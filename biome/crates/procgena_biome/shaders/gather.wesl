// Brings a layer's copies together from all its tiles, in one buffer with the
// copies of each entry and variant next to each other. `count` sizes the
// groups, and `scatter` fills them in no particular order.
import package::copies::{Copy, GIVES_WAY};

struct Tile {
    // The tile's origin from the anchor, in 1/256 m.
    offset: vec2i,
    // The anchor from the centre of the area, in metres.
    shift: vec2f,
    // How many copies the tile holds, for `scatter`.
    copies: u32,
    // How many groups the layer has.
    groups: u32,
    pad: vec2u,
}

// Matches `Placed` in gather.rs.
struct Placed {
    // The columns of its transform, and its position from the centre of the
    // area in their last numbers.
    axis_x: vec4f,
    axis_y: vec4f,
    axis_z: vec4f,
    cell: vec2i,
    // Its spot from the anchor, in 1/256 m.
    at: vec2i,
    gradient: vec2f,
    radius: f32,
    clearance: i32,
}

@group(0) @binding(0) var<uniform> tile: Tile;
// The first group of each entry that can grow.
@group(0) @binding(1) var<storage, read> firsts: array<u32>;
// The tile's candidates, copies and passes done.
@group(0) @binding(2) var<storage, read_write> counts: array<u32>;
@group(0) @binding(3) var<storage, read> copies: array<Copy>;
// The number of copies in each group, then of records that are missing. While
// scattering, where the next copy of each group goes.
@group(0) @binding(4) var<storage, read_write> groups: array<atomic<u32>>;
@group(0) @binding(5) var<storage, read_write> placed: array<Placed>;

fn stays(copy: Copy) -> bool {
    return copy.owned != 0u && (copy.link & GIVES_WAY) == 0u;
}

@compute @workgroup_size(64)
fn count(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i == 0u { counts[2] += 1u; }
    if i >= counts[1] || i >= arrayLength(&copies) { return; }
    let copy = copies[i];
    if copy.species == 0u {
        atomicAdd(&groups[tile.groups], 1u);
    } else if stays(copy) {
        atomicAdd(&groups[firsts[copy.species - 1u] + copy.variant], 1u);
    }
}

@compute @workgroup_size(64)
fn scatter(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= tile.copies { return; }
    let copy = copies[id.x];
    if !stays(copy) { return; }
    let slot = atomicAdd(&groups[firsts[copy.species - 1u] + copy.variant], 1u);
    let at = copy.at + tile.offset;
    // The area is small enough that every spot is exact here.
    let spot = vec2f(at) / 256. + tile.shift;
    placed[slot] = Placed(
        vec4f(copy.axis_x.xyz, spot.x),
        copy.axis_y,
        vec4f(copy.axis_z.xyz, spot.y),
        copy.cell, at, copy.gradient, copy.radius, copy.clearance);
}
