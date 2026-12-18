// The impostor material's bindings, shared by the forward and prepass
// shaders. A material that draws impostors with its own vertex shader binds
// the same four at the same numbers; see `material.rs`. The material
// texture is declared only with `IMPOSTOR_MATERIAL`, and the depth texture
// only with `IMPOSTOR_DEPTH`; without it depth is the normal atlas's alpha.

import package::shaders::place::{ImpostorCamera, ImpostorParams};
import package::shaders::surface::{ImpostorSurface, impostor_surface};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> impostor: ImpostorParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var albedo_atlas: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var atlas_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var normal_atlas: texture_2d<f32>;
@if(IMPOSTOR_MATERIAL)
@group(constants::MATERIAL_BIND_GROUP) @binding(110) var material_atlas: texture_2d<f32>;
@if(IMPOSTOR_DEPTH)
@group(constants::MATERIAL_BIND_GROUP) @binding(111) var depth_atlas: texture_2d<f32>;

/// The surface the bound impostor shows at a fragment of its quad (see
/// `impostor_surface`), with depth read from wherever the material keeps it.
/// Fragment shaders only, in uniform control flow.
fn bound_surface(camera: ImpostorCamera, world_position: vec3<f32>, uv: vec2<f32>) -> ImpostorSurface {
    @if(IMPOSTOR_DEPTH)
    let surface = impostor_surface(
        camera, impostor, albedo_atlas, normal_atlas, depth_atlas, 0u, atlas_sampler, world_position, uv,
    );
    @if(!IMPOSTOR_DEPTH)
    let surface = impostor_surface(
        camera, impostor, albedo_atlas, normal_atlas, normal_atlas, 3u, atlas_sampler, world_position, uv,
    );
    return surface;
}

/// The per-instance input of instanced pipelines: the instance's mesh
/// record index, and its dither level as the bits of an `i32`.
struct Instance {
    @location(12) instance: vec2<u32>,
}
