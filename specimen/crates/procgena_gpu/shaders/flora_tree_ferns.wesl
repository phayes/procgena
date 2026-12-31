// Tree ferns whose fronds bend in a planned arc, and what surrounds their stems: dead fronds,
// the bare midribs of older ones, broken stalks and curled young fronds. `TreeFern` in
// `flora_form.wesl` describes each species.
import package::flora_basal::{leader, leader_count, frond_leader};
import package::flora_common::{axes, p, radial, rng, signed, unit, PI, UP};
import package::flora_limb::{axis_at, mark_spray, store_limb, Limb, DRAW};
import package::flora_spray::{blade, picture};

// Draws from the random stream that a living frond takes after its height and heading.
const FROND_DRAWS: u32 = 5u;

// Segments of a living frond, a dead one, a bare midrib, a stub and a crozier.
const FROND: u32 = 22u;
const DEAD: u32 = 10u;
const RIB: u32 = 9u;
const STUB: u32 = 2u;
const CROZIER: u32 = 46u;

fn vector(v: array<f32, 3>) -> vec3f {
    return vec3f(v[0], v[1], v[2]);
}

// How many axes the parts around one stem take.
fn part_count() -> u32 {
    let f = p.s.fern;
    return f.dead + f.ribs + f.stubs + f.croziers;
}

// The first axis of the parts around stem `i`. They follow all the fronds.
fn first_part(i: u32) -> u32 {
    return p.s.first + p.branches * p.stride + i * part_count();
}

// Number of draws that the parts around a stem take, which grow along with frond `i`.
fn part_draws(i: u32) -> u32 {
    let f = p.s.fern;
    if i >= leader_count() {
        return 0u;
    }
    return f.dead * (4u + u32(p.s.canes > 1u)) + f.ribs * 6u + f.stubs * 3u + f.croziers;
}

// The radius of a trunk at height `t`, as a multiple of the plant's trunk radius.
fn bole(t: f32) -> f32 {
    let f = p.s.fern;
    return f.bole_middle + f.bole_foot * pow(1.0 - t, f.bole_foot_power) + f.bole_top * pow(t, f.bole_top_power)
        + f.bole_wave * sin(f.bole_rate * t + f.bole_phase) * (1.0 - f.bole_fade * t);
}

// How the slope of a stalk changes from its foot to its tip.
struct Slope {
    // A value of the constants below.
    kind: u32,
    // The slopes at the foot and the tip of a living frond, the slope of a hanging one, or
    // where a crozier starts to coil.
    a: f32,
    b: f32,
}
const BENT: u32 = 0u;
const HANGING: u32 = 1u;
const BROKEN: u32 = 2u;
const COILED: u32 = 3u;

// Turns of a crozier's coil.
const TURNS: f32 = 1.9;

fn slope_at(s: Slope, t: f32) -> f32 {
    switch s.kind {
        case HANGING {
            // Old fronds bend sharply at the foot and then lie along the trunk.
            let bend = 1.0 - min(1.0, 5.5 * t);
            return -1.52 + s.a + (1.45 - s.a) * bend * bend * 0.9 - 0.1 * t;
        }
        case BROKEN {
            return select(0.7, 1.12 + 0.35 * t, p.s.fern.rough != 0u);
        }
        case COILED {
            if t < s.a {
                return 1.32 + 0.1 * t / s.a;
            }
            let turned = 1.0 - sqrt(max(0.0, 1.0 - (t - s.a) / (1.0 - s.a)));
            return 1.42 + TURNS * 2.0 * PI * turned;
        }
        default {
            return s.a + (s.b - s.a) * pow(t, p.s.fern.bend);
        }
    }
}

// Adds a stalk as axis `id`. It starts at `l.origin`, bends in the upright plane of its
// heading, and sways aside by `sway` times its length. This takes one draw.
fn stalk(id: u32, state: ptr<function, u32>, l: Limb, heading: f32, length: f32, slope: Slope, sway: f32) {
    let out = radial(heading);
    let aside = vec3f(-out.z, 0.0, out.x);
    axes[id].points[0] = vec4f(l.origin, 0.0);
    var run = vec2f(0.0);
    for (var i = 1u; i <= l.segments; i++) {
        let angle = slope_at(slope, (f32(i) - 0.5) / f32(l.segments));
        run += vec2f(cos(angle), sin(angle)) * (length / f32(l.segments));
        let t = f32(i) / f32(l.segments);
        axes[id].points[i] = vec4f(l.origin + out * run.x + UP * run.y + aside * (sway * length * t * t), 0.0);
    }
    axes[id].segments = l.segments;
    store_limb(id, l, signed(state) * PI);
}

// Colours the wood of axis `id` from its foot to its tip. Give both as multiples of the colour
// of the bark texture.
fn stain(id: u32, foot: vec3f, tip: vec3f) {
    axes[id].tint_foot = 0.85 * min(vec3f(1.0), foot);
    axes[id].tint_tip = min(vec3f(1.0), tip);
}

// Gives the stems and roots, which are the axes up to the first frond, the colour of the trunk.
fn stain_stems() {
    let tint = min(vec3f(1.0), vector(p.s.fern.trunk_tint));
    for (var id = 0u; id < p.s.first; id++) {
        axes[id].tint_foot = tint;
        axes[id].tint_tip = tint;
    }
}

// Grows living frond `i` as axis `id`, towards `heading`.
fn fern_frond(id: u32, i: u32, heading: f32, state: ptr<function, u32>) {
    let f = p.s.fern;
    let scale = p.height / f.size;
    let stem = frond_leader(i);
    let stems = leader_count();
    let u = saturate((f32(i / stems) + 0.5) * f32(stems) / f32(p.branches));

    let foot_slope = mix(f.old_foot, f.young_foot, pow(u, f.erect)) + 0.08 * signed(state) + 0.4 * (p.lift - 0.5);
    let tip_slope = mix(f.old_tip, f.young_tip, pow(u, 1.4)) + 0.12 * signed(state) - 0.6 * (p.droop - 0.3);
    let length = scale * p.spread / f.reach * f.frond * (1.0 - 0.16 * u * u * u) * (1.0 + 0.07 * signed(state));
    let sway = 0.06 * signed(state);

    let t = 0.965 + 0.033 * u;
    let foot = axis_at(stem, t);
    let l = Limb(stem, t, foot, vec3f(0.0), scale * f.stalk, FROND, 7u, 1u, 0.0, 0.12);
    stalk(id, state, l, heading, length, Slope(BENT, foot_slope, tip_slope), sway);
    stain(id, vector(f.stalk_tint), vector(f.tip_tint));
    mark_spray(id, foot, 0.86 + 0.26 * u, 1.0);
    axes[id].flower_angle = heading;
}

// A frond that has died and hangs along stem `stem` from height `t`.
fn hanging(id: u32, stem: u32, t: f32, l: Limb, heading: f32, length: f32, flare: f32, state: ptr<function, u32>) {
    let middle = axis_at(stem, t);
    var limb = l;
    limb.origin = middle + radial(heading) * (0.84 * p.radius * bole(t));
    let sway = 0.05 * signed(state);
    stalk(id, state, limb, heading, min(length, 0.96 * middle.y), Slope(HANGING, flare, 0.0), sway);
}

// Grows everything around the stem of frond `i`, which must be the first on its stem.
// `heading` is that of the frond, and `state` the stream after it.
fn fern_parts(i: u32, heading: f32, state: ptr<function, u32>) {
    let f = p.s.fern;
    let scale = p.height / f.size;
    let stem = leader(i);
    let several = p.s.canes > 1u;
    let dry = vector(f.dry_tint);
    var id = first_part(i);

    // Dead fronds that still have their leaflets.
    for (var k = 0u; k < f.dead; k++) {
        let angle = heading + f32(k) * 2.39996 + 0.3 * signed(state);
        let q = (f32(k) + 0.5) / f32(f.dead);
        let length = scale * f.dead_length * (0.72 + 0.36 * abs(signed(state)));
        var flare = 0.02 + 0.16 * q;
        if several {
            flare = 0.22 * abs(signed(state));
        }
        let t = 0.985 - 0.1 * q;
        let l = Limb(stem, t, vec3f(0.0), vec3f(0.0), scale * f.stalk * 0.75, DEAD, 4u, 2u, 0.0, 0.2);
        hanging(id, stem, t, l, angle, length, flare, state);
        stain(id, 0.8 * dry, dry);
        mark_spray(id, axes[id].points[0].xyz, 1.0, 1.0);
        axes[id].flower_angle = angle;
        axes[id].bells = 1u;
        id++;
    }

    // Bare midribs of older fronds.
    for (var k = 0u; k < f.ribs; k++) {
        let q = (f32(k) + 0.5) / f32(f.ribs);
        let tone = 0.6 + 0.6 * abs(signed(state));
        let angle = f32(k) * 2.39996 + 0.4 * signed(state);
        let length = scale * f.rib_length * (0.62 + 0.45 * abs(signed(state)));
        let flare = -0.05 + 0.14 * abs(signed(state)) * (1.0 - 0.4 * q);
        let t = 0.99 - 0.16 * q;
        let l = Limb(stem, t, vec3f(0.0), vec3f(0.0), scale * f.stalk * 0.42, RIB, 4u, 2u, 0.0, 0.25);
        hanging(id, stem, t, l, angle, length, flare, state);
        stain(id, 0.8 * tone * dry, 1.25 * tone * dry);
        id++;
    }

    // Stubs of broken stalks point up around the stem, or only just below the crown.
    let rough = f.rough != 0u;
    for (var k = 0u; k < f.stubs; k++) {
        let q = (f32(k) + 0.5) / f32(f.stubs);
        let t = select(0.955 + 0.035 * q, 0.03 + 0.94 * q, rough);
        let angle = f32(k) * 2.39996 + 0.35 * signed(state);
        let vary = abs(signed(state));
        let length = scale * f.stub_length * select(0.5 + vary, 0.55 + 0.6 * vary, rough);
        let foot = axis_at(stem, t) + radial(angle) * (0.72 * p.radius);
        let radius = scale * f.stalk * select(1.05, 0.72, rough);
        let l = Limb(stem, t, foot, vec3f(0.0), radius, STUB, select(6u, 4u, rough), select(2u, 3u, rough), 0.0, 0.6);
        stalk(id, state, l, angle, length, Slope(BROKEN, 0.0, 0.0), 0.0);
        stain(id, 1.15 * vector(f.stalk_tint), vector(f.stub_tint));
        id++;
    }

    // Young fronds, still curled up, in the middle of the crown.
    for (var k = 0u; k < f.croziers; k++) {
        let angle = heading + 1.2 + 2.2 * f32(k);
        let rise = scale * f.crozier_rise * (0.8 + 0.25 * f32(k));
        let length = rise + scale * f.crozier_coil * TURNS * PI;
        let l = Limb(stem, 0.997, axis_at(stem, 0.997), vec3f(0.0), scale * f.crozier_radius, CROZIER, 9u, 1u, 0.0, 0.42);
        stalk(id, state, l, angle, length, Slope(COILED, rise / length, 0.0), 0.0);
        stain(id, vector(f.skin_tint), 1.5 * vector(f.skin_tint));
        id++;
    }
}

// Adds the leaflets of frond `id`, in two ranks that follow the bend of its midrib. The third
// picture shows a dead leaflet on species that keep their dead fronds.
fn fern_leaflets(id: u32, state: ptr<function, u32>) {
    let f = p.s.fern;
    let old = axes[id].bells != 0u;
    let count = select(f.pairs, f.dead_pairs, old);
    let start = select(f.bare, 0.08, old);
    let reach = p.height / f.size * p.spread / f.reach * f.pinna * select(1.0, 1.05, old);
    let out = radial(axes[id].flower_angle);
    let lateral = vec3f(-out.z, 0.0, out.x);
    let segments = axes[id].segments;
    for (var i = 0u; i < 2u * count; i++) {
        let side = select(-1.0, 1.0, i % 2u == 1u);
        let h = (f32(i / 2u) + 0.5 + 0.13 * side) / f32(count);
        let t = start + (0.996 - start) * h;
        let k = min(segments - 1u, u32(t * f32(segments)));
        let along = unit(axes[id].points[k + 1u].xyz - axes[id].points[k].xyz);
        var normal = cross(along, lateral);
        normal *= select(-1.0, 1.0, normal.y >= 0.0);

        let sweep = mix(f.sweep_first, f.sweep_last, h * h);
        var lean = -f.hang - 0.1 + 0.12 * signed(state);
        var narrowing = min(1.0, 0.52 + 1.7 * h) * pow(1.0 - pow(h, 2.7), 0.75);
        if f.narrow != 0u {
            narrowing = min(1.0, 0.22 + 2.3 * h) * pow(1.0 - pow(h, 3.4), 0.8);
        }
        if old {
            lean = -0.5 + 0.7 * signed(state);
        }
        let dir = unit(lateral * (side * cos(sweep)) + along * sin(sweep) + normal * lean);
        let across = unit(along - dir * dot(along, dir));
        let size = reach * (0.05 + 0.95 * narrowing) * (1.0 + 0.07 * signed(state));

        var light = axes[id].light * (0.93 + 0.16 * h);
        if old {
            picture = 3u;
            light = 0.68 + 0.32 * abs(sin(1.7 * f32(i)));
        } else if f.dead > 0u {
            picture = 1u + i / 2u % 2u;
        }
        // Tuck the bare foot of the leaflet under the midrib.
        let base = axis_at(id, t) - dir * (0.035 * size);
        blade(state, axes[id].leaf_base + i, base, dir, across, size, p.leaf_width * select(1.0, 0.95, old),
            axes[id].cluster, light, 0u, vec3f(0));
    }
    picture = 0u;
}
