// The sun's shadow map, shared by every stage pass that receives shadows.

import package::camera::camera;

@group(0) @binding(2)
var shadow: texture_depth_2d;
// Voxlets owns binding 3 when tracing a volume.
@if(vox_draw) @group(0) @binding(11) var comparison: sampler_comparison;
@if(!vox_draw) @group(0) @binding(3)
var comparison: sampler_comparison;

// Returns how much of the sun reaches `p`, a point in the stage's frame,
// from 0 to 1. `radius` spreads the twelve taps over that much of the
// shadow map, as a fraction of its width. Points outside the map are lit.
fn visibility(p: vec3f, radius: f32) -> f32 {
    let projected = camera.light * vec4f(p, 1);
    let uv = projected.xy * vec2f(0.5, -0.5) + 0.5;
    if any(abs(uv - 0.5) > vec2f(0.495)) {
        return 1.0;
    }
    var sum = 0.0;
    for(var i = 0; i < 12; i++) {
        let a = f32(i) * 2.39996;
        let tap = vec2f(cos(a), sin(a)) * sqrt(f32(i) / 12.0) * radius;
        sum += textureSampleCompareLevel(shadow, comparison, uv + tap, projected.z - 0.00075);
    }
    return sum / 12.0;
}
