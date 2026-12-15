import package::surface::{Vertex, Info};
import pecania::geometry::triangle::triangle_normal;
public import workgroup::context::WORKGROUP_SIZE;

struct Hit { normal: vec3f, height: f32, face: u32, revision: u32 }
@group(0) @binding(0) var<storage,read> vertices: array<Vertex>;
@group(0) @binding(1) var<storage,read> indices: array<u32>;
@group(0) @binding(2) var<storage,read> info: Info;
@group(0) @binding(3) var<storage,read> points: array<vec2f>;
@group(0) @binding(4) var<storage,read_write> hits: array<Hit>;

fn cross2(a: vec2f, b: vec2f) -> f32 { return a.x*b.y - a.y*b.x; }

// Compute both incident faces' determinants with identical operands.
// The two orientations only differ in the final sign.
fn edge(i: u32, j: u32, p: vec2f) -> f32 {
    let a = vertices[min(i,j)].position.xz;
    let b = vertices[max(i,j)].position.xz;
    let value = cross2(p-a,b-a);
    return select(-value, value, i < j);
}

// Input is in the chunk's local metre frame. Stable face order resolves
// points on common edges. A miss carries revision zero.
@compute @workgroup_size(WORKGROUP_SIZE)
fn query(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&points) { return; }
    let p = points[id.x];
    var hit: Hit;
    for (var f = 0u; f < info.committed.faces; f++) {
        let i = indices[3u*f];
        let j = indices[3u*f+1u];
        let k = indices[3u*f+2u];
        let u = edge(j,k,p);
        let v = edge(k,i,p);
        let w = edge(i,j,p);
        if min(u,min(v,w)) >= 0. {
            let a = vertices[i].position;
            let b = vertices[j].position;
            let c = vertices[k].position;
            let h = a.y + (v*(b.y-a.y) + w*(c.y-a.y))/(u+v+w);
            hit = Hit(triangle_normal(a,b,c),h,f,info.committed.revision);
            break;
        }
    }
    hits[id.x] = hit;
}
