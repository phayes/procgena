// How a surface looks under a clear sky, or in even white light.

import package::sky::{SUNLIGHT, mirrored, skylight};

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

// What a pixel stores for `develop.wesl`.
struct Lit {
    // Light from the sun with its mapped visibility in alpha. Unlit
    // pixels store zero visibility. Multisampled cards use alpha for coverage.
    @location(0) direct: vec4f,
    // Light from the sky and the ground, which surroundings can block. Then how
    // much of its light the surface passes on, by reflecting it or letting it
    // through: bright things light up the gaps between them.
    @location(1) ambient: vec4f,
}

// Returns a colour that is stored as it is.
fn unlit(colour: vec3f) -> Lit {
    return Lit(vec4f(colour, 0), vec4f(0, 0, 0, 1));
}

// How much of the light from all around a surface mirrors, as a scale and an
// offset for its colour when seen straight on. `facing` is the cosine of the
// angle it is seen at. After Karis, "Physically Based Shading on Mobile".
fn mirror_share(roughness: f32, facing: f32) -> vec2f {
    let r = roughness * vec4f(-1, -0.0275, -0.572, 0.022) + vec4f(1, 0.0425, 1.04, -0.04);
    let a = min(r.x * r.x, exp2(-9.28 * facing)) * r.x + r.y;
    return vec2f(-1.04, 1.04) * a + r.zw;
}

// Returns the share of the sun's light that a surface mirrors to the camera.
// `base` is its colour when seen straight on.
fn glint(base: vec3f, roughness: f32, n: vec3f, eye: vec3f, sun: vec3f) -> vec3f {
    let middle = normalize(eye + sun);
    let facing_sun = saturate(dot(n, sun));
    let facing_eye = max(abs(dot(n, eye)), 0.05);
    let a = roughness * roughness;
    let a2 = a * a;
    let spread = pow(saturate(dot(n, middle)), 2.0) * (a2 - 1.0) + 1.0;
    let visible = 0.5 / mix(2.0 * facing_sun * facing_eye, facing_sun + facing_eye, a);
    let edge = pow(1.0 - saturate(dot(eye, middle)), 5.0);
    return (base + (1.0 - base) * edge) * (a2 / (spread * spread) * visible * facing_sun);
}

// Returns the light that a surface facing `n` sends outdoors in the direction
// `eye`. `sun` points to the sun, and `sunlight` is its strength there: 1 in
// full sun and 0 in full shadow.
fn outdoors(own: Substance, n: vec3f, eye: vec3f, sun: vec3f, sunlight: f32) -> Lit {
    let sunshine = SUNLIGHT * sunlight;
    let rough = clamp(own.roughness, 0.16, 1.0);
    let base = mix(vec3f(0.04), own.albedo, own.metallic);
    let matte = own.albedo * (1.0 - own.metallic);

    // Light that passes through a leaf has a purer colour than light that it
    // reflects. More of it goes straight on than to the sides.
    let brightest = max(max(own.albedo.r, own.albedo.g), max(own.albedo.b, 1e-3));
    let through = own.transmission * matte * mix(vec3f(1), own.albedo / brightest, 0.65);
    let toward = dot(n, sun);
    let ahead = 0.75 + 0.9 * pow(saturate(-dot(eye, sun)), 4.0);

    // Light also spreads a little way around the edge of the shadow.
    let wrap = 0.35 * own.transmission;
    let front = saturate((toward + wrap) / (1.0 + wrap));
    let direct = sunshine * (matte * front + through * max(-toward, 0.0) * ahead
        + min(glint(base, rough, n, eye, sun), vec3f(4)));

    // The sky lights both sides, and glossy surfaces mirror it.
    let share = mirror_share(rough, saturate(abs(dot(n, eye))));
    let ray = reflect(-eye, n);
    // Leaves stand among other leaves, so they only mirror the sky above them.
    let among = 0.9 * step(1e-4, own.transmission) * (1.0 - smoothstep(0.0, 0.8, ray.y));
    let around = mix(mirrored(ray, sun, rough), 0.5 * (matte + through), among);
    let ambient = matte * skylight(n, sun) + through * skylight(-n, sun)
        + (base * share.x + share.y) * around;
    let bright = max(max(matte.r + through.r, matte.g + through.g), matte.b + through.b);
    return Lit(vec4f(direct, 1), vec4f(ambient, saturate(bright)));
}

// The same in white light that comes from all around, with some more from where
// the sun is. A surface that faces the sun has about its own colour.
fn neutral(own: Substance, n: vec3f, eye: vec3f, sun: vec3f, sunlight: f32) -> Lit {
    let key = 0.55 * sunlight;
    let rough = clamp(own.roughness, 0.16, 1.0);
    let base = mix(vec3f(0.04), own.albedo, own.metallic);
    let matte = own.albedo * (1.0 - own.metallic);
    let toward = dot(n, sun);
    let around = 0.42 + 0.08 * n.y;
    let back = own.transmission * max(-toward, 0.0);
    let share = mirror_share(rough, saturate(abs(dot(n, eye))));
    // Too much white gloss would hide the colours of dark things.
    return unlit(matte * (around + key * (max(toward, 0.0) + back))
        + (base * share.x + share.y) * 0.4 * around
        + key * min(glint(base, rough, n, eye, sun), vec3f(2)));
}
