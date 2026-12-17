// The far canopy: tree crowns baked top-down into tiles, laid over a
// Biome's ground when the specimens are too small to draw one by one.

import package::camera::camera;
import package::light::illumination;
import package::maps::{leaf, repeat_sampler, secondary};

// Trilinear sampling merges the 128 m pages into 256 m, 512 m and
// larger groups. Offset the eye ray with the canopy's local height.
fn canopy_colour(xz: vec2f, soil: vec3f) -> vec3f {
    let uv = (xz - camera.tile.xy) / camera.tile.z;
    let level = max(log2(camera.tile.w / max(camera.lod.x, 0.0001)), 0.);
    let a = textureSampleLevel(leaf, repeat_sampler, uv, level);
    let d = textureSampleLevel(secondary, repeat_sampler, uv, level);
    let height = d.a * 64.0 / max(0.15,a.a);
    let offset = camera.eye.xz * height / (camera.tile.z * max(camera.eye.y,0.1));
    let b = textureSampleLevel(leaf, repeat_sampler, uv + offset, level);
    let e = textureSampleLevel(secondary, repeat_sampler, uv + offset, level);
    let albedo = mix(a,b,0.45);
    let surface_data = mix(d,e,0.45) / max(albedo.a, 0.01);
    let n = normalize(surface_data.xyz * 2.0 - 1.0 + vec3f(0,0.001,0));
    let ambient = soil * (1.0 - a.a * 0.45);
    return mix(soil,ambient * (1.-albedo.a) + albedo.rgb * illumination(n, 1.),camera.lod.y);
}
