//! procgena_plant_bevy::shaders::fill — sorts copies that are in a GPU buffer into
//! their field's chunks, in the layout `generate.wesl` reads.
//!
//! 1. `count` counts each chunk's copies and finds the ground under them and
//!    how far they reach.
//! 2. `arrange` gives each chunk room for its copies and writes its header.
//! 3. `scatter` writes the copies.
//!
//! `covers::placed::append_clumps` does the same on the CPU for listed copies.

const TAU: f32 = 6.283185307;
/// Twins of `covers::placed::HEADER_WORDS` and `COPY_WORDS`.
const HEADER_WORDS: u32 = 9u;
const COPY_WORDS: u32 = 12u;

/// Mirrors `FillUniform` in `src/render/fill.rs`.
struct Fill {
    /// The field's centre at its base height, in the World.
    origin: vec3f,
    /// The scale of a copy at the plant's full height.
    largest: f32,
    /// The field's X axis in world XZ, and World metres per metre of the field.
    axis: vec2f,
    scale: vec2f,
    /// The specimen's crowns, radius, tufts and tuft size.
    specimen: vec4f,
    /// The first chunk of the grid, and how many it has along X and Z.
    first_chunk: vec2i,
    grid: vec2u,
    chunk_size: f32,
    /// How far the field is turned, in turns.
    turned: f32,
    /// Where the chunks' headers and the copies start in `scene`, in words.
    headers: u32,
    copies: u32,
    /// The copies of `placed` this dispatch sorts, and their seed.
    start: u32,
    count: u32,
    seed: u32,
}

/// One copy. Matches `Placed` in `procgena_biome`'s gather.wesl.
struct Placed {
    axis_x: vec4f,
    axis_y: vec4f,
    axis_z: vec4f,
    cell: vec2i,
    at: vec2i,
    gradient: vec2f,
    radius: f32,
    clearance: i32,
}

/// One chunk while its copies are sorted. The heights and the margin are
/// `ordered`. Mirrors `Bin` in `src/render/fill.rs`.
struct Bin {
    count: atomic<u32>,
    low: atomic<i32>,
    high: atomic<i32>,
    margin: atomic<i32>,
    /// Where the next copy goes, counted in copies.
    next: atomic<u32>,
}

struct Bins {
    /// How many copies have been given room.
    used: atomic<u32>,
    chunks: array<Bin>,
}

@group(0) @binding(0) var<uniform> fill: Fill;
@group(0) @binding(1) var<storage, read> placed: array<Placed>;
@group(0) @binding(2) var<storage, read_write> bins: Bins;
@group(0) @binding(3) var<storage, read_write> scene: array<u32>;

/// The bits of a float as an integer that sorts as the float does.
fn ordered(value: f32) -> i32 {
    let bits = bitcast<i32>(value);
    return bits ^ ((bits >> 31u) & 0x7fffffff);
}

/// The float whose `ordered` integer is `value`.
fn unordered(value: i32) -> f32 {
    return bitcast<f32>(value ^ ((value >> 31u) & 0x7fffffff));
}

/// A direction of the field, in the World.
fn to_world(v: vec3f) -> vec3f {
    let s = v.xz * fill.scale;
    let xz = fill.axis * s.x + vec2f(-fill.axis.y, fill.axis.x) * s.y;
    return vec3f(xz.x, v.y, xz.y);
}

/// A copy's axis along the sloping ground, in the World.
fn along_ground(copy: Placed, axis: vec3f) -> vec3f {
    return to_world(vec3f(axis.x, dot(copy.gradient, axis.xz), axis.z));
}

fn root_of(copy: Placed) -> vec3f {
    return to_world(vec3f(copy.axis_x.w, copy.axis_y.w, copy.axis_z.w)) + fill.origin;
}

/// The chunk of the grid that holds a copy.
fn chunk_of(root: vec3f) -> u32 {
    let chunk = vec2i(floor(root.xz / fill.chunk_size)) - fill.first_chunk;
    // Rounding can put a copy at the edge just outside.
    let inside = vec2u(clamp(chunk, vec2i(0), vec2i(fill.grid) - 1));
    return inside.y * fill.grid.x + inside.x;
}

@compute @workgroup_size(64)
fn count(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= fill.count { return; }
    let copy = placed[fill.start + id.x];
    let root = root_of(copy);
    let chunk = chunk_of(root);

    // Crowns stand at most 1.4 specimen radii from the copy.
    let a = along_ground(copy, copy.axis_x.xyz);
    let b = along_ground(copy, copy.axis_z.xyz);
    let reach = (abs(a) + abs(b)) * (fill.specimen.y * 1.4);
    atomicAdd(&bins.chunks[chunk].count, 1u);
    atomicMin(&bins.chunks[chunk].low, ordered(root.y - reach.y));
    atomicMax(&bins.chunks[chunk].high, ordered(root.y + reach.y));
    atomicMax(&bins.chunks[chunk].margin, ordered(max(reach.x, reach.z)));
}

@compute @workgroup_size(64)
fn arrange(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= fill.grid.x * fill.grid.y { return; }
    let count = atomicLoad(&bins.chunks[id.x].count);
    if count == 0u { return; }
    let first = atomicAdd(&bins.used, count);
    atomicStore(&bins.chunks[id.x].next, first);

    let header = fill.headers + id.x * HEADER_WORDS;
    scene[header + 1u] = bitcast<u32>(fill.specimen.x);
    scene[header + 2u] = bitcast<u32>(fill.specimen.y);
    scene[header + 3u] = bitcast<u32>(fill.specimen.z);
    scene[header + 4u] = bitcast<u32>(fill.specimen.w);
    scene[header + 5u] = bitcast<u32>(unordered(atomicLoad(&bins.chunks[id.x].margin)));
    scene[header + 6u] = bitcast<u32>(unordered(atomicLoad(&bins.chunks[id.x].low)));
    scene[header + 7u] = bitcast<u32>(unordered(atomicLoad(&bins.chunks[id.x].high)));
    scene[header + 8u] = fill.copies + first * COPY_WORDS - (header + 1u);
    scene[header] = 0x80000000u | (count * u32(fill.specimen.x));
}

@compute @workgroup_size(64)
fn scatter(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= fill.count { return; }
    let copy = placed[fill.start + id.x];
    let root = root_of(copy);
    let slot = atomicAdd(&bins.chunks[chunk_of(root)].next, 1u);

    let a = along_ground(copy, copy.axis_x.xyz);
    let b = along_ground(copy, copy.axis_z.xyz);
    let yaw = atan2(copy.axis_z.x, copy.axis_z.z) / TAU - fill.turned;
    let at = fill.copies + slot * COPY_WORDS;
    scene[at] = bitcast<u32>(root.x);
    scene[at + 1u] = bitcast<u32>(root.y);
    scene[at + 2u] = bitcast<u32>(root.z);
    scene[at + 3u] = fill.seed;
    scene[at + 4u] = bitcast<u32>(yaw);
    scene[at + 5u] = bitcast<u32>(length(copy.axis_z.xyz) / fill.largest);
    scene[at + 6u] = bitcast<u32>(a.x);
    scene[at + 7u] = bitcast<u32>(a.y);
    scene[at + 8u] = bitcast<u32>(a.z);
    scene[at + 9u] = bitcast<u32>(b.x);
    scene[at + 10u] = bitcast<u32>(b.y);
    scene[at + 11u] = bitcast<u32>(b.z);
}
