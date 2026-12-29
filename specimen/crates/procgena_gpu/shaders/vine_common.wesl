// What the passes that grow a vine share: the settings, the regions of the word buffer, random
// numbers, small vector helpers, and the surface that the vine grows on. Lengths are in metres.
// The growth follows ProcThreeTree 2.31.0, hanging/grow.js, climb.js and surface.js. See
// flora/LICENSE-TreeGen.

import package::shared::triangle_tree::{Tree, LEAF, first_hit, closest_within, slot_corners};

// What one dispatch works on. Each pass says what the fields mean to it.
struct Turn {
    a: u32,
    b: u32,
    c: u32,
    d: u32,
    e: u32,
    f: u32,
    g: u32,
    h: u32,
}
@group(0) @binding(0) var<uniform> turn: Turn;

// `Setup` in src/vine.rs.
struct Setup {
    // The box around the host.
    low: vec3f,
    triangles: u32,
    high: vec3f,
    // Strands stop above this height.
    ground: f32,
    seed: u32,
    plants: u32,
    given_roots: u32,
    given_discs: u32,
    length: f32,
    // Distance between starting points.
    spacing: f32,
    // Width of the tongues that strands gather in.
    tongue: f32,
    uneven: f32,
    climb_height: f32,
    climb_width: f32,
    // Width of the cells that limit how many leaves share a spot, and that limit.
    crowd_cell: f32,
    crowd_quota: u32,
    // Width of the cells that count leaves to find how much light one gets.
    light_cell: f32,
    // The sum of the shares of the plants.
    shares: f32,
    flowers: f32,
    // The most triangles at full detail.
    budget: u32,
    // Where the discs and the outlines of the blades start in `tables`.
    discs_at: u32,
    from_foot: u32,
    // The points at which shoots are cut off to stay within their buffer.
    point_budget: u32,
    // The detail that is drawn: 0 is full, 1 the game's and 2 that of mobile devices.
    detail: u32,
    // The colour of old wood, and the row of the plant that it belongs to.
    wood: vec3f,
    woody: u32,
    // The pictures along each side of the maps, and the margin around each as a share of its width.
    map_side: u32,
    map_margin: f32,
    // The first slot, the slots, the points of each slot and the first point of each generation of
    // climbing stems.
    generations: array<vec4u, 4>,
    // Where each region starts in `arena`; see `region`.
    regions: array<vec4u, 6>,
}
@group(0) @binding(1) var<uniform> setup: Setup;

// Eight rows for each plant, then the given roots and discs, then the corners of the blades.
@group(0) @binding(2) var<storage, read> tables: array<vec4f>;
@group(0) @binding(3) var<storage, read_write> arena: array<u32>;
@group(0) @binding(4) var<storage, read_write> tallies: array<atomic<u32>>;

// The regions of `arena`, in the order of `Region` in src/vine.rs.
const COUNTS: u32 = 0u;
const POSITIONS: u32 = 1u;
const CORNERS: u32 = 2u;
const MORTON: u32 = 3u;
const TREE_LIST: u32 = 4u;
const TREE_SORTED: u32 = 5u;
const NODES: u32 = 6u;
const READY: u32 = 7u;
const MARKS: u32 = 8u;
const KEYS: u32 = 9u;
const RANKS: u32 = 10u;
const LIST: u32 = 11u;
const NEAR_STARTS: u32 = 12u;
const COVER_KEYS: u32 = 13u;
const COVER_LIST: u32 = 14u;
const COVER_STARTS: u32 = 15u;
const CANDIDATES: u32 = 16u;
const SITES: u32 = 17u;
const STEMS: u32 = 18u;
const BUDS: u32 = 19u;
const DISCS: u32 = 20u;
const OWNERS: u32 = 21u;
const FEET: u32 = 22u;

fn region(i: u32) -> u32 { return setup.regions[i / 4u][i % 4u]; }

// Words of the region `COUNTS`, in the order of `Count` in src/vine.rs.
// The discs that are given and those along the stems, without those along edges.
const STEM_DISC_COUNT: u32 = 0u;
const ROOTS: u32 = 1u;
const DISC_COUNT: u32 = 2u;
const CANDIDATE_COUNT: u32 = 3u;
const SITE_COUNT: u32 = 4u;
const POINT_COUNT: u32 = 5u;
const BRANCH_COUNT: u32 = 6u;
const LEAF_COUNT: u32 = 7u;
const TRIANGLE_COUNT: u32 = 8u;
const SPACING: u32 = 9u;
const TONGUE: u32 = 10u;
const SPARSE: u32 = 11u;
const COVER: u32 = 12u;
const KEEP: u32 = 13u;
// Leaves and parts of flowers, also those that there is no room for.
const ITEM_COUNT: u32 = 14u;

fn count(i: u32) -> u32 { return arena[region(COUNTS) + i]; }
fn set_count(i: u32, n: u32) { arena[region(COUNTS) + i] = n; }
fn load(at: u32) -> f32 { return bitcast<f32>(arena[at]); }
fn store(at: u32, x: f32) { arena[at] = bitcast<u32>(x); }
fn load3(at: u32) -> vec3f { return vec3f(load(at), load(at + 1u), load(at + 2u)); }
fn store3(at: u32, p: vec3f) {
    store(at, p.x);
    store(at + 1u, p.y);
    store(at + 2u, p.z);
}

// The parts of `tallies`. Each has room for every number that a pass uses.
//
// The place of each point of the climbing stems, for stems that grow later.
const TAKEN: u32 = 0u;
const TAKEN_MASK: u32 = 131071u;
// Whether a candidate, a middle of a tongue or a starting point stays.
const CANDIDATE_STATE: u32 = 131072u;
const TONGUE_STATE: u32 = 262144u;
const SITE_STATE: u32 = 294912u;
// The number of leaves in each cell.
const SHADE: u32 = 327680u;
const SHADE_MASK: u32 = 131071u;

const UNDECIDED: u32 = 0u;
const STAYS: u32 = 1u;
const GOES: u32 = 2u;

const UP: vec3f = vec3f(0.0, 1.0, 0.0);
const TAU: f32 = 6.28318530718;
const PI: f32 = 3.14159265359;

// A point on the surface with its normal: 8 words.
const SPOT_WORDS: u32 = 8u;
struct Spot {
    p: vec3f,
    n: vec3f,
    // A random number of its own.
    key: u32,
    // For a starting point, the one in the middle of its tongue. For a disc, its radius.
    other: u32,
}
fn load_spot(at: u32) -> Spot {
    return Spot(load3(at), unpack_way(arena[at + 3u]), arena[at + 4u], arena[at + 5u]);
}
fn store_spot(at: u32, s: Spot) {
    store3(at, s.p);
    arena[at + 3u] = pack_way(s.n);
    arena[at + 4u] = s.key;
    arena[at + 5u] = s.other;
}

// Three random words for three words (PCG3D, Jarzynski and Olano 2020).
fn shuffle(start: vec3u) -> vec3u {
    var v = start * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v ^= v >> vec3u(16u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return v;
}
// The key of the child `number` of `key`.
fn child(key: u32, number: u32) -> u32 { return shuffle(vec3u(key, number, setup.seed)).x; }
// Three random numbers from 0 to 1. Each pair of `key` and `salt` gives its own.
fn random(key: u32, salt: u32) -> vec3f {
    return vec3f(shuffle(vec3u(key, salt, 2654435769u)) >> vec3u(8u)) / 16777216.0;
}
// Three random numbers from -1 to 1.
fn jitter(key: u32, salt: u32) -> vec3f { return random(key, salt) * 2.0 - 1.0; }

// Packs a unit vector in 30 bits. The two highest bits are free.
fn pack_way(v: vec3f) -> u32 {
    var o = v.xy / (abs(v.x) + abs(v.y) + abs(v.z));
    if v.z < 0.0 {
        o = (1.0 - abs(o.yx)) * select(vec2f(-1.0), vec2f(1.0), o >= vec2f(0.0));
    }
    let q = vec2u(round(saturate(o * 0.5 + 0.5) * 32767.0));
    return q.x | (q.y << 15u);
}
fn unpack_way(word: u32) -> vec3f {
    let o = vec2f(f32(word & 32767u), f32((word >> 15u) & 32767u)) / 32767.0 * 2.0 - 1.0;
    var v = vec3f(o, 1.0 - abs(o.x) - abs(o.y));
    if v.z < 0.0 {
        v = vec3f((1.0 - abs(v.yx)) * select(vec2f(-1.0), vec2f(1.0), v.xy >= vec2f(0.0)), v.z);
    }
    return normalize(v);
}

// `v` with length 1, or `other` when it has no direction.
fn unit(v: vec3f, other: vec3f) -> vec3f {
    let l = length(v);
    return select(other, v / max(l, 1e-20), l > 1e-6);
}
// The part of `v` along a surface with normal `n`.
fn flat_on(v: vec3f, n: vec3f) -> vec3f { return v - n * dot(v, n); }

// The cell of width `size` that holds `p`, as a number that few other cells share.
fn cell_key(p: vec3f, size: f32) -> u32 { return cell_hash(vec3i(floor(p / size))); }
fn cell_hash(cell: vec3i) -> u32 { return shuffle(vec3u(cell)).x; }

fn host() -> Tree {
    return Tree(setup.triangles, region(POSITIONS), 3u, region(CORNERS), 3u, region(MORTON),
        region(TREE_SORTED), region(NODES), region(READY));
}

// A point of the host's surface. Its normal is on the side that the question came from.
struct Contact {
    found: bool,
    p: vec3f,
    n: vec3f,
    distance: f32,
}
fn normal_of(slot: u32) -> vec3f {
    let c = slot_corners(host(), slot);
    return unit(cross(c[1] - c[0], c[2] - c[0]), UP);
}
// Where the ray from `p` along the unit vector `way` first meets the host within `far`.
fn cast_ray(p: vec3f, way: vec3f, far: f32) -> Contact {
    let hit = first_hit(host(), p, way, far);
    if hit.slot == LEAF {
        return Contact(false, p, UP, far);
    }
    let n = normal_of(hit.slot);
    return Contact(true, p + way * hit.t, select(n, -n, dot(n, way) > 0.0), hit.t);
}
// The point of the host that is closest to `p`, if one is within `reach`.
fn nearest(p: vec3f, reach: f32) -> Contact {
    let near = closest_within(host(), p, reach * reach);
    if near.distance_squared >= reach * reach {
        return Contact(false, p, UP, reach);
    }
    // Off an edge, the way to `p` lies between the normals of the faces that meet there. Touching the
    // surface, `p` gives no way.
    let n = normal_of(near.slot);
    let away = sqrt(near.distance_squared);
    return Contact(true, near.point, select(n, (p - near.point) / max(away, 1e-20), away > 1e-4), away);
}

// What a plant looks like: its rows of `tables`. See `Plant::rows` in src/vine.rs.
struct Plant {
    share: f32,
    // 0 hangs, 1 climbs, 2 does both.
    habit: u32,
    size: f32,
    gap: f32,
    petiole: f32,
    droop: f32,
    stem: f32,
    pair: bool,
    fingers: u32,
    // The first corner and the triangles of a blade, and its triangles at full detail.
    blade: u32,
    blade_triangles: u32,
    full_triangles: u32,
    bark: vec3f,
    // Where the stalk joins the blade, as a share of its length.
    notch: f32,
    // The colour of a young leaf over that of an old one.
    young: vec3f,
    green: vec3f,
    // The form of its flowers: `CUP` and those after it, or 0 for none.
    flower: u32,
    flower_size: f32,
    flower_count: u32,
    // The share of its leaves that have flowers beside them.
    bloom: f32,
    // The first corner and the triangles of a flower or a bract, and its triangles at full detail.
    face: u32,
    face_triangles: u32,
    full_face_triangles: u32,
}
const CUP: u32 = 1u;
const PINWHEEL: u32 = 2u;
const BRACTS: u32 = 3u;
const TRUMPET: u32 = 4u;
const PETALS: u32 = 5u;
fn plant(row: u32) -> Plant {
    let a = tables[8u * row];
    let b = tables[8u * row + 1u];
    let c = tables[8u * row + 2u];
    let d = tables[8u * row + 3u];
    let e = tables[8u * row + 4u];
    let f = tables[8u * row + 5u];
    let g = tables[8u * row + 6u];
    let h = tables[8u * row + 7u];
    return Plant(a.x, u32(a.y), a.z, a.w, b.x, b.y, b.z, b.w > 0.5, u32(c.x), u32(c.y), u32(c.z),
        u32(c.w), d.xyz, d.w, e.xyz, f.xyz, u32(g.x), g.y, u32(g.z), g.w,
        u32(h.x), u32(h.y), u32(h.z));
}
const HANGS: u32 = 0u;
const CLIMBS: u32 = 1u;

// A strand, a creeping shoot, or a branch of a strand.
struct Shoot {
    start: vec3f,
    out: u32,
    way: u32,
    key: u32,
    // Its starting point, whose tongue it leans towards.
    site: u32,
    // The plant's row, then `CREEPS` and `BRANCHES`.
    flags: u32,
    limit: f32,
    step: f32,
    // The most steps it may take, its first point, and the points that it has.
    steps: u32,
    first: u32,
    live: u32,
    phase: f32,
    radius: f32,
    // Where too many leaves share a spot, those of the shoots with the lowest ranks stay.
    rank: u32,
}
const CREEPS: u32 = 16u;
const BRANCHES: u32 = 32u;

// A leaf, or a part of a flower.
struct Leaf {
    at: vec3f,
    // Which way its face and its tip point.
    face: u32,
    // Where its stalk leaves the shoot.
    foot: vec3f,
    tip: u32,
    // The outward direction of the shoot there.
    out: u32,
    size: f32,
    // Its shoot. For a part of a flower, the point that the flower grows at.
    shoot: u32,
    // The plant's row, then `FACE`, `BRACT` or `TUBE` for a part of a flower.
    row: u32,
    // How young it is, from 0 to 1, how bright, and how much light it gets. For a part of a flower,
    // the first is a random number that all its parts share.
    young: f32,
    shade: f32,
    light: f32,
    // Whether it grows.
    kept: u32,
}

const ROW: u32 = 15u;
// Five petals on a stalk of their own.
const FACE: u32 = 16u;
// One papery leaf of a flower.
const BRACT: u32 = 32u;
// Only a stalk, from `foot` to `at`.
const TUBE: u32 = 64u;
const FLOWERS: u32 = 112u;

// A blade this long has a visible stalk.
fn has_stalk(p: Plant, size: f32) -> bool { return size > 0.045 && p.petiole >= 0.3; }

// The points of the climbing stems, then those of the shoots. A point is its place and its
// outward direction, with two flags in the highest bits.
@group(0) @binding(5) var<storage, read_write> points: array<vec4u>;
@group(0) @binding(6) var<storage, read_write> shoots: array<Shoot>;
@group(0) @binding(7) var<storage, read_write> leaves: array<Leaf>;
// The point is on a stem or a shoot.
const USED: u32 = 0x80000000u;
// Leaves grow at the point.
const LEAFY: u32 = 0x40000000u;

fn make_point(p: vec3f, out: vec3f, flags: u32) -> vec4u {
    return vec4u(bitcast<vec3u>(p), pack_way(out) | flags);
}
fn place_of(point: vec4u) -> vec3f { return bitcast<vec3f>(point.xyz); }
fn first_shoot_point() -> u32 {
    let last = setup.generations[3];
    return last.w + last.y * last.z;
}

// A climbing stem: 16 words. The first 12 are also what a bud of a stem that grows later holds.
const STEM_WORDS: u32 = 16u;
const BUD_WORDS: u32 = 12u;
const STEM_BUDS: u32 = 64u;
struct Stem {
    p: vec3f,
    n: vec3f,
    way: vec3f,
    // How far it leans to the side, and how far it is from its root to the side already.
    lean: f32,
    side: f32,
    // The highest that it climbs, its longest length, and the height of its root.
    top: f32,
    reach: f32,
    base: f32,
    key: u32,
}
fn load_stem(at: u32) -> Stem {
    return Stem(load3(at), unpack_way(arena[at + 3u]), unpack_way(arena[at + 4u]), load(at + 5u),
        load(at + 6u), load(at + 7u), load(at + 8u), load(at + 9u), arena[at + 10u]);
}
fn store_stem(at: u32, s: Stem) {
    store3(at, s.p);
    arena[at + 3u] = pack_way(s.n);
    arena[at + 4u] = pack_way(s.way);
    store(at + 5u, s.lean);
    store(at + 6u, s.side);
    store(at + 7u, s.top);
    store(at + 8u, s.reach);
    store(at + 9u, s.base);
    arena[at + 10u] = s.key;
}
// Words of a stem after those that it shares with buds.
const STEM_LIVE: u32 = 12u;
const STEM_BUD_COUNT: u32 = 13u;
const STEM_RADIUS: u32 = 14u;
const STEM_GROWS: u32 = 15u;
fn stem_at(slot: u32) -> u32 { return region(STEMS) + STEM_WORDS * slot; }
