import package::plant::blade;
import package::ground::{log_surface, ribbon};
import package::mushroom::mushroom;
public import workgroup::context::WORKGROUP_SIZE;
import workgroup::context::WorkgroupContext;
import nibe_gpu::bits::float::ordered::encode_ordered_vec3f;
import pecania::geometry::triangle::triangle_normal;
import package::surface::{Patch, Point};
import package::trees::{wood, card};
import package::garden::cluster;

struct Vertex {
    position: vec3f,
    part: u32,
    normal: vec3f,
    instance: u32,
    colour: vec3f,
    material: u32,
    uv: vec2f,
    padding: vec2u,
}
@group(0) @binding(0)
var<storage, read> patches: array<Patch>;
@group(0) @binding(2)
var<storage, read_write> vertices: array<Vertex>;
struct Bounds {
    extrema: array<atomic<u32>, 6>,
    embed_depth: f32,
    embed_scale: f32,
}
@group(0) @binding(3)
var<storage, read_write> bounds: Bounds;
fn corner(p: Patch, t: u32, j: u32) -> Point {
    if p.mode == 1u {
        let col = select(0u, t + j, j != 0u);
        return wood(p, vec2u(col, 0));
    }
    if p.mode == 2u {
        return card(p.data, array<u32, 6>(0u, 1u, 2u, 0u, 2u, 3u)[t % 2u * 3u + j], t >= 2u);
    }
    if p.mode == 6u {
        return cluster(p, vec2u(t, j));
    }
    // A fan emits one triangle per side, the other rows emit two.
    var full = t;
    if (p.flags & 1u) != 0u {
        full = select(t + p.sides, 2u * t + 1u, t < p.sides);
    }
    let last = 2u * p.sides * (p.rows - 1u);
    if (p.flags & 2u) != 0u && full >= last {
        full = last + 2u * (full - last);
    }
    let cell = full / 2u;
    let base = vec2u(cell % p.sides, cell / p.sides);
    let i = (full % 2u) * 3u + j;
    let delta = array<vec2u, 6>(
            vec2u(0, 0),
            vec2u(0, 1),
            vec2u(1, 0),
            vec2u(1, 0),
            vec2u(0, 1),
            vec2u(1, 1),
        );
    let xy = base + delta[select(i, 3u + (i + 1u) % 3u, (p.flags & 16u) != 0u && i >= 3u)];
    if p.mode == 8u {
        return mushroom(p, xy);
    }
    if p.mode == 10u {
        return blade(p, xy);
    }
    if p.mode == 11u {
        return ribbon(p, xy);
    }
    if p.mode == 9u {
        return log_surface(p, xy);
    }
    if p.mode == 0u {
        return wood(p, xy);
    }
    return cluster(p, xy);
}

fn vertex(p: Patch, a: Point, n: vec3f) -> Vertex {
    let flat = (p.flags & 8u) != 0u || dot(a.n, a.n) < 0.001;
    return Vertex(
            a.p,
            p.part,
            select(a.n, n, flat),
            p.instance,
            a.colour,
            a.material,
            a.uv,
            vec2u(0),
        );
}

@compute @workgroup_size(WORKGROUP_SIZE)
fn generate(ctx: WorkgroupContext, @builtin(workgroup_id) group: vec3u) {
    let tri = group.x * WORKGROUP_SIZE + ctx.index;
    if tri >= arrayLength(&vertices) / 3u {
        return;
    }
    var low = 0u;
    var high = arrayLength(&patches) - 1u;
    while low < high {
        let mid = (low + high) / 2u;
        if patches[mid].end > tri {
            high = mid;
        } else {
            low = mid + 1u;
        }
    }
    let p = patches[low];
    var t = tri;
    if low > 0u {
        t -= patches[low - 1u].end;
    }
    let flip = (p.flags & 4u) != 0u;
    let a = corner(p, t, 0u);
    let b = corner(p, t, select(1u, 2u, flip));
    let c = corner(p, t, select(2u, 1u, flip));
    let n = triangle_normal(a.p, b.p, c.p);
    vertices[3u * tri] = vertex(p, a, n);
    vertices[3u * tri + 1u] = vertex(p, b, n);
    vertices[3u * tri + 2u] = vertex(p, c, n);
    let lo = encode_ordered_vec3f(-min(a.p, min(b.p, c.p)));
    let hi = encode_ordered_vec3f(max(a.p, max(b.p, c.p)));
    for(var d = 0u; d < 3u; d++) {
        atomicMax(&bounds.extrema[d], lo[d]);
        atomicMax(&bounds.extrema[d + 3u], hi[d]);
    }
}

// Expand the native indexed compute output for the shared preview / export
// vertex format. The native draw count stays on the GPU.
@group(0) @binding(4)
var<storage, read> rock: array<f32>;
@group(0) @binding(5)
var<storage, read> indices: array<u32>;
@group(0) @binding(6)
var<storage, read> args: array<u32>;
@group(0) @binding(7)
var<uniform> tint: vec4f;

@compute @workgroup_size(WORKGROUP_SIZE)
fn expand(ctx: WorkgroupContext, @builtin(workgroup_id) group: vec3u) {
    let i = group.x * WORKGROUP_SIZE + ctx.index;
    if i >= args[0] {
        return;
    }
    let j = indices[i] * 6u;
    let pos = vec3f(rock[j], rock[j + 1u], rock[j + 2u]) * bounds.embed_scale;
    let n = vec3f(rock[j + 3u], rock[j + 4u], rock[j + 5u]);
    var uv = pos.xz;
    if abs(n.x) > max(abs(n.y), abs(n.z)) {
        uv = pos.zy;
    }
    if abs(n.z) > max(abs(n.x), abs(n.y)) {
        uv = pos.xy;
    }
    vertices[i] = Vertex(pos, 1u, n, 0u, tint.xyz, 8u, uv / max(0.001, tint.w), vec2u(0));
    let lo = encode_ordered_vec3f(-pos);
    let hi = encode_ordered_vec3f(pos);
    for(var d = 0u; d < 3u; d++) {
        atomicMax(&bounds.extrema[d], lo[d]);
        atomicMax(&bounds.extrema[d + 3u], hi[d]);
    }
}
