// Shared output for every kind of sprig model: where its triangles are stored
// and how to add one.

import package::flora_common::{dust, p, Vertex, SHOOT_SPRIGS, SNOW};
import package::flora_sprigs::SHOOT_KINDS;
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

// A leafy model is built in pieces. Each is one twig or one leaf, and has an invocation of its
// own, which stores it in a slot of its own. `pack_piece` then moves the pieces together.
//
// The number of vertices in each piece of each model, and the slots of all pieces. While the
// pieces are built, `sprig_vertices` is the buffer of slots.
@group(0) @binding(15) var<storage, read_write> piece_sizes: array<u32>;
@group(0) @binding(16) var<storage, read> loose_vertices: array<Vertex>;

// Starting vertex index of the current model or piece, the number of vertices generated for it,
// and how many fit.
var<private> first: u32;
var<private> emitted: u32;
var<private> room: u32;

// The piece that this invocation builds.
var<private> piece: u32;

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
    room = vertex_capacity();
    first = kind * room;
    emitted = 0u;
}

// Call this instead of `begin_model` to add to a finished model.
fn resume_model(kind: u32) {
    begin_model(kind);
    emitted = sprig_draws[kind].vertices;
}

// A model that didn't fit is left empty.
fn finish_model(kind: u32) {
    sprig_draws[kind] = SprigDraw(select(0u, emitted, emitted <= room), 0u, first, 0u);
}

// How many models can be built in pieces. They come first. Keep in step with `leafy_kinds` in
// `src/flora/sprigs.rs`.
fn leafy_kinds() -> u32 {
    return select(kinds(), SHOOT_KINDS, p.sprigs == SHOOT_SPRIGS);
}

// The most pieces that a leafy model has.
fn piece_capacity() -> u32 {
    return arrayLength(&piece_sizes) / leafy_kinds();
}

// Call this before adding the triangles of piece `number` of model `kind`, and `end_piece` after.
fn begin_piece(kind: u32, number: u32) {
    piece = number;
    room = arrayLength(&sprig_vertices) / arrayLength(&piece_sizes);
    first = (kind * piece_capacity() + number) * room;
    emitted = 0u;
}
fn end_piece(kind: u32) {
    piece_sizes[kind * piece_capacity() + piece] = emitted;
}

// Copies piece `number` of model `kind` from its slot to its place in the model, once all pieces
// are built. They follow each other in the order of their numbers. Every lane of `lanes` must
// call this. A model with a piece that didn't fit is left empty.
fn pack_piece(kind: u32, number: u32, lane: u32, lanes: u32) {
    let pieces = kind * piece_capacity();
    let slot = arrayLength(&loose_vertices) / arrayLength(&piece_sizes);
    var before = 0u;
    var total = 0u;
    var fits = true;
    for (var i = 0u; i < piece_capacity(); i++) {
        let size = piece_sizes[pieces + i];
        before += select(0u, size, i < number);
        total += size;
        fits &= size <= slot;
    }
    fits &= total <= vertex_capacity();

    // One lane finishes the model for all.
    let start = kind * vertex_capacity();
    if number == 0u && lane == 0u {
        sprig_draws[kind] = SprigDraw(select(0u, total, fits), 0u, start, 0u);
    }
    if !fits {
        return;
    }
    let size = piece_sizes[pieces + number];
    for (var i = lane; i < size; i += lanes) {
        sprig_vertices[start + before + i] = loose_vertices[(pieces + number) * slot + i];
    }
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
        if emitted < room {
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
