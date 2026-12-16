// Geometry profile 1 uses integer XZ probes. Rule inputs come from the
// published triangles. A zero revision means that geometry is unavailable.
import package::surface::{Vertex, Info, LandformHeights};
import pecania::geometry::lattice::{lattice_triangle, lattice_sample, lattice_interpolate};
import nibe_gpu::diff::stencil::{central_gradient_2d, central_hessian_2d};
import nibe_gpu::linalg::matrix::{symmetric_eigenvalues_2x2, symmetric_quadratic_form_2x2};

const VALLEY = 1u;
const BASIN = 2u;
const RIDGE = 4u;
const PEAK = 8u;
const CLIFF = 16u;
const STEEP = 32u;
const SHEER = 64u;
const BLUFF = 128u;
const GULLY = 256u;
const LEDGE = 512u;
const HILLSIDE = 1024u;
const PENDING = 32768u;
const EXPORT = VALLEY | BASIN | RIDGE | PEAK | CLIFF | PENDING;

struct Rules {
    key: vec2u,
    level: u32,
    step: f32,
    turn: f32,
    ratio: f32,
    slope2: f32,
    cliff2: f32,
    sheer2: f32,
    ledge2: f32,
    incision: f32,
    sharpness: f32,
}
struct Context {
    revisions: array<u32,9>,
    faces: u32,
    vertices: u32,
    summaries: array<u32,4>,
    cells: array<u32,256>,
}
struct Measures {
    slope2: f32,
    convex: f32,
    concave: f32,
    relief: f32,
    candidates: u32,
}
@group(0) @binding(0) var<storage,read> vertices: array<Vertex>;
@group(0) @binding(1) var<storage,read> indices: array<u32>;
@group(0) @binding(2) var<storage,read> info: Info;
@group(0) @binding(3) var<storage,read_write> projected: LandformHeights;
@group(0) @binding(4) var<storage,read> grids: array<LandformHeights>;
@group(0) @binding(5) var<storage,read> rules: Rules;
@group(0) @binding(6) var<storage,read_write> contexts: array<Context>;
@group(0) @binding(7) var<storage,read_write> measures: array<Measures>;
@group(0) @binding(8) var<storage,read_write> masks: array<u32>;
@group(0) @binding(9) var<storage,read> points: array<vec2f>;

fn probe(i:u32) -> vec2u {
    let n = vertices[i].sample_id;
    return vec2u(n%65u,n/65u);
}

// Independent sparse projection for committed meshes. Restore the audit's
// corner order so both paths use the same interpolation anchor.
@compute @workgroup_size(64)
fn project_landform(@builtin(global_invocation_id) id:vec3u) {
    let f = id.x;
    if f == 0u {
        projected.revision = info.committed.revision;
        projected.faces = info.committed.faces;
        projected.vertices = info.committed.vertices;
    }
    if f >= info.committed.faces { return; }
    let a = indices[3u*f];
    let b = indices[3u*f+2u];
    let c = indices[3u*f+1u];
    let t = lattice_triangle(vec2i(probe(a)),vec2i(probe(b)),vec2i(probe(c)),vec2i(64));
    let heights = vec3f(vertices[a].position.y,vertices[b].position.y,vertices[c].position.y);
    let start = (t.lo + 1)/4;
    for (var z=start.y; 4*z+2<=t.hi.y; z++) {
        for (var x=start.x; 4*x+2<=t.hi.x; x++) {
            let s = lattice_sample(t,vec2i(x,z)*4+2);
            if s.owned { projected.values[u32(z*16+x)] = lattice_interpolate(t,s,heights); }
        }
    }
}

fn index(p:vec2u) -> u32 { return p.x + 16u*p.y; }

// Cell coordinates run from -2 through 17, including the diagonal margins.
fn slot(p:vec2i) -> u32 {
    let q = vec2u(p+16)/16u;
    return q.x+3u*q.y;
}
// One 12 × 12 load covers both stencil scales for 64 cells.
var<workgroup> heights: array<f32,144>;
var<workgroup> summary: atomic<u32>;
var<private> origin: vec2i;
fn sample_at(p:vec2i) -> f32 {
    let q = vec2u(p-origin);
    return heights[q.x+12u*q.y];
}
fn row(p:vec2i, r:i32) -> vec3f {
    let d = vec2i(r,0);
    return vec3f(sample_at(p-d),sample_at(p),sample_at(p+d));
}
struct Shape {
    gradient: vec2f,
    h: vec3f,
    bends: vec2f,
    relief: f32,
}
fn stencil(s:vec3f, c:vec3f, n:vec3f, spacing:f32) -> Shape {
    let g = central_gradient_2d(c.x,c.z,s.y,n.y,vec2f(spacing));
    let h = central_hessian_2d(s,c,n,vec2f(spacing));
    let high = max(max(s,c),n);
    let low = min(min(s,c),n);
    let relief = max(high.x,max(high.y,high.z))-min(low.x,min(low.y,low.z));
    return Shape(g,h,-symmetric_eigenvalues_2x2(h),relief);
}

// A one-cell diagonal trench can have equal axial second differences,
// even with a completely flat floor along its length. Check opposite
// diagonal pairs before committing a two-axis form. The common factor
// of 2 * spacing² cancels from their ratio.
fn paired(s:vec3f, centre:f32, n:vec3f, sign:f32) -> bool {
    let d = sign*((s.xz-centre)+(n.zx-centre));
    return min(d.x,d.y)>0.0 && min(d.x,d.y)>=rules.ratio*max(d.x,d.y);
}

fn forms(b:vec2f, threshold:f32,s:vec3f,centre:f32,n:vec3f) -> u32 {
    var bits = 0u;
    if b.x >= threshold {
        bits |= select(RIDGE,PEAK,b.y >= max(threshold,rules.ratio*b.x) && paired(s,centre,n,-1.0));
    }
    if -b.y >= threshold {
        bits |= select(VALLEY,BASIN,-b.x >= max(threshold,-rules.ratio*b.y) && paired(s,centre,n,1.0));
    }
    return bits;
}

fn rounded(g:vec2f,h:vec3f,threshold:f32) -> bool {
    // Across the slope, using an unnormalized contour tangent.
    let v = vec2f(g.y,-g.x);
    let length2 = dot(v,v);
    return length2 > 0.0 && -symmetric_quadratic_form_2x2(h,v) >= threshold*length2;
}

// Each group covers one 8 × 8 tile. Omit secondary shape work across
// quiet tiles. Never infer a missing neighbour from a zero height.
@compute @workgroup_size(64)
fn classify_cells(@builtin(local_invocation_index) lane:u32, @builtin(workgroup_id) group:vec3u) {
    origin = vec2i(vec2u(group.x%2u,group.x/2u)*8u)-2;
    for (var j=lane; j<144u; j+=64u) {
        let site = origin+vec2i(i32(j%12u),i32(j/12u));
        heights[j] = grids[slot(site)].values[index(vec2u(site+16)%16u)];
    }
    workgroupBarrier();
    let p = origin+2+vec2i(i32(lane%8u),i32(lane/8u));
    let i = index(vec2u(p));
    if i<9u { contexts[0].revisions[i] = grids[i].revision; }
    if i==0u {
        contexts[0].faces = grids[4].faces;
        contexts[0].vertices = grids[4].vertices;
    }
    let ready = grids[4].revision != 0u && grids[slot(p-2)].revision != 0u
        && grids[slot(p+2)].revision != 0u && grids[slot(p+vec2i(-2,2))].revision != 0u
        && grids[slot(p+vec2i(2,-2))].revision != 0u;
    let step = 4.0*rules.step;
    let threshold = rules.turn/(2.0*step);
    var bits = PENDING;
    var obs: Measures;
    if ready {
        let outer_s = row(p-vec2i(0,2),2);
        let outer_c = row(p,2);
        let outer_n = row(p+vec2i(0,2),2);
        let broad = stencil(outer_s,outer_c,outer_n,2.0*step);
        bits = forms(broad.bends, threshold,outer_s,outer_c.y,outer_n);
        let slope2 = dot(broad.gradient,broad.gradient);
        // Require relief on both sides of the centre along at least
        // one axis. A single abrupt step beside flat ground fails.
        let a = vec2f(outer_c.z,outer_n.y)-outer_c.y;
        let b = outer_c.y-vec2f(outer_c.x,outer_s.y);
        let sustained = any((a*b>vec2f(0)) & (min(abs(a),abs(b))>vec2f(step)));
        let cliff = slope2 >= rules.cliff2 && sustained;
        if cliff { bits |= CLIFF; }

        let c = row(p,1);
        let south = sample_at(p-vec2i(0,1));
        let north = sample_at(p+vec2i(0,1));
        let g = central_gradient_2d(c.x,c.z,south,north,vec2f(step));
        obs = Measures(dot(g,g),broad.bends.x,broad.bends.y,broad.relief,0u);
        if obs.slope2 >= rules.slope2 { bits |= HILLSIDE; }
        if obs.slope2 >= rules.cliff2 {
            obs.candidates = select(STEEP,SHEER,obs.slope2 >= rules.sheer2);
        }
        if cliff && obs.slope2 < rules.ledge2 { bits |= LEDGE; }

        // Do not gate geometric channels on a broad valley. A narrow
        // incision can sit between level outer samples.
        let bluff = cliff && rounded(broad.gradient,broad.h,threshold);
        if bluff || rules.level <= 1u {
            let s = row(p-vec2i(0,1),1);
            let n = row(p+vec2i(0,1),1);
            let axial = max(min(c.x,c.z),min(s.y,n.y));
            let diagonal = max(min(n.x,s.z),min(n.z,s.x));
            let channel = rules.level <= 1u && max(axial,diagonal)-c.y >= rules.incision*step;
            if bluff || channel {
                let h = central_hessian_2d(s,c,n,vec2f(step));
                if bluff && rounded(g,h,2.0*threshold) { bits |= BLUFF; }
                if channel {
                    let bends = -symmetric_eigenvalues_2x2(h);
                    if (forms(bends,2.0*threshold,s,c.y,n) & VALLEY) != 0u
                        && -bends.y > max(0.0,-broad.bends.y)*rules.sharpness {
                        bits |= GULLY;
                    }
                }
            }
        }
    }
    contexts[0].cells[i] = bits;
    measures[i] = obs;
    atomicOr(&summary,bits | obs.candidates);
    workgroupBarrier();
    if lane==0u { contexts[0].summaries[group.x] = atomicLoad(&summary); }
}

// The input is in thirds of a probe for exact face centroids. Never
// rasterize inherited tags into a new context grid.
fn tag_site(q:vec2u) -> u32 {
    let i = index(min(q/12u,vec2u(15u)));
    var local = contexts[0].cells[i];
    var inherited = 0u;
    for(var d=1u; d<arrayLength(&contexts); d++) {
        let scale = 1u<<d;
        let quadrant = rules.key & vec2u(scale-1u);
        let cell = (quadrant*192u+q)/(scale*12u);
        inherited |= contexts[d].cells[index(cell)] & EXPORT;
    }
    let candidates = measures[i].candidates;
    if ((local|inherited)&CLIFF)!=0u {
        local |= candidates;
    } else if candidates!=0u && (inherited&PENDING)!=0u {
        // The local grade is known, but eligibility still depends on
        // a cliff which an unavailable ancestor could supply.
        local |= PENDING;
    }
    return local | (inherited<<16u);
}

@compute @workgroup_size(64)
fn tag_faces(@builtin(global_invocation_id) id:vec3u) {
    let f = id.x;
    if f>=contexts[0].faces { return; }
    let j = 3u*f;
    masks[f] = tag_site(probe(indices[j])+probe(indices[j+1u])+probe(indices[j+2u]));
}

@compute @workgroup_size(64)
fn tag_vertices(@builtin(global_invocation_id) id:vec3u) {
    if id.x>=info.committed.vertices { return; }
    if info.committed.revision != contexts[0].revisions[4] {
        masks[id.x] = PENDING | (PENDING<<16u);
        return;
    }
    // The last vertex on a closed chunk uses the last interior cell.
    masks[id.x] = tag_site(min(probe(id.x)*3u,vec2u(191u)));
}

@compute @workgroup_size(64)
fn tag_points(@builtin(global_invocation_id) id:vec3u) {
    if id.x>=arrayLength(&points) { return; }
    let p = points[id.x]/rules.step;
    var word = PENDING | (PENDING<<16u);
    if all(p>=vec2f()) && all(p<vec2f(64.0)) {
        word = tag_site(vec2u(p)*3u);
    }
    masks[id.x] = word;
}
