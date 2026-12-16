import package::tile::{Sample, Tile, State, PROBES, INNER_ANCHORS, offset, centimetres, RUN, BAD_INPUT, BAD_TOPOLOGY};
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
    row: u32,
    general:u32, water:u32, band:f32,
}
@group(0) @binding(0) var<storage, read> heights: array<vec2f>;
@group(0) @binding(1) var<storage, read> edges: array<Edge>;
@group(0) @binding(2) var<storage, read_write> keep: array<u32>;
@group(0) @binding(3) var<storage, read> tiles: array<Tile>;
@group(0) @binding(4) var<storage, read_write> samples: array<Sample>;
@group(0) @binding(5) var<storage, read_write> vertices: array<Sample>;
@group(0) @binding(6) var<storage, read_write> counts: array<vec2u>;
@group(0) @binding(7) var<storage, read_write> triangles: array<u32>;
@group(0) @binding(8) var<storage, read_write> mesh: array<u32>;
@group(0) @binding(9) var<storage, read_write> claims: array<atomic<u32>>;
@group(0) @binding(10) var<storage, read_write> edits: array<u32>;
@group(0) @binding(11) var<storage, read> input_triangles: array<u32>;
@group(0) @binding(12) var<storage, read_write> report: array<BuildReport>;
@group(0) @binding(13) var<storage, read_write> check: array<ValidationReport>;
@group(0) @binding(14) var<storage, read_write> state: array<State>;
@group(0) @binding(15) var<storage, read_write> dirty: array<atomic<u32>>;

// A tighter error bound follows the planned river/pond bank. Retain
// shore crossings and an even two-cell sublattice over wet ground in
// both adjacent contracts and refinement. A negative band disables it.
@group(0) @binding(17) var<storage,read> context:array<vec4f>;
fn limit_at(i:u32,row:u32,general:u32,water:u32,band:f32)->u32 {
    if band<0. || context[i].y>band {return general;}
    let here=bitcast<u32>(context[i].w)&1u;
    let neighbours=vec4u(bitcast<u32>(context[i-1u].w),bitcast<u32>(context[i+1u].w),
        bitcast<u32>(context[i-row].w),bitcast<u32>(context[i+row].w)) & vec4u(1u);
    if any(neighbours!=vec4u(here)) || (((i%row)&1u)==1u && ((i/row)&1u)==1u) {
        return 0xffffffffu;
    }
    return min(general,water);
}

// Each invocation owns a disjoint 16-cell span in increasing world order.
// The fixed anchors also bound the covering radius of the interior TIN.
@compute @workgroup_size(WORKGROUP_SIZE)
fn contracts(@builtin(global_invocation_id) id: vec3u) {
    let edge = id.x / 4u;
    if edge >= arrayLength(&edges) { return; }
    let e = edges[edge];
    let start = (id.x % 4u) * 16u;
    let first = e.first + start * e.stride;
    // Planned chunks are joined at a denser spacing during capture.
    // Keep an anchor every four probes to limit the span of each fan.
    var flags = select(1u, 0x1111u, e.band >= 0.);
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
            let site = first+i*e.stride;
            let limit=limit_at(site,e.row,e.general,e.water,e.band);
            if limit==0xffffffffu {split=i;break;}
            let h = heights[site].x;
            let delta = abs((h - h0) - (h1 - h0) * (f32(i-a) / f32(b-a)));
            let error = height_error_grid(left,right,left+vec3i(0,1,0),vec3i(i32(i),0,centimetres(h)));
            if (height_error_over(error,limit) || delta > 0.01*f32(limit+1u)) && delta > worst {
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
    let site=tile.origin+p.x+p.y*tile.stride;
    let h=heights[site].x;
    let limit=limit_at(site,tile.stride,tile.general,tile.water,tile.band);
    samples[id.x] = Sample(vec3i(vec2i(p), centimetres(h)), h,limit);
}

fn triangle(base: u32, i: u32, a: u32, b: u32, c: u32) {
    let j = 3u*(base+i);
    triangles[j] = a;
    triangles[j+1u] = b;
    triangles[j+2u] = c;
}

// One Pecania arena. Each group owns a descriptor, relation rows,
// scratch and attributes. Only slot zero writes the shared header.
@compute @workgroup_size(1)
fn seed_grid(@builtin(workgroup_id) id: vec3u) {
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
    var starts: array<u32, 5>;
    for (var side = 0u; side < 4u; side++) {
        starts[side] = n;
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
    starts[4] = n;
    for (var i = 0u; i < INNER_ANCHORS; i++) {
        let p = 16*(vec2i(i32(i%3u), i32(i/3u)) + 1);
        vertices[m*nv+n+i] = samples[m*PROBES+offset(p)];
    }

    // Eight central triangles, with the lexicographically preferred
    // diagonal. All other triangles connect the two rings.
    var f = 0u;
    for (var i = 0u; i < 4u; i++) {
        let a = n + (i%2u) + 3u*(i/2u);
        triangle(m*nf, f, a, a+1u, a+4u);
        triangle(m*nf, f+1u, a, a+4u, a+3u);
        f += 2u;
    }
    // Walk both rings counterclockwise. Advance the inner vertex twice
    // per side at mandatory anchors. Extra boundary samples just add
    // outer segments. Each corner square is shared by its two sides.
    let first = vec4u(0, 2, 8, 6);
    let stride = vec4i(1, 3, -1, -3);
    for (var side = 0u; side < 4u; side++) {
        var inner = n + first[side];
        let axis = side%2u;
        for (var i = starts[side]; i < starts[side+1u]; i++) {
            let coord = vertices[m*nv+i].point[axis];
            let k = select(coord, 64-coord, side >= 2u);
            // Prefer the same diagonal on opposite sides of the grid.
            if k == 32 || k == select(16, 48, axis == 1u) {
                let next = u32(i32(inner) + stride[side]);
                triangle(m*nf, f, i, next, inner);
                inner = next;
                f++;
            }
            triangle(m*nf, f, i, (i+1u)%n, inner);
            f++;
        }
    }
    counts[m] = vec2u(n+INNER_ANCHORS, f);
    state[m] = State(RUN, tile.general, nf, 0u);
}

var<workgroup> builder: BuildState;
var<workgroup> validator: ValidationState;

@compute @workgroup_size(WORKGROUP_SIZE)
fn build(ctx: WorkgroupContext, @builtin(workgroup_id) id: vec3u) {
    let m = id.x;
    let r = build_mesh(&mesh, m, &input_triangles, counts[m], &claims, &edits, &builder, ctx);
    if ctx.index == 0u { report[m] = r; }
}

@compute @workgroup_size(WORKGROUP_SIZE)
fn validate(ctx: WorkgroupContext, @builtin(workgroup_id) id: vec3u) {
    let m = id.x;
    let r = validate_mesh(&mesh, m, &claims, &validator, ctx);
    if ctx.index == 0u { check[m] = r; }
}

// Sliced builds can validate one settled slot while its siblings refine.
@group(0) @binding(16) var<uniform> destination: Tile;
@compute @workgroup_size(WORKGROUP_SIZE)
fn validate_slot(ctx: WorkgroupContext) {
    let m = destination.slot;
    let r = validate_mesh(&mesh, m, &claims, &validator, ctx);
    if ctx.index == 0u { check[m] = r; }
}

@compute @workgroup_size(WORKGROUP_SIZE)
fn begin_tile(ctx: WorkgroupContext, @builtin(workgroup_id) id: vec3u) {
    let m = id.x;
    let capacity = state[m].capacity;
    let q = dirty_faces(&dirty, m*(dirty_face_words(capacity)+capacity/32u), capacity);
    // The candidate set follows the dirty list in each slot. Single
    // builds reuse scratch, so clear the whole set before growing again.
    for (var i=ctx.index; i<capacity/32u; i+=WORKGROUP_SIZE) {
        atomicStore(&dirty[q.items+capacity+i],0u);
    }
    dirty_reset(&dirty, q, ctx);
    for (var f = ctx.index; f < counts[m].y; f += WORKGROUP_SIZE) {
        _ = mark_face(&dirty, q, f);
    }
    if ctx.index == 0u {
        if !q.ok || report[m].status != BUILD_OK { state[m].status = BAD_INPUT; }
        if check[m].status != VALIDATION_OK { state[m].status = BAD_TOPOLOGY; }
    }
}
