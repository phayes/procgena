// Draws the voxels that replace leaves and thin branches at a distance.
import package::lodlets::gbuffer::store;
import voxlets::hits::{Box, VoxelHit, box_corner, camera_hit, drawn_depth, shadow_hit};
import voxlets::voxels::items;

struct StoredHit {
    @location(0) albedo: vec4f,
    @location(1) finish: vec4f,
    @builtin(frag_depth) depth: f32,
}

@vertex
fn vertex(@builtin(instance_index) instance: u32, @builtin(vertex_index) index: u32) -> Box {
    return box_corner(instance, index);
}

// No voxel is nearer than its box, so the GPU can skip boxes behind other things.
@fragment @early_depth_test(less_equal)
fn camera(in: Box) -> StoredHit { return stored(in, camera_hit(in, 0.0)); }

// Stops rays at surfaces that are already drawn.
@fragment @early_depth_test(less_equal)
fn clipped(in: Box) -> StoredHit { return stored(in, camera_hit(in, drawn_depth(in))); }

// Voxels don't tell leaves from the few thin twigs between them, so light
// passes through both. They don't keep the roughness either.
fn stored(in: Box, hit: VoxelHit) -> StoredHit {
    let custom = bitcast<vec2f>(items[in.item].custom);
    var surface = hit.surface;
    surface.roughness = custom.y;
    let own = store(surface, custom.x);
    return StoredHit(own.albedo, own.finish, hit.depth);
}

@fragment @early_depth_test(less_equal)
fn shadow(in: Box) -> @builtin(frag_depth) f32 { return shadow_hit(in); }
