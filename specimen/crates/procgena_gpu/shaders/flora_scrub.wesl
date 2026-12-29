// Dense native shrubs of New Zealand: hebes, kakabeak, matagouri and wire-netting bush. Ported
// from nature/new-zealand-scrub.js of ProcThreeTree 2.31. Lengths are in metres.
//
// Each invocation draws one cane, fork or shoot. A shoot joins the nearest branch below it, so
// it works out where all the branches are first.
import package::flora_brush::{add_hoops, add_leaf, add_twig, curve_at, hoop, ink, leaf, Curve, Hoop, Leaf};
import package::flora_common::{p, radial, unit, PI, UP};
import package::flora_plants_forms as f;
import package::flora_plants_surfaces::{accent, attach, base, bead, form, jitter, phase, rand, ring, state, vary, TAU, TURN};

// How a species' branches fill a rounded mound. Packed by `src/flora/scrub.rs`.
struct Mound {
    height: f32,
    wide: f32,
    canes: u32,
    // Forks for each cane.
    forks: u32,
    shoots: u32,
    // Usual length of a shoot, and radius of the canes.
    shoot: f32,
    girth: f32,
    // How crooked the branches are, and how uneven the outline is.
    crook: f32,
    rough: f32,
    // Height at which the mound is widest, as a share of its height.
    belly: f32,
    // Width of the foot, as a share of that of the mound, and how far branches sag.
    foot: f32,
    sag: f32,
    // Whether branches turn sharply at even steps.
    kinked: bool,
}

fn mound() -> Mound {
    let a = bitcast<vec4f>(p.plant[1]);
    let b = bitcast<vec4f>(p.plant[2]);
    let c = bitcast<vec4f>(p.plant[3]);
    return Mound(a.x, a.y, u32(a.z), u32(a.w), u32(b.x), b.y, b.z, b.w, c.x, c.y, c.z, c.w, p.plant[4].x != 0u);
}

// Elbows of a kinked branch, and points on each cane and fork that others may grow from.
const ELBOWS: u32 = 6u;
const CANE_SPOTS: u32 = 9u;
const FORK_SPOTS: u32 = 7u;

// Position and radius of the branches at those points. The size allows for 12 canes and 80
// forks.
var<workgroup> spots: array<vec4f, 668>;

// Starts a random stream for one branch, which every invocation can repeat.
fn restart(kind: u32, i: u32) {
    state = p.seed ^ (kind * 0x9e3779b9u + i * 0x85ebca6bu);
    _ = rand();
}

// End of branch `i` of `n`. All of them together fill the mound evenly. `deep` is 0 in its
// heart and 1 on the outside.
fn mound_end(m: Mound, i: u32, n: f32, deep: f32, skew: f32) -> vec3f {
    // Two thirds of the ends fill the taller upper part.
    let q = (f32(i) + 0.5) / n;
    let y = select((0.68 - q) / 0.32, 1.0 - q / 0.68, q < 0.68);
    let a = f32(i) * TURN + phase + skew;
    // Broad shoulders and hollows, so that no two sides share an outline.
    let swell = 1.0 + m.rough * (0.6 * sin(2.0 * a + phase + 1.7 * y) + 0.55 * sin(3.0 * a - 2.0 * phase - 2.4 * y)
        + 0.4 * sin(5.0 * a + 3.0 * y));
    let k = swell * deep;
    let middle = m.height * m.belly;
    let rise = select(middle, m.height - middle, y > 0.0);
    let out = m.wide * pow(max(0.0, 1.0 - y * y), 0.42) * k;
    return radial(a) * out + UP * max(0.04 * m.height, middle + rise * y * k);
}

struct Branch {
    curve: Curve,
    // How far the elbows stand out, or 0 for a smooth branch.
    elbow: vec3f,
    radius: f32,
}

fn zigzag(n: f32) -> f32 {
    if n <= 0.0 || n >= f32(ELBOWS) {
        return 0.0;
    }
    return select(-1.0, 1.0, u32(n) % 2u == 1u);
}

fn branch_at(b: Branch, t: f32) -> vec3f {
    let x = t * f32(ELBOWS);
    return curve_at(b.curve, t) + b.elbow * mix(zigzag(floor(x)), zigzag(floor(x) + 1.0), fract(x));
}

fn branch_dir(b: Branch, t: f32) -> vec3f {
    return unit(branch_at(b, min(1.0, t + 0.02)) - branch_at(b, max(0.0, t - 0.02)));
}

fn bent(m: Mound, a: vec3f, z: vec3f, radius: f32, kinked: bool) -> Branch {
    let length = distance(a, z);
    let axis = (z - a) / max(length, 1e-5);
    let turn = PI * jitter();
    let middle = 0.5 * (a + z) - UP * (m.sag * length) + ring(axis, turn) * (m.crook * length * jitter());
    let elbow = ring(axis, turn + 1.0) * select(0.0, 0.32 * length / f32(ELBOWS), kinked);
    return Branch(Curve(a, middle, z), elbow, radius);
}

// Cane `i`, which rises from the ground.
fn cane(m: Mound, i: u32) -> Branch {
    restart(1u, i);
    let end = mound_end(m, i, 1.35 * f32(m.canes), 0.62 + 0.12 * jitter(), 0.0);
    let heading = atan2(end.z, end.x) + 0.5 * jitter();
    let foot = radial(heading) * (m.foot * m.wide * sqrt((f32(i) + 0.4) / f32(m.canes)));
    let radius = m.girth * (0.75 + 0.4 * rand());
    return bent(m, foot, end, radius, m.kinked);
}

// Fork `i`, which grows from the nearest cane. Call it after `mark_canes`.
fn fork(m: Mound, i: u32) -> Branch {
    restart(2u, i);
    let end = mound_end(m, i, f32(m.canes * m.forks), 0.5 + 0.34 * rand(), 1.0);
    let spot = nearest(end, 0.0, m.canes * CANE_SPOTS);
    return bent(m, spot.xyz, end, min(0.8 * spot.w, 0.5 * m.girth), m.kinked);
}

// The cheapest of the first `n` spots to join is about `ideal` away, and not above `end`.
fn nearest(end: vec3f, ideal: f32, n: u32) -> vec4f {
    var best = 1e9;
    var pick = vec4f(0.0);
    for (var i = 0u; i < n; i++) {
        let spot = spots[i];
        let cost = abs(distance(spot.xyz, end) - ideal) + 0.9 * max(0.0, spot.y - end.y);
        if cost < best {
            best = cost;
            pick = spot;
        }
    }
    return pick;
}

fn mark_canes(m: Mound) {
    for (var i = 0u; i < m.canes; i++) {
        mark(cane(m, i), i * CANE_SPOTS, CANE_SPOTS, 0.12);
    }
}

fn mark(b: Branch, first: u32, n: u32, start: f32) {
    for (var j = 0u; j < n; j++) {
        let t = mix(start, 1.0, f32(j) / f32(n - 1u));
        spots[first + j] = vec4f(branch_at(b, t), b.radius * (1.0 - 0.6 * t));
    }
}

fn add_branch(b: Branch, tip: f32, colour: vec3f, rows: u32, sides: u32) {
    var last: Hoop;
    for (var j = 0u; j <= rows; j++) {
        let t = f32(j) / f32(rows);
        let next = hoop(branch_at(b, t), branch_dir(b, t), mix(b.radius, tip, t), colour * (0.78 + 0.26 * t), t);
        if j > 0u {
            add_hoops(last, next, sides, 0u);
        }
        last = next;
    }
}

// A shoot with leaves, and what each species adds to it.
struct Shoot {
    branch: Branch,
    k: u32,
    length: f32,
    end: vec3f,
    // Which way its tip points.
    dir: vec3f,
    // 0 in the heart of the mound and 1 on the outside.
    layer: f32,
}

// End of shoot `i`, then its layer. It leaves the random stream ready for the rest of the shoot.
fn shoot_end(m: Mound, i: u32) -> vec4f {
    restart(3u, i);
    let layer = shoot_layer(i);
    let deep = (0.3 + 0.7 * sqrt(layer)) * (1.0 + 0.07 * jitter());
    return vec4f(mound_end(m, i, f32(m.shoots), deep, 2.0), layer);
}

fn shoot_layer(i: u32) -> f32 {
    return fract(f32(i) * 0.7548776662 + 0.3);
}

fn scrub(i: u32) {
    let m = mound();
    let look = bark_colours();
    if i < m.canes {
        let b = cane(m, i);
        attach(3u, branch_at(b, 0.0), branch_at(b, 1.0));
        add_branch(b, 0.36 * b.radius, look.bark, select(8u, ELBOWS, m.kinked), 6u);
        return;
    }
    mark_canes(m);
    let forks = m.canes * m.forks;
    if i < m.canes + forks {
        let b = fork(m, i - m.canes);
        attach(3u, branch_at(b, 0.0), branch_at(b, 1.0));
        add_branch(b, 0.4 * b.radius, look.bark, select(5u, ELBOWS, m.kinked), 4u);
        return;
    }
    let canes = m.canes * CANE_SPOTS;
    for (var j = 0u; j < forks; j++) {
        mark(fork(m, j), canes + j * FORK_SPOTS, FORK_SPOTS, 0.15);
    }

    let k = i - m.canes - forks;
    let end = shoot_end(m, k);
    let spot = nearest(end.xyz, m.shoot, canes + forks * FORK_SPOTS);
    let b = bent(m, spot.xyz, end.xyz, min(0.7 * spot.w, 0.2 * m.girth), false);
    let s = Shoot(b, k, max(distance(spot.xyz, end.xyz), 0.01), end.xyz, unit(end.xyz - branch_at(b, 0.9)), end.w);
    attach(3u, spot.xyz, end.xyz);

    let g = form();
    if g != f::MATAGOURI && g != f::WIRE_NETTING {
        add_branch(b, 0.07 * m.girth, mix(0.8 * look.bark, look.green, end.w), 3u, 3u);
    }
    switch g {
        case f::WHIPCORD { whipcord(s); }
        case f::KAKABEAK { kakabeak(m, s); }
        case f::MATAGOURI { matagouri(s); }
        case f::WIRE_NETTING { netting(s); }
        default { hebe(s, g == f::KOROMIKO); }
    }
}

// Colour of the branches, and of the youngest shoots.
struct Barks {
    bark: vec3f,
    green: vec3f,
}

fn bark_colours() -> Barks {
    switch form() {
        case f::KOROMIKO { return Barks(ink(0x6d5a46u), ink(0x8f9a52u)); }
        case f::NAPUKA { return Barks(ink(0x6d5a48u), ink(0x80743fu)); }
        case f::KAKABEAK { return Barks(ink(0x75623fu), ink(0x7f9a4au)); }
        case f::MATAGOURI { return Barks(ink(0x7d766bu), ink(0x7d766bu)); }
        case f::WIRE_NETTING {
            let wood = mix(ink(0x3b312bu), ink(0x6f655bu), 0.45);
            return Barks(wood, wood);
        }
        default { return Barks(ink(0x6a5442u), ink(0x6a5442u)); }
    }
}

// The small open cup of a flower: four lobes on a short tube.
fn cup(at: vec3f, dir: vec3f, length: f32, r: f32, colour: vec3f, throat: vec3f) {
    add_hoops(hoop(at, dir, 0.2 * r, throat, 0.0), hoop(at + dir * length, dir, r, colour, 1.0), 4u, 2u);
}

// Koromiko and napuka: opposite leaves in crossed pairs, and flower spikes that rise from
// between them at the tips of the outer shoots.
fn hebe(s: Shoot, willow: bool) {
    let step = select(0.02, 0.03, willow);
    let span = min(0.94 * s.length, select(0.1, 0.17, willow));
    let nodes = max(2u, u32(round(span / step)));
    let inner = s.layer < 0.42;
    let young = select(ink(0x8fa54cu), ink(0xa3b866u), willow);
    var tints = array<vec3f, 3>(base, ink(0x3f7434u), ink(0x5b8a42u));
    if willow {
        tints = array<vec3f, 3>(base, ink(0x4f7d38u), ink(0x6d9348u));
    }
    for (var j = 0u; j < nodes; j++) {
        let t = 1.0 - span * (1.0 - (f32(j) + 0.7) / f32(nodes)) / s.length;
        let at = branch_at(s.branch, min(1.0, t));
        let axis = branch_dir(s.branch, t);
        // Older leaves spread wider.
        let open = 1.3 - 0.85 * pow((f32(j) + 0.5) / f32(nodes), 1.8);
        let last = j + 1u == nodes;
        let size = select(1.0, 0.7, last) * (0.84 + 0.3 * rand());
        for (var h = 0u; h < 2u; h++) {
            let out = ring(axis, f32(s.k) + f32(j) * 0.5 * PI + f32(h) * PI + 0.25 * jitter());
            // Lift the leaves to the light instead of leaving them on edge.
            let dir = unit(unit(out * sin(open) + axis * cos(open)) + 0.14 * UP);
            var colour = tints[(j + h + s.k) % 3u] * (vary(0.4) * select(1.0, 0.78, inner));
            if last {
                colour = mix(colour, young, 0.45);
            }
            let droop = select(0.08, 0.3, willow) * (0.6 + 0.8 * rand());
            var l = leaf(at, dir, select(0.082, 0.115, willow) * size, select(0.0185, 0.0125, willow) * size, colour, droop, 0.0);
            l.fold = 0.3;
            if willow {
                l.rows = 4u;
                l.outline = array<f32, 9>(0.22, 0.86, 0.97, 0.62, 0.04, 0.0, 0.0, 0.0, 0.0);
            } else {
                l.rows = 5u;
                l.outline = array<f32, 9>(0.14, 0.63, 0.93, 1.0, 0.8, 0.2, 0.0, 0.0, 0.0);
            }
            add_leaf(l);
        }
    }

    // Spikes stand on every few of the outer shoots.
    if s.layer < 0.55 || s.end.y < select(0.3, 0.55, willow) || s.k % select(2u, 3u, willow) != 0u {
        return;
    }
    let spikes = select(1u, 2u, rand() < 0.35);
    for (var n = 0u; n < spikes; n++) {
        let root = branch_at(s.branch, 0.96);
        let out = ring(s.dir, f32(s.k) + f32(n) * PI + 0.4);
        let length = select(0.082, 0.165, willow) * (0.85 + 0.3 * rand());
        let dir = unit(0.5 * radial(atan2(s.end.z, s.end.x)) + select(0.9, 0.8, willow) * UP + 0.45 * out);
        let end = root + dir * length - UP * select(0.0, 0.16 * length, willow);
        spike(Curve(root, root + dir * (0.55 * length), end), willow);
    }
}

// A tapering core of buds, clothed in open flowers whose long stamens stand well clear.
fn spike(c: Curve, willow: bool) {
    let b = Branch(c, vec3f(0.0), 0.0);
    let start = 0.2;
    let open = select(0.56, 0.8, willow);
    let r = select(0.0185, 0.0195, willow);
    let lobe = select(0.0058, 0.0066, willow);
    let white = 1.5 * ink(0xfbfff4u);
    let petal = select(accent, white, willow);
    let throat = petal * select(0.8, 0.92, willow);
    let bud = select(ink(0xa3174fu), ink(0xeef3dcu), willow);
    let thread = select(ink(0xc552b4u), white, willow);
    let anther = select(ink(0x5c2a78u), white, willow);
    add_twig(c, 0.0019, 0.0008, ink(0xa9b66au), 3u, 3u);

    var last: Hoop;
    for (var j = 0u; j <= 5u; j++) {
        let u = f32(j) / 5.0;
        let t = mix(start, 1.0, u);
        var radius = r * (1.0 - 0.78 * pow(u, 1.5)) * select(0.62, 0.1, j == 5u);
        radius = select(radius, 0.2 * r, j == 0u);
        let colour = mix(petal, bud, saturate(5.0 * (u - open + 0.12))) * (0.8 + 0.1 * u);
        let next = hoop(branch_at(b, t), branch_dir(b, t), radius, colour, u);
        if j > 0u {
            add_hoops(last, next, 5u, 2u);
        }
        last = next;
    }

    let florets = select(60u, 56u, willow);
    for (var j = 0u; j < florets; j++) {
        let u = (f32(j) + 0.4) / f32(florets);
        let t = mix(start, 1.0, u);
        let at = branch_at(b, t);
        let axis = branch_dir(b, t);
        let dir = unit(ring(axis, f32(j) * TURN) + axis * (0.15 + 0.75 * u * u));
        let wide = r * (1.0 - 0.78 * pow(u, 1.5));
        if u > open + 0.08 * jitter() {
            cup(at, dir, 0.95 * wide, 0.5 * lobe, bud, bud);
            continue;
        }
        cup(at + dir * (0.25 * wide), dir, 0.5 * wide, lobe * (0.85 + 0.3 * rand()), petal, throat);
        for (var h = 0u; h < 1u + j % 2u; h++) {
            let way = unit(dir + axis * (0.5 * jitter()) + UP * (0.3 * jitter()));
            var l = leaf(at + dir * (0.5 * wide), way, wide * (0.8 + 0.4 * rand()), 0.0009, thread, 0.0, f32(j + h));
            l.cols = 1u;
            l.tile = 2u;
            l.outline = array<f32, 9>(0.8, 1.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            l.tip_colour = anther;
            l.light = vec2f(1.0, 1.05);
            add_leaf(l);
        }
    }
}

// A plump cord of scale leaves pressed to the stem. The third picture shows the scales.
fn cord(c: Branch, start: f32, power: f32, radius: f32, colour: vec3f, rows: u32) {
    var last: Hoop;
    for (var j = 0u; j <= rows; j++) {
        let t = f32(j) / f32(rows);
        let along = mix(start, 1.0, 1.0 - pow(1.0 - t, power));
        var next = hoop(branch_at(c, along), branch_dir(c, along), radius * select(1.0, 0.12, j == rows), colour * (0.72 + 0.4 * t), t);
        // Pairs of leaves stand crosswise to the last pair.
        next.lobes = 2.0;
        next.depth = 0.1;
        next.turn = PI * f32(j);
        if j > 0u {
            add_hoops(last, next, 8u, 3u);
        }
        last = next;
    }
}

fn whipcord(s: Shoot) {
    let tints = array<vec3f, 4>(base, ink(0x8a9430u), ink(0xa5a53au), ink(0x6f8530u));
    let radius = 0.0027;
    let start = max(0.0, 1.0 - 0.07 / s.length);
    cord(s.branch, start, 2.4, radius, tints[s.k % 4u] * (vary(0.35) * select(1.0, 0.8, s.layer < 0.35)), 5u);

    // Short side cords rise beside the main one, like the fingers of a hand.
    for (var j = 0u; j < 2u; j++) {
        let t = max(0.05, 1.0 - (0.05 - 0.02 * f32(j)) / max(0.06, s.length));
        let at = branch_at(s.branch, t);
        let axis = branch_dir(s.branch, t);
        let out = ring(axis, f32(s.k) + f32(j) * PI + 0.6 * jitter());
        let length = 0.045 * (0.7 + 0.5 * rand());
        var bend = at + out * (0.34 * length) + axis * (0.3 * length);
        var end = at + out * (0.44 * length) + axis * length + UP * (0.2 * length);
        bend.y = max(0.006, bend.y);
        end.y = max(0.006, end.y);
        let arm = Branch(Curve(at, bend, end), vec3f(0.0), 0.0);
        cord(arm, 0.0, 2.2, 0.94 * radius, tints[(s.k + j + 1u) % 4u] * vary(0.35), 4u);
    }

    // A tight head of small white flowers caps some of the cords.
    if s.layer < 0.7 || s.end.y < 0.1 || s.k % 3u != 0u {
        return;
    }
    let throat = ink(0xe9ecc9u);
    for (var j = 0u; j < 7u; j++) {
        let q = sqrt((f32(j) + 0.3) / 7.0);
        let out = ring(s.dir, f32(j) * TURN);
        let dir = unit(UP + s.dir + out * (1.5 * q));
        let at = s.end + dir * 0.0035 + out * (0.004 * q);
        cup(at, dir, 0.0045, 0.002, throat, throat);
        for (var h = 0u; h < 4u; h++) {
            let way = unit(ring(dir, f32(h) * 0.5 * PI + f32(j)) + 0.45 * dir);
            add_petal(at + dir * 0.0035, way, dir, 0.0052, 0.0023, ink(0xfdfcf8u), array<f32, 9>(0.5, 1.0, 0.45, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0));
        }
    }
}

// A flat petal of two sections that faces along `axis`.
fn add_petal(at: vec3f, dir: vec3f, axis: vec3f, length: f32, half: f32, colour: vec3f, outline: array<f32, 9>) {
    var l = leaf(at, dir, length, half, colour, 0.0, 0.0);
    l.face = unit(axis - dir * dot(axis, dir));
    l.rows = 2u;
    l.cols = 1u;
    l.tile = 2u;
    l.outline = outline;
    l.light = vec2f(0.94, 1.08);
    add_leaf(l);
}

// Kakabeak: ferny leaves on arching branches, and hanging bunches of flowers.
fn kakabeak(m: Mound, s: Shoot) {
    let tints = array<vec3f, 3>(base, ink(0x4d8a35u), ink(0x74ab48u));
    let inner = s.layer < 0.4;
    let n = select(3u, 2u, inner);
    let span = min(0.9 * s.length, 0.14);
    for (var j = 0u; j < n; j++) {
        let t = 1.0 - span * (f32(n) - 0.9 - f32(j)) / f32(n) / s.length;
        let axis = branch_dir(s.branch, t);
        let share = f32(j) / f32(n);
        let dir = unit(ring(axis, f32(s.k) + 2.6 * f32(j)) + axis * (0.5 + 0.5 * share) + 0.12 * UP);
        let colour = tints[(s.k + j) % 3u] * (vary(0.35) * select(1.0, 0.8, inner));
        let length = 0.155 * (0.85 + 0.35 * rand());
        pinnate(branch_at(s.branch, min(1.0, t)), dir, length, select(8u, 6u, inner), colour, select(0.035, 0.041, inner));
    }
    if !hangs(m, s.k) {
        return;
    }

    // The bunch hangs clear of the leaves on the outer side.
    let calyx = ink(0x9fb45cu);
    let a = atan2(s.end.z, s.end.x);
    let root = branch_at(s.branch, 0.92);
    let hub = root + radial(a) * 0.1 - UP * 0.075;
    add_twig(Curve(root, root + radial(a) * 0.085 + UP * 0.012, hub), 0.0022, 0.0018, calyx, 4u, 4u);
    let count = 6u + u32(4.0 * rand());
    for (var j = 0u; j < count; j++) {
        // Two whorls, the lower one tucked inside the upper.
        let low = f32(j % 2u);
        let out = radial(a + f32(j) * TAU / f32(count) + 0.45 * jitter());
        let top = hub + UP * (0.014 - 0.03 * low);
        let seat = top + out * (select(0.036, 0.018, j % 2u == 1u) * (0.8 + 0.5 * rand())) - UP * (0.012 + 0.03 * low + 0.022 * rand());
        add_twig(Curve(top, 0.5 * (top + seat), seat), 0.0012, 0.0012, calyx, 1u, 3u);
        beak(seat, out, 0.07 * (0.8 + 0.36 * rand()), accent * vary(0.2), calyx);
    }
}

// The most bunches of flowers on one plant.
const BUNCHES: u32 = 18u;

// Whether shoot `k` carries a bunch of flowers. Bunches keep apart, so each shoot counts them
// in the same order.
fn hangs(m: Mound, k: u32) -> bool {
    let saved = state;
    var taken: array<vec3f, BUNCHES>;
    var n = 0u;
    var found = false;
    for (var i = 0u; i <= k && n < BUNCHES; i++) {
        let end = shoot_end(m, i);
        if end.w < 0.6 || end.y < 0.36 || length(end.xz) < 0.3 {
            continue;
        }
        var clear = true;
        for (var j = 0u; j < n; j++) {
            clear = clear && distance(taken[j], end.xyz) >= 0.24;
        }
        if clear {
            taken[n] = end.xyz;
            n++;
            found = i == k;
        }
    }
    state = saved;
    return found;
}

// Rounded oblong leaflets in pairs, with one at the tip.
fn pinnate(root: vec3f, dir: vec3f, length: f32, pairs: u32, colour: vec3f, size: f32) {
    let stem = leaf(root, dir, length, 0.0011, ink(0x8a9a58u), 0.15 + 0.35 * rand(), 0.5 * jitter());
    let flat = cross(stem.dir, stem.face);
    let axis = unit(dir * length + stem.sag * 1.2);
    add_twig(Curve(root, root + dir * (0.5 * length), root + dir * length + stem.sag), 0.0011, 0.0005, stem.foot_colour, 2u, 3u);
    for (var i = 0u; i < 2u * pairs + 1u; i++) {
        let t = 0.14 + 0.86 * f32(i / 2u) / f32(pairs);
        let end = i == 2u * pairs;
        let side = select(2.0 * f32(i % 2u) - 1.0, 0.0, end);
        let at = root + dir * (length * t) + stem.sag * (t * t);
        let way = unit(select(flat * side + 0.3 * axis, axis, end) + 0.1 * UP);
        let long = size * (0.72 + 0.4 * sin(PI * (0.12 + 0.72 * t)));
        var l = leaf(at, way, long, 0.26 * long, colour, 0.1, 0.12 * side);
        l.cols = 1u;
        l.rows = 4u;
        l.outline = array<f32, 9>(0.3, 0.92, 1.0, 0.92, 0.35, 0.0, 0.0, 0.0, 0.0);
        l.light = vec2f(0.9, 1.1);
        add_leaf(l);
    }
}

// One flower of a kakabeak. The keel is a long claw that bulges outwards and hooks to a point,
// and the banner is swept back above it.
fn beak(seat: vec3f, out: vec3f, s: f32, red: vec3f, calyx: vec3f) {
    let across = vec3f(-out.z, 0.0, out.x);
    let pale = ink(0xf2a097u);
    let dark = ink(0xa01528u);
    bead(seat, UP, 0.0052, 0.0058, 1.0, calyx, 3u, 5u, 2u);

    let a = seat + out * (0.62 * s) - UP * (0.16 * s);
    let b = seat + out * (0.5 * s) - UP * (0.78 * s);
    let end = seat + out * (0.12 * s) - UP * (1.05 * s);
    let rows = 9u;
    var last: Hoop;
    for (var j = 0u; j <= rows; j++) {
        let t = f32(j) / f32(rows);
        let at = mix(curve_at(Curve(seat, a, b), t), curve_at(Curve(a, b, end), t), t);
        let e = min(1.0, t + 0.01);
        let g = max(0.0, t - 0.01);
        let ahead = mix(curve_at(Curve(seat, a, b), e), curve_at(Curve(a, b, end), e), e);
        let behind = mix(curve_at(Curve(seat, a, b), g), curve_at(Curve(a, b, end), g), g);
        let radius = s * select(0.02 + 0.125 * pow(max(0.0, sin(PI * pow(t, 0.72))), 0.85), 0.004, j == rows);
        let colour = mix(mix(pale, red, min(1.0, 0.45 + 2.4 * t)), dark, 0.35 * t * t) * (0.94 + 0.1 * t);
        var next = hoop(at, unit(ahead - behind), radius, colour, t);
        next.squash = -0.42 * across;
        if j > 0u {
            add_hoops(last, next, 8u, 2u);
        }
        last = next;
    }

    // The banner curls up and away from the claw to a point of its own.
    let banner = Curve(seat, seat + UP * (0.42 * s) + out * (0.1 * s), seat + UP * (0.72 * s) - out * (0.5 * s));
    var l = leaf(seat, unit(banner.z - seat), distance(banner.z, seat), 0.17 * s, mix(red, pale, 0.4), 0.0, 0.0);
    // The middle of the curve stands off the straight line between its ends.
    l.dir = unit(banner.m - seat);
    l.length = 2.0 * distance(banner.m, seat);
    l.face = unit(out - l.dir * dot(out, l.dir));
    l.sag = banner.z + seat - 2.0 * banner.m;
    l.rows = 5u;
    l.outline = array<f32, 9>(0.3, 0.82, 1.0, 0.86, 0.5, 0.03, 0.0, 0.0, 0.0);
    l.fold = 0.5;
    l.tile = 2u;
    l.tip_colour = mix(red, dark, 0.2);
    l.light = vec2f(0.98);
    add_leaf(l);

    for (var i = 0u; i < 2u; i++) {
        let side = 2.0 * f32(i) - 1.0;
        let dir = unit(out - 0.75 * UP + across * (0.55 * side));
        add_petal(seat + across * (0.004 * side), dir, UP, 0.42 * s, 0.06 * s, 0.9 * red, array<f32, 9>(0.5, 1.0, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0));
    }
}

// Matagouri: thin dark twigs with spines in crossed pairs, and tiny leaves beside them.
fn matagouri(s: Shoot) {
    let grey = ink(0x7d766bu);
    let dark = ink(0x51463cu);
    let tints = array<vec3f, 3>(base, ink(0x5d7436u), ink(0x7d8a3fu));
    let wood = select(mix(dark, base, 0.35), mix(dark, grey, rand()), s.k % 4u != 0u);
    var b = s.branch;
    b.radius = 0.0031;
    add_branch(b, 0.0011, wood, 4u, 3u);

    let spine = mix(wood, ink(0x9d9587u), 0.35);
    let point = ink(0x5f3626u);
    let span = min(s.length, 0.26);
    let nodes = max(3u, u32(round(span / 0.043)));
    for (var j = 0u; j < nodes; j++) {
        let t = 1.0 - span * (1.0 - (f32(j) + 0.7) / f32(nodes)) / s.length;
        let at = branch_at(b, t);
        let axis = branch_dir(b, t);
        let turn = f32(s.k) + f32(j) * 0.5 * PI;
        for (var h = 0u; h < 2u; h++) {
            let out = ring(axis, turn + f32(h) * PI + 0.15 * jitter());
            let dir = unit(out + axis * (0.38 + 0.2 * jitter()));
            let length = 0.042 * (0.7 + 0.6 * rand());
            add_hoops(
                hoop(at, dir, 0.0016, 0.95 * spine, 0.0),
                hoop(at + dir * length, dir, 0.0002, 0.95 * mix(spine, point, 0.75), 1.0), 3u, 0u,
            );
            let way = unit(ring(axis, turn + f32(h) * PI + 0.9 * jitter()) + 0.8 * axis + 0.3 * UP);
            for (var n = 0u; n < select(1u, 2u, s.layer > 0.6); n++) {
                var l = leaf(at, unit(way + out * (0.9 * f32(n))), 0.019 * (0.7 + 0.6 * rand()), 0.0044, tints[(s.k + j + n) % 3u], 0.0, 0.0);
                l.cols = 1u;
                l.rows = 3u;
                l.outline = array<f32, 9>(0.4, 0.95, 0.95, 0.35, 0.0, 0.0, 0.0, 0.0, 0.0);
                l.light = vec2f(0.85, 1.12);
                add_leaf(l);
            }
        }
        if s.k % 6u == 0u && j % 2u == 1u {
            for (var h = 0u; h < 3u; h++) {
                let dir = unit(ring(axis, 2.1 * f32(h) + f32(j)) + 0.3 * UP);
                cup(at + dir * 0.002, dir, 0.005, 0.0036, ink(0xf6f5eau), accent);
            }
        }
    }
}

// The most turns of a wire.
const TURNS: u32 = 10u;

// Points where the wires of the current shoot turn.
var<private> joints: array<vec3f, 11>;

// Adds a dark twig that turns at each of `n` even steps, and notes where in `joints`.
fn wire(start: vec3f, dir: vec3f, length: f32, n: u32, radius: f32, seed: f32) {
    let colour = mix(ink(0x3b312bu), ink(0x6f655bu), 0.6 * rand());
    // The bends lie in a plane that slowly turns along the twig.
    joints[0] = start;
    for (var j = 1u; j <= n; j++) {
        let aside = ring(dir, seed + 0.6 * f32(j)) * (select(-0.95, 0.95, j % 2u == 1u) * (0.8 + 0.4 * rand()));
        let step = unit(dir + aside) * (length / f32(n) * (1.1 + 0.4 * rand()));
        joints[j] = joints[j - 1u] + step;
        joints[j].y = max(0.01, joints[j].y);
    }
    var last: Hoop;
    for (var j = 0u; j <= n; j++) {
        let t = f32(j) / f32(n);
        let way = unit(joints[min(n, j + 1u)] - joints[max(1u, j) - 1u]);
        let next = hoop(joints[j], way, radius * (1.0 - 0.55 * t), colour * (0.78 + 0.26 * t), t);
        if j > 0u {
            add_hoops(last, next, 3u, 0u);
        }
        last = next;
    }
}

// Wire-netting bush: twigs that turn at every node and lace through each other, with small
// spoon-shaped leaves, yellow stars and a few berries.
fn netting(s: Shoot) {
    let start = s.branch.curve.a;
    let n = clamp(u32(round(s.length / 0.026)), 4u, TURNS);
    wire(start, unit(s.end - start), s.length, n, 0.0023, f32(s.k));
    var forks: array<vec3f, 2>;
    for (var j = 0u; j < 2u; j++) {
        forks[j] = joints[u32(max(1, i32(n) - 2 - 2 * i32(j)))];
    }
    dress(s, n, 0u);
    for (var j = 0u; j < 2u; j++) {
        let out = ring(s.dir, 1.3 * f32(s.k) + 2.7 * f32(j));
        wire(forks[j], unit(out + 0.15 * s.dir), 0.12, 5u, 0.0015, f32(s.k + j));
        dress(s, 5u, j + 1u);
    }
}

// Adds the leaves, flowers and berries of twig `w`, whose `n` turns are in `joints`.
fn dress(s: Shoot, n: u32, w: u32) {
    let tints = array<vec3f, 4>(base, ink(0x567a30u), ink(0x6f8f3au), ink(0x4a6a34u));
    for (var j = u32(max(1, i32(n) - 5)); j <= n; j++) {
        let at = joints[j];
        let leaves = select(u32((s.k + j + w) % 3u != 0u), 2u, j == n);
        for (var h = 0u; h < leaves; h++) {
            let heading = f32(s.k) + 2.4 * f32(j) + 2.2 * f32(h) + jitter();
            let dir = unit(radial(heading) + UP * (0.35 + 0.6 * jitter()));
            let colour = select(tints[(s.k + j + h) % 4u], ink(0xa8812fu), rand() < 0.05);
            var l = leaf(at, dir, 0.0185 * (0.75 + 0.5 * rand()), 0.0062, colour * vary(0.35), 0.0, 0.0);
            l.cols = 1u;
            l.rows = 4u;
            l.outline = array<f32, 9>(0.14, 0.7, 1.0, 0.95, 0.36, 0.0, 0.0, 0.0, 0.0);
            l.light = vec2f(0.8, 1.1);
            add_leaf(l);
        }

        let pick = (5u * s.k + 3u * w + j) % 9u;
        if s.layer > 0.35 && pick == 2u {
            let dir = unit(radial(atan2(s.end.z, s.end.x) + 0.7 * jitter()) + 0.75 * UP);
            let top = at + dir * 0.009;
            add_twig(Curve(at, 0.5 * (at + top), top), 0.0008, 0.0012, ink(0xa9ad92u), 1u, 3u);
            for (var h = 0u; h < 5u; h++) {
                let way = unit(ring(dir, f32(h) * TAU / 5.0) + 0.22 * dir);
                add_petal(top, way, dir, 0.0112, 0.0031, accent, array<f32, 9>(0.5, 1.0, 0.12, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0));
            }
            bead(top + dir * 0.001, dir, 0.0018, 0.0016, 1.0, ink(0xe58a1cu), 3u, 4u, 2u);
        } else if pick == 7u && w == 1u && s.k % 3u == 0u {
            let end = at - UP * 0.012;
            add_twig(Curve(at, 0.5 * (at + end), end), 0.0007, 0.0007, ink(0x3b312bu), 1u, 3u);
            bead(end - UP * 0.003, UP, 0.0042, 0.0048, 1.0, ink(0xb3201cu), 3u, 6u, 4u);
        }
    }
}
