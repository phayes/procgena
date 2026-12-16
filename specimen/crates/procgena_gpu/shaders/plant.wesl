// Rest pose of procgena_plant_bevy's near and mid-detail plant.wesl and
// common.wesl. Each patch addresses the same strip as plant_vertex.
// No terrain placements, camera-facing widening, wind or density thinning.
import package::surface::{Patch, Point, words, TAU};
import nibe_gpu::hash::integer::pcg;
import nibe_gpu::hash::float::hash_to_unit_f32;

fn stem_droop(setting: f32, random: f32, height: f32) -> vec2<f32> {
    return vec2<f32>(
            min(setting, 1.0) * random * (0.5 + 0.5 * height),
            clamp(setting - 1.0, 0.0, 1.0),
        );
}

fn blade_curve(
    height: f32,
    lean: vec2<f32>,
    bend: vec2<f32>,
    droop_wanted: f32,
    arch_wanted: f32,
) -> array<vec3<f32>, 3> {
    let wanted = (lean + bend) * height;
    // An upright blade has no side to droop toward.
    let droop = select(0.0, droop_wanted, dot(wanted, wanted) > 1e-12);
    let arch = select(0.0, arch_wanted, dot(wanted, wanted) > 1e-12);
    let horizontal = min(length(wanted) + droop * 0.7 * height, height * 0.95);
    let offset = select(
            vec2<f32>(0.0),
            normalize(wanted) * horizontal,
            horizontal > 1e-6 && dot(wanted, wanted) > 1e-12,
        );
    let p0 = vec3<f32>(0.0);
    var p2 = vec3<f32>(
            offset.x,
            sqrt(max(height * height - horizontal * horizontal, 0.0)) * (1.0 - 0.7 * droop),
            offset.y,
        );
    let ratio = horizontal / max(height, 1e-6);
    var p1 = vec3<f32>(0.0, height * max(1.0 - ratio, 0.05 * max(ratio, 1.0)), 0.0);
    p1.y += (height * 0.9 - p1.y) * min(droop * 2.0, 1.0);
    if arch > 0.0 {
        // Blend towards an arch whose tip rests on the ground. Its top is 0.25 of
        // its span for an undrooped stem, leaving the root at 45°, and flattens to
        // 0.12 as droop rises. The span is sized with the length estimate below,
        // so that the correction leaves a full arch's tip on the ground. Both ends
        // are rooted, so the arch faces along the lean alone and the bend only
        // sways its top, by half as much as it would move a free tip.
        let along = select(normalize(wanted), normalize(lean), dot(lean, lean) > 1e-12);
        let rise = 0.25 - 0.13 * droop;
        let span = height * 3.0 / (2.0 + sqrt(1.0 + 16.0 * rise * rise));
        let tip = vec3<f32>(along.x * span, 0.0, along.y * span);
        let sway = bend * height * 0.5;
        let top = vec3<f32>(
                along.x * span * 0.5 + sway.x,
                2.0 * rise * span,
                along.y * span * 0.5 + sway.y,
            );
        p1 = p1 + (top - p1) * arch;
        p2 = p2 + (tip - p2) * arch;
    }
    for(var i = 0; i < 2; i++) {
        let chord = distance(p2, p0);
        let polygon = distance(p1, p0) + distance(p2, p1);
        let scale = height / max((2.0 * chord + polygon) / 3.0, 1e-6);
        p1 = p0 + (p1 - p0) * scale;
        p2 = p1 + (p2 - p1) * scale;
    }
    return array<vec3<f32>, 3>(p0, p1, p2);
}

fn profile_width(t: f32, profile: f32) -> f32 {
    let pointed = 1.0 - pow(t, 1.4);
    let oval = sqrt(max(4.0 * t * (1.0 - t), 0.0));
    return mix(pointed, oval, profile);
}

fn length_envelope(u: f32, widest: f32) -> f32 {
    let w = clamp(widest, 0.01, 0.99);
    let rise = u / w;
    let fall = (1.0 - u) / (1.0 - w);
    return pow(clamp(select(fall, rise, u < w), 0.0, 1.0), 0.6);
}

/// World-space segment curve and the dimensions and orientation of its visible strip.
struct Segment {
    p0: vec3<f32>,
    p1: vec3<f32>,
    p2: vec3<f32>,
    /// Length scale before bending, in metres.
    length: f32,
    /// Width scale before applying the outline profile, in metres.
    width: f32,
    /// Direction across the strip at its base.
    across: vec3<f32>,
    /// Total base-to-tip rotation of the strip, in radians.
    twist: f32,
    profile: f32,
    fold: f32,
}

fn bezier_point(s: Segment, t: f32) -> vec3<f32> {
    let u = 1.0 - t;
    return s.p0 * (u * u) + s.p1 * (2.0 * u * t) + s.p2 * (t * t);
}

/// Twin of `mirror::bezier_tangent`.
fn bezier_tangent(s: Segment, t: f32) -> vec3<f32> {
    let d = (s.p1 - s.p0) * (2.0 * (1.0 - t)) + (s.p2 - s.p1) * (2.0 * t);
    return normalize(d + vec3<f32>(0.0, 1e-5, 0.0));
}

/// Rotates `v` around the unit-length `axis` by `angle` radians. Twin of
/// `mirror::turn_about`.
fn turn_about(v: vec3<f32>, axis: vec3<f32>, angle: f32) -> vec3<f32> {
    // A zero rotation leaves the vertex unchanged, so no trigonometry is needed.
    if angle == 0.0 {
        return v;
    }
    let c = cos(angle);
    let s = sin(angle);
    return v * c + cross(axis, v) * s + axis * dot(axis, v) * (1.0 - c);
}

/// Position and orientation along a segment at parameter `t`. `frame_at` is the twin
/// of `mirror::frame_at`.
struct SegmentFrame {
    point: vec3<f32>,
    tangent: vec3<f32>,
    /// Twisted width direction, perpendicular to the curve tangent.
    across: vec3<f32>,
    /// Surface-facing direction, computed as across × tangent.
    normal: vec3<f32>,
}

fn frame_at(s: Segment, t: f32) -> SegmentFrame {
    var f: SegmentFrame;
    f.point = bezier_point(s, t);
    f.tangent = bezier_tangent(s, t);
    let twisted = turn_about(s.across, f.tangent, s.twist * t);
    let flat = twisted - f.tangent * dot(twisted, f.tangent);
    f.across = select(vec3<f32>(1.0, 0.0, 0.0), normalize(flat), dot(flat, flat) > 1e-10);
    f.normal = normalize(cross(f.across, f.tangent));
    return f;
}

fn child_segment(parent: Segment, attach: vec4f, size: vec4f, form: vec4f, index: u32, key: f32) -> Segment {
    let count = u32(attach.x);
    // Opposite children share attachment points; alternate children have one each.
    // Index parity selects the side in both arrangements.
    let opposite = attach.y < 0.5;
    let points = select(count, max(count / 2u, 1u), opposite);
    let at_point = select(index, index / 2u, opposite);
    let side = select(1.0, -1.0, (index % 2u) == 1u);
    let u = (f32(at_point) + 0.5) / f32(points);
    let start = attach.z;
    let f = frame_at(parent, start + (1.0 - start) * u);
    let length = size.x * parent.length * length_envelope(u, attach.w);

    // Spread rotates attachments around the parent; angle sweeps them towards its tip.
    // The parent fold also tilts their initial direction.
    let spread = size.w;
    let roll = f32(at_point) * spread * 3.14159265;
    let aside = turn_about(f.across * side, f.tangent, roll);
    let face = turn_about(f.normal, f.tangent, roll);
    let angle = size.z * 1.5707963;
    var out_dir = normalize(aside * cos(angle) + f.tangent * sin(angle));
    out_dir = normalize(out_dir - face * parent.fold * 0.6);

    let droop = form.y;
    let end_dir = normalize(out_dir + vec3<f32>(0.0, -1.2 * droop, 0.0));

    var s: Segment;
    s.p0 = f.point;
    s.p1 = f.point + out_dir * (0.5 * length);
    s.p2 = s.p1 + end_dir * (0.5 * length);
    s.length = length;
    s.width = size.y * length;
    // Flat arrangements align leaf width along the parent. With spread enabled, a
    // horizontal width direction turns the leaf face towards the sky.
    let along = f.tangent - out_dir * dot(f.tangent, out_dir);
    s.across = select(face, normalize(along), dot(along, along) > 1e-6);
    let level_across = cross(out_dir, vec3<f32>(0.0, 1.0, 0.0));
    if spread > 0.0 && dot(level_across, level_across) > 1e-6 {
        s.across = normalize(level_across);
    }
    s.twist = form.z * TAU
        * (fract(key * 7.31 + f32(index) * 0.618) * 2.0 - 1.0);
    s.profile = form.x;
    s.fold = form.w;
    return s;
}

fn rand(seed: u32) -> f32 {
    return hash_to_unit_f32(pcg(seed));
}

fn blade(p: Patch, xy: vec2u) -> Point {
    let base = p.data;
    let root = words[base + 16u];
    let dimensions = words[base + 0];
    let crown = words[base + 1];
    let k = (p.instance / 1024u) % u32(crown.y);
    let seed = bitcast<u32>(crown.x);
    let stem = select(pcg(seed ^ pcg(k)), seed, k == 0u);
    let jitter = 0.35 * (rand(stem ^ 0x5e3u) - 0.5);
    let facing = fract(root.z + select(0.0, (f32(k) + jitter) / crown.y, k > 0u));
    let key = f32(stem >> 24u) / 255.0;
    let bits = (stem >> 24u) | (u32(facing * 256.0) << 8u);
    let height = mix(dimensions.x, dimensions.y, rand(stem ^ 0x68u));
    let width = dimensions.z * (0.75 + 0.5 * rand(stem ^ 0x77u));
    let form = words[base + 3];
    let droop = stem_droop(form.y, rand(bits ^ 0x7c2u), height / max(dimensions.y, 0.001));
    let face = vec2f(sin(facing * TAU), cos(facing * TAU));
    let curve = blade_curve(height, face * dimensions.w, vec2f(0), droop.x, droop.y);
    var s = Segment(
            curve[0],
            curve[1],
            curve[2],
            height,
            width,
            vec3f(face.y, 0, -face.x),
            form.z * TAU * (rand(bits ^ 0x7c1u) * 2.0 - 1.0),
            form.x,
            form.w,
        );
    let i = p.instance % 1024u;
    if p.part >= 2u {
        s = child_segment(s, words[base + 12], words[base + 13], words[base + 6], select(i, i / 32u, p.part == 3u), key);
    }
    if p.part == 3u {
        s = child_segment(s, words[base + 14], words[base + 15], words[base + 9], i % 32u, fract(key + 0.37));
    }
    let head = p.part == 1u && words[base + 12].x == 0.0 && crown.z > 0.0;
    let tip = xy.y == p.rows;
    var t = f32(xy.y) / f32(p.rows);
    if head && !tip {
        t = f32(xy.y) / f32(p.rows - 1u) * (1.0 - 0.5 * crown.z);
    }
    let side = select(f32(xy.x) - 0.5, 0.0, tip);
    let f = frame_at(s, t);
    var shape = profile_width(t, s.profile);
    if p.rows == 1u && (p.part == 3u || words[base + 14].x == 0.0) {
        // A triangular leaf has half the area of its bounding rectangle.
        shape = 2.0 * mix(0.5833333, 0.7853982, s.profile);
    }
    var w = s.width * shape * (1.0 - 0.4 * s.fold);
    // Field look.wesl's resting colour and occlusion. A specimen shares
    // a patch tint across its roots and varies brightness per stem.
    let shade = mix(0.82, 1.12, root.w) * (0.94 + 0.12 * key);
    let green = mix(words[base + 3u * p.part + 1u].xyz, words[base + 3u * p.part + 2u].xyz, pow(t, 0.7)) * shade;
    let straw = dot(green, vec3f(0.3, 0.59, 0.11)) * vec3f(1.25, 1.1, 0.6);
    var colour = mix(green, straw, 0.4 * step(0.8, fract(root.w * 5.3)));
    if head && xy.y + 1u >= p.rows {
        w = max(w, crown.w * width / dimensions.z);
        colour = words[base + 2].xyz;
    }
    let pos = f.point + f.across * side * w;
    let normal = normalize(f.normal + f.across * side * 1.154 * (1.0 - 2.0 * s.fold));
    let ao = 1.0 - words[base + 2].w * (1.0 - smoothstep(0.0, 0.6, pos.y / max(height, 1e-3)));
    return Point(pos + vec3f(root.x, 0, root.y), normal, colour * ao, vec2f(f32(xy.x), t), 0u);
}
