// One invocation owns the entire grid of a p. Its indices and vertices
// have deterministic disjoint ranges, so area-weighted normals, degenerate
// faces and seams need no atomics, even at a shared pole.
import package::surface::{Patch, Point, words, unit, UP, rotate};
import package::garden::cluster;

struct Vertex {
    point: vec3f,
    flutter: f32,
    normal: vec3f,
    unused: f32,
    colour: vec4f,
    uv: vec2f,
    reserved: vec2f,
}

@group(0) @binding(0) var<storage, read> patches: array<Patch>;
@group(0) @binding(2) var<storage, read_write> vertices: array<Vertex>;
@group(0) @binding(3) var<storage, read_write> indices: array<u32>;
@group(0) @binding(4) var<storage, read_write> draw: array<u32>;

fn write_vertex(i: u32, a: Point, flutter: f32, normal: vec3f, uv: vec2f) {
    vertices[i] = Vertex(a.p, flutter, normal, 0.0, vec4f(a.colour, 1), uv, vec2f(0));
}
fn write_face(at: u32, a: u32, b: u32, c: u32) {
    indices[at] = a;
    indices[at + 1u] = b;
    indices[at + 2u] = c;
}
fn face(at: u32, a: u32, b: u32, c: u32) -> u32 {
    let ab = vertices[b].point - vertices[a].point;
    let ac = vertices[c].point - vertices[a].point;
    let n = cross(ab, ac);
    // Skip triangles with no area. Check for overlapping corners directly
    // because GPU rounding can make the area look slightly larger than zero.
    if all(ab == vec3f(0)) || all(ac == vec3f(0)) || all(ab == ac) || dot(n, n) <= 0.0 {
        return at;
    }
    vertices[a].normal += n;
    vertices[b].normal += n;
    vertices[c].normal += n;
    write_face(at, a, b, c);
    return at + 3u;
}

@compute @workgroup_size(64)
fn mesh_fruit(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= patches[0].data { return; }
    let p = patches[id.x + 1u];
    let head = words[p.data - 1u];
    let start = u32(head.x);
    var out = 3u * patches[id.x].end;
    let end = 3u * p.end;

    if p.mode == 6u || (p.mode == 3u && p.sides == 1u) {
        for (var j = 0u; j < p.sides; j++) {
            let k = start + 3u * j;
            let a = cluster(p, vec2u(j, 0));
            var b = cluster(p, vec2u(j, 1));
            var c = cluster(p, vec2u(j, 2));
            if p.mode == 3u {
                b = cluster(p, vec2u(1, 0));
                c = cluster(p, vec2u(0, 1));
            }
            let n = cross(b.p - a.p, c.p - a.p);
            if dot(n, a.n) < 0.0 { let tmp = b; b = c; c = tmp; }
            write_vertex(k, a, head.y, a.n, vec2f(0.5, 0));
            write_vertex(k + 1u, b, head.y, a.n, vec2f(0, 1));
            write_vertex(k + 2u, c, head.y, a.n, vec2f(1, 1));
            if dot(n, n) > 0.0 {
                write_face(out, k, k + 1u, k + 2u);
                out += 3u;
            }
        }
    } else {
        let columns = p.sides + 1u;
        let wrap = !((p.mode == 3u && p.flags == 0u) || (p.mode == 7u && p.sides == 1u));
        for (var row = 0u; row <= p.rows; row++) {
            var flutter = head.y;
            if p.part == 1u && words[0].z > 0.0 {
                flutter = saturate(words[u32(head.z) + 1u + row].w / words[0].z);
            }
            for (var x = 0u; x < columns; x++) {
                let a = cluster(p, vec2u(x, row));
                write_vertex(start + row * columns + x, a, flutter, vec3f(0), a.uv);
            }
        }
        for (var row = 0u; row < p.rows; row++) {
            for (var x = 0u; x < p.sides; x++) {
                let a = start + row * columns + x;
                let c = a + columns;
                out = face(out, a, c, a + 1u);
                out = face(out, a + 1u, c, c + 1u);
            }
        }
        var fallback = UP;
        if p.mode == 3u || p.mode == 4u {
            fallback = rotate(words[p.data + 1u], UP);
        }
        for (var row = 0u; row <= p.rows; row++) {
            let a = start + row * columns;
            var pole = true;
            var sum = vec3f(0);
            for (var x = 0u; x < columns; x++) {
                pole = pole && all(vertices[a + x].point == vertices[a].point);
                sum += vertices[a + x].normal;
            }
            let seam = vertices[a].normal + vertices[a + p.sides].normal;
            for (var x = 0u; x < columns; x++) {
                var n = vertices[a + x].normal;
                if wrap && (x == 0u || x == p.sides) { n = seam; }
                if pole { n = sum; }
                vertices[a + x].normal = select(normalize(n), fallback, dot(n, n) == 0.0);
            }
        }
    }
    while out < end { indices[out] = 0xffffffffu; out += 3u; }
}

@compute @workgroup_size(1)
fn compact() {
    var at = 0u;
    for (var i = 0u; i < draw[0]; i += 3u) {
        if indices[i] == 0xffffffffu { continue; }
        if at < i { write_face(at, indices[i], indices[i + 1u], indices[i + 2u]); }
        at += 3u;
    }
    draw[0] = at;
}
