// Leaves made of several parts: leaflets along a stalk, or fingers that spread from
// one point. Each part follows the outline that `flora_compound.wesl` paints.

import package::flora_paint_common::p as paint;
import package::flora_common::{p, PI};
import package::flora_compound::{arc, joined_row, joined_rows, joined_width};
import package::flora_spray::Blade;
import package::flora_sprig_leaves::{above_petiole, leaf_triangle, on_stalk, petiole, raised_point, STALK_FOOT};
import package::flora_sprig_seeds::{stream_unit, LEAFLETS};
import package::flora_toothed::{teeth_per_vein, toothed_leaflet, toothed_width, tooth_shift, vein_count, worn_width, Toothed, TOOTHED};
import package::surface::Point;

// Rows of points along a leaflet and a finger, and how far along a leaflet each one is.
// Keep the counts in step with `src/flora/sprigs.rs`.
const FINGER_STEPS = 8u;
const LEAFLET_STEPS = 7u;
const STEPS = array<f32, LEAFLET_STEPS>(0.0, 0.1, 0.28, 0.5, 0.72, 0.9, 1.0);

// Rows of points between the ends of a plain leaflet, or 0 for the full `LEAFLET_STEPS`.
// Twiglets with very many leaves set this before they build them.
var<private> plain_rows: u32 = 0u;

// How far along each small leaflet of a divided leaf its rows of points are. Trees with
// very many leaves have three rows, or two. `p.pinnule_rows` is the count, or 0 where those
// along each side stalk join into one strip.
fn pinnule_row(j: u32) -> f32 {
    if p.pinnule_rows == 2u {
        return array<f32, 2>(0.1, 0.9)[j];
    }
    if p.pinnule_rows == 3u {
        return array<f32, 3>(0.06, 0.5, 0.95)[j];
    }
    return array<f32, 5>(0.02, 0.15, 0.5, 0.85, 0.98)[j];
}

// Width of a small leaflet at that row, as a fraction of its widest part.
fn pinnule_width(j: u32) -> f32 {
    // The narrowest are only a few pixels wide in the picture, so stay well inside them.
    let fit = select(1.0, 0.92, has_trait(FINE_PINNULES) || paint.pinnae >= 13.5);
    return fit * select(arc(pinnule_row(j), 0.53), 0.715, p.pinnule_rows == 2u);
}

// How far along each lobe of a leaflet its rows of points are. There are three or four,
// again depending on the number of leaves.
fn lobe_row(j: u32) -> f32 {
    if lobe_rows() == 3u {
        return array<f32, 3>(0.0, 0.62, 1.0)[j];
    }
    return array<f32, 4>(0.0, 0.5, 0.85, 1.0)[j];
}

// Sections along the middle of a leaflet with lobes. Keep in step with
// `src/flora/sprigs.rs`.
const RIB_STEPS = 4u;

// Sections along the stalk that carries the leaflets, and how strongly it arches. Keep
// the sections in step with `src/flora/sprigs.rs`.
const STALK_STEPS = 4u;
const ARCH = 0.35;

fn lobe_rows() -> u32 {
    return clamp(p.pinnule_rows, 3u, 4u);
}

// Bits of `paint.traits`, numbered in `src/flora_maps/profile.rs`.
const OWN_OUTLINE = 65536u;
const EQUAL_PAIRS = 131072u;
const LARGE_UPPER_PAIR = 262144u;
const LOBED_PINNAE = 524288u;
const FINE_PINNULES = 1048576u;
const ALTERNATE_PINNULES = 2097152u;
const BUTTERFLY = 4194304u;
const BIFOLIATE = 1024u;
const SAW_FINGERS = 256u;
const OBOVATE = 8388608u;

fn has_trait(bit: u32) -> bool {
    return (paint.traits & bit) != 0u;
}

// How the leaflet being built stands off the leaf's surface. Lengths are in leaf lengths,
// and directions run across the leaf, then along it.
struct Pose {
    // Where the leaflet joins the stalk, the way it points, and its length.
    foot: vec2f,
    axis: vec2f,
    length: f32,
    // Slope at the foot, and how far the tip then sinks, as a share of the length.
    rise: f32,
    sag: f32,
    // Slope from its left edge to its right edge.
    roll: f32,
    // Slope from its middle up to both edges.
    fold: f32,
    // How strongly the stalk that carries it arches.
    arch: f32,
}

var<private> pose: Pose;

// Lets the parts that follow lie along the leaf's stalk, which arches by `arch`.
fn lie_flat(arch: f32) {
    pose = Pose(vec2f(0.0), vec2f(0.0, 1.0), 1.0, 0.0, 0.0, 0.0, 0.0, arch);
}

// Poses a leaflet that runs from `foot` to `tip`, given as in `begin_strip`. No two
// values of `seed` give quite the same pose.
fn pose_leaflet(blade: Blade, foot: vec2f, tip: vec2f, fold: f32, seed: f32) {
    let scale = vec2f(blade.width, 1.0);
    let reach = (tip - foot) * scale;
    let long = max(length(reach), 0.001);
    let phase = 2.0 * PI * stream_unit(LEAFLETS, 0u);
    let rise = 0.4 + 0.2 * sin(seed * 12.9 + phase);
    let sag = 0.55 + 0.15 * sin(seed * 7.7 + 2.0 * phase);
    let roll = 0.32 * sin(seed * 4.1 + 3.0 * phase);
    pose = Pose(foot * scale, reach / long, long, rise, sag, roll, fold, pose.arch);
}

// A point of the leaflet being built: its distance from the leaf's central stalk,
// negative on the left, then its height.
fn posed_point(blade: Blade, at: vec2f) -> Point {
    // Measure along the leaflet, and sideways from its middle.
    let from_foot = at * vec2f(blade.width, 1.0) - pose.foot;
    let sideways = vec2f(-pose.axis.y, pose.axis.x);
    let t = dot(from_foot, pose.axis) / pose.length;
    let aside = dot(from_foot, sideways);

    var lift = pose.length * t * (pose.rise - pose.sag * t) + pose.roll * aside + pose.fold * abs(aside);
    var slope = pose.axis * (pose.rise - 2.0 * pose.sag * t)
        + sideways * (pose.roll + pose.fold * sign(aside));

    // The stalk climbs from the twig, then bends over.
    lift += pose.arch * at.y * (0.8 - 1.2 * at.y);
    slope.y += pose.arch * (0.8 - 2.4 * at.y);
    return raised_point(blade, at.y, at.x, lift, slope);
}

// The last two points of the strip of triangles being built.
var<private> strip: array<Point, 2>;

// Starts a strip with an edge from `a` to `b`. Each has its distance from the leaf's
// central stalk, negative on the left, then its height.
fn begin_strip(blade: Blade, a: vec2f, b: vec2f) {
    strip = array<Point, 2>(posed_point(blade, a), posed_point(blade, b));
}

// Continues the strip to a new edge.
fn extend_strip(blade: Blade, a: vec2f, b: vec2f, leaf: u32) {
    let next = array<Point, 2>(posed_point(blade, a), posed_point(blade, b));
    // An edge that is a single point needs only one triangle.
    if any(strip[0].uv != strip[1].uv) {
        leaf_triangle(strip[0], strip[1], next[1], leaf);
    }
    if any(a != b) {
        leaf_triangle(strip[0], next[1], next[0], leaf);
    }
    strip = next;
}

// The stalk that carries all the leaflets.
fn stalk(blade: Blade, width: f32, top: f32, leaf: u32) {
    lie_flat(ARCH);
    on_stalk = true;
    begin_strip(blade, vec2f(-width, STALK_FOOT), vec2f(width, STALK_FOOT));
    for (var j = 1u; j <= STALK_STEPS; j++) {
        let v = mix(STALK_FOOT, top, f32(j) / f32(STALK_STEPS));
        extend_strip(blade, vec2f(-width, v), vec2f(width, v), leaf);
    }
    on_stalk = false;
}

// The leaflet at the end of the stalk, from height `base` to `tip`.
fn end_leaflet(blade: Blade, base: f32, tip: f32, width: f32, power: f32, swell: f32, leaf: u32) {
    // It carries on along the arch of the stalk, so it needs little bend of its own.
    pose_leaflet(blade, vec2f(0.0, base), vec2f(0.0, tip), 0.0, f32(leaf));
    pose.rise *= 0.3;
    pose.sag *= 0.3;
    for (var j = 0u; j < LEAFLET_STEPS; j++) {
        let f = STEPS[j];
        let half = max(select(0.0, 0.022, j == 0u), width * arc(f, power) * (1.0 - swell + 2.0 * swell * f));
        let v = mix(base, tip, f);
        if j == 0u {
            begin_strip(blade, vec2f(-half, v), vec2f(half, v));
        } else {
            extend_strip(blade, vec2f(-half, v), vec2f(half, v), leaf);
        }
    }
}

// Adds a leaf made of pairs of leaflets along a stalk.
fn unfold_leaflets(blade: Blade, leaf: u32) {
    if has_trait(TOOTHED) {
        toothed_leaf(blade, leaf);
    } else if !has_trait(OWN_OUTLINE) {
        plain_leaflets(blade, leaf);
    } else if has_trait(EQUAL_PAIRS) {
        equal_leaflets(blade, leaf);
    } else {
        shaped_leaflets(blade, leaf);
    }
}

// Toothed leaflets, as on brambles and roses: one at the end of the stalk, then the pairs
// along it. Each is folded along its middle. `p.pinnule_rows` is 5 for the finest ones, 3
// for ones with fewer folds, 2 for ones without teeth, or 1 for ones with three points on each
// edge.
fn toothed_leaf(blade: Blade, leaf: u32) {
    let variant = f32(blade.tile);
    let terminal = paint.terminal != 0u;
    let top = select(paint.leaflet_last, paint.leaflet_top, terminal);
    stalk(blade, 0.022, top + 0.02, leaf);
    for (var i = select(2u, 1u, terminal); i < 2u + 2u * u32(max(1.0, paint.pairs)); i++) {
        // The one at the end counts as the right half of pair 0.
        let side = f32(i % 2u) * 2.0 - 1.0;
        let l = toothed_leaflet(i / 2u, side, variant);
        let along = vec2f(side * sin(l.angle), cos(l.angle));
        let above = vec2f(-side * cos(l.angle), sin(l.angle));

        // Convert to distances from the central stalk in units of half the picture's width.
        let scale = vec2f(1.0 / paint.leaflet_aspect, 1.0);
        let foot = vec2f(0.0, l.foot);
        let long = along * scale * l.length;
        pose_leaflet(blade, foot, foot + long, 0.17, f32(i + 31u * leaf));
        // They lie flatter than most, and the one at the end follows the stalk's arch.
        pose.rise *= select(0.55, 0.25, i == 1u);
        pose.sag *= 0.45;
        for (var h = 0u; h < 2u; h++) {
            let half = f32(h) * 2.0 - 1.0;
            half_leaflet(blade, l, long, above * scale * half, i > 1u && h == 0u, leaf);
        }
    }
}

// One half of a toothed leaflet, from its middle to its edge. `long` runs from its foot to
// its tip and `aside` one leaf length sideways, as in `begin_strip`. `lower` is true for
// the half of a side leaflet that faces the twig.
fn half_leaflet(blade: Blade, l: Toothed, long: vec2f, aside: vec2f, lower: bool, leaf: u32) {
    let foot = vec2f(0.0, l.foot);
    let plain = p.pinnule_rows <= 2u;
    let plainest = p.pinnule_rows == 1u;
    let teeth = teeth_per_vein() * vein_count();
    let count = select(select(2u * teeth, LEAFLET_STEPS - 1u, plain), 3u, plainest);
    let per_rib = select(
        select(2u * teeth_per_vein() * select(3u, 1u, p.pinnule_rows == 5u), 2u, plain), 3u, plainest,
    );

    var rib = posed_point(blade, foot);
    var edge = rib;
    // How far along the leaflet the last vein started.
    var middle = 0.0;
    for (var j = 0u; j < count; j++) {
        // The two ends of each tooth, on either side of the step to the next.
        var t = (f32(j / 2u) + select(0.02, 0.98, j % 2u == 1u)) / f32(teeth);
        var width = 0.0;
        var back = 0.0;
        if plain {
            t = select(STEPS[j] + select(0.0, 0.02, j == 0u), 0.12 + 0.36 * f32(j), plainest);
            width = worn_width(l, t, lower);
        } else {
            width = toothed_width(l, t, lower);
            back = min(t, tooth_shift(l, t, width, lower));
        }
        let next = posed_point(blade, foot + long * (t - back) + aside * width);
        leaf_triangle(rib, edge, next, leaf);
        edge = next;
        if (j + 1u) % per_rib == 0u {
            // The tooth here leans, so its vein starts closer to the foot. A vein that
            // started beside the point would leave the leaflet in front of the tooth.
            let start = t - select(tooth_shift(l, t, 0.0, lower), 0.0, plain);
            middle = max(middle, start);
            let next_rib = posed_point(blade, foot + long * middle);
            leaf_triangle(rib, edge, next_rib, leaf);
            rib = next_rib;
        }
    }
    leaf_triangle(rib, edge, posed_point(blade, foot + long), leaf);
}

// Leaflets of a species without an outline of its own.
fn plain_leaflets(blade: Blade, leaf: u32) {
    let variant = f32(blade.tile);
    let pairs = max(1.0, paint.pairs);
    let single = pairs == 1.0;
    let terminal = paint.terminal != 0u;
    let divided = paint.pinnae > 0.0;
    let bifoliate = has_trait(BIFOLIATE);
    let last = select(0.745, 0.69, terminal);
    let start = select(0.13, 0.37, single);
    let pitch = select((last - start) / max(1.0, pairs - 1.0), 0.46, single);

    stalk(blade, 0.026, select(select(last + 0.026, 0.82, terminal), start + 0.02, bifoliate), leaf);
    if terminal {
        end_leaflet(blade, select(last, 0.48, single), 0.97, select(0.156, 0.374, single), 0.65, 0.0, leaf);
    }

    let widest = select(select(0.42, 0.45, divided), 0.66, bifoliate);
    // Rows for each part of a divided leaflet: one in the gap before it, then one or two
    // beside it, depending on the number of leaves.
    let each = clamp(p.pinnule_rows, 2u, 3u);
    let joined = divided && p.pinnule_rows == 0u;
    let whole = select(plain_rows + 2u, LEAFLET_STEPS, plain_rows == 0u);
    let rows = select(select(whole, each * u32(ceil(paint.pinnae)) + each + 1u, divided), joined_rows(), joined);
    for (var i = 0u; i < 2u * u32(pairs); i++) {
        let pair = f32(i / 2u);
        let side = f32(i % 2u) * 2.0 - 1.0;
        let age = pair / max(1.0, pairs - 1.0);
        let reach = (0.91 - 0.28 * age * age) * (0.96 + 0.037 * sin(pair * 29.0 + variant + side));
        let foot = start + pitch * (pair - 0.045 * side);
        let tip = foot + reach * select(0.141, 0.28, single) + 0.015 * reach * reach;
        pose_leaflet(blade, vec2f(0.0, foot), vec2f(side * reach, tip), 0.0, f32(i + 31u * leaf));
        for (var j = 0u; j < rows; j++) {
            var t = 0.0;
            var cut = 1.0;
            if joined {
                t = joined_row(j);
            } else if divided {
                let within = select(array<f32, 3>(0.0, 0.3, 0.7)[j % each], 0.5 * f32(j % each), each == 2u);
                t = saturate((f32(j / each) - 0.5 + within - 0.14 * side) / paint.pinnae);
                cut = 1.0 - 0.67 * pow(abs(sin(PI * (t * paint.pinnae + 0.14 * side))), 6.0);
            } else if plain_rows > 0u {
                t = saturate((f32(j) - 0.45) / (f32(plain_rows) + 0.1));
            } else {
                t = STEPS[j];
            }
            let width = select(widest * arc(t, select(0.61, 0.34, divided)) * cut, joined_width(t), joined);
            let x = 0.01 + t * reach;
            let middle = foot + x * select(0.141, 0.28, single) + 0.015 * x * x;
            let a = vec2f(side * x, middle - pitch * width);
            let b = vec2f(side * x, middle + pitch * width);
            if j == 0u {
                begin_strip(blade, a, b);
            } else {
                extend_strip(blade, a, b, leaf);
            }
        }
    }
}

// Many leaflets of the same size.
fn equal_leaflets(blade: Blade, leaf: u32) {
    let variant = f32(blade.tile);
    let pairs = max(1.0, paint.pairs);
    let single = pairs == 1.0;
    let terminal = paint.terminal != 0u;
    let start = select(0.115, 0.43, single);
    let pitch = select(0.79 / pairs, 0.49, single);

    stalk(blade, 0.036, select(start + pitch * (pairs - 0.954), 0.928, terminal), leaf);
    if terminal {
        end_leaflet(blade, 0.899, 0.997, 0.142, 0.5, 0.0, leaf);
    }
    for (var i = 0u; i < 2u * u32(pairs); i++) {
        let pair = f32(i / 2u);
        let side = f32(i % 2u) * 2.0 - 1.0;
        let reach = 0.84 + 0.06 * sin(2.3 * pair + side + variant);
        let foot = start + pitch * (pair + 0.046 * side);
        let tip = vec2f(side * reach, foot + 0.048 * reach);
        pose_leaflet(blade, vec2f(0.0, foot), tip, 0.0, f32(i + 31u * leaf));
        for (var j = 0u; j < LEAFLET_STEPS; j++) {
            let x = STEPS[j] * reach;
            let width = 0.39 * arc(STEPS[j], 0.48);
            let middle = foot + 0.048 * x;
            let a = vec2f(side * x, middle - pitch * width);
            let b = vec2f(side * x, middle + pitch * width);
            if j == 0u {
                begin_strip(blade, a, b);
            } else {
                extend_strip(blade, a, b, leaf);
            }
        }
    }
}

// One leaflet of a leaf whose species sets its outline.
struct Leaflet {
    pair: f32,
    side: f32,
    variant: f32,
    // Height of its foot on the stalk, and the distance to the next pair.
    along: f32,
    pitch: f32,
    // Distance from the stalk to its tip.
    reach: f32,
}

// A point at fraction `t` along the leaflet, `row` pairs above its central vein.
fn on_leaflet(l: Leaflet, t: f32, row: f32) -> vec2f {
    let x = t * l.reach;
    var v = l.along + l.pitch * (row + paint.curve * t * (1.0 - t)) + paint.rise * x + 0.023 * x * x;
    v += 0.011 * x * sin(12.0 * v + l.variant + 2.4 * l.side);
    return vec2f(l.side * x, v);
}

// Leaflets whose outline the species sets. They may be divided once more.
fn shaped_leaflets(blade: Blade, leaf: u32) {
    let variant = f32(blade.tile);
    let pairs = u32(max(1.0, paint.pairs));
    let single = pairs == 1u;
    let start = select(paint.first_pair, 0.334, single);
    let end = select(paint.last_pair, start, single);
    let pitch = select((end - start) / max(1.0, f32(pairs) - 1.0), 0.45, single);
    let terminal = paint.terminal != 0u;
    let worn = 1.0 - 0.5 * paint.tooth;

    let top = end + select(pitch * paint.stagger * 0.5, 0.03, terminal);
    stalk(blade, 0.022, top, leaf);
    if terminal {
        let tip = end + select(0.014, paint.petiolule, paint.petiolule > 0.0);
        end_leaflet(blade, tip, 0.975, worn * paint.terminal_width * 0.99, 0.64, 0.121, leaf);
    }

    for (var i = 0u; i < 2u * pairs; i++) {
        let pair = f32(i / 2u);
        let side = f32(i % 2u) * 2.0 - 1.0;
        let age = pair / max(1.0, f32(pairs) - 1.0);
        let reach = select(0.936 - 0.257 * age * age, 0.61 + 0.3 * age, has_trait(LARGE_UPPER_PAIR))
            * (0.976 + 0.024 * sin(4.8 * pair + variant + side));
        let along = start + pitch * (pair + 0.5 * paint.stagger * side);
        let leaflet = Leaflet(pair, side, variant, along, pitch, reach);
        // The small parts of a divided leaflet stand up in a V along its middle.
        let fold = select(0.0, 0.5, paint.pinnae > 0.0);
        pose_leaflet(blade, vec2f(0.0, along), on_leaflet(leaflet, 1.0, 0.0), fold, f32(i + 31u * leaf));
        if has_trait(LOBED_PINNAE) {
            lobed_leaflet(blade, leaflet, age, leaf);
        } else if paint.pinnae > 0.0 {
            divided_leaflet(blade, leaflet, pairs, leaf);
        } else {
            whole_leaflet(blade, leaflet, worn, leaf);
        }
    }
}

// A leaflet with a smooth edge, on a short stalk of its own.
fn whole_leaflet(blade: Blade, l: Leaflet, worn: f32, leaf: u32) {
    begin_strip(blade, on_leaflet(l, 0.0, -0.026), on_leaflet(l, 0.0, 0.026));
    for (var j = 0u; j < LEAFLET_STEPS; j++) {
        let t = mix(paint.petiolule, 1.0, STEPS[j]);
        let shape = arc(STEPS[j], select(0.68, 0.37, has_trait(BUTTERFLY)));
        let width = max(select(0.0, 0.02, j == 0u), worn * paint.slender * shape);
        extend_strip(blade, on_leaflet(l, t, -width), on_leaflet(l, t, width), leaf);
    }
}

// A leaflet cut into slanting lobes that join along its middle.
fn lobed_leaflet(blade: Blade, l: Leaflet, age: f32, leaf: u32) {
    for (var j = 0u; j <= RIB_STEPS; j++) {
        let t = 0.99 * f32(j) / f32(RIB_STEPS);
        let width = 0.085 * (1.0 - pow(t, 6.0));
        if j == 0u {
            begin_strip(blade, on_leaflet(l, t, -width), on_leaflet(l, t, width));
        } else {
            extend_strip(blade, on_leaflet(l, t, -width), on_leaflet(l, t, width), leaf);
        }
    }

    let count = paint.pinnae - round(2.0 * age);
    for (var k = 2u; k < 2u * u32(max(1.0, count)); k++) {
        let lobe = f32(k / 2u);
        let half = f32(k % 2u) * 2.0 - 1.0;
        let reach = 0.416 + 0.066 * sin(4.0 * lobe + l.variant + l.pair);
        for (var j = 0u; j < lobe_rows(); j++) {
            let d = lobe_row(j) * reach;
            let width = 0.275 * (1.0 - pow(lobe_row(j), 3.0));
            var ends: array<vec2f, 2>;
            for (var e = 0u; e < 2u; e++) {
                let goal = lobe + (f32(e) * 2.0 - 1.0) * width + 1.77 * d;
                var t = goal / (count + 0.72);
                t = (goal - 0.09 * sin(7.0 * t + l.side + l.pair)) / (count + 0.72);
                ends[e] = on_leaflet(l, clamp(t, 0.0, 0.995), half * d);
            }
            if j == 0u {
                begin_strip(blade, ends[0], ends[1]);
            } else {
                extend_strip(blade, ends[0], ends[1], leaf);
            }
        }
    }
}

// A leaflet divided into rows of smaller leaflets, as on mimosas and jacarandas.
fn divided_leaflet(blade: Blade, l: Leaflet, pairs: u32, leaf: u32) {
    let fine = has_trait(FINE_PINNULES);
    let alternate = has_trait(ALTERNATE_PINNULES);
    let long_form = (pairs == 3u && paint.pinnae >= 10.0) || fine;
    if p.pinnule_rows == 0u {
        for (var j = 0u; j < joined_rows(); j++) {
            let t = joined_row(j);
            let width = joined_width(t);
            if j == 0u {
                begin_strip(blade, on_leaflet(l, t, -width), on_leaflet(l, t, width));
            } else {
                extend_strip(blade, on_leaflet(l, t, -width), on_leaflet(l, t, width), leaf);
            }
        }
        return;
    }
    let wire = select(0.046, 0.02, long_form);
    let end = 1.0 - select(0.65, 0.43, alternate) / paint.pinnae;
    begin_strip(blade, on_leaflet(l, 0.0, -wire), on_leaflet(l, 0.0, wire));
    extend_strip(blade, on_leaflet(l, 0.5 * end, -wire), on_leaflet(l, 0.5 * end, wire), leaf);
    extend_strip(blade, on_leaflet(l, end, -wire), on_leaflet(l, end, wire), leaf);

    for (var k = 0u; k < 2u * u32(paint.pinnae); k++) {
        let cell = f32(k / 2u);
        let half = f32(k % 2u) * 2.0 - 1.0;
        let shift = 0.27 + select(0.0, 0.4, alternate && half > 0.0);
        for (var j = 0u; j < p.pinnule_rows; j++) {
            var ends: array<vec2f, 2>;
            for (var e = 0u; e < 2u; e++) {
                // Each edge has its own width and length.
                let way = (f32(e) * 2.0 - 1.0) * pinnule_width(j);
                var at = cell + 0.35 * way;
                at = cell + way * (0.35 + 0.042 * sin(4.0 * at + l.pair + l.variant));
                var length = select(0.451, 0.21, pairs == 2u);
                if long_form {
                    length = 0.348 + 0.045 * sin(2.7 * cell + l.pair + l.variant);
                }
                if fine {
                    length = 0.33 + 0.053 * sin(7.0 * at + l.side + l.variant);
                }

                // The slant and length also change along the row, so close in on them.
                let goal = at + shift;
                var t = goal / (paint.pinnae + 0.42);
                var d = 0.0;
                for (var n = 0u; n < 3u; n++) {
                    d = pinnule_row(j) * length * (1.0 - 0.37 * t * t);
                    let sweep = select(0.72, 1.65 + 0.42 * sin(11.0 * t + l.pair + l.side), long_form);
                    t = clamp((goal + sweep * d) / (paint.pinnae + 0.42), 0.0, 0.998);
                }
                ends[e] = on_leaflet(l, t, half * d);
            }
            if j == 0u {
                begin_strip(blade, ends[0], ends[1]);
            } else {
                extend_strip(blade, ends[0], ends[1], leaf);
            }
        }
    }
}

// Adds a hand-shaped leaf, whose fingers spread from the top of its stalk.
fn unfold_fingers(blade: Blade, leaf: u32) {
    // `palmate` measures angles from this height, with heights stretched by `tall`.
    let base = 0.19;
    let tall = 1.54;
    petiole(blade, above_petiole(base), leaf);

    // A finger with a stalk widens quickly just above it.
    let steps = array<f32, FINGER_STEPS>(0.0, 0.15, 0.3, 0.45, 0.62, 0.8, 0.92, 1.0);
    let half_count = max(0.5, (paint.fingers - 1.0) * 0.5);
    let interval = 1.26 / half_count;
    for (var i = 0u; i <= u32(round(2.0 * half_count)); i++) {
        let finger = f32(i) - half_count;
        let dir = vec2f(sin(finger * interval), cos(finger * interval));
        let reach = 1.18 - 0.288 * abs(finger) / half_count;
        let foot = vec2f(0.0, above_petiole(base));
        let tip = vec2f(dir.x * reach, above_petiole(base + dir.y * reach / tall));
        lie_flat(0.0);
        pose_leaflet(blade, foot, tip, 0.0, f32(i + 31u * leaf));
        for (var j = 0u; j <= FINGER_STEPS; j++) {
            // Each finger may start with a short stalk of its own.
            let t = select(0.0, mix(paint.petiolule, 1.0, steps[max(j, 1u) - 1u]), j > 0u);
            let length = t * reach;
            // The straight edges between points cut off a little of the painted 0.18.
            var width = 0.189 * paint.finger_width * pow(2.0 / half_count, 0.65) * arc(t, 0.89) * (0.86 + t * 0.22);
            // Cut through the middle of the teeth.
            if has_trait(SAW_FINGERS) {
                width *= 1.0 - 0.22 * paint.tooth;
            }
            if has_trait(OBOVATE) {
                width *= (0.42 + 1.26 * t) * (1.0 - 0.16 * paint.tooth);
            }
            if paint.petiolule > 0.0 {
                width = min(width, 0.012 + 0.39 * interval * length * saturate((t - paint.petiolule) * 8.0));
            }
            // Neighbours meet halfway between them.
            width = min(width, length * tan(0.5 * interval));

            var ends: array<vec2f, 2>;
            for (var e = 0u; e < 2u; e++) {
                let at = dir * length + vec2f(-dir.y, dir.x) * width * (1.0 - 2.0 * f32(e));
                ends[e] = vec2f(at.x, above_petiole(base + at.y / tall));
            }
            if j == 0u {
                begin_strip(blade, ends[0], ends[1]);
            } else {
                extend_strip(blade, ends[0], ends[1], leaf);
            }
        }
    }
}
