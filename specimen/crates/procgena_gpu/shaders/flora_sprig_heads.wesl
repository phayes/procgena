// Models of whole heads of flowers or clusters of fruit that a shrub bears. `ShrubHeads` in
// `src/flora_maps/shrub_heads.rs` describes them for each species, and counts the triangles.
// ProcThreeTree 2.31.0 src/plants/shrub-blooms.js.
//
// A model holds all the heads that grow together from one place on a shoot. It starts there,
// with +X away from the shrub and +Y up. Lengths are in heads until `emit` scales them.
//
// Shader compilers copy a function to every place that calls it, and run out of room if large
// ones are called from many. So `piece_of` describes every piece of every kind of head, and
// one loop draws them.

import package::flora_common::{p, unit, PI, UP};
import package::flora_sprig_flowers::{vary, GOLDEN};
import package::flora_sprig_mesh::{begin_model, finish_model, kinds, triangle, FLOWER_STALK, FRUIT, PETAL};
import package::flora_sprig_petals::grow_floret;
import package::surface::Point;

struct Head {
    place: u32, part: u32, count: u32, together: u32,
    extras: u32, extra: u32, outline: u32, flags: u32,
    // Places along a shoot where these heads may grow, the chance that they do, the length of
    // a head in metres, and where the only place is.
    sites: u32, odds: f32, size: f32, seat: f32,
    // How far the heads stand out from the shoot, the least height in metres that they grow
    // at, how far apart in metres they are at least, and their brightness.
    shift: f32, low: f32, apart: f32, light: f32,
    // The way that heads point: up, away from the shrub and away from each other. `vary` is how
    // much shorter the last of them is.
    rise: f32, lean: f32, fan: f32, vary: f32,
    // Where a head starts on its stalk, and how much further out the last one is.
    start: f32, start_more: f32, pedicel: f32, half: f32,
    // Length of a flower or diameter of a ball. `scale` turns a flower into its model.
    floret: f32, scale: f32, depth: f32, foot: f32,
    nod: f32, splay: f32, hook: f32, core: f32,
    thread: f32, pin: f32, open: f32, pitch: f32,
    forks: f32, climb: f32, spread: f32, second: f32,
    rows: f32, young: f32, whorl: f32, axis: f32,
    // How many bare gaps a spike has along its stem.
    gaps: f32,
    // Colours in linear light, whose fourth number is 0 for one that the head lacks.
    petal: vec4f, inner: vec4f, middle: vec4f, stem: vec4f,
    other: vec4f, pollen: vec4f, top: vec4f, filling: vec4f,
}
@group(0) @binding(14) var<storage, read> heads: array<Head>;

// Number of versions, as in `src/flora_maps/shrub_heads.rs`. The first three face more and
// more steeply up, and so do the last three.
const VERSIONS = 6u;
const TILTS = 3u;

// Values of `Head::place`.
const ONE = 1u;
const BALL = 2u;
const AXIS = 3u;
const COLUMN = 4u;
const BEADS = 5u;
const WHORLS = 6u;
const HEAD = 7u;
const GOBLET = 8u;
const SOLE_FRUIT = 9u;
const BRUSH = 10u;
const PANICLE = 11u;
const CAPSULE = 12u;

// Values of `Head::part`.
const FLOWER = 1u;
const BEAD = 2u;
const THREAD = 3u;
const BRACT = 4u;
// Other pieces: nothing, a stem with four sides and a thin stalk.
const NOTHING = 0u;
const STEM = 5u;
const STALK = 6u;

// Values of `Head::outline`.
const TAPERED = 1u;
const BLUNT = 2u;
const ROUNDED = 3u;
const DOME = 4u;
const SPHERE = 5u;
const SPIRE = 6u;
const FLAT = 7u;

// Values that `Head::flags` adds up.
const LEADER = 1u;
const ALONG = 2u;
const AROUND = 4u;
const EVEN = 8u;
const LEAFLESS = 16u;
// The heads are fruit rather than flowers.
const FRUITS = 32u;
const SIDED = 64u;
const PEAS = 128u;
const FILLED = 256u;
const BELLS = 512u;

// All surfaces but petals sample this white spot of the leaf pictures, which `paint_leaves` in
// `flora_broadleaf.wesl` paints.
const PATCH = vec2f(3.0 / 128.0);

var<private> head: Head;
var<private> version: u32;
// The horizontal way out of the shrub, tilted up as steeply as this version is.
var<private> out: vec3f;

fn has(flag: u32) -> bool {
    return (head.flags & flag) != 0u;
}

// The first model of a shrub's heads. They follow all its other models.
fn first_head() -> u32 {
    return kinds() - VERSIONS * arrayLength(&heads);
}

// The steepness of a version's way out, in radians. Flowers all around a shoot also face down.
fn tilt_of(v: u32, around: bool) -> f32 {
    let step = f32(v % TILTS);
    return select(0.15 + 0.45 * step, 0.7 * (step - 1.0), around);
}

// One piece of a head.
struct Piece {
    kind: u32,
    at: vec3f,
    // The way that it points, and the direction across it that a bract or a flower turns up.
    way: vec3f,
    front: vec3f,
    reach: f32,
    // Radius, or half the width of a bract.
    radius: f32,
    // How blunt a ball is: 1 for an ellipsoid and less for a rod.
    blunt: f32,
    low: vec3f,
    high: vec3f,
    tone: f32,
}

fn piece(kind: u32, at: vec3f, way: vec3f, reach: f32, radius: f32) -> Piece {
    return Piece(kind, at, way, way, reach, radius, 1.0, head.petal.rgb, head.petal.rgb, 1.0);
}

fn none() -> Piece {
    return piece(NOTHING, vec3f(0), UP, 0.0, 0.0);
}

// A stem or stalk from `low` to `high`.
fn between(kind: u32, low: vec3f, high: vec3f, radius: f32) -> Piece {
    let span = distance(low, high);
    if span < 0.01 {
        return none();
    }
    var made = piece(kind, low, (high - low) / span, span, radius);
    made.low = head.stem.rgb;
    made.high = head.stem.rgb;
    return made;
}

fn level(angle: f32) -> vec3f {
    return vec3f(cos(angle), 0, sin(angle));
}

// Two directions square to `axis` and to each other.
fn across(axis: vec3f) -> mat2x3f {
    let side = cross(UP, axis);
    let u = select(unit(side), vec3f(1, 0, 0), dot(side, side) < 1e-4);
    return mat2x3f(u, cross(axis, u));
}

// Where one of the heads that grow together starts, and the way that it points.
struct Place {
    root: vec3f,
    at: vec3f,
    way: vec3f,
    length: f32,
    seed: u32,
}

fn place_of(i: u32) -> Place {
    let seed = 997u * version + 131u * i;
    let node = out * head.shift;
    let share = f32(i) / f32(head.together);
    let turn = GOLDEN * f32(i);
    if head.place == WHORLS {
        // Rings follow each other up an extension of the shoot.
        let way = unit(head.lean * out + UP);
        let step = head.pitch;
        return Place(way * step * max(0.0, f32(i) - 0.45), way * step * (f32(i) + 0.55), way, 1.0 - 0.2 * f32(i), seed);
    }

    var way = head.lean * out + head.rise * UP;
    if head.place == BALL {
        way = unit(way);
    }
    if head.fan > 0.0 && !(has(LEADER) && i == 0u) {
        way += head.fan * level(turn + vary(seed));
    }
    if head.place == ONE && head.vary == 0.0 && head.together > 1u && i == 0u {
        way += 0.4 * UP;
    }
    way = unit(way);
    var at = node + way * (head.start + head.start_more * share);
    if head.pedicel > 0.0 {
        // Nodding bells hang side by side, each from an arched stalk of its own.
        at += level(turn + vary(seed)) * head.pedicel + UP * (0.45 + 0.3 * vary(seed + 1u));
    }
    return Place(vec3f(0), at, way, 1.0 - head.vary * share, seed);
}

// Half the width of a spike at `t` along it, as a share of the widest.
fn spike(t: f32) -> f32 {
    switch head.outline {
        case TAPERED: {
            return (0.32 + 0.68 * sqrt(saturate((1.0 - t) * 1.12))) * min(1.0, 0.72 + 3.0 * t);
        }
        case BLUNT: {
            let end = max(0.0, max((t - 0.93) / 0.075, (0.08 - t) / 0.12));
            return sqrt(max(0.015, 1.0 - end * end));
        }
        case ROUNDED: {
            return sqrt(max(0.1, 1.0 - (2.0 * t - 1.0) * (2.0 * t - 1.0)));
        }
        default: {
            return min(1.0, (1.0 - t) * 3.2 + 0.32);
        }
    }
}

// Part of a head, and the foot of its stalk.
struct Floret {
    made: Piece,
    foot: vec3f,
}

// Part `k` of the head at `place`.
fn floret_of(place: Place, k: u32) -> Floret {
    let n = f32(head.count);
    let t = (f32(k) + 0.5) / n;
    let seed = place.seed + 7u * k;
    let roll = vary(seed + 3u);
    let axis = place.way;
    let sides = across(axis);
    let angle = GOLDEN * f32(k) + 6.0 * vary(place.seed);
    let ring = sides[0] * cos(angle) + sides[1] * sin(angle);
    let long = place.length;
    let tone = 0.88 + 0.2 * roll;

    var made = piece(head.part, place.at, axis, head.floret * long, head.thread);
    made.tone = tone;
    var foot = place.at;
    switch head.place {
        case BALL: {
            // Threads all around the core, with their foot inside it.
            let y = 1.0 - 2.0 * t;
            let way = unit(axis * y + ring * sqrt(max(0.0, 1.0 - y * y)) + 0.15 * (level(9.0 * roll) + UP * (roll - 0.5)));
            made.at = place.at + way * 0.42 * head.core;
            made.way = way;
            made.reach = 0.5 * (0.76 + 0.24 * roll) - 0.42 * head.core;
            made.low = head.inner.rgb;
        }
        case BRUSH: {
            // Every third thread is short, which keeps the inside of the brush airy.
            let bend = head.spread * sqrt(t);
            let reach = select(0.86, 0.62, k % 3u == 0u) + 0.14 * roll;
            let tip = axis * (0.95 * reach * cos(bend)) + ring * (0.95 * reach * sin(bend) * head.half);
            made.reach = max(0.02, length(tip));
            made.way = tip / made.reach;
            made.low = head.inner.rgb;
        }
        case COLUMN: {
            let y = 0.03 + 0.95 * t;
            let wide = head.half * spike(y);
            made.at = place.at + axis * y + ring * (0.55 * wide);
            made.way = unit(ring + axis * (0.5 * roll - 0.1 + 4.0 * head.hook));
            made.reach = wide * (0.42 + 0.14 * roll);
            made.radius = 2.4 * head.thread;
            made.low = 0.7 * head.petal.rgb;
        }
        case AXIS: {
            if fract(t * head.gaps) > 0.62 {
                return Floret(none(), foot);
            }
            let y = head.foot + (0.97 - head.foot) * t;
            let young = 1.0 - head.young * t * t;
            let wide = 0.97 * head.half * spike(t);
            let node = place.at + axis * (long * y);
            if head.top.w > 0.0 {
                let mixed = mix(head.petal.rgb, head.top.rgb, saturate((t - 0.55) * 3.0));
                made.low = mixed;
                made.high = mixed;
            }
            foot = node;
            made.reach *= young;
            var side = ring;
            if has(SIDED) {
                // Bells of a one-sided spike all face the light.
                side = unit(ring + 0.9 * (out - axis * dot(out, axis)));
            }
            if head.part == THREAD {
                made.at = node;
                made.reach = wide * (0.8 + 0.24 * roll);
                made.way = unit(side + axis * (head.hook / max(0.05, made.reach)));
                made.low = 0.72 * made.low;
            } else if head.part == BEAD {
                made.at = node + side * max(0.0, wide - 0.5 * made.reach);
                made.way = side;
                made.radius = 0.5 * made.reach;
                made.at -= side * made.radius;
            } else if head.part == BRACT {
                // Overlapping scales hide the axis.
                made.at = node + side * (0.35 * wide) - axis * 0.2 * made.reach;
                made.way = unit(axis + 0.6 * side);
                made.front = side;
                made.reach *= 2.0;
                made.radius = 0.42 * made.reach;
                made.low = 0.7 * made.low;
            } else if has(PEAS) {
                made.at = node + side * (0.3 * wide) + axis * 0.02;
                made.way = unit(side + 0.35 * axis);
                made.front = axis;
            } else if has(BELLS) {
                let lean = 0.5 * PI * head.nod;
                made.at = node + side * (0.4 * wide);
                made.way = unit(axis * sin(lean) + side * (cos(lean) + 0.5 * head.splay));
            } else {
                made.at = node + side * max(0.02, wide - 0.5 * made.reach);
                made.way = unit(side + 0.35 * axis);
            }
        }
        case BEADS: {
            // Each version has its own number of berries.
            let most = f32(head.count) / 1.25;
            let count = max(1.0, round(most * (0.75 + 0.5 * vary(place.seed + 5u))));
            if f32(k) >= count {
                return Floret(none(), foot);
            }
            let few = count < 2.0;
            let q = select(sqrt((f32(k) + 0.3) / count), 0.0, few);
            let far = select(0.56 * sqrt(count), 0.0, few);
            made.reach = 0.88 + 0.2 * roll;
            made.radius = 0.5 * made.reach;
            made.way = unit(ring * q + axis * (0.4 + sqrt(1.0 - q * q)));
            made.at = place.at + ring * (far * q) + axis * (far * 0.7 * sqrt(1.0 - q * q)) - made.way * made.radius;
            foot = place.at - axis * 0.45;
        }
        case WHORLS: {
            let y = 0.55 * (2.0 * vary(seed + 1u) - 1.0);
            made.way = unit(ring + y * axis);
            made.at = place.at + made.way * (0.24 * long);
            made.front = axis;
            foot = place.at + axis * (0.24 * y);
        }
        case HEAD: {
            return floret_on(place, k, made, ring);
        }
        case GOBLET: {
            // Bracts in rows, the outer ones open widest.
            let per = max(1.0, round(n / head.rows));
            let row = floor(f32(k) / per);
            let a = (f32(k) + 0.5 * row) * 2.0 * PI / per;
            let rim = sides[0] * cos(a) + sides[1] * sin(a);
            let open = head.open * (1.0 - 0.42 * row / head.rows) * (0.9 + 0.2 * roll);
            made.at = place.at + rim * 0.06;
            made.way = unit(axis + rim * open);
            made.front = -rim;
            made.reach = 0.62 - 0.05 * row;
            // A bract is at least wide enough to meet its neighbours.
            made.radius = max(0.5 * head.floret, 1.1 / per) * made.reach;
            made.low = 0.72 * head.petal.rgb;
        }
        case SOLE_FRUIT: {
            if head.count == 1u {
                made.at = place.at + axis * 0.22;
                made.reach = 0.78;
                made.radius = min(0.39, 0.97 * head.half);
            } else {
                // Drupelets over an egg.
                let y = 1.0 - 2.0 * t;
                let far = ring * sqrt(1.0 - y * y) * (0.72 * head.half) + axis * (0.4 * y);
                made.way = unit(far);
                made.radius = 0.5 * made.reach * head.half * 1.9;
                made.reach = 2.0 * made.radius;
                made.at = place.at + axis * 0.55 + far - made.way * made.radius;
            }
        }
        case CAPSULE: {
            let a = 0.5 * PI * f32(k);
            let rim = sides[0] * cos(a) + sides[1] * sin(a);
            made.way = unit(axis + 0.25 * rim);
            made.at = place.at + axis * 0.25 + rim * 0.13;
            made.reach = 0.5;
            made.radius = 0.2;
        }
        case PANICLE: {
            return floret_in(place, k, made);
        }
        default: {
            made.reach = long;
        }
    }
    return Floret(made, foot);
}

// Part `k` of a rounded, flat or pointed head. `ring` points away from its axis.
fn floret_on(place: Place, k: u32, part: Piece, ring: vec3f) -> Floret {
    var made = part;
    let axis = place.way;
    let t = (f32(k) + 0.5) / f32(head.count);
    // Keep the edges of the outermost flowers inside the head.
    let far = 0.5 - 0.25 * head.floret;
    var at: vec3f;
    var normal: vec3f;
    var foot = -0.12 * axis;
    switch head.outline {
        case SPIRE: {
            // Rows get shorter towards the tip, so share the flowers by area.
            let y = 1.0 - pow(1.0 - t, 0.68);
            let wide = far * (1.0 - 0.86 * y) * (0.86 + 0.2 * vary(place.seed + 3u * k));
            at = ring * wide + axis * (0.88 * head.depth * y);
            normal = ring + axis * (0.16 + 1.8 * pow(y, 6.0));
            foot = axis * max(0.0, 0.88 * head.depth * y - 0.5 * wide);
        }
        case FLAT: {
            let r = sqrt(t);
            at = ring * (far * r) + axis * (0.5 * head.depth * (1.0 - r * r));
            normal = 0.8 * r * r * ring + axis;
            foot = -axis * (0.25 + 0.2 * r);
        }
        default: {
            let y = 1.0 - t * select(1.02, 1.86, head.outline == SPHERE);
            let r = sqrt(max(0.0, 1.0 - y * y));
            normal = ring * r + axis * y;
            at = ring * (far * r) + axis * (far * y * head.depth);
            foot = select(-0.2 * axis, vec3f(0), head.outline == SPHERE);
        }
    }
    // Real heads are a little lumpy.
    let bump = vary(place.seed + 5u * k + 2u) - 0.5;
    let roll = vary(place.seed + 13u * k + 9u) - 0.5;
    normal = unit(normal + 0.7 * bump * cross(axis, ring) + 0.5 * roll * axis);
    made.at = place.at + at * (1.0 + 0.24 * bump);
    made.reach *= 1.0 + 0.3 * roll;
    made.way = normal;
    if made.kind == BEAD {
        made.radius = 0.5 * made.reach;
        made.at -= normal * made.radius;
    }
    return Floret(made, place.at + foot);
}

// Flower `k` of a panicle. The first of each side branch ends it, and the others stand on
// stalks along it. The last flower of all ends the stem.
fn floret_in(place: Place, k: u32, part: Piece) -> Floret {
    var made = part;
    let axis = place.way;
    let length = place.length;
    if k + 1u == head.count {
        made.at = place.at + axis * (0.95 * length);
        return Floret(made, place.at + axis * (0.86 * length));
    }
    let each = 1u + u32(head.forks);
    let branch = k / each;
    let own = place.seed + 41u * branch;
    let t = (f32(branch) + 0.5) / f32((head.count - 1u) / each);
    let sides = across(axis);
    let angle = GOLDEN * f32(branch) + 6.0 * vary(place.seed);
    let ring = sides[0] * cos(angle) + sides[1] * sin(angle);
    let bulge = 1.9 * t - 0.85;
    let wide = select(1.0 - 0.82 * pow(t, 0.85), sqrt(max(0.12, 1.0 - bulge * bulge)), head.outline == ROUNDED);
    let reach = max(0.02, 0.95 * head.half - 0.5 * head.floret) * wide * (0.8 + 0.2 * vary(own));
    let low = axis * (head.foot + (0.9 - head.foot) * t) * length;
    let tip = low + length * (ring * reach + axis * reach * head.climb * (0.75 + 0.5 * vary(own + 1u)));
    let q = k % each;
    var at = tip;
    var foot = low;
    if q > 0u {
        // Stalks spread to all sides of the branch.
        let s = (f32(q) - 0.45) / (f32(each - 1u) + 0.25);
        foot = mix(low, tip, s);
        let a = GOLDEN * f32(k);
        let side = unit(cross(axis, ring));
        at = foot + length * head.floret * (0.65 + 0.25 * vary(own + 5u * q)) * unit(axis * cos(a) + side * sin(a) + 0.5 * ring);
    }
    made.at = place.at + at;
    made.way = unit(at - foot + 0.3 * axis * head.floret + 0.4 * ring * head.floret);
    return Floret(made, place.at + foot);
}

// Piece `k` of what fills a goblet, the ring of large flowers around a lacecap, or the seeds
// of a capsule.
fn extra_of(place: Place, k: u32) -> Floret {
    let t = (f32(k) + 0.5) / f32(head.extras);
    let roll = vary(place.seed + 11u * k + 5u);
    let axis = place.way;
    let sides = across(axis);
    let around = select(GOLDEN * f32(k), 2.0 * PI * t, head.place == HEAD);
    let ring = sides[0] * cos(around) + sides[1] * sin(around);
    var made = piece(head.extra, place.at, axis, 0.33, head.thread);
    made.low = head.other.rgb;
    made.high = head.other.rgb;
    made.tone = 0.88 + 0.2 * roll;
    var foot = place.at;
    if head.place == HEAD {
        made.at = place.at + ring * 0.59 + axis * 0.08;
        made.way = unit(axis + 0.35 * ring);
        foot = place.at - axis * 0.12;
    } else if head.place == AXIS {
        // Flowers that open between the bracts of a spike, below its youngest ones.
        let node = place.at + axis * (place.length * mix(head.foot, 0.75, t));
        made.at = node + ring * (0.4 * head.half * spike(t));
        made.way = unit(ring + 0.5 * axis);
        made.front = axis;
        made.reach = 1.7 * head.floret * place.length;
        foot = node;
    } else if head.place == CAPSULE {
        made.at = place.at + axis * 0.62 + ring * 0.08;
        made.way = unit(axis + ring);
        made.reach = 0.18;
        made.radius = 0.09;
    } else if head.extra == BRACT {
        // Scales or silky styles that close over a cone, from its foot to its tip.
        let tall = head.second;
        let wide = 0.32 * tall * sqrt(1.0 - 0.95 * t);
        made.at = place.at + axis * (0.62 * tall * t) + ring * wide;
        made.way = unit(axis - 0.35 * ring * t + 0.12 * ring * (1.0 - t));
        made.front = ring;
        made.reach = 0.4 * tall;
        made.radius = 0.09 * tall;
        made.low = 0.72 * head.other.rgb;
    } else {
        let bend = 0.55 * sqrt(t);
        made.way = unit(axis * cos(bend) + ring * sin(bend));
        made.reach = head.second * (0.85 + 0.2 * roll);
        made.low = head.middle.rgb;
    }
    return Floret(made, foot);
}

// Piece `j` of head `i`: its stalk, its core, and then a stalk and a part in turn.
fn piece_of(i: u32, j: u32) -> Piece {
    let place = place_of(i);
    let axis = place.way;
    let spiked = head.place == AXIS || head.place == PANICLE;
    if j == 0u {
        return between(STEM, place.root, place.at, max(0.012, 0.6 * head.axis));
    }
    if j == 1u {
        switch head.place {
            case AXIS, PANICLE: {
                return between(STEM, place.at, place.at + axis * (0.97 * place.length), max(0.006, 0.5 * head.axis));
            }
            case BALL: {
                var core = piece(BEAD, place.at - axis * 0.5 * head.core, axis, head.core, 0.5 * head.core);
                core.low = head.middle.rgb;
                core.high = head.middle.rgb;
                return core;
            }
            case COLUMN: {
                var core = piece(BEAD, place.at, axis, 0.97, 0.62 * head.half);
                core.blunt = 0.4;
                core.low = head.middle.rgb;
                core.high = head.middle.rgb;
                return core;
            }
            case WHORLS: {
                var core = piece(BEAD, place.at - axis * 0.2 * place.length, axis, 0.4 * place.length, 0.24 * place.length);
                core.low = head.middle.rgb;
                core.high = head.middle.rgb;
                return core;
            }
            case HEAD: {
                if head.outline == SPIRE {
                    // The stem that carries all flowers.
                    return between(STEM, place.at, place.at + axis * (0.88 * head.depth), max(0.012, head.axis));
                }
                if !has(FILLED) {
                    return none();
                }
                // Dense flowers hide a darker ball between them.
                let far = 0.36;
                let tall = far * head.depth * select(1.0, 2.0, head.outline == SPHERE);
                let low = select(0.0, -far * head.depth, head.outline == SPHERE);
                var core = piece(BEAD, place.at + axis * low, axis, tall, far);
                core.low = head.filling.rgb;
                core.high = head.filling.rgb;
                return core;
            }
            case GOBLET: {
                if head.extra != BRACT {
                    return none();
                }
                var core = piece(BEAD, place.at, axis, 0.95 * head.second, 0.3 * head.second);
                core.low = 0.7 * head.other.rgb;
                core.high = head.other.rgb;
                return core;
            }
            default: {
                return none();
            }
        }
    }

    let k = (j - 2u) / 2u;
    var part: Floret;
    if k < head.count {
        part = floret_of(place, k);
    } else {
        part = extra_of(place, k - head.count);
    }
    if j % 2u == 0u {
        // Threads and bracts grow from the core itself.
        if part.made.kind != FLOWER && part.made.kind != BEAD {
            return none();
        }
        return between(STALK, part.foot, part.made.at, max(0.012, 0.5 * head.axis));
    }
    return part.made;
}

fn at_patch(place: vec3f, normal: vec3f, colour: vec3f) -> Point {
    return Point(head.size * place, normal, min(colour, vec3f(1)), PATCH, 2u);
}

// Draws one piece, which is number `leaf` of the model. Flowers are drawn elsewhere. `core`
// marks the ball in the middle of a head.
fn draw(made: Piece, leaf: u32, core: bool) {
    let sides = across(made.way);
    let low = made.tone * made.low;
    let high = made.tone * made.high;
    let few = head.count <= 4u || core;
    var rows = 1u;
    var around = 1u;
    switch made.kind {
        case STEM: {
            around = 4u;
        }
        case BEAD: {
            // `ShrubHeads::triangles` counts these: one row fewer than the points along it.
            let coarse = p.organ_detail;
            rows = select(4u - min(1u, coarse), 7u - 2u * coarse, few);
            around = select(6u - coarse, 9u - 2u * coarse, few);
        }
        case BRACT: {
            rows = 2u;
            around = 2u;
        }
        default: {}
    }
    let part = select(PETAL, FLOWER_STALK, made.kind == STEM || made.kind == STALK);
    let surface = select(part, FRUIT, made.kind == BEAD && has(FRUITS));
    for (var row = 0u; row < rows; row++) {
        for (var side = 0u; side < around; side++) {
            var corners: array<Point, 4>;
            for (var c = 0u; c < 4u; c++) {
                let t = f32(row + c / 2u) / f32(rows);
                let s = f32(side + c % 2u) / f32(around);
                let colour = mix(low, high, t);
                switch made.kind {
                    case STEM: {
                        let ring = sides[0] * cos(2.0 * PI * s) + sides[1] * sin(2.0 * PI * s);
                        let at = made.at + made.way * (made.reach * t) + ring * (made.radius * (1.0 - 0.45 * t));
                        corners[c] = at_patch(at, ring, colour);
                    }
                    case BEAD: {
                        let ring = sides[0] * cos(2.0 * PI * s) + sides[1] * sin(2.0 * PI * s);
                        let up = -cos(PI * t);
                        let wide = pow(max(0.0, sin(PI * t)), made.blunt);
                        let at = made.at + made.way * (0.5 * made.reach * (1.0 + up)) + ring * (made.radius * wide);
                        let normal = unit(ring * wide / made.radius + made.way * (2.0 * up / made.reach));
                        // The underside of a ball is a little darker.
                        corners[c] = at_patch(at, normal, colour * (0.9 + 0.12 * normal.y));
                    }
                    case BRACT: {
                        let edge = 2.0 * s - 1.0;
                        let wide = select(select(0.35, 1.0, t > 0.2), 0.0, t > 0.8);
                        let side_way = unit(cross(made.way, made.front));
                        let front = unit(cross(side_way, made.way));
                        let at = made.at + made.way * (made.reach * t) + side_way * (made.radius * wide * edge)
                            + front * (made.radius * 0.4 * wide * edge * edge + 0.12 * made.reach * t * t);
                        corners[c] = at_patch(at, unit(front - 0.5 * edge * side_way), colour);
                    }
                    default: {
                        // Threads and stalks are strips that face away from the shrub.
                        let side_way = unit(cross(made.way, out + 0.2 * UP));
                        let at = made.at + made.way * (made.reach * t) + side_way * (made.radius * (s - 0.5) * (1.0 - 0.3 * t));
                        corners[c] = at_patch(at, unit(cross(side_way, made.way) + 0.4 * made.way), colour);
                    }
                }
            }
            triangle(corners[0], corners[1], corners[3], surface, leaf);
            triangle(corners[0], corners[3], corners[2], surface, leaf);
        }
    }

    if made.kind == THREAD && head.pin > 0.0 {
        // A dot of pollen at the tip.
        let tip = made.at + made.way * made.reach;
        let side_way = unit(cross(made.way, out + 0.2 * UP));
        let wide = 0.6 * head.pin;
        let normal = unit(cross(side_way, made.way) + 0.6 * made.way);
        let colour = made.tone * head.pollen.rgb;
        let a = at_patch(tip - side_way * wide, normal, colour);
        let b = at_patch(tip + side_way * wide, normal, colour);
        triangle(a, at_patch(tip - made.way * wide, normal, colour), b, PETAL, leaf);
        triangle(a, b, at_patch(tip + made.way * wide, normal, colour), PETAL, leaf);
    }
}

// Builds model `id` if it is a group of heads.
fn grow_heads(id: u32) {
    if id < first_head() {
        return;
    }
    let number = id - first_head();
    head = heads[number / VERSIONS];
    version = number % VERSIONS;
    let tilt = tilt_of(version, has(AROUND));
    out = vec3f(cos(tilt), sin(tilt), 0);

    begin_model(id);
    let pieces = 2u + 2u * (head.count + head.extras);
    for (var j = 0u; j < head.together * pieces; j++) {
        let made = piece_of(j / pieces, j % pieces);
        if made.kind == FLOWER {
            // The youngest flowers of a spike are still closed. Flowers between bracts are not.
            let k = (j % pieces - 2u) / 2u;
            let young = head.place == AXIS && head.count > 12u && k < head.count && 8u * k > 7u * head.count;
            let length = head.size * made.reach * head.scale;
            grow_floret(head.size * made.at, made.way, made.front, length, vec3f(made.tone), j, young);
        } else if made.kind != NOTHING {
            draw(made, j, j % pieces == 1u);
        }
    }
    finish_model(id);
}
