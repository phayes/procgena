// What a caller's shader writes when it draws an impostor's first level:
// where a vertex lands in its view, and the normal and depth texel and the
// material texel of a fragment. Every caller that draws a first level
// writes its texels with these functions, so impostors from every caller
// store normals, depth and material the same way.
//
// The module needs no bindings and imports nothing.

/// The clip position of `point` drawn into one view of an impostor, for a
/// viewport that covers just that view.
///
/// `point` and `center` are in the object's own coordinates, `radius` is
/// half the view's width in the same units (the frame), and `basis` holds
/// the view's right, up and towards-the-viewer axes as `view_basis` gives
/// them. The frame's square maps to the viewport, and depth runs from 0 at
/// the frame's near side to 1 at its far side, so draw with a depth test
/// that keeps the lesser depth. Back faces keep their winding: a triangle
/// whose front faces the viewer is counter-clockwise on screen.
///
/// Returns the centre of the viewport, at depth 0.5, when `radius` is 0 or
/// less.
fn view_clip(point: vec3<f32>, center: vec3<f32>, radius: f32, basis: mat3x3<f32>) -> vec4<f32> {
    let offset = select(vec3<f32>(0.0), (point - center) / radius, radius > 0.0);
    let across = transpose(basis) * offset;
    return vec4<f32>(across.x, across.y, 0.5 - 0.5 * across.z, 1.0);
}

/// How far towards the viewer a fragment drawn at `view_clip`'s clip
/// position lies, from its depth (`@builtin(position).z`): -1 at the
/// frame's far side, 0 at its centre, 1 at its near side.
fn view_height(frag_depth: f32) -> f32 {
    return 1.0 - 2.0 * frag_depth;
}

/// The normal and depth texel of a fragment: `normal`, a unit vector in the
/// object's own coordinates, packed into 0–1 as `normal * 0.5 + 0.5` in
/// red, green and blue, and `height`, how far towards the viewer the
/// fragment lies from -1 to 1 (as `view_height` gives it), as depth in
/// alpha: 0 at the frame's far side and 1 at its near side.
fn detail_texel(normal: vec3<f32>, height: f32) -> vec4<f32> {
    return vec4<f32>(normal * 0.5 + 0.5, height * 0.5 + 0.5);
}

/// The material texel of a fragment: perceptual roughness, reflectance,
/// metallic and diffuse occlusion, each 0 to 1, in red, green, blue and
/// alpha. Reflectance is as Bevy's `StandardMaterial` takes it, where 0.5
/// is a 4% reflection head-on.
fn material_texel(roughness: f32, reflectance: f32, metallic: f32, occlusion: f32) -> vec4<f32> {
    return vec4<f32>(roughness, reflectance, metallic, occlusion);
}
