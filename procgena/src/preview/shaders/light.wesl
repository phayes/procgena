// The sky, ground bounce and sun that light impostors and a Biome's ground.

import package::camera::{camera, toward_eye};
import package::shadow::visibility;

// Returns the light reaching a surface facing `n`. `sunlight` scales the
// sun's share, from 0 in full shadow to 1 in full sun.
fn illumination(n: vec3f, sunlight: f32) -> vec3f {
    let sky = vec3f(0.39, 0.45, 0.53) * (0.85 + 0.46 * n.y);
    return sky + vec3f(0.21, 0.13, 0.08) * (1.0 - n.y)
        + sunlight * max(dot(n, camera.sun.xyz), 0.0) * camera.sun.w * vec3f(1, 0.91, 0.79);
}

// What a surface is made of.
struct Substance {
    albedo: vec3f,
    // From 0 for a mirror to 1 for completely matte.
    roughness: f32,
    // From 0 for wood and stone to 1 for bare metal.
    metallic: f32,
    // How much light passes through from behind, from 0 to 1.
    transmission: f32,
}

// Returns the colour of a specimen's surface under the sky and the sun, shadows
// included. `p` is the point in the stage's frame and `n` its unit normal.
fn surface_light(p: vec3f, n: vec3f, own: Substance) -> vec3f {
    let sun = camera.sun.xyz;
    let eye = toward_eye(p);
    let scale = select(1.0, camera.entry.y, camera.entry.y > 0.0);
    let sunlight = visibility(p + n * (0.001 * scale), 0.0016);
    let light = max(dot(n, sun), 0.0) * sunlight;
    // The smooth normals of leaves and needles can point away from the camera.
    let rim = pow(1.0 - saturate(abs(dot(n, eye))), 3.0);
    let rough = saturate(own.roughness);
    let gloss = pow(saturate(dot(normalize(eye + sun), n)), mix(120.0, 9.0, rough)) * light;
    let reflection = mix(vec3f(0.31 - 0.26 * rough), own.albedo, own.metallic);
    let back = own.transmission * max(-dot(n, sun), 0.0) * camera.sun.w;
    return own.albedo * (illumination(n, sunlight) + back) + reflection * gloss + vec3f(0.06 * rim);
}
