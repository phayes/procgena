import package::tile::{Sample, State, Tile, INNER_ANCHORS, finite_height, offset, DONE, BAD_AUDIT, BAD_TOPOLOGY};
import package::surface::{Vertex, Report, Info, LandformHeights};
import pecania::geometry::lattice::{lattice_triangle, lattice_sample};
import pecania::workgroup::layout::{INVALID, mesh_desc, edge_vertices, edge_faces};
import pecania::workgroup::query::face_corners;
import pecania::workgroup::validate::{ValidationReport, VALIDATION_OK};
import workgroup::context::WorkgroupContext;
public import workgroup::context::WORKGROUP_SIZE;

@group(0) @binding(0) var<storage, read_write> mesh: array<u32>;
@group(0) @binding(1) var<storage, read> vertices: array<Sample>;
@group(0) @binding(2) var<uniform> tile: Tile;
@group(0) @binding(3) var<storage, read> heights: array<vec2f>;
@group(0) @binding(4) var<storage, read_write> info: Info;
@group(0) @binding(5) var<storage, read> states: array<State>;
@group(0) @binding(6) var<storage, read> checks: array<ValidationReport>;
@group(0) @binding(7) var<storage, read> counts: array<vec2u>;
@group(0) @binding(8) var<storage, read_write> output: array<Vertex>;
@group(0) @binding(9) var<storage, read_write> indices: array<u32>;

// The final audit runs after the last use of the refinement error cache.
// Each slot borrows the first 256 words of its own Cached rows (4 words
// each). Neighbouring slots may still be refining during publication.
@group(0) @binding(10) var<storage,read_write> captured: array<f32>;
@group(0) @binding(11) var<storage,read_write> land: LandformHeights;

fn at(p: vec2i) -> u32 { return tile.origin + u32(p.y)*tile.stride + u32(p.x); }
fn area(a: vec2i, b: vec2i, c: vec2i) -> i32 {
    let u = b-a;
    let v = c-a;
    return u.x*v.y - u.y*v.x;
}
var<workgroup> bad: atomic<u32>;
var<workgroup> total: atomic<u32>;
var<workgroup> boundary: atomic<u32>;
var<workgroup> worst: atomic<u32>;
var<workgroup> lows: array<f32, WORKGROUP_SIZE>;
var<workgroup> highs: array<f32, WORKGROUP_SIZE>;

// Check the original floats, independently of the centimetre ranking.
// Winding + Pecania's manifold check + the unchanged oriented square
// boundary establish coverage. Sum double areas as a separate guard.
@compute @workgroup_size(WORKGROUP_SIZE)
fn audit(ctx: WorkgroupContext) {
    let d = mesh_desc(&mesh,tile.slot);
    let state = states[tile.slot];
    let check = checks[tile.slot].status;
    var low = 2.e7;
    var high = -2.e7;
    if state.status == DONE && check == VALIDATION_OK {
        for (var i = ctx.index; i < d.vertex_count; i += WORKGROUP_SIZE) {
            let v = vertices[d.vertex_base + i];
            let h = v.height;
            let p = v.point.xy;
            let j = at(p);
            if !finite_height(h) || h != heights[j].x
                || !finite_height(heights[j-1u].x) || !finite_height(heights[j+1u].x)
                || !finite_height(heights[j-tile.stride].x) || !finite_height(heights[j+tile.stride].x) {
                atomicStore(&bad, 1u);
            }
            low = min(low,h);
            high = max(high,h);
        }
        for (var e = ctx.index; e < d.edge_count; e += WORKGROUP_SIZE) {
            let vs = edge_vertices(&mesh,d,e);
            let a = vertices[d.vertex_base + vs.x].point.xy;
            let b = vertices[d.vertex_base + vs.y].point.xy;
            let u = a-b;
            if u.x*u.x + u.y*u.y > 1024 { atomicStore(&bad,1u); }
            if any(edge_faces(&mesh,d,e) == vec2u(INVALID)) {
                let n = counts[tile.slot].x - INNER_ANCHORS;
                if vs.x >= n || vs.y >= n || ((vs.x+1u)%n != vs.y && (vs.y+1u)%n != vs.x) {
                    atomicStore(&bad,1u);
                }
                atomicAdd(&boundary,1u);
            }
        }
        for (var f = ctx.index; f < d.face_count; f += WORKGROUP_SIZE) {
            let ids = face_corners(&mesh,d,f);
            let a = vertices[d.vertex_base + ids.x];
            let b = vertices[d.vertex_base + ids.y];
            let c = vertices[d.vertex_base + ids.z];
            let x = a.point.xy;
            let y = b.point.xy;
            let z = c.point.xy;
            let size = area(x,y,z);
            if size <= 0 { atomicStore(&bad,1u); continue; }
            atomicAdd(&total,u32(size));
            let triangle = lattice_triangle(x,y,z,vec2i(64));
            let lo = triangle.lo;
            let hi = triangle.hi;
            var error = 0.;
            for (var j = lo.y; j <= hi.y; j++) {
                for (var i = lo.x; i <= hi.x; i++) {
                    let p = vec2i(i,j);
                    let v = area(x,p,z);
                    let w = area(x,y,p);
                    if min(v,w) < 0 || v+w > size { continue; }
                    let h = heights[at(p)].x;
                    if !finite_height(h) { atomicStore(&bad,1u); }
                    let delta = (f32(v)*(b.height-a.height) + f32(w)*(c.height-a.height)) / f32(size);
                    error = max(error,abs((h-a.height) - delta));
                    // All faces audit shared probes. Only one captures a cell centre.
                    if i%4 == 2 && j%4 == 2 && lattice_sample(triangle,p).owned {
                        let cell = u32(i/4 + 16*(j/4));
                        captured[4u*d.face_base + cell] = a.height + delta;
                    }
                }
            }
            atomicMax(&worst, bitcast<u32>(error));
        }
    }
    lows[ctx.index] = low;
    highs[ctx.index] = high;
    workgroupBarrier();
    if ctx.index == 0u {
        for (var i = 1u; i < WORKGROUP_SIZE; i++) {
            low = min(low,lows[i]);
            high = max(high,highs[i]);
        }
        var status = state.status;
        let error = bitcast<f32>(atomicLoad(&worst));
        if status == DONE {
            if check != VALIDATION_OK { status = BAD_TOPOLOGY; }
            else if atomicLoad(&bad) != 0u || atomicLoad(&boundary) != counts[tile.slot].x - INNER_ANCHORS ||
                atomicLoad(&total) != 8192u || error > 0.01 * f32(tile.general+1u) { status = BAD_AUDIT; }
        }
        if tile.revision <= info.committed.revision { status = 10u; }
        info.attempt = Report(status,state.passes,d.vertex_count,d.face_count,low,high,error,tile.revision);
    }
}

@compute @workgroup_size(WORKGROUP_SIZE)
fn publish(ctx: WorkgroupContext) {
    let r = info.attempt;
    if r.status != DONE { return; }
    let d = mesh_desc(&mesh,tile.slot);
    for (var i = ctx.index; i < r.vertices; i += WORKGROUP_SIZE) {
        let v = vertices[d.vertex_base + i];
        let p = v.point.xy;
        let j = at(p);
        let s = f32(tile.step);
        let n = normalize(vec3f(heights[j-1u].x - heights[j+1u].x, 2.*s,
            heights[j-tile.stride].x - heights[j+tile.stride].x));
        output[i] = Vertex(vec3f(f32(p.x)*s,v.height,f32(p.y)*s),offset(p),n,heights[j].y);
    }
    for (var f = ctx.index; f < r.faces; f += WORKGROUP_SIZE) {
        let ids = face_corners(&mesh,d,f);
        // Positive projected XZ area faces down in XYZ.
        indices[3u*f] = ids.x;
        indices[3u*f+1u] = ids.z;
        indices[3u*f+2u] = ids.y;
    }
    for (var i = ctx.index; i < 256u; i += WORKGROUP_SIZE) {
        land.values[i] = captured[4u*d.face_base + i];
    }
    if ctx.index == 0u {
        land.revision = r.revision;
        land.vertices = r.vertices;
        land.faces = r.faces;
        info.committed = r;
        info.index_count = 3u*r.faces;
        info.instances = 1u;
    }
}
