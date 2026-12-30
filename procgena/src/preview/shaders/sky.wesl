// The clear sky of the Beautiful view: how it looks, and how it lights things.
// Light is in units where a white surface lit by 1 has the brightness 1.

const ZENITH = vec3f(0.11, 0.25, 0.60);
const HORIZON = vec3f(0.60, 0.74, 0.92);
// Sunlit ground, as things above it see it.
const GROUND = vec3f(0.22, 0.20, 0.155);
// What reaches a surface that faces the sun, at the view's usual intensity.
const SUNLIGHT = vec3f(2.05, 1.80, 1.44);

// Returns the light from the sky and the ground that reaches a matte surface
// facing `n`. `sun` points to the sun.
fn skylight(n: vec3f, sun: vec3f) -> vec3f {
    let above = vec3f(0.32, 0.40, 0.54);
    let open = 0.5 + 0.5 * n.y;
    // The sky is brighter and warmer around the sun.
    let glow = saturate(0.5 + 0.5 * dot(n, sun));
    return mix(GROUND, above, open) + vec3f(0.15, 0.12, 0.08) * glow * glow;
}

// Returns the brightness of the sky in the direction `ray`, without the sun
// itself. Below the horizon this is haze.
fn clear_sky(ray: vec3f, sun: vec3f) -> vec3f {
    let height = saturate(ray.y);
    let air = mix(HORIZON, ZENITH, pow(height, 0.5));
    let near = saturate(dot(ray, sun));
    return air + vec3f(0.34, 0.27, 0.16) * pow(near, 6.0);
}

// Returns what a surface of this roughness mirrors in the direction `ray`. A
// rough one blurs the sky and the ground together.
fn mirrored(ray: vec3f, sun: vec3f, roughness: f32) -> vec3f {
    let edge = 0.03 + 0.5 * roughness;
    // Thin bright clouds make gloss stand out more than an empty sky does.
    let sky = mix(clear_sky(ray, sun), vec3f(1.15, 1.18, 1.2), 0.55);
    let sharp = mix(GROUND, sky, smoothstep(-edge, edge, ray.y));
    return mix(sharp, skylight(ray, sun), roughness * roughness);
}
