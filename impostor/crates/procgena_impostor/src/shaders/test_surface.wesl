// Tests only: runs `place.wesl`'s and `surface.wesl`'s functions on cases
// that `tests/place.rs` and `tests/march.rs` build and check.

import package::place::{ImpostorCamera, ImpostorParams, MAX_QUAD_MARGIN, quad_margin};
import package::surface::{
    ImpostorSurface, ViewSample, blend_views, impostor_material, impostor_surface, march_view,
    surface_depth,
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
    let found = march_view(albedo_atlas, normal_atlas, 3u, atlas_sampler, 1u, vec2u(0u), c.entry, c.exit, c.level);
    marches[i] = vec4f(found.hit, found.guess, select(0., 1., found.blocked), 0.);
}

// The same view's depth in a one-channel texture of its own, as a loaded
// impostor keeps it.
@group(0) @binding(13) var depth_atlas: texture_2d<f32>;

// `march`, with depth read from `depth_atlas` instead of the normal atlas.
@compute @workgroup_size(1)
fn march_depth(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= arrayLength(&march_cases) {return;}
    let c = march_cases[i];
    let found = march_view(albedo_atlas, depth_atlas, 0u, atlas_sampler, 1u, vec2u(0u), c.entry, c.exit, c.level);
    marches[i] = vec4f(found.hit, found.guess, select(0., 1., found.blocked), 0.);
}

// One `blend_views` case: per view, its blend weight, whether it can tell
// what the ray meets (1) or not (0), its coverage and its normal.
struct BlendCase {
    weights: vec3f,
    padding: f32,
    known: vec3u,
    padding_2: u32,
    coverages: vec3f,
    padding_3: f32,
    normals: array<vec4f, 3>,
}

@group(0) @binding(7) var<storage, read> blend_cases: array<BlendCase>;
// Per case, the blended coverage, the heaviest sample and the normal's
// length.
@group(0) @binding(8) var<storage, read_write> blends: array<vec4f>;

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
        samples[v].normal = c.normals[v].xyz;
        samples[v].position = vec3f(0.);
    }
    let blended = blend_views(c.weights, samples);
    blends[i] = vec4f(blended.coverage, f32(blended.heaviest), blended.normal_length, 0.);
}

// A material texture, and the impostor's layout for `material_read`.
@group(0) @binding(10) var material_atlas: texture_2d<f32>;
@group(0) @binding(9) var<uniform> params: ImpostorParams;

// One `impostor_material` case: the view's cell, where on its square the
// surface is, and the colour's mip level.
struct MaterialCase {
    cell: vec2u,
    across: vec2f,
    level: f32,
    padding: f32,
    padding_2: vec2f,
}

@group(0) @binding(11) var<storage, read> material_cases: array<MaterialCase>;
// Per case, the material read.
@group(0) @binding(12) var<storage, read_write> materials: array<vec4f>;

@compute @workgroup_size(1)
fn material_read(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= arrayLength(&material_cases) {return;}
    let c = material_cases[i];
    var surface: ImpostorSurface;
    surface.view_cell = c.cell;
    surface.view_across = c.across;
    surface.level = c.level;
    let read = impostor_material(params, material_atlas, atlas_sampler, surface);
    materials[i] = vec4f(read.roughness, read.reflectance, read.metallic, read.occlusion);
}

// Never drawn: building a pipeline with these checks that the whole
// surface, with its textures passed as parameters, compiles into the
// backend's own shader language.
struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) world_position: vec3f,
    @location(1) uv: vec2f,
}

@vertex
fn surface_vertex(@builtin(vertex_index) i: u32) -> Varyings {
    let corner = vec2f(f32(i & 1u), f32(i >> 1u));
    return Varyings(vec4f(corner, 0., 1.), vec3f(corner, 0.), corner);
}

@fragment
fn surface_material(@location(0) world_position: vec3f, @location(1) uv: vec2f) -> @location(0) vec4f {
    var camera: ImpostorCamera;
    camera.position = vec3f(0.);
    camera.backward = vec3f(0., 0., 1.);
    camera.orthographic = true;
    camera.shadow = false;
    camera.clip_from_world = mat4x4f(
        vec4f(1., 0., 0., 0.), vec4f(0., 1., 0., 0.), vec4f(0., 0., 1., 0.), vec4f(0., 0., 0., 1.),
    );
    let found = impostor_surface(
        camera, params, albedo_atlas, normal_atlas, normal_atlas, 3u, atlas_sampler, world_position, uv,
    );
    let read = impostor_material(params, material_atlas, atlas_sampler, found);
    return vec4f(found.color * read.roughness, found.normal_length);
}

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
    let found = impostor_surface(
        camera, params, albedo_atlas, normal_atlas, normal_atlas, 3u, atlas_sampler, world_position, uv,
    );
    if found.coverage < 0.5 {
        discard;
    }
    return surface_depth(camera, found);
}
