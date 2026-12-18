// The prepass twin of `fruit_impostor.wesl`: depth, normals and shadows of
// a cluster's impostor attached to a tree.

import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
import bevy_render::globals::Globals;
import procgena_core_bevy::shaders::instanced::{copy_record, copy_dither};
import procgena_impostor_bevy::shaders::common::impostor;
import procgena_impostor_bevy::shaders::vertex_prepass::impostor_prepass_vertex;
import package::shaders::fruit_impostor_place::{Attached, ClusterPlace, place_cluster};

/// The prepass view's time, as the tree's own prepass shader binds it.
@group(0) @binding(1) var<uniform> globals: Globals;

@vertex
fn vertex(in: Vertex, copy: Attached) -> VertexOutput {
    let record = copy_record(copy.instance);
    let vertex = decompress_vertex(in, record);
    let place: ClusterPlace = place_cluster(copy, record, globals.time);
    var out = impostor_prepass_vertex(
        impostor,
        vertex.position.xy,
        place.world_from_cluster,
        place.cluster_from_world,
        place.sway,
        record,
    );
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = copy_dither(copy.instance);
    return out;
}
