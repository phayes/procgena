// Tests only: runs `place.wesl`'s and `surface.wesl`'s functions on cases
// that `tests/place.rs` and `tests/march.rs` build and check.

import package::place::{ImpostorCamera, ImpostorParams, MAX_QUAD_MARGIN, quad_margin};
import package::surface::{
    ViewSample, blend_views, impostor_surface, march_view, surface_depth,
};
import constants::LINE;

// One `quad_margin` case: where the viewer is from the sphere's centre, the
// sphere's radius, the unit direction the quad faces, and whether the view
// is orthographic (1) or not (0).
struct MarginCase {
    to_view: vec3f,
    radius: f32,
    facing: vec3f,
    orthographic: u32,
}

@group(0) @binding(0) var<storage, read> margin_cases: array<MarginCase>;
// Per case, the margin and `MAX_QUAD_MARGIN`.
@group(0) @binding(1) var<storage, read_write> margins: array<vec2f>;

@compute @workgroup_size(LINE)
fn margin(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= arrayLength(&margin_cases) {return;}
    let c = margin_cases[i];
    margins[i] = vec2f(quad_margin(c.to_view, c.facing, c.radius, c.orthographic != 0u), MAX_QUAD_MARGIN);
}

// The view a march case crosses: cell 0 of an atlas with one view.
@group(0) @binding(2) var albedo_atlas: texture_2d<f32>;
@group(0) @binding(3) var normal_atlas: texture_2d<f32>;
@group(0) @binding(4) var atlas_sampler: sampler;

// One `march_view` case: the ray's entry and exit across the view.
struct MarchCase {
    entry: vec3f,
    level: f32,
    exit: vec3f,
    padding: f32,
}

@group(0) @binding(5) var<storage, read> march_cases: array<MarchCase>;
// Per case, the hit, the guess, and 1 if blocked or 0 if not.
@group(0) @binding(6) var<storage, read_write> marches: array<vec4f>;

@compute @workgroup_size(1)
fn march(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= arrayLength(&march_cases) {return;}
    let c = march_cases[i];
    let found = march_view(albedo_atlas, normal_atlas, atlas_sampler, 1u, vec2u(0u), c.entry, c.exit, c.level);
    marches[i] = vec4f(found.hit, found.guess, select(0., 1., found.blocked), 0.);
}

// One `blend_views` case: per view, its blend weight, whether it can tell
// what the ray meets (1) or not (0), and its coverage.
struct BlendCase {
    weights: vec3f,
    padding: f32,
    known: vec3u,
    padding_2: u32,
    coverages: vec3f,
    padding_3: f32,
}

@group(0) @binding(7) var<storage, read> blend_cases: array<BlendCase>;
// Per case, the blended coverage.
@group(0) @binding(8) var<storage, read_write> blends: array<f32>;

@compute @workgroup_size(1)
fn blend(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= arrayLength(&blend_cases) {return;}
    let c = blend_cases[i];
    var samples: array<ViewSample, 3>;
    for (var v = 0u; v < 3u; v += 1u) {
        samples[v].known = c.known[v] != 0u;
        samples[v].coverage = c.coverages[v];
        samples[v].color = vec3f(1.);
        samples[v].normal = vec3f(0., 0., 1.);
        samples[v].position = vec3f(0.);
    }
    blends[i] = blend_views(c.weights, samples).coverage;
}

// Never drawn: creating the module checks that the whole surface, with its
// textures passed as parameters, compiles in a fragment shader.
@group(0) @binding(9) var<uniform> params: ImpostorParams;

@fragment
fn surface(@location(0) world_position: vec3f, @location(1) uv: vec2f) -> @builtin(frag_depth) f32 {
    var camera: ImpostorCamera;
    camera.position = vec3f(0.);
    camera.backward = vec3f(0., 0., 1.);
    camera.orthographic = false;
    camera.shadow = true;
    camera.clip_from_world = mat4x4f(
        vec4f(1., 0., 0., 0.), vec4f(0., 1., 0., 0.), vec4f(0., 0., 1., 0.), vec4f(0., 0., 0., 1.),
    );
    let found = impostor_surface(camera, params, albedo_atlas, normal_atlas, atlas_sampler, world_position, uv);
    if found.coverage < 0.5 {
        discard;
    }
    return surface_depth(camera, found);
}
