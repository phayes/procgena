// The sun's shadow map, shared by every stage pass that receives shadows.

import package::camera::camera;

@group(0) @binding(2)
var shadow: texture_depth_2d;
@group(0) @binding(3)
var comparison: sampler_comparison;

fn shadow_tap(i: f32, radius: f32, uv: vec2f, z: f32) -> f32 {
    let angle = i * 2.39996;
    let tap = vec2f(cos(angle), sin(angle)) * sqrt(i / 12.) * radius;
    return textureSampleCompareLevel(shadow, comparison, uv + tap, z + 0.00075);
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
    for (var i = 0; i < 12; i++) {
        sum += shadow_tap(f32(i), radius, uv, projected.z);
    }
    return sum / 12.0;
}
