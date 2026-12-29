// Draws the voxels that replace leaves and thin branches at a distance.
import package::lodlets::gbuffer::store;
import lodlets::draw::voxlets::{
    Box, VoxelHit, box_corner, camera_hit, drawn_depth, object_words, shadow_hit,
};

struct StoredHit {
    @location(0) albedo: vec4f,
    @location(1) finish: vec4f,
    @builtin(frag_depth) depth: f32,
}

@vertex
fn vertex(@builtin(instance_index) instance: u32, @builtin(vertex_index) index: u32) -> Box {
    return box_corner(instance, index);
}

// No voxel is nearer than its box, so GPUs with early depth tests can skip boxes
// behind other things.
@if(early_depth) @fragment @early_depth_test(less_equal)
fn camera(in: Box) -> StoredHit { return stored(in, camera_hit(in, 0.0)); }
@if(!early_depth) @fragment
fn camera(in: Box) -> StoredHit { return stored(in, camera_hit(in, 0.0)); }

// Stops rays at surfaces that are already drawn.
@if(early_depth) @fragment @early_depth_test(less_equal)
fn clipped(in: Box) -> StoredHit { return stored(in, camera_hit(in, drawn_depth(in))); }
@if(!early_depth) @fragment
fn clipped(in: Box) -> StoredHit { return stored(in, camera_hit(in, drawn_depth(in))); }

// Voxels don't tell leaves from the few thin twigs between them, so light
// passes through both. They don't keep the roughness either.
fn stored(in: Box, hit: VoxelHit) -> StoredHit {
    let custom = bitcast<vec2f>(object_words(in));
    var surface = hit.surface;
    surface.roughness = custom.y;
    let own = store(surface, custom.x);
    return StoredHit(own.albedo, own.finish, hit.depth);
}

@if(early_depth) @fragment @early_depth_test(less_equal)
fn shadow(in: Box) -> @builtin(frag_depth) f32 { return shadow_hit(in); }
@if(!early_depth) @fragment
fn shadow(in: Box) -> @builtin(frag_depth) f32 { return shadow_hit(in); }
