// Studio vertices are consecutive triangles. Convert the vertex attributes
// to Bevy's order, add a tangent frame and split the indirect index lists.
import package::packed::{Packed, live_triangle};
import constants::{DRAW_WORDS, LIVE_COUNT, WORKGROUP};

struct Vertex {
    position: vec3f, part: u32,
    normal: vec3f, instance: u32,
    colour: vec3f, material: u32,
    uv: vec2f, padding: vec2u,
}
@group(0) @binding(0) var<storage, read> source: array<Vertex>;
@group(0) @binding(1) var<storage, read_write> packed: array<Packed>;
@group(0) @binding(2) var<storage, read_write> indices: array<u32>;
// One draw for each surface, then the live source vertex count.
@group(0) @binding(3) var<storage, read_write> args: array<atomic<u32>>;

// The material of the wood where a stem is cut.
const CUT_WOOD = 3u;

@compute @workgroup_size(WORKGROUP)
fn split(@builtin(global_invocation_id) id: vec3u) {
    let first = id.x * 3u;
    if !live_triangle(first, atomicLoad(&args[LIVE_COUNT]), arrayLength(&source)) {return;}
    let a = source[first];
    let b = source[first+1u];
    let c = source[first+2u];
    let ab = b.position - a.position;
    let ac = c.position - a.position;
    let du = b.uv - a.uv;
    let dv = c.uv - a.uv;
    let orientation = select(1., -1., du.x * dv.y < du.y * dv.x);
    let tangent = (ab * dv.y - ac * du.y) * orientation;
    let bitangent = (ac * du.x - ab * dv.x) * orientation;
    // Bark, leaves or cut ends: `SURFACES` in `shader_constants.rs`.
    let layer = select(select(0u, 2u, a.material == CUT_WOOD), 1u, a.part == 2u);
    let start = atomicAdd(&args[layer * DRAW_WORDS], 3u) + layer * arrayLength(&source);
    for (var i = 0u; i < 3u; i++) {
        let v = source[first+i];
        let n = v.normal;
        var t = tangent - dot(tangent,n)*n;
        if dot(t,t) < 1e-15 {
            t = cross(n, select(vec3f(0.,1.,0.),vec3f(1.,0.,0.),abs(n.y)>.95));
        }
        let w = select(1.,-1.,dot(cross(n,t),bitangent)<0.);
        packed[first+i] = Packed(vec4f(v.position,n.x),vec4f(n.yz,v.uv),
            vec4f(normalize(t),w),vec4f(v.colour,1.));
        indices[start+i] = first+i;
    }
}
