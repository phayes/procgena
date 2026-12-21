// The sun's shadow map, shared by every stage pass that receives shadows.

import package::camera::camera;

@group(0) @binding(2)
var shadow: texture_depth_2d;
// Voxlets owns binding 3 when tracing a volume.
@if(vox_draw) @group(0) @binding(11) var comparison: sampler_comparison;
@if(!vox_draw) @group(0) @binding(3)
var comparison: sampler_comparison;

fn shadow_tap(i: f32, radius: f32, uv: vec2f, z: f32) -> f32 {
    let angle = i * 2.39996;
    let tap = vec2f(cos(angle), sin(angle)) * sqrt(i / 12.) * radius;
    return textureSampleCompareLevel(shadow, comparison, uv + tap, z - 0.00075);
}

// Returns how much of the sun reaches `p`, a point in the stage's frame,
// from 0 to 1. `radius` spreads the twelve taps over that much of the
// shadow map, as a fraction of its width. Points outside the map are lit.
fn visibility(p: vec3f, radius: f32) -> f32 {
    let projected = camera.light * vec4f(p, 1);
    let uv = projected.xy * vec2f(0.5, -0.5) + 0.5;
    if any(abs(uv - 0.5) > vec2f(0.495)) {
        return 1.0;
    }
    var sum = 0.;
    // Constant indices let the compiler fold the spiral offsets in
    // the four-sample Voxlets shader. Keep all twelve comparisons.
    @if(!vox_draw) for (var i = 0; i < 12; i++) {
        sum += shadow_tap(f32(i), radius, uv, projected.z);
    }
    @if(vox_draw) {
        sum += shadow_tap(0., radius, uv, projected.z);
        sum += shadow_tap(1., radius, uv, projected.z);
        sum += shadow_tap(2., radius, uv, projected.z);
        sum += shadow_tap(3., radius, uv, projected.z);
        sum += shadow_tap(4., radius, uv, projected.z);
        sum += shadow_tap(5., radius, uv, projected.z);
        sum += shadow_tap(6., radius, uv, projected.z);
        sum += shadow_tap(7., radius, uv, projected.z);
        sum += shadow_tap(8., radius, uv, projected.z);
        sum += shadow_tap(9., radius, uv, projected.z);
        sum += shadow_tap(10., radius, uv, projected.z);
        sum += shadow_tap(11., radius, uv, projected.z);
    }
    return sum / 12.0;
}
