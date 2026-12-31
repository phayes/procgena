import package::surface::{Vertex, Info};
import pecania::geom::triangle::triangle_normal;
public import workgroup::context::WORKGROUP_SIZE;

struct Hit { normal: vec3f, height: f32, face: u32, revision: u32, tested: u32 }

// Squares along each side of the finest lookup grid.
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
    // Squares along each side.
    side: u32,
    // The chunk's width in metres.
    width: f32,
    // Where each square's triangles start in `faces`, row by row along x.
    starts: array<u32, 1025>,
    faces: array<u32>,
}

// The points of one chunk in a lookup over many: a run of `order`.
struct Run { first: u32, count: u32 }

@group(0) @binding(0) var<storage,read> vertices: array<Vertex>;
@group(0) @binding(1) var<storage,read> indices: array<u32>;
@group(0) @binding(2) var<storage,read> info: Info;
@group(0) @binding(3) var<storage,read> points: array<vec2f>;
@group(0) @binding(4) var<storage,read_write> hits: array<Hit>;
@group(0) @binding(5) var<storage,read_write> grid: Grid;
@group(0) @binding(6) var<storage,read> lookup: Grid;
@group(0) @binding(7) var<storage,read> order: array<u32>;
@group(0) @binding(8) var<uniform> run: Run;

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

// Whether the square centred on m lies wholly outside the side from a to b.
fn beyond(a: vec2f, b: vec2f, m: vec2f) -> bool {
    let d = b-a;
    return cross2(m-a,d) + (0.5+SLACK)*(abs(d.x)+abs(d.y)) < 0.;
}

// Visit the squares that face f touches, in a grid `side` squares wide.
// Count them, or list the face.
fn visit(f: u32, side: u32, list: bool) {
    let scale = f32(side)/grid.width;
    let a = vertices[indices[3u*f]].position.xz * scale;
    let b = vertices[indices[3u*f+1u]].position.xz * scale;
    let c = vertices[indices[3u*f+2u]].position.xz * scale;
    let last = f32(side-1u);
    let lo = vec2u(clamp(floor(min(a,min(b,c))-SLACK),vec2f(0.),vec2f(last)));
    let hi = vec2u(clamp(floor(max(a,max(b,c))+SLACK),vec2f(0.),vec2f(last)));
    for (var z = lo.y; z <= hi.y; z++) {
        for (var x = lo.x; x <= hi.x; x++) {
            let m = vec2f(f32(x),f32(z)) + 0.5;
            if beyond(a,b,m) || beyond(b,c,m) || beyond(c,a,m) { continue; }
            let at = atomicAdd(&next[z*side+x],1u);
            if list { grid.faces[at] = f; }
        }
    }
}

// Sort the committed triangles into the grid, unless it already holds this
// revision: count each square's triangles, add the counts up to place the
// lists one after another, then fill them. If the lists need more room than
// there is, start again with squares twice as wide. One square lists each
// triangle once, which always fits. One workgroup handles a chunk.
@compute @workgroup_size(WORKGROUP_SIZE)
fn index_ground(@builtin(local_invocation_index) lane: u32) {
    if lane == 0u { stale = grid.revision != info.committed.revision; }
    if !workgroupUniformLoad(&stale) { return; }
    let faces = info.committed.faces;
    for (var side = SIDE; side > 0u; side /= 2u) {
        for (var f = lane; f < faces; f += WORKGROUP_SIZE) { visit(f,side,false); }
        workgroupBarrier();
        if lane == 0u {
            var total = 0u;
            for (var s = 0u; s < side*side; s++) {
                grid.starts[s] = total;
                total += atomicExchange(&next[s],total);
            }
            grid.starts[side*side] = total;
            grid.side = side;
            grid.revision = info.committed.revision;
            fits = total <= arrayLength(&grid.faces);
            if !fits {
                for (var s = 0u; s < side*side; s++) { atomicStore(&next[s],0u); }
            }
        }
        if workgroupUniformLoad(&fits) {
            for (var f = lane; f < faces; f += WORKGROUP_SIZE) { visit(f,side,true); }
            return;
        }
    }
}

// Whether a comes before b, by z and then x: -1, 0 or 1.
fn compare(a: vec2f, b: vec2f) -> i32 {
    let d = vec2i(sign(a-b));
    return select(d.y,d.x,d.y == 0);
}

// A face's corners, starting at the first by z and then x.
fn ordered(f: u32) -> array<vec2f,3> {
    let a = vertices[indices[3u*f]].position.xz;
    let b = vertices[indices[3u*f+1u]].position.xz;
    let c = vertices[indices[3u*f+2u]].position.xz;
    if compare(b,a) < 0 && compare(b,c) < 0 { return array(b,c,a); }
    if compare(c,a) < 0 { return array(c,a,b); }
    return array(a,b,c);
}

// Whether face f comes before g in canonical order. This depends only on
// where their corners are, so every copy of a mesh gives a shared edge to
// the same triangle, however its faces are numbered.
fn precedes(f: u32, g: u32) -> bool {
    let a = ordered(f);
    let b = ordered(g);
    var c = compare(a[0],b[0]);
    if c == 0 { c = compare(a[1],b[1]); }
    if c == 0 { c = compare(a[2],b[2]); }
    return c < 0;
}

// Whether both coordinates are finite. This reads their bits, since a
// compiler may assume that no float is NaN and drop a comparison of floats.
fn finite(p: vec2f) -> bool {
    return all((bitcast<vec2u>(p) & vec2u(0x7f800000u)) != vec2u(0x7f800000u));
}

// The ground under p, in the chunk's local metre frame. A miss carries
// revision zero, as does a point that isn't finite. A point on an edge or
// corner goes to the first triangle sharing it in canonical order.
fn find(p: vec2f) -> Hit {
    if !finite(p) { return Hit(); }
    let side = lookup.side;
    let at = vec2u(clamp(floor(p*f32(side)/lookup.width),vec2f(0.),vec2f(f32(side-1u))));
    let square = at.y*side + at.x;
    let first = lookup.starts[square];
    let count = lookup.starts[square+1u]-first;
    var found = NONE;
    for (var n = 0u; n < count; n++) {
        let f = lookup.faces[first+n];
        let i = indices[3u*f];
        let j = indices[3u*f+1u];
        let k = indices[3u*f+2u];
        if min(edge(j,k,p),min(edge(k,i,p),edge(i,j,p))) < 0. { continue; }
        if found == NONE || precedes(f,found) { found = f; }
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
    return hit;
}

@compute @workgroup_size(WORKGROUP_SIZE)
fn query(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&points) { return; }
    hits[id.x] = find(points[id.x]);
}

// The points of one chunk among those of many. Each hit goes to its
// point's own place.
@compute @workgroup_size(WORKGROUP_SIZE)
fn query_run(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= run.count { return; }
    let i = order[run.first+id.x];
    hits[i] = find(points[i]);
}
