// Lights an impostor fragment with every light Bevy would light a
// `StandardMaterial` with, treating each texel as the spread of surfaces it
// stands for (see the baker's `lighting.wesl`). Lights are found, shadowed
// and attenuated by Bevy's own functions, as `apply_pbr_lighting` does;
// only the reflection itself is the spread's.
//
// Lit like Bevy, with the spread:
// - point, spot and directional lights, with their shadow maps, contact
//   shadows and the mesh's directional shadow factor;
// - ambient light.
//
// Lit like Bevy, at the spread's average direction:
// - environment maps and irradiance volumes, with the highlight widened by
//   the spread;
// - rectangular area lights.
//
// Left out, because impostors never have them:
// - lightmaps, which need a lightmapped mesh;
// - clearcoat, anisotropy and diffuse or specular transmission, which need
//   a material with those set.
//
// Left out, though Bevy has them:
// - textures projected by lights (the `LIGHT_TEXTURES` decals);
// - a sphere light's radius, which Bevy uses to widen and brighten its
//   highlight: every point and spot light lights the impostor as if its
//   radius were 0;
// - the atmosphere's dimming of directional light (`ATMOSPHERE`);
// - a specular tint: the reflectance is one value for all three channels;
// - Bevy's lookup table for the energy a highlight loses (`DFG_LUT`, off
//   unless Bevy's `dfg_lut` feature is on): the spread lighting always uses
//   Bevy's fitted curve instead.
//
// Emissive colour, the cluster debug view and the shadow cascade debug view
// are kept.

import bevy_pbr::render::{
    clustered_forward as clustering,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_bindings as view_bindings,
    mesh_view_types,
    pbr_functions,
    pbr_lighting as lighting,
    pbr_lighting::LAYER_BASE,
    pbr_types::PbrInput,
    shadows,
};
@if(ENVIRONMENT_MAP) import bevy_pbr::light_probe::environment_map;
@if(IRRADIANCE_VOLUME) import bevy_pbr::light_probe::irradiance_volume;
import package::shaders::lighting::{SpreadMaterial, SpreadSurface, spread_ambient, spread_light, spread_surface};
import package::shaders::surface::ImpostorMaterial;

/// The lit colour of an impostor fragment, before Bevy's fog and other
/// post-lighting steps (`main_pass_post_lighting_processing`), which the
/// caller applies.
///
/// - `in` is the fragment as Bevy's `pbr_input_from_standard_material`
///   makes it, with `N` and `world_normal` the surface's unit normal, its
///   position the surface's, and its base colour the impostor's.
/// - `normal_length` is how long the surface's average normal was, 0 to 1:
///   1 lights it as one smooth surface, exactly as Bevy would.
/// - `material` is the surface's material; its roughness is perceptual, as
///   `StandardMaterial`'s is, and its occlusion multiplies `in`'s diffuse
///   occlusion.
fn lit_impostor(in: PbrInput, normal_length: f32, material: ImpostorMaterial) -> vec4<f32> {
    // The surfaces, as this viewer sees them.
    let base_color = in.material.base_color;
    let surface = spread_surface(
        in.N,
        normal_length,
        in.V,
        SpreadMaterial(base_color.rgb, material.roughness, material.reflectance, material.metallic),
    );
    let diffuse_occlusion = in.diffuse_occlusion * material.occlusion;
    let specular_occlusion = in.specular_occlusion;
    let receives_shadows = (in.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u;

    // The clustered lights that may reach this fragment, found as Bevy
    // finds them.
    let view_z = dot(vec4<f32>(
        view_bindings::view.view_from_world[0].z,
        view_bindings::view.view_from_world[1].z,
        view_bindings::view.view_from_world[2].z,
        view_bindings::view.view_from_world[3].z
    ), in.world_position);
    let cluster_index = clustering::view_fragment_cluster_index(in.frag_coord.xy, view_z, in.is_orthographic);
    var ranges = clustering::unpack_clusterable_object_index_ranges(cluster_index);

    var direct = vec3<f32>(0.0);

    // Point lights.
    for (var i = ranges.first_point_light_index_offset; i < ranges.first_spot_light_index_offset; i += 1u) {
        let light_id = clustering::get_clusterable_object_id(i);
        let light = &view_bindings::clustered_lights.data[light_id];
        var shadow = 1.0;
        if receives_shadows
                && ((*light).flags & mesh_view_types::POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
            shadow = shadows::fetch_point_shadow(light_id, in.world_position, in.world_normal, in.frag_coord.xy);
        }
        let to_light = normalize((*light).position_radius.xyz - in.world_position.xyz);
        shadow *= clustered_contact_shadow(in, light_id, shadow, to_light);
        direct += clustered_light(surface, light_id, in.world_position.xyz) * shadow;
    }

    // Spot lights: point lights narrowed to their cone.
    for (var i = ranges.first_spot_light_index_offset; i < ranges.first_rect_light_index_offset; i += 1u) {
        let light_id = clustering::get_clusterable_object_id(i);
        let light = &view_bindings::clustered_lights.data[light_id];
        var shadow = 1.0;
        if receives_shadows
                && ((*light).flags & mesh_view_types::POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
            shadow = shadows::fetch_spot_shadow(
                light_id,
                in.world_position,
                in.world_normal,
                (*light).shadow_map_near_z,
                in.frag_coord.xy,
            );
        }
        let to_light = normalize((*light).position_radius.xyz - in.world_position.xyz);
        shadow *= clustered_contact_shadow(in, light_id, shadow, to_light);
        direct += clustered_light(surface, light_id, in.world_position.xyz)
            * spot_falloff(light_id, to_light) * shadow;
    }

    // Directional lights.
    for (var i = 0u; i < view_bindings::lights.n_directional_lights; i += 1u) {
        let light = &view_bindings::lights.directional_lights[i];
        var shadow = 1.0;
        if receives_shadows {
            // The factor applies even to lights without a shadow map.
            shadow = in.directional_shadow_factor;
            if ((*light).flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
                shadow *= shadows::fetch_directional_shadow(i, in.world_position, in.world_normal, view_z, in.frag_coord.xy);
            }
        }
        let to_light = (*light).direction_to_light.xyz;
@if(CONTACT_SHADOWS && DEPTH_PREPASS)
        if receives_shadows && shadow > 0.0
                && ((*light).flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_CONTACT_SHADOWS_ENABLED_BIT) != 0u {
            shadow *= contact_shadow(in, to_light);
        }
        var light_contribution = spread_light(surface, to_light) * (*light).color.rgb;
@if(DIRECTIONAL_LIGHT_SHADOW_MAP_DEBUG_CASCADES)
        light_contribution = shadows::cascade_debug_visualization(light_contribution, i, view_z);
        direct += light_contribution * shadow;
    }

    // Bevy's own lighting at the average direction, for the lights the
    // spread doesn't cover.
@if(AREA_LIGHT_LUTS || ENVIRONMENT_MAP)
    var axis = axis_input(in, surface, material);

    // Rectangular area lights.
@if(AREA_LIGHT_LUTS) {
@if(AVAILABLE_STORAGE_BUFFER_BINDINGS__GE_3)
    let rect_light_start = ranges.first_rect_light_index_offset;
@if(AVAILABLE_STORAGE_BUFFER_BINDINGS__GE_3)
    let rect_light_end = ranges.first_reflection_probe_index_offset;
@if(!AVAILABLE_STORAGE_BUFFER_BINDINGS__GE_3)
    let rect_light_start = 0u;
@if(!AVAILABLE_STORAGE_BUFFER_BINDINGS__GE_3)
    let rect_light_end = view_bindings::lights.n_rect_lights;
    for (var i = rect_light_start; i < rect_light_end; i += 1u) {
@if(AVAILABLE_STORAGE_BUFFER_BINDINGS__GE_3)
        var light = lighting::unpack_clustered_rect_light(clustering::get_clusterable_object_id(i));
@if(!AVAILABLE_STORAGE_BUFFER_BINDINGS__GE_3)
        var light = view_bindings::lights.rect_lights[i];
        direct += lighting::rect_light(&light, &axis, true);
    }
}

    // Indirect light: an irradiance volume if there is one, else the
    // environment map's diffuse light; then the environment map's
    // reflections and ambient light.
    var indirect = vec3<f32>(0.0);
    var found_diffuse_indirect = false;
@if(IRRADIANCE_VOLUME) {
    indirect += irradiance_volume::irradiance_volume_light(in.world_position.xyz, in.N, &ranges)
        * surface.diffuse_color * diffuse_occlusion;
    found_diffuse_indirect = true;
}
@if(ENVIRONMENT_MAP) {
    // Screen-space reflections add the reflections themselves.
@if(SCREEN_SPACE_REFLECTIONS)
    let use_ssr = surface.wide_perceptual <= view_bindings::ssr_settings.max_perceptual_roughness
        && surface.wide_perceptual >= view_bindings::ssr_settings.min_perceptual_roughness;
@else
    let use_ssr = false;
    let environment = environment_map::environment_map_light(&axis, &ranges, found_diffuse_indirect);
    indirect += environment.diffuse * diffuse_occlusion;
    if !use_ssr {
        indirect += environment.specular * specular_occlusion;
    }
}
    indirect += spread_ambient(surface) * view_bindings::lights.ambient_color.rgb * diffuse_occlusion;

    // Emissive colour, then the total, as Bevy adds them.
    let emissive = in.material.emissive;
    let emissive_light = emissive.rgb * base_color.a * mix(1.0, view_bindings::view.exposure, emissive.a);
    let color = vec4<f32>(view_bindings::view.exposure * (direct + indirect) + emissive_light, base_color.a);
    return clustering::cluster_debug_visualization(color, view_z, in.is_orthographic, ranges, cluster_index);
}

/// The light a clustered point or spot light `light_id` sends to the
/// surfaces at `position`, before its shadow and a spot light's cone:
/// treated as a point, dimmed with distance as Bevy dims it.
fn clustered_light(surface: SpreadSurface, light_id: u32, position: vec3<f32>) -> vec3<f32> {
    let light = &view_bindings::clustered_lights.data[light_id];
    let to_light = (*light).position_radius.xyz - position;
    let distance_squared = dot(to_light, to_light);
    let attenuation = lighting::getDistanceAttenuation(distance_squared, (*light).color_inverse_square_range.w);
    return spread_light(surface, normalize(to_light)) * (*light).color_inverse_square_range.rgb * attenuation;
}

/// How much of spot light `light_id`'s light reaches a point in direction
/// `-to_light` from it, 0 outside its cone to 1 inside its inner cone.
///
/// The same as Bevy's `spot_light` in `pbr_lighting.wesl`, which
/// doesn't offer it on its own.
fn spot_falloff(light_id: u32, to_light: vec3<f32>) -> f32 {
    let light = &view_bindings::clustered_lights.data[light_id];
    // The spot's direction, from x and z and the sign of y.
    var spot_dir = vec3<f32>((*light).light_custom_data.x, 0.0, (*light).light_custom_data.y);
    spot_dir.y = sqrt(max(0.0, 1.0 - spot_dir.x * spot_dir.x - spot_dir.z * spot_dir.z));
    if ((*light).flags & mesh_view_types::POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE) != 0u {
        spot_dir.y = -spot_dir.y;
    }
    let cd = dot(-spot_dir, to_light);
    let attenuation = saturate(cd * (*light).light_custom_data.z + (*light).light_custom_data.w);
    return attenuation * attenuation;
}

/// The contact shadow of clustered light `light_id`, lying in direction
/// `to_light`, where its shadow map gives `shadow`; 1 where contact shadows
/// are off.
fn clustered_contact_shadow(in: PbrInput, light_id: u32, shadow: f32, to_light: vec3<f32>) -> f32 {
@if(CONTACT_SHADOWS && DEPTH_PREPASS) {
    let receives_shadows = (in.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u;
    let flags = view_bindings::clustered_lights.data[light_id].flags;
    if receives_shadows && shadow > 0.0
            && (flags & mesh_view_types::POINT_LIGHT_FLAGS_CONTACT_SHADOWS_ENABLED_BIT) != 0u {
        return contact_shadow(in, to_light);
    }
}
    return 1.0;
}

/// Bevy's contact shadow towards `to_light`, where the view has contact
/// shadows on; 1 where it doesn't.
@if(CONTACT_SHADOWS && DEPTH_PREPASS)
fn contact_shadow(in: PbrInput, to_light: vec3<f32>) -> f32 {
    let steps = view_bindings::contact_shadows_settings.linear_steps;
    if steps == 0u {
        return 1.0;
    }
    return pbr_functions::calculate_contact_shadow(in.world_position.xyz, in.frag_coord.xy, to_light, steps);
}

/// Bevy's lighting input for one surface facing the spread's average
/// direction, with the highlight widened by the spread.
fn axis_input(in: PbrInput, surface: SpreadSurface, material: ImpostorMaterial) -> lighting::LightingInput {
    var out: lighting::LightingInput;
    out.layers[LAYER_BASE].NdotV = surface.NdotV;
    out.layers[LAYER_BASE].N = surface.direction;
    out.layers[LAYER_BASE].R = reflect(-in.V, surface.direction);
    out.layers[LAYER_BASE].perceptual_roughness = surface.wide_perceptual;
    out.layers[LAYER_BASE].roughness = surface.wide;
    out.P = in.world_position.xyz;
    out.V = in.V;
    out.diffuse_color = surface.diffuse_color;
    out.metallic = material.metallic;
    out.F0_dielectric = pbr_functions::calculate_F0_dielectric(vec3<f32>(material.reflectance));
    out.F0_metallic = in.material.base_color.rgb;
    out.F_ab = lighting::F_AB(surface.wide_perceptual, surface.NdotV);
    return out;
}
