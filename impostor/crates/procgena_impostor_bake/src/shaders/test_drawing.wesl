// Tests only: places each case's point with `drawing.wesl`, so
// `tests/drawing.rs` can check it against where `surface.wesl` reads views
// and depth back.

import package::drawing::{detail_texel, view_clip, view_height};
import package::layout::view_basis;
import package::place::ImpostorParams;
import package::surface::{height, square};
import constants::LINE;

// One case: a point drawn into the view looking from `direction`, framed
// around the sphere at `center` with `radius`.
struct Case {
    point: vec3f,
    radius: f32,
    center: vec3f,
    padding: f32,
    direction: vec3f,
    padding_too: f32,
}

@group(0) @binding(0) var<storage, read> cases: array<Case>;
// Per case, two vectors: the clip position's x and y, then the view's
// square there as `surface.wesl` finds it; then the height from the clip
// depth, the height `surface.wesl` finds, the depth the detail texel
// stores, and the clip position's w.
@group(0) @binding(1) var<storage, read_write> results: array<vec4f>;

@compute @workgroup_size(LINE)
fn run(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= arrayLength(&cases) {return;}
    let c = cases[i];
    let basis = view_basis(c.direction);
    let params = ImpostorParams(c.center, c.radius, 1u, -90.);
    let clip = view_clip(c.point, c.center, c.radius, basis);
    let drawn_height = view_height(clip.z);
    let texel = detail_texel(vec3f(0., 0., 1.), drawn_height);
    results[i * 2u] = vec4f(clip.xy, square(params, c.point, basis));
    results[i * 2u + 1u] = vec4f(drawn_height, height(params, c.point, basis), texel.a, clip.w);
}
