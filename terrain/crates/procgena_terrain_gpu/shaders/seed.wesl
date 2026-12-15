import package::tile::{Sample, Tile, State, PROBES, offset, centimetres, tolerance, RUN, BAD_INPUT, BAD_TOPOLOGY};
import pecania::workgroup::height::{height_error_grid, height_error_over};
import pecania::workgroup::layout::{MESH_MAGIC, MESH_LAYOUT_VERSION, HEADER_WORDS, DESC_WORDS, flip_claim_words, flip_edit_words};
import pecania::workgroup::build::{BuildState, BuildReport, BUILD_OK, build_mesh};
import pecania::workgroup::validate::{ValidationReport, ValidationState, VALIDATION_OK, validate_mesh};
import pecania::workgroup::dirty::{dirty_faces, dirty_face_words, dirty_reset, mark_face};
import workgroup::context::WorkgroupContext;
public import workgroup::context::WORKGROUP_SIZE;

struct Edge {
    first: u32,
    stride: u32,
    step: u32,
}
@group(0) @binding(0) var<storage, read> heights: array<vec2f>;
@group(0) @binding(1) var<storage, read> edges: array<Edge>;
@group(0) @binding(2) var<storage, read_write> keep: array<u32>;
@group(0) @binding(3) var<storage, read> tiles: array<Tile>;
@group(0) @binding(4) var<storage, read_write> samples: array<Sample>;
@group(0) @binding(5) var<storage, read_write> vertices: array<Sample>;
@group(0) @binding(6) var<storage, read_write> counts: array<vec2u>;
@group(0) @binding(7) var<storage, read_write> fan: array<u32>;
@group(0) @binding(8) var<storage, read_write> mesh: array<u32>;
@group(0) @binding(9) var<storage, read_write> claims: array<atomic<u32>>;
@group(0) @binding(10) var<storage, read_write> edits: array<u32>;
@group(0) @binding(11) var<storage, read> input_fan: array<u32>;
@group(0) @binding(12) var<storage, read_write> report: array<BuildReport>;
@group(0) @binding(13) var<storage, read_write> check: array<ValidationReport>;
@group(0) @binding(14) var<storage, read_write> state: array<State>;
@group(0) @binding(15) var<storage, read_write> dirty: array<atomic<u32>>;

// Each invocation owns a disjoint 16-cell span in increasing world order.
// The fixed anchors also bound the covering radius of the interior TIN.
@compute @workgroup_size(WORKGROUP_SIZE)
fn contracts(@builtin(global_invocation_id) id: vec3u) {
    let edge = id.x / 4u;
    if edge >= arrayLength(&edges) { return; }
    let e = edges[edge];
    let start = (id.x % 4u) * 16u;
    let first = e.first + start * e.stride;
    var flags = 1u;
    for (var a = 0u; a < 16u; ) {
        var b = a + 1u;
        while b < 16u && (flags & (1u << b)) == 0u { b++; }
        let h0 = heights[first + a*e.stride].x;
        let h1 = heights[first + b*e.stride].x;
        // Use the same rational predicate as the incident faces. The
        // synthetic third point has zero barycentric weight on this edge.
        let left = vec3i(i32(a),0,centimetres(h0));
        let right = vec3i(i32(b),0,centimetres(h1));
        var worst = -1.;
        var split = 0u;
        for (var i = a + 1u; i < b; i++) {
            let h = heights[first + i*e.stride].x;
            let delta = abs((h - h0) - (h1 - h0) * (f32(i-a) / f32(b-a)));
            let error = height_error_grid(left,right,left+vec3i(0,1,0),vec3i(i32(i),0,centimetres(h)));
            if (height_error_over(error,tolerance(e.step)) || delta > .5*f32(e.step)) && delta > worst {
                worst = delta;
                split = i;
            }
        }
        if split == 0u { a = b; } else { flags |= 1u << split; }
    }
    keep[id.x] = flags;
}

@compute @workgroup_size(WORKGROUP_SIZE)
fn gather(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&samples) { return; }
    let tile = tiles[id.x / PROBES];
    let i = id.x % PROBES;
    let p = vec2u(i % 65u, i / 65u);
    let h = heights[tile.origin + p.x + p.y*tile.stride].x;
    samples[id.x] = Sample(vec3i(vec2i(p), centimetres(h)), h);
}

// One Pecania arena. Each group owns a descriptor, relation rows,
// scratch and attributes. Only slot zero writes the shared header.
@compute @workgroup_size(1)
fn seed_fan(@builtin(workgroup_id) id: vec3u) {
    let m = id.x;
    let tile = tiles[m];
    let slots = arrayLength(&tiles);
    let nv = arrayLength(&vertices) / slots;
    let ne = 3u * nv;
    let nf = 2u * nv;
    let ev = HEADER_WORDS + DESC_WORDS*slots + m*(4u*ne + 3u*nf + nv);
    let fe = ev + 2u*ne;
    let ef = fe + 3u*nf;
    let ve = ef + 2u*ne;
    if m == 0u {
        let header = array<u32, 8>(MESH_MAGIC, MESH_LAYOUT_VERSION, arrayLength(&mesh),
            slots, HEADER_WORDS, DESC_WORDS, 0u, 0u);
        for (var i = 0u; i < HEADER_WORDS; i++) { mesh[i] = header[i]; }
    }
    let desc = array<u32, 16>(
        ev, fe, ef, 0u, 0u, 0u, nv, ne, nf, m*nv, m*ne, m*nf, 0u,
        m*flip_claim_words(nv), m*flip_edit_words(ne), ve,
    );
    for (var i = 0u; i < DESC_WORDS; i++) { mesh[HEADER_WORDS + m*DESC_WORDS + i] = desc[i]; }
    var n = 0u;
    for (var side = 0u; side < 4u; side++) {
        for (var k = 0u; k < 64u; k++) {
            let t = select(k, 64u-k, side >= 2u);
            if k != 0u && (keep[tile.edges[side]*4u + t/16u] & (1u << (t%16u))) == 0u { continue; }
            var p = vec2i(i32(t), 0);
            if side == 1u { p = vec2i(64, i32(t)); }
            if side == 2u { p = vec2i(i32(t), 64); }
            if side == 3u { p = vec2i(0, i32(t)); }
            vertices[m*nv + n] = samples[m*PROBES + offset(p)];
            n++;
        }
    }
    vertices[m*nv + n] = samples[m*PROBES + offset(vec2i(32))];
    for (var i = 0u; i < n; i++) {
        fan[3u*(m*nf+i)] = i;
        fan[3u*(m*nf+i) + 1u] = (i+1u) % n;
        fan[3u*(m*nf+i) + 2u] = n;
    }
    counts[m] = vec2u(n+1u, n);
    state[m] = State(RUN, tolerance(tile.step), nf, 0u);
}

var<workgroup> builder: BuildState;
var<workgroup> validator: ValidationState;

@compute @workgroup_size(WORKGROUP_SIZE)
fn build(ctx: WorkgroupContext, @builtin(workgroup_id) id: vec3u) {
    let m = id.x;
    let r = build_mesh(&mesh, m, &input_fan, counts[m], &claims, &edits, &builder, ctx);
    if ctx.index == 0u { report[m] = r; }
}

@compute @workgroup_size(WORKGROUP_SIZE)
fn validate(ctx: WorkgroupContext, @builtin(workgroup_id) id: vec3u) {
    let m = id.x;
    let r = validate_mesh(&mesh, m, &claims, &validator, ctx);
    if ctx.index == 0u { check[m] = r; }
}

@compute @workgroup_size(WORKGROUP_SIZE)
fn begin_tile(ctx: WorkgroupContext, @builtin(workgroup_id) id: vec3u) {
    let m = id.x;
    let capacity = state[m].capacity;
    let q = dirty_faces(&dirty, m*dirty_face_words(capacity), capacity);
    dirty_reset(&dirty, q, ctx);
    for (var f = ctx.index; f < counts[m].y; f += WORKGROUP_SIZE) {
        _ = mark_face(&dirty, q, f);
    }
    if ctx.index == 0u {
        if !q.ok || report[m].status != BUILD_OK { state[m].status = BAD_INPUT; }
        if check[m].status != VALIDATION_OK { state[m].status = BAD_TOPOLOGY; }
    }
}
