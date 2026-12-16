// Adapted from Pecania's heightfield example (BSD-2-Clause, see PECANIA-LICENSE).
// One workgroup per construction slot. Only internal edges are eligible for
// splits and flips. The immutable edge set is installed by seed_grid.
import package::tile::{Sample, State, PROBES, offset, RUN, MEASURE, DONE, FULL, BAD_INPUT, BAD_FLIP, BAD_CACHE, BAD_CONTRACT};
public import workgroup::context::WORKGROUP_SIZE;
import workgroup::context::WorkgroupContext;
import nibe_gpu::collectives::broadcast::broadcast_u32;
import nibe_gpu::collections::bitset::{bitset_word_index, bitset_test};
import pecania::workgroup::layout::{
    INVALID, MeshDesc, mesh_desc_checked, mesh_desc_checked_rows,
    set_mesh_revision, set_mesh_growth, face_edges, packed_edge, edge_faces,
};
import pecania::workgroup::grid::{GRID_WINDING, GRID_DEGENERATE};
import pecania::workgroup::query::face_corners;
import package::probe_math::{area2, probe_flip, residual, compare_errors};
import nibe_gpu::math::integer::wide::{I64, cmp_i64, mul_wide_i32};
import pecania::workgroup::dirty::{
    DirtyFaces, dirty_faces, dirty_face_words, mark_face, dirty_count, dirty_face_at, dirty_clear,
};
import pecania::workgroup::select::{
    FlipCandidate, flip_scratch, flip_candidate, set_flip_candidate, flip_bid,
};
import pecania::workgroup::quad::{quad_of, flip_quad, FLIP_BOUNDARY};
import pecania::workgroup::growth::{GrowthRows, GrowthRoom, growth_limit};
import pecania::workgroup::insert::{INSERT_COST, insert_offer, insert_delta, insert_initialize, insert_commit};
import pecania::workgroup::split::{SplitOffer, split_offer, split_delta, split_initialize, split_commit};

struct Cached {
    numerator: I64,
    denominator: i32,
    // Low 16 bits hold a probe index (0..4224). The high half is the
    // edge slot, or INTERIOR. INVALID in the whole word means no error.
    site: u32,
}
const INTERIOR = 3u;
fn probe(c: Cached) -> u32 { return c.site & 0xffffu; }
fn edge_slot(c: Cached) -> u32 { return c.site >> 16u; }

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
    return dirty_faces(&dirty, slot*(dirty_face_words(capacity)+capacity/32u), capacity);
}

var<workgroup> requests: atomic<u32>;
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
    if ctx.index == 0u { atomicStore(&requests,0u); }
    workgroupBarrier();
    // The seed marks every face. After convergence only edges incident
    // to edited faces can change their Delaunay test. Keep the list
    // through all flip rounds so a losing bid is offered again.
    for (var i = ctx.index; i < 3u*n; i += WORKGROUP_SIZE) {
        let f = dirty_face_at(&dirty,q,i/3u);
        if f >= d.face_count { atomicStore(&failed,1u); continue; }
        let e = packed_edge(face_edges(&mesh,d,f)[i%3u]);
        if e >= d.edge_count { atomicStore(&failed,1u); continue; }
        let faces = edge_faces(&mesh,d,e);
        // Submit each edge at most once. The lower dirty
        // face owns a shared edge, regardless of append order.
        let other = select(faces.x,faces.y,faces.x == f);
        if other < f && bitset_test(atomicLoad(&dirty[bitset_word_index(q.bits,other)]),other) {
            continue;
        }
        let quad = quad_of(&mesh,d,e);
        if !quad.ok {
            if quad.status != FLIP_BOUNDARY { atomicStore(&failed,1u); }
            continue;
        }
        let a = vertices[d.vertex_base + quad.a].point.xy;
        let b = vertices[d.vertex_base + quad.b].point.xy;
        let c = vertices[d.vertex_base + quad.c].point.xy;
        let p = vertices[d.vertex_base + quad.d].point.xy;
        let choice = probe_flip(a,b,c,p);
        if choice.status == GRID_WINDING || choice.status == GRID_DEGENERATE {
            atomicStore(&failed,1u);
        }
        if !choice.wanted { continue; }
        let corners = vec4(quad.a,quad.b,quad.c,quad.d);
        // Only clear claims we will read. Several lanes may clear the
        // same corner, but no lane bids before the storage barrier.
        for (var k=0u; k<4u; k++) {
            atomicStore(&claims[s.claims+corners[k]],0u);
        }
        let j = atomicAdd(&requests,1u);
        set_flip_candidate(&edits,s,j,FlipCandidate(e,corners));
    }
    storageBarrier();
    let count = workgroupUniformLoad(&requests);
    // One deterministic bidding round. The largest bid is unique and
    // must win. Losing candidates remain dirty for the next pass.
    for (var i=ctx.index; i<count; i+=WORKGROUP_SIZE) {
        let c = flip_candidate(&edits,s,i);
        let bid = flip_bid(c.edge,42u);
        for (var k=0u; k<4u; k++) {
            atomicMax(&claims[s.claims+c.corners[k]],bid);
        }
    }
    storageBarrier();
    for (var i=ctx.index; i<count; i+=WORKGROUP_SIZE) {
        let c = flip_candidate(&edits,s,i);
        let bid = flip_bid(c.edge,42u);
        var won = true;
        for (var k=0u; k<4u; k++) {
            won = won && atomicLoad(&claims[s.claims+c.corners[k]])==bid;
        }
        if !won { continue; }
        // Only winners read topology here. Their quads are vertex-disjoint.
        // A strict convex flip in a planar TIN cannot duplicate an edge:
        // the new diagonal would cross the old one.
        let quad = quad_of(&mesh,d,c.edge);
        if !quad.ok { atomicStore(&failed,1u); continue; }
        let delta = flip_quad(&mesh,d,quad);
        note(q,delta.faces.x);
        note(q,delta.faces.y);
    }
    storageBarrier();
    workgroupBarrier();
    if ctx.index == 0u {
        state[slot].passes++;
        if count != 0u { set_mesh_revision(&mesh,m,d.revision+1u); }
        if atomicLoad(&failed) != 0u {
            state[slot].status = BAD_FLIP;
        } else if count == 0u {
            state[slot].status = MEASURE;
        }
    }
}

// A total order independent of sample array order and dirty append order.
// On a shared edge both faces compute the same rational error.
fn prefer(a: Cached, fa: u32, b: Cached, fb: u32) -> bool {
    if a.site == INVALID { return false; }
    if b.site == INVALID { return true; }
    let order = compare_errors(a.numerator,a.denominator,b.numerator,b.denominator);
    if order != 0 { return order > 0; }
    let p = samples[slot*PROBES + probe(a)].point;
    let r = samples[slot*PROBES + probe(b)].point;
    if p.x != r.x { return p.x < r.x; }
    if p.y != r.y { return p.y < r.y; }
    return fa < fb;
}

// The fixed 16-cell anchors give a covering radius below 16 cells.
// Bound scans to the triangle's box and cache only actual violations.
// The 1 cm reserve covers quantizing both sample and interpolant.
fn evaluate(d: MeshDesc, f: u32) -> Cached {
    var best: Cached;
    best.site = INVALID;
    let ids = face_corners(&mesh,d,f);
    if any(ids >= vec3(d.vertex_count)) { atomicStore(&failed,1u); return best; }
    let a = vertices[d.vertex_base + ids.x].point;
    let b = vertices[d.vertex_base + ids.y].point;
    let c = vertices[d.vertex_base + ids.z].point;
    let lo = min(a.xy,min(b.xy,c.xy));
    let hi = max(a.xy,max(b.xy,c.xy));
    let denominator = area2(a.xy,b.xy,c.xy);
    if denominator<=0 { atomicStore(&failed,1u); return best; }
    let heights = vec3i(a.z,b.z,c.z);
    for (var z = lo.y; z <= hi.y; z++) {
        for (var x = lo.x; x <= hi.x; x++) {
            let p = vec2i(x,z);
            let u = area2(p,b.xy,c.xy);
            let v = area2(p,c.xy,a.xy);
            let w = denominator-u-v;
            // Outside or an existing vertex. Reject before loading a sample.
            if min(u,min(v,w))<0 || max(u,max(v,w))==denominator { continue; }
            let index = offset(p);
            let site=samples[slot*PROBES+index];
            let bound=mul_wide_i32(denominator,i32(site.limit_cm));
            let error = residual(vec3i(u,v,w),heights,site.point.z,denominator);
            if site.limit_cm==0xffffffffu || cmp_i64(error,bound)>0 {
                var edge = INTERIOR;
                if u==0 { edge=1u; }
                if v==0 { edge=2u; }
                if w==0 { edge=0u; }
                let candidate = Cached(error,denominator,(edge<<16u)|index);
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

// The 64-lane reduction visits WIDTH before reducing to the final winner.
var<workgroup> winners: array<u32,256>;
// Keep one winner per face-ID residue class before the last reductions.
const WIDTH = 16u;
// Stay greedy on small meshes. Early groups can change narrow channels
// well before there is enough independent work to fill the group.
const GROUP_MIN_FACES = 160u;
var<workgroup> admitted: atomic<u32>;
var<workgroup> blocked: atomic<u32>;
var<workgroup> picks: array<u32,WIDTH>;
fn best_face(d: MeshDesc, q:DirtyFaces, ctx: WorkgroupContext) -> u32 {
    var best = INVALID;
    // Transpose candidate bits so each lane still visits the same
    // residue class and sparse sets skip 32 cache rows at a time.
    let set_base=q.items+q.capacity;
    for (var base=ctx.index; base<d.face_count; base+=32u*WORKGROUP_SIZE) {
        var bits=atomicLoad(&dirty[set_base+ctx.index+(base/WORKGROUP_SIZE/32u)*WORKGROUP_SIZE]);
        while bits!=0u {
            let f=base+firstTrailingBit(bits)*WORKGROUP_SIZE;
            best=better_face(d.face_base,f,best);
            bits &= bits-1u;
        }
    }
    if ctx.index == 0u {
        atomicStore(&admitted,0u);
        atomicStore(&blocked,0u);
    }
    winners[ctx.index] = best;
    workgroupBarrier();
    var n = WORKGROUP_SIZE;
    while n > 1u {
        if n==WIDTH && ctx.index<WIDTH { picks[ctx.index]=winners[ctx.index]; }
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
    if !mark_face(&dirty,q,f) { atomicMax(&failed,BAD_CACHE); }
}

// A strict interior insertion and an internal edge split each add
// one vertex, three edges and two faces. Reserve room for a full batch
// or use just the best candidate.
fn grow(d: MeshDesc, q: DirtyFaces, winner: u32, ctx: WorkgroupContext) {
    let lane = ctx.index;
    let room = GrowthRoom(GrowthRows(INVALID,INVALID,INVALID),INVALID);
    let limit = growth_limit(d,INSERT_COST,room);
    if broadcast_u32(limit,0u,ctx)==0u {
        if lane==0u { state[slot].status=FULL; }
        return;
    }
    let best = cache[d.face_base+winner];
    var f = INVALID;
    if lane<WIDTH {
        let candidate = picks[lane];
        if candidate==winner {
            f = winner;
        } else if candidate!=INVALID && d.face_count>=GROUP_MIN_FACES && limit>=WIDTH {
            let other = cache[d.face_base+candidate];
            // Doubling the denominator halves the threshold.
            if compare_errors(other.numerator,other.denominator,
                    best.numerator,2*best.denominator)>=0 {
                f = candidate;
            }
        }
    }

    // A split needs both incident faces. Bid for its four vertices
    // (endpoints and opposite vertices), keeping priority zero for the
    // global winner. Even two offers on the same edge have unique bids.
    var site: SplitOffer;
    let splitting = f!=INVALID && edge_slot(cache[d.face_base+f])!=INTERIOR;
    var corners = vec4u(0u);
    var other_face = INVALID;
    if splitting {
        let edge = packed_edge(face_edges(&mesh,d,f)[edge_slot(cache[d.face_base+f])]);
        site = split_offer(&mesh,d,edge);
        other_face = select(site.faces.x,site.faces.y,site.faces.x==f);
        if !site.ok || site.boundary {
            atomicMax(&failed,select(BAD_INPUT,BAD_CONTRACT,site.ok));
            f = INVALID;
        } else if other_face==winner {
            f = INVALID;
        } else {
            corners = vec4(site.ends,site.opposite);
            for (var k=0u;k<4u;k++) { atomicStore(&claims[d.claim_base+corners[k]],INVALID); }
        }
    }
    storageBarrier();
    let priority = select(lane+1u,0u,f==winner);
    if splitting && f!=INVALID {
        for (var k=0u;k<4u;k++) { atomicMin(&claims[d.claim_base+corners[k]],priority); }
    }
    storageBarrier();
    if splitting && f!=INVALID {
        for (var k=0u;k<4u;k++) {
            if atomicLoad(&claims[d.claim_base+corners[k]])!=priority { f=INVALID; }
        }
        // A winning split also displaces any interior insertion on
        // its second face. The reduction grouped faces by ID modulo WIDTH.
        if f!=INVALID && picks[other_face%WIDTH]==other_face {
            atomicOr(&blocked,1u<<(other_face%WIDTH));
        }
    }
    workgroupBarrier();
    if (atomicLoad(&blocked)&(1u<<(lane%32u)))!=0u { f=INVALID; }
    if f!=INVALID { atomicOr(&admitted,1u<<lane); }
    let mask = workgroupUniformLoad(&admitted);
    // New IDs follow lane order. Adjacent edits with different parent
    // faces only touch their own directed edge-face slots. All reads of
    // old incidence finish before the first commit.
    let count = countOneBits(mask);
    let rank = countOneBits(mask & ((1u<< (lane%32u))-1u));
    if f!=INVALID {
        vertices[d.vertex_base+d.vertex_count+rank]=samples[slot*PROBES+probe(cache[d.face_base+f])];
        if splitting {
            let delta = split_delta(d,site,rank);
            split_initialize(&mesh,d,site,rank);
            for (var k=0u;k<2u;k++) {
                note(q,site.faces[k]);
                note(q,delta.children[k]);
            }
        } else {
            let offer = insert_offer(&mesh,d,f);
            if !offer.ok { atomicMax(&failed,BAD_INPUT); }
            let delta = insert_delta(d,f,rank);
            insert_initialize(&mesh,d,offer,rank);
            for (var k=0u;k<3u;k++) { note(q,delta.faces[k]); }
        }
    }
    storageBarrier();
    workgroupBarrier();
    let failure = workgroupUniformLoad(&failed);
    if count==0u || failure!=0u {
        if lane==0u { state[slot].status=select(BAD_CACHE,failure,failure!=0u); }
        return;
    }
    if f!=INVALID {
        if splitting { split_commit(&mesh,d,site,rank); }
        else { insert_commit(&mesh,d,f,rank); }
    }
    storageBarrier();
    if lane==0u {
        set_mesh_growth(&mesh,slot,vec3(d.vertex_count+count,
            d.edge_count+3u*count,d.face_count+2u*count),d.revision+1u);
        state[slot].status=RUN;
    }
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
        let candidate = evaluate(d,f);
        cache[d.face_base + f] = candidate;
        let word=q.items+q.capacity+(f%WORKGROUP_SIZE)+(f/WORKGROUP_SIZE/32u)*WORKGROUP_SIZE;
        let bit=1u<<((f/WORKGROUP_SIZE)%32u);
        if candidate.site==INVALID { atomicAnd(&dirty[word],~bit); }
        else { atomicOr(&dirty[word],bit); }
    }
    // dirty_clear ends in a storageBarrier, ordering cache writes before
    // best_face reads them in a different lane order.
    dirty_clear(&dirty,q,ctx);
    workgroupBarrier();
    if broadcast_u32(atomicLoad(&failed),0u,ctx) != 0u {
        if ctx.index == 0u { state[slot].status = BAD_CACHE; }
        return;
    }
    let winner = best_face(d,q,ctx);
    storageBarrier();
    if winner==INVALID {
        if ctx.index==0u { state[slot].status=DONE; }
        return;
    }
    grow(d,q,winner,ctx);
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
