// The camera impostors are drawn for, from Bevy's current view.

import bevy_pbr::render::mesh_view_bindings::view;
import package::shaders::place::ImpostorCamera;

/// The current view as the impostor placement and surface see it. A shadow
/// view, whose LOD position is another camera's, is marked as a shadow
/// camera.
fn impostor_camera() -> ImpostorCamera {
    var camera: ImpostorCamera;
    camera.position = view.world_position;
    camera.backward = view.world_from_view[2].xyz;
    camera.orthographic = view.clip_from_view[3][3] == 1.0;
    camera.shadow = any(view.lod_view_world_position != view.world_position);
    camera.clip_from_world = view.clip_from_world;
    return camera;
}
