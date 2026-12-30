import package::surface::{Vertex, Info};
import pecania::geom::triangle::triangle_normal;
public import workgroup::context::WORKGROUP_SIZE;

struct Hit { normal: vec3f, height: f32, face: u32, revision: u32, tested: u32 }

// Squares along each side of the chunk's lookup grid.
const SIDE = 32u;
const SQUARES = 1024u;
// How far past a square, as a share of its width, a triangle still counts
// as touching it. It covers rounding, here and in the lookup's edge tests,
// so no square can miss a triangle that a point in it could choose.
const SLACK = 0.00390625;
const NONE = 0xffffffffu;

struct Grid {
    // The committed revision the grid was made from.
    revision: u32,
    // 1 when the lists didn't fit: every triangle must be tested.
    overflow: u32,
    // Squares per metre.
    scale: f32,
    // Where each square's triangles start in `faces`, row by row along x.
    starts: array<u32, 1025>,
    faces: array<u32>,
}

@group(0) @binding(0) var<storage,read> vertices: array<Vertex>;
@group(0) @binding(1) var<storage,read> indices: array<u32>;
@group(0) @binding(2) var<storage,read> info: Info;
@group(0) @binding(3) var<storage,read> points: array<vec2f>;
@group(0) @binding(4) var<storage,read_write> hits: array<Hit>;
@group(0) @binding(5) var<storage,read_write> grid: Grid;
@group(0) @binding(6) var<storage,read> lookup: Grid;

fn cross2(a: vec2f, b: vec2f) -> f32 { return a.x*b.y - a.y*b.x; }

// Compute both incident faces' determinants with identical operands.
// The two orientations only differ in the final sign.
fn edge(i: u32, j: u32, p: vec2f) -> f32 {
    let a = vertices[min(i,j)].position.xz;
    let b = vertices[max(i,j)].position.xz;
    let value = cross2(p-a,b-a);
    return select(-value, value, i < j);
}

var<workgroup> stale: bool;
var<workgroup> fits: bool;
// First each square's count, then the next free place in its list.
var<workgroup> next: array<atomic<u32>, SQUARES>;

// A triangle's corners, in squares from the chunk's smallest corner.
struct Corners { a: vec2f, b: vec2f, c: vec2f }
fn corners(f: u32) -> Corners {
    return Corners(
        vertices[indices[3u*f]].position.xz * grid.scale,
        vertices[indices[3u*f+1u]].position.xz * grid.scale,
        vertices[indices[3u*f+2u]].position.xz * grid.scale,
    );
}

// Whether the square centred on m lies wholly outside the side from a to b.
fn beyond(a: vec2f, b: vec2f, m: vec2f) -> bool {
    let d = b-a;
    return cross2(m-a,d) + (0.5+SLACK)*(abs(d.x)+abs(d.y)) < 0.;
}

// Visit the squares that face f touches. Count them, or list the face.
fn visit(f: u32, list: bool) {
    let t = corners(f);
    let last = f32(SIDE-1u);
    let lo = vec2u(clamp(floor(min(t.a,min(t.b,t.c))-SLACK),vec2f(0.),vec2f(last)));
    let hi = vec2u(clamp(floor(max(t.a,max(t.b,t.c))+SLACK),vec2f(0.),vec2f(last)));
    for (var z = lo.y; z <= hi.y; z++) {
        for (var x = lo.x; x <= hi.x; x++) {
            let m = vec2f(f32(x),f32(z)) + 0.5;
            if beyond(t.a,t.b,m) || beyond(t.b,t.c,m) || beyond(t.c,t.a,m) { continue; }
            let at = atomicAdd(&next[z*SIDE+x],1u);
            if list { grid.faces[at] = f; }
        }
    }
}

// Sort the committed triangles into the grid, unless it already holds this
// revision. One workgroup handles a chunk.
@compute @workgroup_size(WORKGROUP_SIZE)
fn index_ground(@builtin(local_invocation_index) lane: u32) {
    if lane == 0u { stale = grid.revision != info.committed.revision; }
    if !workgroupUniformLoad(&stale) { return; }
    let faces = info.committed.faces;
    for (var f = lane; f < faces; f += WORKGROUP_SIZE) { visit(f,false); }
    workgroupBarrier();
    // Turn the counts into the start of each square's list.
    if lane == 0u {
        var total = 0u;
        for (var s = 0u; s < SQUARES; s++) {
            grid.starts[s] = total;
            total += atomicExchange(&next[s],total);
        }
        grid.starts[SQUARES] = total;
        fits = total <= arrayLength(&grid.faces);
        grid.overflow = select(1u,0u,fits);
        grid.revision = info.committed.revision;
    }
    if !workgroupUniformLoad(&fits) { return; }
    for (var f = lane; f < faces; f += WORKGROUP_SIZE) { visit(f,true); }
}

// Points are in the chunk's local metre frame. The lowest-numbered face
// holding a point answers for it, whatever order its square lists them in.
// A miss carries revision zero.
@compute @workgroup_size(WORKGROUP_SIZE)
fn query(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&points) { return; }
    let p = points[id.x];
    let at = vec2u(clamp(floor(p*lookup.scale),vec2f(0.),vec2f(f32(SIDE-1u))));
    let square = at.y*SIDE + at.x;
    let listed = lookup.overflow == 0u;
    let first = select(0u,lookup.starts[square],listed);
    let count = select(info.committed.faces,lookup.starts[square+1u]-first,listed);
    var found = NONE;
    for (var n = 0u; n < count; n++) {
        var f = n;
        if listed { f = lookup.faces[first+n]; }
        if f >= found { continue; }
        let i = indices[3u*f];
        let j = indices[3u*f+1u];
        let k = indices[3u*f+2u];
        if min(edge(j,k,p),min(edge(k,i,p),edge(i,j,p))) >= 0. { found = f; }
    }
    var hit: Hit;
    hit.tested = count;
    if found != NONE {
        let i = indices[3u*found];
        let j = indices[3u*found+1u];
        let k = indices[3u*found+2u];
        let u = edge(j,k,p);
        let v = edge(k,i,p);
        let w = edge(i,j,p);
        let a = vertices[i].position;
        let b = vertices[j].position;
        let c = vertices[k].position;
        let h = a.y + (v*(b.y-a.y) + w*(c.y-a.y))/(u+v+w);
        hit = Hit(triangle_normal(a,b,c),h,found,info.committed.revision,count);
    }
    hits[id.x] = hit;
}
