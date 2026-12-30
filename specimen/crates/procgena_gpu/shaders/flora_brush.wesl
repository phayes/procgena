// Surfaces shared by the shrubs, climbers and rock daisies: leaves cut by an outline, leaves
// that bend in an arc, and tubes along a curve. Each call adds one surface to the part of the
// plant that `begin` in `flora_plants_surfaces.wesl` started.
import package::flora_common::{unit, PI, UP};
import package::flora_order::{claim, counting};
import package::flora_plants_surfaces::{part, quad, ring, sample_at, Sample, TAU};

// Values for the first argument of `part`: what a surface belongs to.
const STEM: u32 = 3u;
const FOLIAGE: u32 = 7u;
const FLOWER: u32 = 9u;

// The linear colour of a hexadecimal sRGB number such as 0x7fa24a.
fn ink(rgb: u32) -> vec3f {
    let c = vec3f(vec3u(rgb >> 16u, rgb >> 8u, rgb) & vec3u(255u)) / 255.0;
    return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c < vec3f(0.04045));
}

// A leaf or petal that is flat apart from a fold along its middle.
struct Leaf {
    // Where it starts, the way it points and the way its upper side faces.
    root: vec3f,
    dir: vec3f,
    face: vec3f,
    length: f32,
    half: f32,
    // Half its width at even steps from the stalk to the tip, as fractions of `half`. `rows` is
    // the number of those steps, up to 8.
    outline: array<f32, 9>,
    rows: u32,
    // 1 for a flat strip or 2 for one with a fold.
    cols: u32,
    // How steeply both halves rise from the fold.
    fold: f32,
    // How far the tip moves from a straight line.
    sag: vec3f,
    // The picture it shows: 1 for a leaf, 2 for a petal.
    tile: u32,
    foot_colour: vec3f,
    tip_colour: vec3f,
    // Brightness at the foot and at the tip, and how much brighter the middle is.
    light: vec2f,
    ridge: f32,
}

// A leaf that droops by `droop` lengths and faces up. `roll` turns it about its middle. Fill in
// `outline` and `rows` afterwards.
fn leaf(root: vec3f, dir: vec3f, length: f32, half: f32, colour: vec3f, droop: f32, roll: f32) -> Leaf {
    var side = cross(dir, UP);
    if dot(side, side) < 1e-4 {
        side = vec3f(1.0, 0.0, 0.0);
    }
    side = unit(side);
    side = side * cos(roll) + cross(dir, side) * sin(roll);
    return Leaf(
        root, dir, unit(cross(side, dir)), length, half, array<f32, 9>(), 1u, 2u, 0.25, UP * (-droop * length), 1u,
        colour, colour, vec2f(0.72, 1.08), 1.12,
    );
}

fn leaf_spot(l: Leaf, u: f32, row: u32) -> Sample {
    let t = f32(row) / f32(l.rows);
    let x = 2.0 * u - 1.0;
    let side = cross(l.dir, l.face);
    let w = l.half * l.outline[row];
    var at = l.root + l.dir * (l.length * t) + side * (x * w) + l.face * (l.fold * w * abs(x)) + l.sag * (t * t);
    // Low leaves rest on the ground.
    at.y = max(at.y, 0.004);

    let across = side + l.face * (l.fold * sign(x) * f32(l.cols > 1u));
    let along = l.dir * l.length + l.sag * (2.0 * t);
    let shade = mix(l.light.x, l.light.y, sqrt(t)) * select(1.0, l.ridge, abs(x) < 0.5 && l.cols > 1u);
    return sample_at(at, unit(cross(across, along)), mix(l.foot_colour, l.tip_colour, t) * shade, l.tile, u, t);
}

fn add_leaf(l: Leaf) {
    var first = claim(l.rows * l.cols * 6u);
    part(select(FOLIAGE, FLOWER, l.tile == 2u));
    if counting {
        return;
    }
    for (var j = 0u; j < l.rows; j++) {
        for (var k = 0u; k < l.cols; k++) {
            let u = vec2f(f32(k), f32(k + 1u)) / f32(l.cols);
            quad(first, leaf_spot(l, u.x, j), leaf_spot(l, u.y, j), leaf_spot(l, u.y, j + 1u), leaf_spot(l, u.x, j + 1u));
            first += 6u;
        }
    }
}

// A leaf or petal whose middle bends along a circular arc. Angles are in radians from `axis`:
// 0 stands along it, and half a turn hangs back.
struct Sheet {
    root: vec3f,
    // The way it leans, at right angles to `axis`.
    dir: vec3f,
    axis: vec3f,
    length: f32,
    half: f32,
    // Its angle at the foot and at the tip.
    foot: f32,
    tip: f32,
    // Where it is widest, how wide its foot is and how pointed its tip is.
    widest: f32,
    narrow: f32,
    taper: f32,
    // How its sides rise from the middle: in a curve, straight, and as a twist.
    cup: f32,
    fold: f32,
    twist: f32,
    // Lifts all of it off its arc, in half widths.
    lift: f32,
    rows: u32,
    cols: u32,
    tile: u32,
    colour: vec3f,
    light: vec2f,
    // Colour of the rib along the middle, and how strongly it shows at the foot.
    rib: vec3f,
    rib_mix: f32,
}

fn sheet_point(s: Sheet, side: vec3f, x: f32, t: f32) -> vec3f {
    // Rows stand closer together towards a round tip.
    let v = 1.0 - pow(1.0 - t, select(1.15, 1.4, s.taper < 0.8));
    let q = max(0.0, (v - s.widest) / (1.0 - s.widest));
    var w = pow(max(0.0, 1.0 - q * q), s.taper);
    if v < s.widest {
        w = mix(s.narrow, 1.0, sin(0.5 * PI * v / s.widest));
    }
    w = max(0.012, w) * s.half;

    let bend = select(s.tip - s.foot, 0.01, abs(s.tip - s.foot) < 0.01);
    let a = s.foot + bend * v;
    let run = (cos(s.foot) - cos(a)) / bend * s.length;
    let rise = (sin(a) - sin(s.foot)) / bend * s.length;
    let roll = s.twist * v;
    let lift = w * (s.cup * x * x + s.fold * abs(x) + x * sin(roll)) + s.lift * s.half;
    return s.root + s.dir * (run - lift * cos(a)) + s.axis * (rise + lift * sin(a)) + side * (x * w * cos(roll));
}

fn sheet_spot(s: Sheet, u: f32, t: f32) -> Sample {
    let side = unit(cross(s.dir, s.axis));
    let x = 2.0 * u - 1.0;
    let e = 0.01;
    let across = sheet_point(s, side, min(1.0, x + e), t) - sheet_point(s, side, max(-1.0, x - e), t);
    let along = sheet_point(s, side, x, min(1.0, t + e)) - sheet_point(s, side, x, max(0.0, t - e));
    let shade = mix(s.light.x, s.light.y, sqrt(t));
    let rib = s.rib_mix * (1.0 - 0.8 * t) * f32(abs(x) < 0.05);
    return sample_at(sheet_point(s, side, x, t), unit(cross(across, along)), mix(s.colour, s.rib, rib) * shade, s.tile, u, t);
}

fn add_sheet(s: Sheet) {
    var first = claim(s.rows * s.cols * 6u);
    part(select(FOLIAGE, FLOWER, s.tile == 2u));
    if counting {
        return;
    }
    for (var j = 0u; j < s.rows; j++) {
        let t = vec2f(f32(j), f32(j + 1u)) / f32(s.rows);
        for (var k = 0u; k < s.cols; k++) {
            let u = vec2f(f32(k), f32(k + 1u)) / f32(s.cols);
            quad(first, sheet_spot(s, u.x, t.x), sheet_spot(s, u.y, t.x), sheet_spot(s, u.y, t.y), sheet_spot(s, u.x, t.y));
            first += 6u;
        }
    }
}

// One ring of a tube. Lengths are in the units of the plant.
struct Hoop {
    at: vec3f,
    // Along the tube.
    dir: vec3f,
    radius: f32,
    colour: vec3f,
    // Height in the picture, from 0 to 1.
    v: f32,
    // The tube has `lobes` ridges that stand out by `depth` radii, turned by `turn` radians.
    lobes: f32,
    depth: f32,
    turn: f32,
    // Points move by this much for each unit of distance from the middle along it. Use a vector
    // `-k * n` to flatten the tube by `k` in the direction `n`.
    squash: vec3f,
}

fn hoop(at: vec3f, dir: vec3f, radius: f32, colour: vec3f, v: f32) -> Hoop {
    return Hoop(at, dir, radius, colour, v, 0.0, 0.0, 0.0, vec3f(0.0));
}

fn hoop_spot(h: Hoop, u: f32, tile: u32) -> Sample {
    let angle = TAU * u;
    let out = ring(h.dir, angle);
    let ridge = h.lobes * angle + h.turn;
    let offset = out * (h.radius * (1.0 + h.depth * cos(ridge)));
    let amount = dot(h.squash, h.squash);
    var at = offset;
    var normal = out + ring(h.dir, angle + 0.5 * PI) * (h.depth * h.lobes * sin(ridge));
    if amount > 0.0 {
        // `squash` holds both the direction and the amount.
        let way = -h.squash / sqrt(amount);
        at -= way * (sqrt(amount) * dot(offset, way));
        normal += way * (dot(normal, way) * sqrt(amount) / (1.0 - sqrt(amount)));
    }
    return sample_at(h.at + at, unit(normal), h.colour, tile, u, h.v);
}

// Joins two rings with `sides` faces. The rings of one tube must not turn sharply.
fn add_hoops(a: Hoop, b: Hoop, sides: u32, tile: u32) {
    let first = claim(sides * 6u);
    part(select(STEM, FLOWER, tile == 2u));
    if counting {
        return;
    }
    for (var k = 0u; k < sides; k++) {
        let u = vec2f(f32(k), f32(k + 1u)) / f32(sides);
        quad(first + 6u * k, hoop_spot(a, u.x, tile), hoop_spot(a, u.y, tile), hoop_spot(b, u.y, tile), hoop_spot(b, u.x, tile));
    }
}

// A curve with one bend, from `a` to `z`.
struct Curve {
    a: vec3f,
    m: vec3f,
    z: vec3f,
}

fn curve_at(c: Curve, t: f32) -> vec3f {
    let s = 1.0 - t;
    return c.a * (s * s) + c.m * (2.0 * s * t) + c.z * (t * t);
}

fn curve_dir(c: Curve, t: f32) -> vec3f {
    let d = (c.m - c.a) * (1.0 - t) + (c.z - c.m) * t;
    return unit(select(c.z - c.a, d, dot(d, d) > 1e-12));
}

// A thin twig along a curve, which narrows from `foot` to `tip`.
fn add_twig(c: Curve, foot: f32, tip: f32, colour: vec3f, rows: u32, sides: u32) {
    var last = hoop(c.a, curve_dir(c, 0.0), foot, colour * 0.78, 0.0);
    for (var j = 1u; j <= rows; j++) {
        let t = f32(j) / f32(rows);
        let next = hoop(curve_at(c, t), curve_dir(c, t), mix(foot, tip, t), colour * (0.78 + 0.26 * t), t);
        add_hoops(last, next, sides, 0u);
        last = next;
    }
}
