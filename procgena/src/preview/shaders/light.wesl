// The sky, ground bounce and sun that light impostors and a Biome's ground.

import package::camera::camera;

// Returns the light reaching a surface facing `n`. `sunlight` scales the
// sun's share, from 0 in full shadow to 1 in full sun.
fn illumination(n: vec3f, sunlight: f32) -> vec3f {
    let sky = vec3f(0.39, 0.45, 0.53) * (0.85 + 0.46 * n.y);
    return sky + vec3f(0.21, 0.13, 0.08) * (1.0 - n.y)
        + sunlight * max(dot(n, camera.sun.xyz), 0.0) * camera.sun.w * vec3f(1, 0.91, 0.79);
}
