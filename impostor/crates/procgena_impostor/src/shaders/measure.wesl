// Measures the sphere an impostor is framed by: centred on the middle of
// the mesh's bounds, reaching its farthest live vertex.

import nibe_gpu::bits::float::ordered::decode_ordered_vec3f;
import nibe_gpu::dispatch::linear_invocation_index;
import constants::{LINE, NONE};

// Where things are in the bound buffers, in words.
struct Layout {
    // Words from one vertex to the next, and from a vertex's start to its
    // position (three `f32`).
    stride: u32, position: u32,
    // Whole vertices the vertex buffer holds.
    stored: u32,
    // The word of the live vertex count, or NONE to read every stored
    // vertex.
    live: u32,
    // The first of the bounds' six ordered keys: the negated minimum, then
    // the maximum.
    bounds: u32,
}

// The radius is the bit pattern of a non-negative f32, whose order as a
// u32 is the order of the values. Any NaN orders above every number, and
// infinity above every finite number.
struct Sphere { centre: vec3f, radius: atomic<u32> }

@group(0) @binding(0) var<uniform> words: Layout;
@group(0) @binding(1) var<storage, read> vertices: array<u32>;
@group(0) @binding(2) var<storage, read> bounds: array<u32>;
@group(0) @binding(3) var<storage, read> live: array<u32>;
// Cleared to zero before the pass.
@group(0) @binding(4) var<storage, read_write> sphere: Sphere;

@compute @workgroup_size(LINE)
fn measure(
    @builtin(workgroup_id) group: vec3u,
    @builtin(num_workgroups) groups: vec3u,
    @builtin(local_invocation_index) lane: u32,
) {
    let i = linear_invocation_index(group, groups, lane, LINE);
    let b = words.bounds;
    let negated_lowest = decode_ordered_vec3f(vec3u(bounds[b], bounds[b + 1u], bounds[b + 2u]));
    let highest = decode_ordered_vec3f(vec3u(bounds[b + 3u], bounds[b + 4u], bounds[b + 5u]));
    let centre = .5 * (highest - negated_lowest);
    if i == 0u {sphere.centre = centre;}

    var count = words.stored;
    if words.live != NONE {count = min(count, live[words.live]);}
    if i >= count {return;}
    let w = i * words.stride + words.position;
    let position = bitcast<vec3f>(vec3u(vertices[w], vertices[w + 1u], vertices[w + 2u]));
    atomicMax(&sphere.radius, bitcast<u32>(distance(position, centre)));
}
