// Measure the sphere an impostor bake is framed by: centred on the middle
// of the mesh's bounds, reaching its farthest drawn vertex.
import nibe_gpu::bits::float::ordered::decode_ordered_vec3f;
import package::packed::{Packed, live_triangle};
import constants::{LIVE_COUNT, WORKGROUP};

// The radius is the bit pattern of a non-negative f32, whose order as a
// u32 is the order of the values.
struct Sphere { centre: vec3f, radius: atomic<u32> }
@group(0) @binding(0) var<storage, read> vertices: array<Packed>;
// Six ordered extrema (`-min`, then `max`), then two placement values.
@group(0) @binding(1) var<storage, read> bounds: array<u32>;
// One draw for each surface, then the live vertex count.
@group(0) @binding(2) var<storage, read> args: array<u32>;
@group(0) @binding(3) var<storage, read_write> sphere: Sphere;

@compute @workgroup_size(WORKGROUP)
fn measure(@builtin(global_invocation_id) id: vec3u) {
    // The first three keys hold the negated minimum, so the centre is half
    // of `highest - (-lowest)`.
    let negated_lowest = decode_ordered_vec3f(vec3u(bounds[0], bounds[1], bounds[2]));
    let highest = decode_ordered_vec3f(vec3u(bounds[3], bounds[4], bounds[5]));
    let centre = 0.5 * (highest - negated_lowest);
    if id.x == 0u {sphere.centre = centre;}
    // One triangle per invocation, read as the split pass reads them.
    let first = id.x * 3u;
    if !live_triangle(first, args[LIVE_COUNT], arrayLength(&vertices)) {return;}
    var far = 0.;
    for (var i = 0u; i < 3u; i++) {
        far = max(far, distance(vertices[first + i].pos_nx.xyz, centre));
    }
    atomicMax(&sphere.radius, bitcast<u32>(far));
}
