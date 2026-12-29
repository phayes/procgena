// Draws the triangles of placed objects.
import package::lodlets::gbuffer::{Stored, store};
import package::pattern::{Pattern, patterned};
import lodlets::draw::meshlets::{
    Corner, ShadowCorner, casts_no_shadow, clamped_shadow_corner, corner, given_away, is_hole,
    object_words, shadow_corner, surface,
};
import lodlets::surface::Surface;

@vertex
fn vertex(@builtin(instance_index) instance: u32, @builtin(vertex_index) index: u32) -> Corner {
    return corner(instance, index);
}

// For triangles that cover all of their pixels.
@fragment
fn solid(in: Corner, @builtin(front_facing) front: bool) -> Stored {
    return store(surface(in, front), 0.0);
}

// For triangles with holes, and for those that are turning into voxels.
@fragment
fn tested(in: Corner, @builtin(front_facing) front: bool) -> Stored {
    let own = surface(in, front);
    if is_hole(own.alpha) || given_away(in) { discard; }
    return store(own, 0.0);
}

// How much light passes through the thin parts of the object.
fn transmission(in: Corner) -> f32 { return bitcast<f32>(object_words(in).x); }

// The same two for leaves, and other materials that let light through.
@fragment
fn thin_solid(in: Corner, @builtin(front_facing) front: bool) -> Stored {
    return store(surface(in, front), transmission(in));
}

@fragment
fn thin_tested(in: Corner, @builtin(front_facing) front: bool) -> Stored {
    let own = surface(in, front);
    if is_hole(own.alpha) || given_away(in) { discard; }
    return store(own, transmission(in));
}

// The material of mushrooms and stones that have a pattern.
struct Look {
    pattern: Pattern,
    // Which material, as `patterned` counts them.
    kind: u32,
}

@group(3) @binding(0) var<uniform> look: Look;
@group(3) @binding(1) var surface_map: texture_2d<f32>;
@group(3) @binding(2) var secondary_map: texture_2d<f32>;
@group(3) @binding(3) var around: sampler;

fn decorated(in: Corner, front: bool) -> Surface {
    var own = surface(in, front);
    // Placed objects never move, so their patterns can follow the world.
    own.color = patterned(
        look.pattern, look.kind, own.color, in.world, own.normal, in.uv.x, surface_map,
        secondary_map, around,
    );
    return own;
}

@fragment
fn patterned_solid(in: Corner, @builtin(front_facing) front: bool) -> Stored {
    return store(decorated(in, front), transmission(in));
}

@fragment
fn patterned_tested(in: Corner, @builtin(front_facing) front: bool) -> Stored {
    let own = decorated(in, front);
    if is_hole(own.alpha) || given_away(in) { discard; }
    return store(own, transmission(in));
}

@vertex
fn shadow(@builtin(instance_index) instance: u32, @builtin(vertex_index) index: u32) -> ShadowCorner {
    return shadow_corner(instance, index);
}

@fragment
fn shadow_tested(in: ShadowCorner) {
    if casts_no_shadow(in) { discard; }
}

// For GPUs that always cut off triangles in front of the near plane.
@vertex
fn shadow_clamped(@builtin(instance_index) instance: u32, @builtin(vertex_index) index: u32) -> ShadowCorner {
    return clamped_shadow_corner(instance, index);
}

@fragment
fn shadow_depth(in: ShadowCorner) -> @builtin(frag_depth) f32 {
    if casts_no_shadow(in) { discard; }
    return in.depth;
}
