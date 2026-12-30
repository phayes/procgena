// Climbers of New Zealand: puawananga, a clematis, and kiekie. Ported from
// nature/new-zealand-ferns.js of ProcThreeTree 2.31. Lengths are in metres.
import package::flora_brush::{add_hoops, add_leaf, add_twig, hoop, ink, leaf, Curve, Hoop, FOLIAGE};
import package::flora_common::{radial, unit, PI, UP};
import package::flora_order::{claim, counting};
import package::flora_plants_forms as f;
import package::flora_plants_surfaces::{accent, attach, base, bead, count, form, jitter, part, phase, quad, rand, ring, sample_at, vary, Sample, TAU, TURN};

// The most segments of a midrib.
const STEPS: u32 = 28u;

// A shoot or leaf that bends in the upright plane of its heading. It is laid out once, and
// then read at any point along it.
struct Midrib {
    root: vec3f,
    out: vec3f,
    side: vec3f,
    sway: f32,
    steps: u32,
    // Distance outwards, height above the root and slope at every step.
    line: array<vec3f, 29>,
}
var<private> midrib: Midrib;

// Lays out a midrib whose slope changes from `foot` to `tip`, in radians. It has turned
// `(quick * t)^power` of the way at fraction `t` of its length, and rests on the ground if it
// reaches that.
fn lay(root: vec3f, heading: f32, length: f32, foot: f32, tip: f32, quick: f32, power: f32, sway: f32, steps: u32) {
    let out = radial(heading);
    midrib.root = root;
    midrib.out = out;
    midrib.side = vec3f(-out.z, 0.0, out.x);
    midrib.sway = sway * length;
    midrib.steps = steps;
    var at = vec2f(0.0);
    for (var i = 1u; i <= steps; i++) {
        let t = (f32(i) - 0.5) / f32(steps);
        var slope = foot + (tip - foot) * pow(min(1.0, quick * t), power);
        if slope < 0.0 && slope > -1.6 {
            slope = max(slope, min(0.06, -6.0 * (root.y + at.y - 0.04) / length));
        }
        at += vec2f(cos(slope), sin(slope)) * (length / f32(steps));
        midrib.line[i] = vec3f(at, slope);
    }
    midrib.line[0] = vec3f(0.0, 0.0, midrib.line[1].z);
}

fn rib_at(t: f32) -> vec3f {
    let x = saturate(t) * f32(midrib.steps);
    let i = min(midrib.steps - 1u, u32(x));
    let at = mix(midrib.line[i], midrib.line[i + 1u], x - f32(i));
    return midrib.root + midrib.out * at.x + UP * at.y + midrib.side * (midrib.sway * t * t);
}

fn rib_slope(t: f32) -> f32 {
    let x = saturate(t) * f32(midrib.steps) + 0.5;
    let i = min(midrib.steps - 1u, u32(x));
    return mix(midrib.line[i].z, midrib.line[i + 1u].z, min(1.0, x - f32(i)));
}

fn rib_dir(t: f32) -> vec3f {
    let slope = rib_slope(t);
    return midrib.out * cos(slope) + UP * sin(slope);
}

// The way that the upper side of an arching leaf faces.
fn rib_normal(t: f32) -> vec3f {
    let slope = rib_slope(t);
    return UP * cos(slope) - midrib.out * sin(slope);
}

fn vine(i: u32) {
    if form() == f::NZ_KIEKIE {
        kiekie(i);
    } else {
        clematis(i);
    }
}

// The old stems of the clematis climb around each other.
fn clematis_stem(k: u32, t: f32) -> vec3f {
    let turn = 6.0 * t + 2.1 * f32(k);
    let lean = phase + 2.1 * f32(k);
    return vec3f(0.055 * sin(turn), 1.85 * t, 0.055 * cos(turn)) + radial(lean) * (0.16 * t * t);
}

// Leathery leaflets in threes, and white six-pointed stars, on a shoot that hangs from the
// stems. The first three invocations also draw a stem each.
fn clematis(i: u32) {
    let wood = ink(0x75604au);
    if i < 3u {
        var last: Hoop;
        for (var j = 0u; j <= 26u; j++) {
            let t = f32(j) / 26.0;
            let dir = unit(clematis_stem(i, t + 0.01) - clematis_stem(i, t - 0.01));
            var next = hoop(clematis_stem(i, t), dir, 0.02 - 0.008 * t - 0.003 * f32(i), wood * (0.78 + 0.26 * t), t);
            next.lobes = 3.0;
            next.depth = 0.2;
            next.turn = 22.0 * t;
            if j > 0u {
                add_hoops(last, next, 12u, 0u);
            }
            last = next;
        }
    }

    // Most shoots spill from the top and hang to the ground. Some scramble low.
    let low = i % 5u == 4u;
    let start = select(0.45 + 0.55 * pow(fract(f32(i) * 0.7549), 0.6), 0.05 + 0.3 * rand(), low);
    let heading = phase + f32(i) * TURN;
    let length = select(0.55 + 0.5 * rand() + 0.85 * start, 0.6 + 0.3 * rand(), low);
    let foot = select(0.25, 0.7, low) + 0.7 * rand();
    let tip = select(-1.5 + 0.12 * jitter(), -0.9, low);
    lay(clematis_stem(i % 3u, start), heading, length, foot, tip, select(2.1, 1.12, low), 0.8, 0.2 * jitter(), STEPS);
    attach(3u, rib_at(0.0), rib_at(1.0));

    let shoot = mix(wood, base, 0.3);
    var last = hoop(rib_at(0.0), rib_dir(0.0), 0.0045, 0.78 * shoot, 0.0);
    for (var j = 1u; j <= 10u; j++) {
        let t = f32(j) / 10.0;
        let next = hoop(rib_at(t), rib_dir(t), 0.0045 - 0.0033 * t, shoot * (0.78 + 0.26 * t), t);
        add_hoops(last, next, 4u, 0u);
        last = next;
    }

    let nodes = u32(round(3.0 + 5.2 * length));
    for (var j = 0u; j < nodes; j++) {
        let t = 0.1 + 0.9 * (f32(j) + 0.5 * rand()) / f32(nodes);
        let node = rib_at(t);
        let along = rib_dir(t);
        for (var s = 0u; s < 2u; s++) {
            let side = 2.0 * f32(s) - 1.0;
            let turn = select(1.25, 0.35, j % 2u == 1u);
            let dir = unit(midrib.side * (side * cos(turn)) + rib_normal(t) * (sin(turn) * select(0.35, 1.0, s == 1u)) + 0.35 * along);
            let green = mix(base, accent, 0.25 * rand()) * vary(0.4);
            leaf_of_three(node, dir, 0.09 * (0.8 + 0.4 * rand()), green, mix(green, wood, 0.3));
        }

        // Flowers open in loose groups above the leaves on the outer half.
        if t < 0.3 || (i + j) % 2u == 1u {
            continue;
        }
        let group = 1u + u32(round(1.9 * rand()));
        for (var k = 0u; k < group; k++) {
            let turn = f32(k) - 1.0;
            let face = unit(0.75 * radial(heading + 0.8 * turn + 0.35 * jitter()) + 0.75 * UP) + along * (0.25 * jitter());
            let way = 0.62 * radial(heading + 1.15 * turn + 0.4 * jitter()) + 0.72 * UP;
            let end = node + way * (0.12 + 0.05 * rand());
            add_twig(Curve(node, 0.5 * (node + end), end), 0.0013, 0.0011, mix(base, ink(0xa6b06au), 0.5), 1u, 3u);
            star(end, unit(face), 0.066 * (0.84 + 0.3 * rand()));
        }
    }
}

// A leaf of three leaflets that turn their upper sides to the light.
fn leaf_of_three(at: vec3f, dir: vec3f, size: f32, green: vec3f, stalk: vec3f) {
    var face = unit(UP - dir * dir.y + 0.35 * radial(TAU * rand()));
    let hand = at + dir * (0.55 * size);
    let over = unit(cross(dir, face));
    face = unit(cross(over, dir));
    add_twig(Curve(at, 0.5 * (at + hand), hand), 0.0013, 0.001, stalk, 1u, 3u);
    for (var i = 0u; i < 3u; i++) {
        let side = f32(i) - 1.0;
        let middle = i == 1u;
        let way = unit(dir * select(0.2, 1.0, middle) + over * side);
        let length = size * select(1.02, 1.2, middle);
        var l = leaf(hand + way * (size * select(0.06, 0.12, middle)), way, length, 0.33 * size, green, 0.2, 0.0);
        l.face = face;
        l.sag = face * (-0.2 * length);
        l.fold = 0.12;
        l.rows = 5u;
        for (var j = 0u; j <= l.rows; j++) {
            let t = f32(j) / f32(l.rows);
            l.outline[j] = max(0.03, 1.08 * sqrt(min(1.0, 0.02 + 2.6 * t)) * (1.0 - pow(t, 2.4)));
        }
        l.light = vec2f(0.86, 1.12);
        add_leaf(l);
    }
}

// A flower with a brush of golden stamens. `axis` is the way it faces.
fn star(at: vec3f, axis: vec3f, r: f32) {
    let white = ink(0xf9fcffu);
    let petals = select(6u, 7u, rand() < 0.2);
    let open = 0.12 + 0.35 * rand();
    let spin = TAU * rand();
    for (var k = 0u; k < petals; k++) {
        let out = ring(axis, spin + f32(k) * TAU / f32(petals) + 0.08 * jitter());
        let dir = unit(out + axis * open);
        let length = r * (0.94 + 0.1 * rand());
        var l = leaf(at + dir * (0.04 * r), dir, length, 0.235 * r, mix(white, ink(0xeaf3e6u), 0.4), 0.0, 0.0);
        l.face = unit(axis - dir * dot(axis, dir));
        l.sag = l.face * (-length * (0.16 * jitter() + 0.08));
        l.fold = 0.22;
        l.tile = 2u;
        l.tip_colour = white;
        l.rows = 5u;
        for (var j = 0u; j <= l.rows; j++) {
            let t = f32(j) / f32(l.rows);
            l.outline[j] = max(0.03, min(1.0, 0.3 + 2.0 * t) * pow(1.0 - pow(t, 4.5), 0.7));
        }
        l.light = vec2f(1.0, 1.02);
        l.ridge = 1.03;
        add_leaf(l);
    }

    bead(at + axis * (0.07 * r), axis, 0.14 * r, 0.11 * r, 1.0, ink(0xdcc93au), 3u, 6u, 3u);
    for (var k = 0u; k < 9u; k++) {
        let reach = 0.12 + 0.32 * sqrt(f32(k) / 9.0);
        let way = ring(axis, spin + f32(k) * TURN) * reach + axis * (0.36 - 0.35 * reach);
        var l = leaf(at, unit(way), r * length(way), 0.034 * r, ink(0xf2c81cu), 0.0, f32(k));
        l.cols = 1u;
        l.tile = 2u;
        l.rows = 2u;
        l.outline = array<f32, 9>(0.55, 0.55, 1.4, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        l.light = vec2f(0.95, 1.1);
        add_leaf(l);
    }
}

// Where a stem of kiekie runs. It creeps in from its own root, then climbs and leans out.
struct Climb {
    heading: f32,
    height: f32,
    foot: f32,
    out: f32,
    lean: f32,
}

fn climb_at(c: Climb, t: f32) -> vec3f {
    let bow = 5.2 * t * c.height + c.heading;
    return radial(c.heading) * (c.foot * pow(1.0 - t, 2.4)) + radial(c.lean) * (c.out * pow(t, 2.2))
        + radial(bow) * (0.06 * sin(PI * t)) + vec3f(0.1 * t, 0.012 + c.height * pow(t, 1.3), 0.0);
}

fn climb_dir(c: Climb, t: f32) -> vec3f {
    return unit(climb_at(c, min(1.0, t + 0.01)) - climb_at(c, max(0.0, t - 0.01)));
}

// One ringed stem of kiekie, with its clinging roots and a heavy tuft of arching leaves.
fn kiekie(i: u32) {
    let wood = ink(0x8b7254u);
    let dead = ink(0x9a7c50u);
    let heading = phase + f32(i) * TURN;
    let low = i + 1u == count();
    var c = Climb(heading, 0.42, 0.2 + 0.3 * rand(), 0.62, heading + 2.4 + 0.5 * jitter());
    if !low {
        c.height = 2.2 - 1.35 * pow(f32(i) / f32(max(2u, count()) - 1u), 0.85) + 0.12 * jitter();
        c.out = 0.16 + 0.5 * f32(i) / f32(count()) + 0.12 * rand();
    }
    attach(3u, climb_at(c, 0.0), climb_at(c, 1.0));

    // Raised rings mark the fallen leaves.
    let rows = u32(round(14.0 + 22.0 * c.height));
    var last: Hoop;
    for (var j = 0u; j <= rows; j++) {
        let t = f32(j) / f32(rows);
        let raised = j % 2u == 1u;
        let radius = (0.021 - 0.004 * t) * select(0.93, 1.13, raised);
        let next = hoop(climb_at(c, t), climb_dir(c, t), radius, wood * select(0.72, 1.08, raised), t);
        if j > 0u {
            add_hoops(last, next, 8u, 0u);
        }
        last = next;
    }

    // Short clinging roots reach sideways in combs. A few long ones hang free.
    for (var k = 0u; f32(k) < 15.0 * c.height; k++) {
        let at = climb_at(c, 0.08 + 0.8 * rand());
        let turn = heading + 1.1 * jitter() + select(PI, 0.0, k % 2u == 1u);
        let long = k % 5u == 0u;
        let length = min(at.y, select(0.07 + 0.12 * rand(), 0.25 + 0.4 * rand(), long));
        let dir = unit(radial(turn) * select(1.0, 0.22, long) + UP * select(-0.25, -1.0, long));
        var root = leaf(at, dir, length, 0.004, mix(wood, dead, 0.4) * vary(0.4), 0.0, 0.0);
        root.face = unit(radial(turn) * select(0.3, 1.0, long) + UP * select(1.0, 0.2, long));
        root.sag = root.face * (-0.35 * length);
        root.cols = 1u;
        root.tile = 0u;
        root.rows = 4u;
        root.outline = array<f32, 9>(1.0, 0.82, 0.65, 0.48, 0.3, 0.0, 0.0, 0.0, 0.0);
        root.light = vec2f(0.86, 1.12);
        add_leaf(root);
    }

    let axis = unit(climb_dir(c, 0.98) + 0.75 * UP);
    kiekie_tuft(climb_at(c, 1.0), axis, select(0.78, 0.62, low) * (0.88 + 0.2 * rand()), i < 3u);
}

fn kiekie_tuft(at: vec3f, axis: vec3f, size: f32, bloom: bool) {
    let cream = ink(0xfbffeeu);
    let leaves = 46u;
    // The heart of a flowering tuft stays open around its bracts.
    let grown = select(leaves, 29u, bloom);
    for (var i = 0u; i < grown; i++) {
        let u = (f32(i) + 0.5) / f32(leaves);
        let old = f32(i) < 0.1 * f32(leaves);
        let length = size * (0.82 + 0.3 * rand()) * (1.0 - 0.35 * pow(u, 4.0));
        var foot = 0.3 + 1.17 * pow(u, 0.8);
        var tip = foot - 1.7 + 0.5 * u + 0.25 * jitter();
        var colour = mix(base, accent, 0.55 * rand()) * vary(0.45);
        if old {
            foot = -0.25;
            tip = -1.52;
            colour = ink(0x9a7c50u) * vary(0.7);
        }
        let heading = phase + f32(i) * TURN;
        let root = at + axis * (0.15 * u - 0.05) + radial(heading) * 0.012;
        lay(root, heading, length, foot, tip, 1.0, 1.3, 0.12 * jitter(), 14u);
        add_strap(Strap(colour, 0.0235 * select(1.0, 0.75, old), cream, select(0.35, 0.0, old)));
    }
    if !bloom {
        return;
    }

    // Fleshy cream bracts open around three upright spikes.
    let top = at + axis * 0.19;
    add_twig(Curve(at, 0.5 * (at + top), top), 0.017, 0.02, mix(base, cream, 0.5), 1u, 6u);
    for (var i = 0u; i < 9u; i++) {
        let heading = f32(i) * TURN;
        let lean = 0.45 + 0.6 * (1.0 - f32(i) / 9.0);
        let length = 0.27 * (1.1 - 0.35 * f32(i) / 9.0);
        var bract = leaf(top + radial(heading) * 0.012, unit(radial(heading) * lean + 0.8 * UP), length, 0.043, cream, 0.0, 0.0);
        bract.face = unit(-0.8 * radial(heading) + UP * lean);
        bract.sag = bract.face * (-0.12 * length);
        bract.fold = 0.35;
        bract.tile = 2u;
        bract.rows = 6u;
        for (var j = 0u; j <= bract.rows; j++) {
            let t = f32(j) / f32(bract.rows);
            bract.outline[j] = max(0.03, min(1.0, 0.6 + 2.0 * t) * (1.0 - pow(t, 2.4)));
        }
        bract.light = vec2f(1.0, 1.1);
        bract.ridge = 1.05;
        add_leaf(bract);
    }
    let spike = mix(cream, ink(0xcdbd72u), 0.5);
    for (var i = 0u; i < 3u; i++) {
        let out = radial(2.1 * f32(i));
        let dir = unit(0.25 * out + UP);
        var last: Hoop;
        for (var j = 0u; j <= 6u; j++) {
            let t = f32(j) / 6.0;
            let radius = 0.012 * sqrt(1.02 - pow(t, 6.0));
            let next = hoop(top + out * 0.012 + dir * (0.13 * t), dir, radius, spike * (0.78 + 0.26 * t), t);
            if j > 0u {
                add_hoops(last, next, 7u, 3u);
            }
            last = next;
        }
    }
}

// A long leaf along the current midrib, folded along its middle.
struct Strap {
    colour: vec3f,
    half: f32,
    // Its foot is mixed with this colour by this share.
    pale: vec3f,
    share: f32,
}

fn strap_spot(s: Strap, u: f32, t: f32) -> Sample {
    let x = 2.0 * u - 1.0;
    let half = s.half * (min(1.0, 0.7 + 3.0 * t) * (1.0 - t * t * t) + 0.02);
    let up = rib_normal(t);
    let at = rib_at(t) + midrib.side * (x * half) + up * (0.42 * abs(x) * half);
    let light = 0.72 + 0.42 * sqrt(t) - select(0.0, 0.08, x == 0.0);
    let colour = mix(s.colour * light, s.pale, select(0.0, s.share, t == 0.0));
    return sample_at(at, unit(up - midrib.side * (0.42 * sign(x))), colour, 1u, u, t);
}

fn add_strap(s: Strap) {
    let rows = 8u;
    var first = claim(rows * 2u * 6u);
    part(FOLIAGE);
    if counting {
        return;
    }
    for (var j = 0u; j < rows; j++) {
        let t = vec2f(f32(j), f32(j + 1u)) / f32(rows);
        for (var k = 0u; k < 2u; k++) {
            let u = vec2f(f32(k), f32(k + 1u)) / 2.0;
            quad(first, strap_spot(s, u.x, t.x), strap_spot(s, u.y, t.x), strap_spot(s, u.y, t.y), strap_spot(s, u.x, t.y));
            first += 6u;
        }
    }
}
