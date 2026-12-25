// Per-instance transforms, and the dithered switch between a specimen's
// levels of detail.

import package::camera::{bounds, camera};

struct InstanceTransform {
    @location(7) x: vec4f,
    @location(8) y: vec4f,
    @location(9) z: vec4f,
    @location(10) w: vec4f,
}

fn transform(t: InstanceTransform) -> mat4x4f {
    return mat4x4f(t.x, t.y, t.z, t.w);
}

// The entry's sink is already in the translation. Lower the instance
// vertically by its scaled specimen depth, including on sloping ground.
fn placed(t: InstanceTransform, p: vec3f) -> vec3f {
    var pos = (transform(t) * vec4f(p, 1)).xyz;
    pos.y -= bounds.embed_depth * bounds.embed_scale * length(t.y.xyz);
    return pos;
}

// Flora keeps the original material batches. Picking, highlighting and
// shadow isolation use the botanical class and the source ordinal.
fn semantic(part: u32, binding: vec2u) -> u32 {
    let kind = binding.y >> 24u;
    return select(part, kind, kind > 0u && kind <= 17u);
}

// A negative mask isolates the selection, a positive one dims its neighbours.
fn visible(position: vec4f, part: u32) -> vec4f {
    let excluded = camera.selection.y < 0.0 && (u32(abs(camera.selection.y)) & (1u << part)) == 0u;
    return select(position, vec4f(2.0, 2.0, 2.0, 1.0), excluded);
}

// Both draws carry the same mesh weight in the affine matrix's unused
// x.w. Use complementary pixels in colour, selection and light space.
fn dither(pixel: vec2f) -> f32 {
    return fract(52.982 * fract(dot(floor(pixel), vec2f(0.06711056, 0.00583715))) + camera.lens.y);
}

fn transition(fade: f32, pixel: vec2f) {
    // A negative weight marks the farther mesh in a two-mesh transition.
    if fade != 0.0 && (dither(pixel) < abs(fade)) == (camera.entry.z > 0.0 || fade < 0.0) {
        discard;
    }
}
