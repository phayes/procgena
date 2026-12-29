// Smooth normals of a settled fruit or vegetable, then its triangles in metres. Coarser levels
// take some of the rows and columns of the full mesh, so pose and size never change between
// levels. After ProcThreeTree 2.31.0, nature/brush.js and lod.js. See fruit/LICENSE-TreeGen.
import nibe_gpu::bits::float::ordered::encode_ordered_vec3f;
import package::produce_cut_shape::pierced;
import package::produce_parts::{parts, state, verts, fates, part_of, direction, Part, DISC, WRAPS,
    CLOSED_START, CLOSED_END};

@group(0) @binding(6) var<storage, read_write> smooth_: array<vec4f>;
@group(0) @binding(7) var<storage, read_write> welded: array<vec4f>;

// The normal of the triangles around each vertex, weighted by their area.
@compute @workgroup_size(64)
fn normals(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&verts) { return; }
    let p = parts[part_of(id.x)];
    let wide = p.cols + 1u;
    let k = id.x - p.start;
    let row = k / wide;
    let col = k % wide;

    // Each cell is split from its first corner to the opposite one.
    var n = vec3f(0.0);
    for (var y = 0u; y < 2u; y++) {
        for (var x = 0u; x < 2u; x++) {
            if row + y < 1u || row + y > p.rows || col + x < 1u || col + x > p.cols { continue; }
            let a = id.x + y * wide + x - wide - 1u;
            let first = verts[a].at;
            let across = verts[a + wide + 1u].at - first;
            if !(y == 0u && x == 1u) {
                n += cross(verts[a + 1u].at - first, across);
            }
            if !(y == 1u && x == 0u) {
                n += cross(across, verts[a + wide].at - first);
            }
        }
    }
    smooth_[id.x] = vec4f(direction(n), 0.0);
}

// The normal in a row of a part, the same on both sides of its seam.
fn seamless(p: Part, row: u32, col: u32) -> vec3f {
    let first = p.start + row * (p.cols + 1u);
    if (p.flags & WRAPS) != 0u && (col == 0u || col == p.cols) {
        return direction(smooth_[first].xyz + smooth_[first + p.cols].xyz);
    }
    return smooth_[first + col].xyz;
}

// Where the knife pressed a leaf flat, triangles have no area and no normal. They point up.
fn usable(n: vec3f) -> vec4f {
    return vec4f(select(n, vec3f(0.0, 1.0, 0.0), dot(n, n) < 0.5), 0.0);
}

// Joins the normals along seams, and those of the ring that closes an end in one point.
@compute @workgroup_size(64)
fn weld(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&verts) { return; }
    let p = parts[part_of(id.x)];
    let k = id.x - p.start;
    let row = k / (p.cols + 1u);
    let col = k % (p.cols + 1u);
    let start = row == 0u && (p.flags & CLOSED_START) != 0u;
    let end = row == p.rows && (p.flags & CLOSED_END) != 0u;
    if !(start || end) || (p.kind == DISC && pierced()) {
        welded[id.x] = usable(seamless(p, row, col));
        return;
    }
    var n = vec3f(0.0);
    for (var i = 0u; i <= p.cols; i++) { n += seamless(p, row, i); }
    welded[id.x] = usable(direction(n));
}

// As in generate.wesl.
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
struct Bounds {
    extrema: array<atomic<u32>, 6>,
    embed_depth: f32,
    embed_scale: f32,
}
@group(0) @binding(8) var<storage, read_write> vertices: array<Vertex>;
@group(0) @binding(9) var<storage, read_write> bounds: Bounds;

@compute @workgroup_size(64)
fn emit(@builtin(global_invocation_id) id: vec3u) {
    let last = arrayLength(&parts) - 1u;
    if id.x >= fates[last].end { return; }

    // The part of this triangle.
    var low = 0u;
    var high = last;
    while low < high {
        let middle = (low + high) / 2u;
        if fates[middle].end > id.x { high = middle; } else { low = middle + 1u; }
    }
    let p = parts[low];
    var t = id.x;
    if low > 0u { t -= fates[low - 1u].end; }

    // Its corners, on the rows and columns that this level keeps.
    let cell = vec2u(t / 2u % p.kept_cols, t / 2u / p.kept_cols);
    let corners = array<vec2u, 6>(vec2u(0, 0), vec2u(1, 0), vec2u(1, 1), vec2u(0, 0), vec2u(1, 1), vec2u(0, 1));
    let origin = vec3f((state.low.x + state.high.x) / 2.0, state.low.y, (state.low.z + state.high.z) / 2.0);
    let inward = fates[low].inward != 0u;
    for (var i = 0u; i < 3u; i++) {
        let corner = select(i, 2u - i, inward);
        let at = vec2f(cell + corners[t % 2u * 3u + corner]);
        let full = vec2u(floor(at * vec2f(vec2u(p.cols, p.rows)) / vec2f(vec2u(p.kept_cols, p.kept_rows)) + 0.5));
        let k = p.start + full.y * (p.cols + 1u) + full.x;
        let v = verts[k];
        let position = (v.at - origin) * state.scale;
        let normal = welded[k].xyz * select(1.0, -1.0, inward);
        vertices[3u * id.x + i] = Vertex(position, p.section, normal, p.instance, v.colour, 2u, v.uv, vec2u(0));

        let least = encode_ordered_vec3f(-position);
        let most = encode_ordered_vec3f(position);
        for (var d = 0u; d < 3u; d++) {
            atomicMax(&bounds.extrema[d], least[d]);
            atomicMax(&bounds.extrema[d + 3u], most[d]);
        }
    }
}
