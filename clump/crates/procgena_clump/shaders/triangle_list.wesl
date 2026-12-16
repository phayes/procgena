// Stable filtering of a resident non-indexed triangle list. A block scan
// retains the original primitive order, including through material seams.
@group(0) @binding(0) var<storage, read> source: array<u32>;
@group(0) @binding(1) var<storage, read> draw: array<u32>;
@group(0) @binding(2) var<storage, read> rules: array<vec4u>;
@group(0) @binding(3) var<storage, read_write> slots: array<u32>;
@group(0) @binding(4) var<storage, read_write> blocks: array<u32>;
@group(0) @binding(5) var<storage, read_write> args: array<u32>;
@group(0) @binding(6) var<storage, read_write> vertices: array<u32>;
@group(0) @binding(7) var<storage, read_write> indices: array<u32>;
const INVALID = 0xffffffffu;
var<workgroup> scan: array<u32, 64>;

fn selected(t: u32) -> bool {
    if t >= draw[0] / 3u || t >= arrayLength(&slots) { return false; }
    let layout_info = rules[0];
    let vertex = (draw[2] + t * 3u) * layout_info.x;
    let part = source[vertex + rules[1].x];
    let material = source[vertex + rules[1].y];
    for (var i = 2u; i < arrayLength(&rules); i++) {
        let ids = rules[i];
        if (ids.z == 0u || ids.x == part) && (ids.w == 0u || ids.y == material) { return true; }
    }
    return false;
}

@compute @workgroup_size(64)
fn select_triangles(@builtin(global_invocation_id) id: vec3u, @builtin(local_invocation_index) lane: u32) {
    let keep = selected(id.x);
    scan[lane] = u32(keep);
    workgroupBarrier();
    for (var offset = 1u; offset < 64u; offset *= 2u) {
        var delta = 0u;
        if lane >= offset { delta = scan[lane - offset]; }
        workgroupBarrier();
        scan[lane] += delta;
        workgroupBarrier();
    }
    if id.x < arrayLength(&slots) { slots[id.x] = select(INVALID, scan[lane] - 1u, keep); }
    if lane == 63u { blocks[id.x / 64u] = scan[63]; }
}

@compute @workgroup_size(1)
fn prefix() {
    var n = 0u;
    for (var i = 0u; i < arrayLength(&blocks); i++) {
        let count = blocks[i];
        blocks[i] = n;
        n += count;
    }
    let capacity = arrayLength(&source) / rules[0].x;
    let valid = draw[0] % 3u == 0u && draw[0] / 3u <= arrayLength(&slots)
        && draw[2] <= capacity && draw[0] <= capacity - draw[2];
    args[0] = select(INVALID, 3u * n, valid);
    args[1] = 1u;
    args[2] = 0u;
    args[3] = 0u;
    args[4] = 0u;
}

@compute @workgroup_size(64)
fn copy_triangles(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&slots) || slots[id.x] == INVALID { return; }
    let destination = 3u * (blocks[id.x / 64u] + slots[id.x]);
    let format = rules[0];
    for (var i = 0u; i < 3u; i++) {
        let src = (draw[2] + id.x * 3u + i) * format.x;
        let v = destination + i;
        indices[v] = v;
        for (var d = 0u; d < 3u; d++) {
            vertices[v * 6u + d] = source[src + format.y + d];
            vertices[v * 6u + d + 3u] = source[src + format.z + d];
        }
    }
}
