// Shared output for every kind of sprig model: where its triangles are stored
// and how to add one.

import package::flora_common::{dust, p, Vertex, SNOW};
import package::surface::Point;

// Part classes named in `flora_rig.rs`. A sprig's twig counts as a shoot.
const SHOOT = 6u;
const LEAF = 7u;
const NEEDLES = 8u;
const PETAL = 9u;
const FLOWER_STALK = 10u;
const FROND = 11u;
const LEAFLET = 13u;
const FRUIT = 16u;
const CONE = 17u;

// One indirect draw command covers all placements of a single sprig model.
struct SprigDraw {
    vertices: u32,
    instances: u32,
    first: u32,
    base: u32,
}

@group(0) @binding(8) var<storage, read_write> sprig_vertices: array<Vertex>;
@group(0) @binding(10) var<storage, read_write> sprig_draws: array<SprigDraw>;

// Starting vertex index and number of vertices generated for the current model.
var<private> first: u32;
var<private> emitted: u32;

// Number of sprig models that this plant uses.
fn kinds() -> u32 {
    return arrayLength(&sprig_draws);
}

// Each model has its own space for vertices.
fn vertex_capacity() -> u32 {
    return arrayLength(&sprig_vertices) / kinds();
}

// Call this before adding the triangles of model `kind`, and `finish_model` after.
fn begin_model(kind: u32) {
    first = kind * vertex_capacity();
    emitted = 0u;
}

// Call this instead of `begin_model` to add to a finished model.
fn resume_model(kind: u32) {
    first = kind * vertex_capacity();
    emitted = sprig_draws[kind].vertices;
}

// A model that didn't fit is left empty.
fn finish_model(kind: u32) {
    let fits = emitted <= vertex_capacity();
    sprig_draws[kind] = SprigDraw(select(0u, emitted, fits), 0u, first, 0u);
}

// Adds a triangle to the current model. `kind` is one of the part classes above,
// and `leaf` numbers the leaf, flower or fruit within the model.
// Its front face is the one that agrees with the surface normals.
fn triangle(a: Point, b: Point, c: Point, kind: u32, leaf: u32) {
    let face = cross(b.p - a.p, c.p - a.p);
    add_triangle(a, b, c, dot(face, a.n + b.n + c.n) < 0.0, kind, leaf);
}

// As `triangle`, with its front face towards the viewer who sees the corners run
// anticlockwise, or clockwise if `clockwise` is set.
//
// Skip triangles with almost no area where edge points meet.
fn add_triangle(a: Point, b: Point, c: Point, clockwise: bool, kind: u32, leaf: u32) {
    let face = cross(b.p - a.p, c.p - a.p);
    if dot(face, face) < 1e-14 {
        return;
    }
    var corners = array<Point, 3>(a, b, c);
    if clockwise {
        corners = array<Point, 3>(a, c, b);
    }
    let part = select(2u, 1u, kind == SHOOT);
    for (var i = 0u; i < 3u; i++) {
        if emitted < vertex_capacity() {
            var pt = corners[i];
            if p.s.habit == SNOW {
                pt = dust(pt, part == 2u);
            }
            sprig_vertices[first + emitted] = Vertex(
                pt.p, part, pt.n, leaf, pt.colour, pt.material, pt.uv,
                vec2u(leaf, (kind << 24u) | (255u << 16u)),
            );
        }
        emitted++;
    }
}
