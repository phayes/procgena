// What the passes that build a fruit or vegetable share: its grids, its vertices and its pose.
// Lengths are in centimetres until the last pass. After ProcThreeTree 2.31.0,
// nature/produce.js. See fruit/LICENSE-TreeGen.
import package::produce_figure::f;

// `Kind` in src/produce/parts.rs.
const BODY=0u;
const FLANK=1u;
const DISC=2u;
const SOLID=3u;
const CALYX=4u;
const SCALE=5u;
const LEEK_LEAF=6u;
const CABBAGE_LEAF=7u;
const KERNEL=8u;

const WRAPS=1u;
const CLOSED_START=2u;
const CLOSED_END=4u;
const LIMP=8u;
const TRIMMED=16u;
const CURVED=32u;

// One grid of vertices. `Part` in src/produce/parts.rs explains the fields.
struct Part {
    kind: u32,
    start: u32,
    ring: u32,
    flags: u32,
    rows: u32,
    cols: u32,
    kept_rows: u32,
    kept_cols: u32,
    section: u32,
    instance: u32,
    anchor: u32,
    size_kind: u32,
    tint_kind: u32,
    draw: u32,
    pad: vec2u,
    cell: vec4f,
    a: vec4f,
    b: vec4f,
    c: vec4f,
    d: vec4f,
    wave: vec4f,
    pace: vec4f,
    radius: vec4f,
    section_shape: vec4f,
    flute: vec4f,
    flute_turn: vec4f,
    flute_more: vec4f,
    facing: vec4f,
    colours: array<vec4f, 3>,
    shade: vec4f,
}
@group(0) @binding(1) var<storage, read> parts: array<Part>;

// What the passes find out about the whole piece.
struct State {
    // Rotation from the outline to the resting piece.
    pose: vec4f,
    // The planes of the knife: a normal towards the side that is taken away, and its offset.
    knives: array<vec4f, 2>,
    knife_count: u32,
    // Metres to a centimetre, or 0 to fit the piece to its height.
    given_scale: f32,
    scale: f32,
    // The lowest vertex that this level draws.
    ground: f32,
    // The box around the settled piece.
    low: vec3f,
    high: vec3f,
}
@group(0) @binding(2) var<storage, read_write> state: State;

const CARRIES=0u;
const YIELDS=1u;
const GONE=2u;
struct Vert {
    at: vec3f,
    // Whether it carries the piece, yields to its weight or was cut away.
    role: u32,
    colour: vec3f,
    uv: vec2f,
}
@group(0) @binding(3) var<storage, read_write> verts: array<Vert>;

struct Fate {
    // Whether the knife left some of the part.
    live: atomic<u32>,
    // Its number among the live parts that end under the knife.
    trim: u32,
    // Kept triangles of the live parts up to and with this one.
    end: u32,
    // 1 if its grid winds inwards, so that its triangles must be turned round.
    inward: u32,
}
@group(0) @binding(4) var<storage, read_write> fates: array<Fate>;

// One cross section of a solid.
struct Ring {
    centre: vec3f,
    // Half its width.
    wide: f32,
    side: vec3f,
    // Half its thickness.
    high: f32,
    other: vec3f,
    // Place along the solid.
    t: f32,
}
@group(0) @binding(5) var<storage, read_write> rings: array<Ring>;

// The part that vertex `id` belongs to.
fn part_of(id: u32) -> u32 {
    var low = 0u;
    var high = arrayLength(&parts);
    while high - low > 1u {
        let middle = (low + high) / 2u;
        if parts[middle].start <= id { low = middle; } else { high = middle; }
    }
    return low;
}

// The row (or column) of a full grid of `all` that row `at` of `kept` stands on.
fn sampled(at: vec2u, all: vec2u, kept: vec2u) -> vec2u { return (2u * at * all + kept) / (2u * kept); }

// Whether `p` lies further than `room` behind the knife.
fn beyond(p: vec3f, room: f32) -> bool {
    for (var i = 0u; i < state.knife_count; i++) {
        if dot(state.knives[i].xyz, p) - state.knives[i].w > room { return true; }
    }
    return false;
}

fn turned(q: vec4f, v: vec3f) -> vec3f {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}
// The rotation `b` followed by `a`.
fn joined(a: vec4f, b: vec4f) -> vec4f {
    return vec4f(a.w * b.xyz + b.w * a.xyz + cross(a.xyz, b.xyz), a.w * b.w - dot(a.xyz, b.xyz));
}
fn rotation(axis: vec3f, angle: f32) -> vec4f { return vec4f(axis * sin(angle / 2.0), cos(angle / 2.0)); }

// Normalizes, and leaves a vector without a length as it is.
fn direction(v: vec3f) -> vec3f {
    let l = length(v);
    return v / select(l, 1.0, l == 0.0);
}
