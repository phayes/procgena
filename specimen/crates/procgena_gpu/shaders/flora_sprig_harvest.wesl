// Models of the clusters of fruit that a tree bears on its shoots or old wood. `Harvest` in
// `src/flora_maps/harvest.rs` describes the clusters of each species, and counts the triangles.
// ProcThreeTree 2.31.0 src/plants/tree-fruit.js.
//
// A model is in metres. It starts where the cluster leaves the bark or shoot, with +X away
// from the tree and +Y up. Every version of it takes its own random numbers.

import package::flora_common::{rng, PI, UP};
import package::flora_sprig_mesh::{begin_model, finish_model, kinds, triangle, FLOWER_STALK, FRUIT};
import package::flora_sprig_seeds::{stream_seed, HARVEST};
import package::surface::Point;

struct Harvest {
    form: u32, pattern: u32, site: u32, count: u32,
    // The fewest and most fruits in a cluster, and the rows and sides of a fruit's surface.
    least: u32, most: u32, rows: u32, sides: u32,
    // Length of a fruit in metres, and the room that the leaves at the end of a shoot take up.
    // Other lengths are in fruits.
    size: f32, tuft: f32, cord: f32, spread: f32,
    drop: f32, drop_more: f32, step: f32, ripple: f32,
    stalk: f32, stalk_more: f32, stalk_width: f32, padding: f32,
    reach: f32, reach_more: f32, ratio: f32, padding_b: f32,
    // The two colours of the skin, in linear light.
    colour: vec4f, second: vec4f,
}
@group(0) @binding(14) var<storage, read> harvest: Harvest;

// Number of versions, as in `src/flora_maps/harvest.rs`.
const VERSIONS = 6u;

// Values of `Harvest::site`.
const TWIG = 1u;
const BOUGH = 2u;
const TRUNK = 3u;

// Values of `Harvest::pattern`.
const SINGLE = 0u;
const FAN = 1u;
const SESSILE = 2u;
const BUNCH = 3u;
const CORYMB = 4u;
const AXIL = 5u;
const STRING = 6u;
const FIGS = 7u;
const BURRS = 8u;

// Values of `Harvest::form`, which are also the outlines of a fruit's surface.
const KNOBBLY = 0u;
const SPINY = 1u;
const SOURSOP = 2u;
const SCALED = 3u;
const GLOBE = 4u;
const EGG = 5u;
const POD = 6u;
const CASHEW = 7u;
const SAUSAGE = 8u;
const BELL = 9u;
const STARRED = 10u;
const HAIRY = 11u;
const FIG = 17u;
const WINGS = 18u;
const FOURWING = 19u;
const BALLOON = 20u;
const DISC = 21u;
const BEAN = 22u;
const ARIL = 23u;
const BURR = 24u;
// Other outlines: a round berry of one colour, a short cylinder and an open cup.
const DRUPE = 30u;
const CAP = 31u;
const CUP = 32u;

const DOWN = vec3f(0, -1, 0);
const TURN = 2.39996323;
const WOOD = vec3f(0.147, 0.093, 0.04);
// All surfaces sample this white spot of the leaf pictures, which `paint_leaves` in
// `flora_broadleaf.wesl` paints.
const PATCH = vec2f(3.0 / 128.0);

// The first model of a cluster. They follow all other models of the tree.
fn harvest_model() -> u32 {
    return kinds() - VERSIONS;
}

// Whether version `v` grows on the trunk, where fruit stands further out than on a limb.
fn on_bole(v: u32) -> bool {
    return harvest.site == TRUNK && v < VERSIONS / 2u;
}

const NOTHING = 0u;
const SOLID = 1u;
const CORD = 2u;
const SHEET = 3u;
const HAIR = 4u;

// One surface, drawn as a grid of `rows` and `sides`.
struct Piece {
    form: u32,
    outline: u32,
    rows: u32,
    sides: u32,
    // The foot of the piece, and the way that it points from there.
    at: vec3f,
    axis: vec3f,
    // The direction that a sheet spreads in, or that a solid bends towards.
    across: vec3f,
    reach: f32,
    // Half the width of a sheet, and the radius of the others.
    radius: f32,
    // How far a solid bends, how far a cord sags in metres, and how far a sheet curls up.
    bend: f32,
    phase: f32,
    low: vec3f,
    high: vec3f,
}

fn piece(form: u32, outline: u32, at: vec3f, axis: vec3f, reach: f32, radius: f32, rows: u32, sides: u32) -> Piece {
    var made: Piece;
    made.form = form;
    made.outline = outline;
    made.at = at;
    made.axis = axis;
    made.reach = reach;
    made.radius = radius;
    made.rows = rows;
    made.sides = sides;
    made.across = frame_of(axis)[0];
    made.low = harvest.colour.rgb;
    made.high = harvest.second.rgb;
    return made;
}

// A stalk from `low` to `high`.
fn cord(low: vec3f, high: vec3f, radius: f32, sides: u32) -> Piece {
    let way = high - low;
    let span = length(way);
    if span < 1e-5 {
        var none: Piece;
        return none;
    }
    var made = piece(CORD, 0u, low, way / span, span, radius, 1u, sides);
    made.low = WOOD;
    made.high = WOOD;
    return made;
}

// Two directions square to `axis` and to each other.
fn frame_of(axis: vec3f) -> mat2x3f {
    let a = normalize(cross(axis, select(vec3f(1, 0, 0), vec3f(0, 0, 1), abs(axis.z) < 0.9)));
    return mat2x3f(a, cross(axis, a));
}

fn level(angle: f32) -> vec3f {
    return vec3f(cos(angle), 0, sin(angle));
}

// Radius of a solid at `t` along it and at `angle` around it, as a share of its widest.
// `odd` alternates between neighbouring points of the grid, and `side` numbers those around.
fn girth(made: Piece, t: f32, angle: f32, side: u32, odd: bool) -> f32 {
    let round = max(0.0, sin(PI * t));
    let egg = pow(round, 0.92);
    let ridge = side % 2u == 1u;
    switch made.outline {
        case KNOBBLY: {
            return egg * (1.0 + 0.09 * cos(2.0 * angle + made.phase) + select(-0.055, 0.055, odd));
        }
        case SPINY: {
            return egg * select(0.84, 1.17, odd);
        }
        case SOURSOP: {
            return egg * (1.12 - 0.34 * t) * (1.0 + 0.07 * cos(angle + made.phase)) * select(0.97, 1.05, odd);
        }
        case SCALED: {
            return egg * (1.09 - 0.24 * t) * select(0.92, 1.07, odd);
        }
        case EGG: {
            return egg;
        }
        case POD: {
            return pow(round, 0.7) * (1.0 + 0.035 * cos(5.0 * angle));
        }
        case CASHEW: {
            return (0.42 + 0.62 * t) * pow(round, 0.42);
        }
        case SAUSAGE: {
            return pow(round, 0.4);
        }
        case BELL: {
            let flare = 0.14 + 0.9 * pow(sin(0.5 * PI * min(1.0, 1.24 * t)), 1.4);
            return select(0.62, flare, t < 0.93) * (1.0 + 0.05 * cos(4.0 * angle));
        }
        case STARRED: {
            return egg * select(1.0, 0.47, ridge);
        }
        case FIG: {
            return (0.45 + 0.6 * t) * pow(round, 0.55);
        }
        case FOURWING: {
            return sqrt(round) * select(1.0, 0.17, ridge);
        }
        case BALLOON: {
            return max(0.0, sin(PI * pow(t, 0.6))) * (0.86 + 0.24 * cos(3.0 * angle));
        }
        case DISC: {
            return round * select(0.9, 1.12, odd);
        }
        case BEAN: {
            return pow(round, 0.3) * (0.75 + 0.3 * cos(2.0 * angle)) * (1.0 + 0.12 * harvest.ripple * sin(26.0 * t));
        }
        case ARIL: {
            return pow(round, 0.8) * select(0.92, 1.06, odd);
        }
        case CAP: {
            return 1.0;
        }
        case CUP: {
            return pow(sin(PI * min(0.62, t)), 0.7);
        }
        default: {
            return round;
        }
    }
}

// How far the skin is from the first colour of the fruit to the second.
fn ripeness(made: Piece, t: f32, angle: f32, row: u32, side: u32, odd: bool) -> f32 {
    let ripe = fract(0.159155 * made.phase);
    let ridge = side % 2u == 1u;
    let spots = vec2f(f32(side), f32(row));
    switch made.outline {
        case KNOBBLY: {
            return select(0.85, 0.0, odd);
        }
        case SPINY: {
            return select(0.95, 0.0, odd);
        }
        case SOURSOP: {
            return select(0.1, 0.9, odd);
        }
        case SCALED: {
            return select(1.0, 0.0, odd);
        }
        case GLOBE: {
            return 0.5 * ripe + 0.45 * (1.0 - t) * (0.6 + 0.4 * cos(angle + made.phase));
        }
        case EGG: {
            return 0.8 - t + 0.15 * cos(3.0 * angle);
        }
        case POD: {
            return 0.35 + 0.3 * sin(dot(spots, vec2f(7, 11)));
        }
        case BELL: {
            return pow(1.0 - t, 1.6);
        }
        case CASHEW: {
            return select(0.55 * (1.0 - t), 0.9, ripe > 0.62);
        }
        case STARRED: {
            return select(0.1, 0.75, ridge);
        }
        case HAIRY: {
            return 0.1;
        }
        case FIG: {
            return select(0.1, 0.95, ripe > 0.5);
        }
        case FOURWING: {
            return f32(ridge);
        }
        case BALLOON: {
            return 0.3 + 0.35 * cos(3.0 * angle) + 0.25 * t;
        }
        case DISC: {
            return 1.0;
        }
        case BEAN: {
            return 0.5 + 0.4 * sin(31.0 * t);
        }
        case SAUSAGE: {
            return 0.4 + 0.4 * sin(dot(spots, vec2f(5, 3)));
        }
        case DRUPE: {
            return ripe * ripe;
        }
        default: {
            return 0.0;
        }
    }
}

struct Spot {
    at: vec3f,
    colour: vec3f,
}

// Point `side` of row `row` of a piece.
fn spot(made: Piece, row: u32, side: u32) -> Spot {
    let t = f32(row) / f32(made.rows);
    let i = side % made.sides;
    let odd = (row + i) % 2u == 1u;
    let angle = 2.0 * PI * f32(i) / f32(made.sides);
    let f = frame_of(made.axis);
    let out = f * vec2f(cos(angle), sin(angle));
    var here: Spot;
    if made.form == SHEET {
        // A papery wing between two edges.
        let x = 2.0 * f32(side) / f32(made.sides) - 1.0;
        let wide = made.radius * (0.06 + 0.94 * pow(sin(PI * (0.04 + 0.92 * t)), 0.62));
        here.at = made.at + made.axis * (made.reach * t) + made.across * (x * wide)
            + cross(made.axis, made.across) * (made.bend * made.radius * (x * x + 0.4 * sin(5.0 * t)));
        here.colour = mix(made.low, made.high, abs(x));
        return here;
    }
    if made.form == CORD {
        here.at = made.at + made.axis * (made.reach * t) + out * made.radius + DOWN * (made.bend * 4.0 * t * (1.0 - t));
        here.colour = made.low;
        return here;
    }
    let end = row == 0u || row == made.rows;
    let wide = max(0.012, select(girth(made, t, angle, i, odd), 0.012, end));
    here.at = made.at + made.axis * (made.reach * (0.5 - 0.5 * cos(PI * t))) + out * (made.radius * wide)
        + made.across * (made.bend * made.reach * sin(PI * t));
    here.colour = mix(made.low, made.high, saturate(ripeness(made, t, angle, row, i, odd)));
    return here;
}

// The same point with the normal of the surface around it.
fn corner(made: Piece, row: u32, side: u32) -> Point {
    let here = spot(made, row, side);
    var around: array<vec3f, 4>;
    let closed = made.form != SHEET;
    let last = made.sides;
    for (var k = 0u; k < 4u; k++) {
        let r = array<u32, 4>(max(row, 1u) - 1u, min(row + 1u, made.rows), row, row)[k];
        // Neighbours wrap around, except on a sheet.
        let before = select(max(side, 1u) - 1u, (side + last - 1u) % last, closed);
        let after = select(min(side + 1u, last), side + 1u, closed);
        around[k] = spot(made, r, array<u32, 4>(side, side, before, after)[k]).at;
    }
    var normal = cross(around[1] - around[0], around[3] - around[2]);
    if closed {
        let t = f32(row) / f32(made.rows);
        let middle = made.at + made.axis * dot(here.at - made.at, made.axis);
        if made.form == SOLID && (row == 0u || row == made.rows) {
            normal = made.axis * select(1.0, -1.0, row == 0u);
        } else if dot(normal, here.at - middle - made.across * (made.bend * made.reach * sin(PI * t) * f32(made.form == SOLID))) < 0.0 {
            normal = -normal;
        }
    } else if normal.y < 0.0 {
        normal = -normal;
    }
    normal = select(UP, normalize(normal), dot(normal, normal) > 1e-20);
    return Point(here.at, normal, here.colour, PATCH, 2u);
}

fn draw(made: Piece, number: u32) {
    let kind = select(FRUIT, FLOWER_STALK, made.form == CORD);
    if made.form == HAIR {
        let tip = made.at + made.axis * made.reach + DOWN * (0.2 * made.reach);
        var points: array<Point, 4>;
        for (var k = 0u; k < 4u; k++) {
            let x = array<f32, 4>(-1.0, 1.0, 0.15, -0.15)[k] * made.radius;
            let end = k > 1u;
            points[k] = Point(
                select(made.at, tip, end) + made.across * x, made.axis, select(made.low, made.high, end), PATCH, 2u,
            );
        }
        triangle(points[0], points[1], points[2], kind, number);
        triangle(points[0], points[2], points[3], kind, number);
        return;
    }
    for (var j = 0u; j < made.rows; j++) {
        for (var i = 0u; i < made.sides; i++) {
            var points: array<Point, 4>;
            for (var k = 0u; k < 4u; k++) {
                points[k] = corner(made, j + k / 2u, i + (k & 1u));
            }
            // Turn alternate quads, so that raised points stay pyramids.
            let turn = select(0u, 1u, (i + j) % 2u == 1u);
            for (var k = 0u; k < 2u; k++) {
                let c = array<vec3u, 4>(vec3u(0, 1, 3), vec3u(0, 3, 2), vec3u(0, 1, 2), vec3u(1, 3, 2))[2u * turn + k];
                triangle(points[c.x], points[c.y], points[c.z], kind, number);
            }
        }
    }
}

var<private> stream: u32;
fn draw_number() -> f32 {
    var state = stream;
    let value = rng(&state);
    stream = state;
    return value;
}

// The cluster that is being built: its first and last point of the cord, how it is turned, the
// way that a single fruit hangs, and its number of fruits.
struct Cluster {
    root: vec3f,
    tip: vec3f,
    phase: f32,
    axis: vec3f,
    fruits: u32,
}
var<private> cluster: Cluster;

// The way that fruit `i` of `n` hangs where they spread by `spread`.
fn fan(i: u32, n: u32, spread: f32) -> vec3f {
    let wide = select(spread * sqrt((f32(i % 7u) + 0.6) / f32(min(n, 7u))), 0.12, n == 1u);
    return normalize(level(cluster.phase + f32(i) * TURN) * wide + DOWN);
}

// The place of a fruit: where its stalk starts, its foot, and the way that it points.
struct Place {
    node: vec3f,
    foot: vec3f,
    axis: vec3f,
}

fn place_of(i: u32) -> Place {
    let size = harvest.size;
    let n = cluster.fruits;
    let at = f32(i);
    let half = (at + 0.5) / f32(n);
    let turn = level(at * TURN + cluster.phase);
    var here: Place;
    here.axis = DOWN;
    switch harvest.pattern {
        case SINGLE: {
            here.node = cluster.tip;
            here.foot = cluster.tip;
            here.axis = cluster.axis;
        }
        case FAN, SESSILE: {
            let start = select(cluster.tip, cluster.root, harvest.pattern == SESSILE);
            here.node = start + DOWN * (at * harvest.step * size);
            here.axis = fan(i, n, harvest.spread);
            let uneven = select(draw_number(), f32(i % 2u), harvest.form == ARIL);
            here.foot = here.node + here.axis * (size * (harvest.stalk + harvest.stalk_more * uneven));
        }
        case BUNCH: {
            here.node = mix(cluster.root, cluster.tip, 0.35 + 0.65 * half);
            here.axis = fan(i, 7u, harvest.spread);
            here.foot = here.node + here.axis * (size * (harvest.stalk + harvest.stalk_more * f32(i % 2u)));
        }
        case CORYMB: {
            let wide = 1.05 * size * sqrt(f32(n));
            let t = sqrt(half);
            here.foot = cluster.tip + turn * (wide * t) + DOWN * (wide * (0.62 * t * t - 0.35));
            // One stalk in three is enough to hold the head together.
            here.node = select(here.foot, cluster.tip, i % 3u == 0u);
        }
        case AXIL: {
            let out = normalize(turn + UP * (0.7 * cos(2.1 * at)));
            here.foot = cluster.root + out * (size * (0.75 + 0.22 * f32(i % 4u))) + DOWN * (1.1 * size);
            here.node = select(here.foot, cluster.root, i % 2u == 1u);
        }
        case STRING: {
            let t = (at + 0.4) / f32(n);
            here.foot = mix(cluster.root, cluster.tip, t) + turn * (size * (2.1 - 1.4 * t));
            here.node = here.foot;
        }
        case FIGS: {
            let arm = i % 3u;
            let from_arm = mix(cluster.root, cluster.tip, 0.45 + 0.27 * f32(arm));
            here.node = mix(from_arm, arm_end(arm), 0.2 + 0.8 * (f32(i / 3u) + 0.7) / f32((n + 2u) / 3u));
            here.axis = normalize(level(f32(i / 3u) * TURN + f32(arm)) + 0.5 * DOWN);
            here.foot = here.node + here.axis * (0.12 * size);
        }
        default: {
            // An upright head of burrs.
            let q = sqrt(half);
            here.foot = cluster.tip + turn * (0.85 * size * sqrt(f32(n)) * q) + UP * (size * (0.9 - 0.7 * q));
            here.node = cluster.tip;
            here.axis = normalize(turn * (0.6 * q) + UP);
        }
    }
    return here;
}

// Where stalk `arm` of a cluster of figs ends.
fn arm_end(arm: u32) -> vec3f {
    let from_arm = mix(cluster.root, cluster.tip, 0.45 + 0.27 * f32(arm));
    let way = 0.72 * level(f32(arm) * TURN + cluster.phase) + vec3f(0.3, 0, 0);
    let fall = 2.4 + 2.0 * fract(cluster.phase * (1.3 + f32(arm)));
    return from_arm + harvest.size * (4.2 * way + fall * DOWN);
}

// Number of pieces besides the stalk and the surface of each fruit.
fn extras() -> u32 {
    switch harvest.form {
        case SOURSOP: {return 60u;}
        case HAIRY: {return 22u;}
        case BURR: {return 46u;}
        case ARIL: {return 2u;}
        case GLOBE, CASHEW, BELL, WINGS, DISC: {return 1u;}
        default: {return 0u;}
    }
}

// Piece `k` of a fruit: its surface at 0, and then what else it has.
fn fruit_piece(here: Place, reach: f32, phase: f32, i: u32, k: u32) -> Piece {
    let form = harvest.form;
    let small = harvest.pattern == CORYMB || harvest.pattern == AXIL || harvest.pattern == STRING
        || form == 12u || form == 15u;
    let radius = reach * harvest.ratio;
    let size = harvest.size;
    if k == 0u {
        var made = piece(SOLID, select(form, DRUPE, small), here.foot, here.axis, reach, radius, harvest.rows, harvest.sides);
        made.phase = phase;
        switch form {
            case KNOBBLY: {made.bend = 0.07 * (fract(phase) - 0.5);}
            case SOURSOP: {made.bend = 0.04;}
            case SAUSAGE: {made.bend = 0.03;}
            case BEAN: {made.bend = 0.1 * fract(phase);}
            case ARIL: {made.at += here.axis * (0.18 * size);}
            case WINGS, DISC: {
                made.form = SHEET;
                made.across = frame_of(here.axis) * vec2f(cos(phase), sin(phase));
                made.bend = select(0.12, 0.16, form == WINGS);
                if form == DISC {
                    made.high = made.low;
                } else if i % 2u == 0u {
                    made.low = made.high;
                }
            }
            default: {}
        }
        return made;
    }

    // Spines, hairs and bristles spread evenly over the surface.
    let j = k - 1u;
    if form == SOURSOP || form == HAIRY || form == BURR {
        let share = (f32(j) + 0.5) / f32(extras());
        let around = frame_of(here.axis) * vec2f(cos(f32(j) * TURN), sin(f32(j) * TURN));
        var made: Piece;
        if form == SOURSOP {
            let t = 0.08 + 0.84 * share;
            let wide = 0.385 * reach * pow(sin(PI * t), 0.92) * (1.12 - 0.34 * t);
            let foot = here.foot + here.axis * (reach * (0.5 - 0.5 * cos(PI * t))) + around * wide;
            made = piece(HAIR, 0u, foot, normalize(around + 0.45 * here.axis), 0.1 * reach, 0.028 * reach, 1u, 1u);
            made.low = made.high;
            made.across = cross(around, here.axis);
        } else {
            let z = 1.0 - 2.0 * share;
            let out = around * sqrt(1.0 - z * z) + here.axis * z;
            let r = 0.5 * reach;
            let foot = here.foot + here.axis * r + out * (0.88 * r);
            made = piece(HAIR, 0u, foot, out, 0.92 * r, r * select(0.09, 0.1, form == HAIRY), 1u, 1u);
            made.across = normalize(cross(out, here.axis) + vec3f(1e-5));
        }
        return made;
    }

    var made: Piece;
    switch form {
        case GLOBE: {
            // The old flower at the end of the fruit.
            made = piece(SOLID, CAP, here.foot + here.axis * (0.965 * reach), here.axis, 0.055 * reach, 0.11 * reach, 2u, 5u);
            made.low = WOOD;
        }
        case BELL: {
            made = piece(SOLID, CAP, here.foot + here.axis * (0.96 * reach), here.axis, 0.08 * reach, 0.2 * reach, 2u, 5u);
            made.low = WOOD;
        }
        case CASHEW: {
            // The nut hangs crosswise from the swollen stalk.
            let side = frame_of(here.axis) * vec2f(cos(phase), sin(phase));
            let foot = here.foot + here.axis * (1.05 * reach) - side * (0.24 * reach);
            made = piece(SOLID, EGG, foot, side, 0.48 * reach, 0.15 * reach, 6u, 7u);
            made.low = vec3f(0.212, 0.231, 0.138);
            made.high = mix(made.low, WOOD, 0.3);
            made.bend = -0.18;
        }
        case WINGS: {
            // The seed thickens the middle of the wing.
            made = piece(SOLID, EGG, here.foot + here.axis * (0.18 * reach), here.axis, 0.6 * reach, 0.075 * reach, 3u, 3u);
            made.low *= 0.92;
            made.high = made.low;
        }
        case DISC: {
            // Bristles make the seed case look dark, and much thicker than the wing.
            let normal = frame_of(here.axis) * vec2f(-sin(phase), cos(phase));
            let foot = here.foot + here.axis * (0.5 * reach) - normal * (0.12 * reach);
            made = piece(SOLID, DISC, foot, normal, 0.24 * reach, 0.21 * reach, 4u, 12u);
        }
        default: {
            // The split capsule of an aril, and the black seed at its end.
            if j == 0u {
                made = piece(SOLID, CUP, here.foot, here.axis, 0.62 * size, 0.46 * size, 3u, 6u);
                made.low = vec3f(0.254, 0.147, 0.06);
            } else {
                let foot = here.foot + here.axis * (0.66 * size);
                made = piece(SOLID, CUP, foot, here.axis, 0.56 * size, 0.33 * size, 3u, 6u);
                made.low = vec3f(0.007, 0.005, 0.005);
            }
        }
    }
    return made;
}

// How far down the end of the cord is.
fn drop_of() -> f32 {
    let n = f32(cluster.fruits);
    let own = harvest.drop + harvest.drop_more * draw_number();
    switch harvest.pattern {
        case BUNCH: {return 1.15 * sqrt(n);}
        case CORYMB: {return 0.79 * sqrt(n);}
        case STRING: {return 0.62 * n;}
        case SESSILE, AXIL: {return 0.0;}
        default: {return select(own, 0.2, harvest.form == SCALED && harvest.site == TWIG);}
    }
}

// Builds version `v` of the cluster.
fn grow_harvest(v: u32) {
    begin_model(harvest_model() + v);
    stream = stream_seed(HARVEST, v) + 104729u * harvest.form;
    for (var i = 0u; i < 3u; i++) {
        draw_number();
    }
    let size = harvest.size;
    cluster.phase = 2.0 * PI * draw_number();
    cluster.axis = normalize(0.12 * level(cluster.phase) + DOWN);
    cluster.fruits = harvest.least + u32(draw_number() * f32(harvest.most - harvest.least + 1u));

    // Hang the fruit clear of the leaves at the end of the shoot. A corymb stands among them.
    let fall = select(0.12 + 0.22 * draw_number(), -0.06, harvest.pattern == CORYMB);
    cluster.root = harvest.tuft * vec3f(0.3, -fall, 0);
    // On old wood, leave the bark at a right angle first.
    var out = 0.0;
    if harvest.site >= BOUGH {
        out = size * select(0.12, select(0.36, 0.62, harvest.form == SOURSOP), on_bole(v)) * (0.8 + 0.4 * draw_number());
    }
    let drop = size * drop_of();
    cluster.tip = cluster.root + vec3f(out, -drop, 0);

    // The fruits, after the cords that hold them all.
    for (var i = 0u; i <= cluster.fruits; i++) {
        var here: Place;
        var reach = 0.0;
        var phase = 0.0;
        var pieces = 5u;
        if i > 0u {
            here = place_of(i - 1u);
            reach = size * (harvest.reach + harvest.reach_more * draw_number());
            phase = 2.0 * PI * draw_number();
            pieces = 2u + extras();
        }
        for (var k = 0u; k < pieces; k++) {
            var made: Piece;
            if i > 0u && k > 0u {
                made = fruit_piece(here, reach, phase, i - 1u, k - 1u);
            } else {
                var low = here.node;
                var high = here.foot;
                var radius = size * harvest.stalk_width;
                var sides = 3u;
                if i == 0u && k == 0u {
                    low = vec3f(0);
                    high = cluster.root;
                    radius = min(0.05 * size, 0.004 + 0.008 * harvest.tuft);
                } else if i == 0u && k == 1u {
                    low = cluster.root;
                    high = cluster.tip;
                    radius = size * harvest.cord;
                    sides = 5u;
                } else if i == 0u && harvest.pattern == FIGS {
                    low = mix(cluster.root, cluster.tip, 0.45 + 0.27 * f32(k - 2u));
                    high = arm_end(k - 2u);
                    sides = 4u;
                }
                made = cord(low, high, radius, sides);
                if i == 0u && k == 1u && out > 0.0 {
                    made.rows = 3u;
                    made.bend = 0.25 * out + select(0.0, 0.02 * drop, harvest.form == SAUSAGE);
                }
            }
            if made.form != NOTHING {
                draw(made, i);
            }
        }
    }
    finish_model(harvest_model() + v);
}
