// Tests only: runs `layout.wesl`'s functions on each case, so
// `tests/layout.rs` can compare them with the Rust ones.

import package::layout::{atlas_square, view_basis, view_cell, view_direction, view_grid};
import constants::LINE;

// One case: a direction to look from, the coverage's lowest elevation, an
// atlas cell and the atlas's cells per side.
struct Case {
    direction: vec3f,
    lowest: f32,
    cell: vec2u,
    frames: u32,
    padding: u32,
}

@group(0) @binding(0) var<storage, read> cases: array<Case>;
// Per case, six vectors: the square and the cell, the cell's direction,
// the grid position, then the direction's basis, column by column.
@group(0) @binding(1) var<storage, read_write> results: array<vec4f>;

@compute @workgroup_size(LINE)
fn run(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= arrayLength(&cases) {return;}
    let c = cases[i];
    let base = i * 6u;
    let cell = view_cell(c.direction, c.frames, c.lowest);
    results[base] = vec4f(atlas_square(c.direction, c.lowest), vec2f(cell));
    results[base + 1u] = vec4f(view_direction(c.cell, c.frames, c.lowest), 0.);
    results[base + 2u] = vec4f(view_grid(c.direction, c.frames, c.lowest), 0., 0.);
    var back = c.direction;
    if dot(back, back) < 1e-12 {back = vec3f(0., 1., 0.);}
    let basis = view_basis(back);
    results[base + 3u] = vec4f(basis[0], 0.);
    results[base + 4u] = vec4f(basis[1], 0.);
    results[base + 5u] = vec4f(basis[2], 0.);
}
