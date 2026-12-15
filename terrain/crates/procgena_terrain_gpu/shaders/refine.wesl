// Adapted from Pecania's heightfield example (BSD-2-Clause, see PECANIA-LICENSE).
// One workgroup per construction slot. Only internal edges are eligible for
// splits and flips. The immutable edge set is installed by seed_fan.
import package::tile::{Sample, State, PROBES, offset, RUN, MEASURE, DONE, FULL, BAD_INPUT, BAD_FLIP, BAD_CACHE, BAD_CONTRACT};
public import workgroup::context::WORKGROUP_SIZE;
import workgroup::context::WorkgroupContext;
import nibe_gpu::collectives::broadcast::broadcast_u32;
import nibe_gpu::collections::bitset::{bitset_word_index, bitset_test};
import pecania::workgroup::layout::{
    INVALID, MeshDesc, mesh_desc_checked, mesh_desc_checked_rows,
    set_mesh_revision, set_mesh_growth, face_edges, packed_edge, edge_faces,
};
import pecania::workgroup::grid::{delaunay_grid, GRID_SPAN, GRID_DEGENERATE, GRID_WINDING};
import pecania::workgroup::query::face_corners;
import pecania::workgroup::height::{
    HeightError, height_error_grid, height_error_cmp, height_error_over,
    HEIGHT_SPAN, HEIGHT_DEGENERATE, HEIGHT_EDGE, HEIGHT_FACE,
};
import pecania::workgroup::dirty::{
    DirtyFaces, dirty_faces, dirty_face_words, dirty_reset, mark_face, dirty_count, dirty_face_at, dirty_clear,
};
import pecania::workgroup::select::{FlipState, flip_scratch, flip_select};
import pecania::workgroup::batch::{
    flip_begin, flip_offer, flip_request, flip_candidate_count, flip_selected,
    flip_apply_one, flip_applied, flip_end, FLIP_RESULT_FLIPPED, FLIP_RESULT_INVALID,
};
import pecania::workgroup::growth::{GrowthRows, GrowthRoom, growth_limit};
import pecania::workgroup::insert::{INSERT_COST, insert_offer, insert_delta, insert_initialize, insert_commit};
import pecania::workgroup::split::{split_offer, split_cost, split_delta, split_initialize, split_commit};

struct Cached {
    error: HeightError,
    index: u32,
    anchor: u32,
}
@group(0) @binding(0) var<storage, read_write> mesh: array<u32>;
@group(0) @binding(1) var<storage, read_write> vertices: array<Sample>;
@group(0) @binding(2) var<storage, read_write> dirty: array<atomic<u32>>;
@group(0) @binding(3) var<storage, read_write> state: array<State>;
@group(0) @binding(4) var<storage, read_write> claims: array<atomic<u32>>;
@group(0) @binding(5) var<storage, read_write> edits: array<u32>;
@group(0) @binding(6) var<storage, read_write> cache: array<Cached>;
@group(0) @binding(7) var<storage, read> samples: array<Sample>;

// Each workgroup keeps its own Pecania descriptor and attribute rows.
// Sample and face IDs used for tie-breaking stay local to the slot.
var<private> slot: u32;

fn list() -> DirtyFaces {
    let capacity = state[slot].capacity;
    return dirty_faces(&dirty, slot*dirty_face_words(capacity), capacity);
}

var<workgroup> flips: FlipState;
var<workgroup> failed: atomic<u32>;

fn tile_status(ctx: WorkgroupContext) -> u32 {
    var status = 0u;
    if ctx.index == 0u { status = state[slot].status; }
    return broadcast_u32(status, 0u, ctx);
}

// One parallel batch of disjoint flips. Measure only when no unconstrained
// edge wants a flip. A failed request must not look like convergence.
fn legalize(ctx: WorkgroupContext) {
    let m = slot;
    let checked = mesh_desc_checked(&mesh,m,arrayLength(&claims),arrayLength(&edits));
    let d = checked.desc;
    let q = list();
    let n = dirty_count(&dirty,q,ctx);
    let ok = checked.ok
        && q.ok && n <= d.face_count && q.capacity >= d.face_capacity
        && d.vertex_base+d.vertex_capacity <= arrayLength(&vertices);
    if broadcast_u32(select(0u,1u,ok),0u,ctx) == 0u {
        if ctx.index == 0u { state[slot].status = BAD_INPUT; }
        return;
    }
    let s = flip_scratch(d);
    flip_begin(&claims,&edits,d,s,0u,&flips,ctx);
    // The seed marks every face. After convergence only edges incident
    // to edited faces can change their Delaunay test. Keep the list
    // through all flip rounds so a losing bid is offered again.
    for (var i = ctx.index; i < 3u*n; i += WORKGROUP_SIZE) {
        let f = dirty_face_at(&dirty,q,i/3u);
        if f >= d.face_count { atomicStore(&failed,1u); continue; }
        let e = packed_edge(face_edges(&mesh,d,f)[i%3u]);
        if e >= d.edge_count { atomicStore(&failed,1u); continue; }
        let faces = edge_faces(&mesh,d,e);
        // Pecania accepts exactly one offer per edge. The lower dirty
        // face owns a shared edge, regardless of append order.
        let other = select(faces.x,faces.y,faces.x == f);
        if other < f && bitset_test(atomicLoad(&dirty[bitset_word_index(q.bits,other)]),other) {
            continue;
        }
        let quad = flip_offer(&mesh,d,e);
        var wanted = false;
        if quad.ok {
            let a = vertices[d.vertex_base + quad.a].point.xy;
            let b = vertices[d.vertex_base + quad.b].point.xy;
            let c = vertices[d.vertex_base + quad.c].point.xy;
            let p = vertices[d.vertex_base + quad.d].point.xy;
            let choice = delaunay_grid(a,b,c,p);
            if choice.status == GRID_SPAN || choice.status == GRID_WINDING || choice.status == GRID_DEGENERATE {
                atomicStore(&failed,1u);
            }
            wanted = choice.wanted;
        }
        flip_request(&edits,s,quad,wanted,&flips);
    }
    flip_select(&mesh,&claims,&edits,d,s,4u,42u,d.edge_count,&flips,ctx);
    let count = flip_candidate_count(&flips);
    for (var i = ctx.index; i < count; i += WORKGROUP_SIZE) {
        let selected_quad = flip_selected(&mesh,&edits,d,s,i);
        if selected_quad.ok {
            let delta = flip_apply_one(&mesh,&edits,d,s,selected_quad);
            let x = mark_face(&dirty,q,delta.faces.x);
            let y = mark_face(&dirty,q,delta.faces.y);
            if !x || !y { atomicStore(&failed,1u); }
        }
    }
    flip_applied(&flips,ctx);
    flip_end(&edits,s,&flips,ctx);
    if ctx.index == 0u {
        let changed = edits[s.results+FLIP_RESULT_FLIPPED];
        state[slot].passes++;
        if changed != 0u { set_mesh_revision(&mesh,m,d.revision+1u); }
        if atomicLoad(&failed) != 0u || edits[s.results+FLIP_RESULT_INVALID] != 0u
            || (count != 0u && changed == 0u) {
            state[slot].status = BAD_FLIP;
        } else if count == 0u {
            state[slot].status = MEASURE;
        }
    }
}

// A total order independent of sample array order and dirty append order.
// On a shared edge both faces compute the same rational error.
fn prefer(a: Cached, fa: u32, b: Cached, fb: u32) -> bool {
    if a.index == INVALID { return false; }
    if b.index == INVALID { return true; }
    if a.anchor != b.anchor { return a.anchor > b.anchor; }
    let order = height_error_cmp(a.error,b.error);
    if order != 0 { return order > 0; }
    let p = samples[slot*PROBES + a.index].point;
    let r = samples[slot*PROBES + b.index].point;
    if p.x != r.x { return p.x < r.x; }
    if p.y != r.y { return p.y < r.y; }
    return fa < fb;
}

// The fixed 16-cell anchors give a covering radius below 16 cells.
// Bound scans to the triangle's box and cache only actual violations.
// The 1 cm reserve covers quantizing both sample and interpolant.
fn evaluate(d: MeshDesc, f: u32) -> Cached {
    var best: Cached;
    best.index = INVALID;
    let ids = face_corners(&mesh,d,f);
    if any(ids >= vec3(d.vertex_count)) { atomicStore(&failed,1u); return best; }
    let a = vertices[d.vertex_base + ids.x].point;
    let b = vertices[d.vertex_base + ids.y].point;
    let c = vertices[d.vertex_base + ids.z].point;
    let lo = min(a.xy,min(b.xy,c.xy));
    let hi = max(a.xy,max(b.xy,c.xy));
    for (var z = lo.y; z <= hi.y; z++) {
        for (var x = lo.x; x <= hi.x; x++) {
            let index = offset(vec2i(x,z));
            let err = height_error_grid(a,b,c,samples[slot*PROBES + index].point);
            if err.site == HEIGHT_SPAN || err.site == HEIGHT_DEGENERATE {
                atomicStore(&failed,1u);
            }
            if err.site != HEIGHT_EDGE && err.site != HEIGHT_FACE { continue; }
            let anchor = (x%16 == 0 && z%16 == 0);
            if anchor || height_error_over(err, state[slot].tolerance) {
                let candidate = Cached(err, index, u32(anchor));
                if prefer(candidate,f,best,f) { best = candidate; }
            }
        }
    }
    return best;
}

fn better_face(base: u32, a: u32, b: u32) -> u32 {
    if a == INVALID { return b; }
    if b == INVALID { return a; }
    return select(b,a,prefer(cache[base+a],a,cache[base+b],b));
}

// Non-power-of-two workgroups keep the unpaired middle lane in each round.
var<workgroup> winners: array<u32,256>;
fn best_face(d: MeshDesc, ctx: WorkgroupContext) -> u32 {
    var best = INVALID;
    for (var f = ctx.index; f < d.face_count; f += WORKGROUP_SIZE) {
        if cache[d.face_base + f].index != INVALID { best = better_face(d.face_base, f,best); }
    }
    winners[ctx.index] = best;
    workgroupBarrier();
    var n = WORKGROUP_SIZE;
    while n > 1u {
        let half = (n+1u)/2u;
        if ctx.index < n-half {
            winners[ctx.index] = better_face(d.face_base, winners[ctx.index],winners[ctx.index+half]);
        }
        workgroupBarrier();
        n = half;
    }
    return workgroupUniformLoad(&winners[0]);
}

fn note(q: DirtyFaces, f: u32) {
    if !mark_face(&dirty,q,f) { atomicStore(&failed,1u); }
}

// The argmax admits at most one point. One lane owns the complete edit.
// Checked topology, every application array and the dirty list all have
// space for the same capacity.
fn commit(d: MeshDesc, q: DirtyFaces, f: u32) -> GrowthRows {
    let no_edit = GrowthRows();
    if f == INVALID { state[slot].status = DONE; return no_edit; }
    let choice = cache[d.face_base + f];
    let p = samples[slot*PROBES + choice.index];
    let unbounded = GrowthRoom(GrowthRows(INVALID,INVALID,INVALID),INVALID);
    var cost = INSERT_COST;
    if choice.error.site == HEIGHT_EDGE {
        let e = packed_edge(face_edges(&mesh,d,f)[choice.error.slot]);
        let site = split_offer(&mesh,d,e);
        if !site.ok { state[slot].status = BAD_INPUT; return no_edit; }
        if site.boundary { state[slot].status = BAD_CONTRACT; return no_edit; }
        cost = split_cost(false);
        if growth_limit(d,cost,unbounded) != 0u {
            let delta = split_delta(d,site,0u);
            vertices[d.vertex_base + d.vertex_count] = p;
            split_initialize(&mesh,d,site,0u);
            for (var i = 0u; i < 2u; i++) {
                if site.faces[i] == INVALID { continue; }
                note(q,site.faces[i]);
                note(q,delta.children[i]);
            }
            split_commit(&mesh,d,site,0u);
            state[slot].status = RUN;
            return cost;
        }
    } else if growth_limit(d,cost,unbounded) != 0u {
        let site = insert_offer(&mesh,d,f);
        if !site.ok { state[slot].status = BAD_INPUT; return no_edit; }
        let delta = insert_delta(d,f,0u);
        vertices[d.vertex_base + d.vertex_count] = p;
        insert_initialize(&mesh,d,site,0u);
        for (var i = 0u; i < 3u; i++) {
            note(q,delta.faces[i]);
        }
        insert_commit(&mesh,d,f,0u);
        state[slot].status = RUN;
        return cost;
    }
    state[slot].status = FULL;
    return no_edit;
}

fn refine(ctx: WorkgroupContext) {
    let checked = mesh_desc_checked_rows(&mesh,slot);
    let d = checked.desc;
    let q = list();
    let n = dirty_count(&dirty,q,ctx);
    let ok = checked.ok && n <= d.face_count && q.capacity >= d.face_capacity
        && d.face_base + d.face_capacity <= arrayLength(&cache);
    if broadcast_u32(select(0u,1u,ok),0u,ctx) == 0u {
        if ctx.index == 0u { state[slot].status = BAD_CACHE; }
        return;
    }
    for (var i = ctx.index; i < n; i += WORKGROUP_SIZE) {
        let f = dirty_face_at(&dirty,q,i);
        if f >= d.face_count { atomicStore(&failed,1u); continue; }
        cache[d.face_base + f] = evaluate(d,f);
    }
    // dirty_clear ends in a storageBarrier, ordering cache writes before
    // best_face reads them in a different lane order.
    dirty_clear(&dirty,q,ctx);
    workgroupBarrier();
    if broadcast_u32(atomicLoad(&failed),0u,ctx) != 0u {
        if ctx.index == 0u { state[slot].status = BAD_CACHE; }
        return;
    }
    let winner = best_face(d,ctx);
    storageBarrier();
    var added = GrowthRows();
    if ctx.index == 0u {
        added = commit(d,q,winner);
    }
    storageBarrier();
    if ctx.index == 0u && added.vertices != 0u {
        set_mesh_growth(&mesh,slot,vec3(d.vertex_count+added.vertices,
            d.edge_count+added.edges,d.face_count+added.faces),d.revision+1u);
        if atomicLoad(&failed) != 0u { state[slot].status = BAD_CACHE; }
    }
}

// Reuse the same slot and group for a bounded batch of edits. All decisions
// to enter or leave a collective are uniform. A finished slot does no work
// in the remaining dispatches.
@compute @workgroup_size(WORKGROUP_SIZE)
fn advance(ctx: WorkgroupContext, @builtin(workgroup_id) id: vec3u) {
    slot = id.x;
    for (var round = 0u; round < 16u; round++) {
        if tile_status(ctx) != RUN { break; }
        legalize(ctx);
        storageBarrier();
        workgroupBarrier();
        if tile_status(ctx) == MEASURE {
            refine(ctx);
            storageBarrier();
            workgroupBarrier();
        }
    }
}
