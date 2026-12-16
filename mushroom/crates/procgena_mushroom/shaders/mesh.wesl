import package::surface::{Patch, words};
import package::mushroom::sample_surface;
struct Vertex {
    position: vec3f,
    zone: f32,
    normal: vec3f,
    u: f32,
    tangent: vec4f,
    color: vec3f,
    v: f32,
}
@group(0) @binding(0) var<storage, read> patches: array<Patch>;
@group(0) @binding(2) var<storage, read_write> vertices: array<Vertex>;
@group(0) @binding(3) var<storage, read_write> indices: array<u32>;

fn face(first: u32, a: u32, b: u32, c: u32, flip: bool) {
    indices[first] = a;
    indices[first + 1u] = select(b, c, flip);
    indices[first + 2u] = select(c, b, flip);
}

@compute @workgroup_size(64)
fn mesh_mushroom(@builtin(global_invocation_id) id: vec3u) {
    let index = id.x;
    if index >= u32(words[0].w) { return; }
    var low = 1u;
    var high = patches[0].data;
    while low < high {
        let mid = (low + high + 1u) / 2u;
        if (patches[mid].flags >> 5u) > index { high = mid - 1u; } else { low = mid; }
    }
    let p = patches[low];
    let width = p.sides + 1u;
    let i = index - (p.flags >> 5u);
    let xy = vec2u(i % width, i / width);
    let s = sample_surface(p, xy);
    let a = s.point;
    vertices[index] = Vertex(a.p, f32(s.zone), a.n, a.uv.x, s.tangent, a.colour, a.uv.y);
    if xy.x == p.sides || xy.y == p.rows { return; }
    let flip = (p.flags & 4u) != 0u;
    let start = p.flags & 1u;
    let first = xy.y == 0u && start == 1u;
    let last = xy.y + 1u == p.rows && (p.flags & 2u) != 0u;
    let before = xy.y * 2u - select(start, 0u, xy.y == 0u);
    var at = 3u * (patches[low - 1u].end + before * p.sides + xy.x * (2u - u32(first) - u32(last)));
    if !first {
        face(at, index, index + width, index + 1u, flip);
        at += 3u;
    }
    if !last { face(at, index + width, index + width + 1u, index + 1u, flip); }
}
