// Measure the sphere an impostor bake is framed by: centred on the middle
// of the mesh's bounds, reaching its farthest drawn vertex.
struct Packed {
    pos_nx: vec4f, nyz_uv: vec4f, tangent: vec4f, colour: vec4f,
}
// The radius is the bit pattern of a non-negative f32, whose order as a
// u32 is the order of the values.
struct Sphere { centre: vec3f, radius: atomic<u32> }
@group(0) @binding(0) var<storage, read> vertices: array<Packed>;
// Six ordered extrema (`-min`, then `max`), then two placement values.
@group(0) @binding(1) var<storage, read> bounds: array<u32>;
// Two indexed draws, then the live vertex count at word 10.
@group(0) @binding(2) var<storage, read> args: array<u32>;
@group(0) @binding(3) var<storage, read_write> sphere: Sphere;

// The inverse of the ordered encoding the generator writes, as decoded by
// `GpuMesh::measure` in procgena_gpu.
fn decode(key: u32) -> f32 {
    return bitcast<f32>(select(key ^ 0x80000000u, ~key, (key & 0x80000000u) == 0u));
}

@compute @workgroup_size(64)
fn measure(@builtin(global_invocation_id) id: vec3u) {
    var centre: vec3f;
    for (var d = 0u; d < 3u; d++) {
        centre[d] = 0.5 * (decode(bounds[d + 3u]) - decode(bounds[d]));
    }
    if id.x == 0u {sphere.centre = centre;}
    // One triangle per invocation, as `split.wgsl` reads them.
    let first = id.x * 3u;
    if first + 2u >= min(args[10], arrayLength(&vertices)) {return;}
    var far = 0.;
    for (var i = 0u; i < 3u; i++) {
        far = max(far, distance(vertices[first + i].pos_nx.xyz, centre));
    }
    atomicMax(&sphere.radius, bitcast<u32>(far));
}
