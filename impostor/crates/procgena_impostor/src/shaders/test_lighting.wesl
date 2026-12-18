// Tests only: runs `lighting.wesl` on each case, beside the truth it
// stands for, so `tests/lighting.rs` can measure its error.
//
// The truth is the lighting of a single surface (a length of 1, which the
// procgena_impostor_bevy tests check against Bevy's own) averaged over the cone
// of directions the length fixes, keeping only the directions that face the
// viewer. The directions are spread evenly over the cone, in rings of equal
// area turned by the golden angle.

import package::lighting::{SpreadMaterial, spread_ambient, spread_light, spread_surface, stored_length};
import constants::LINE;

// One case: the average direction and its length, the directions to the
// light and the viewer, and the material.
struct Case {
    direction: vec3f,
    mean_length: f32,
    to_light: vec3f,
    perceptual_roughness: f32,
    to_viewer: vec3f,
    reflectance: f32,
    base_color: vec3f,
    metallic: f32,
}

@group(0) @binding(0) var<storage, read> cases: array<Case>;
// Per case, seven vectors: the light from `spread_light`, its truth (with the
// share of directions the viewer sees in w) and its value from an 8-bit
// stored normal (with the raw stored length in w); then the same three for
// `spread_ambient`; then the light from the 8-bit normal with its raw
// length.
@group(0) @binding(1) var<storage, read_write> results: array<vec4f>;

// Directions averaged over for each truth.
const SAMPLES: u32 = 16384u;

@compute @workgroup_size(LINE)
fn run(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= arrayLength(&cases) {return;}
    let k = cases[i];
    let m = SpreadMaterial(k.base_color, k.perceptual_roughness, k.reflectance, k.metallic);
    let base = i * 7u;

    // The model.
    let model = spread_surface(k.direction, k.mean_length, k.to_viewer, m);
    results[base] = vec4f(spread_light(model, k.to_light), 0.);
    results[base + 3u] = vec4f(spread_ambient(model), 0.);

    // The truth: single surfaces over the seen part of the cone.
    let c = 2. * clamp(k.mean_length, 0., 1.) - 1.;
    var side = cross(k.direction, vec3f(0., 1., 0.));
    if dot(side, side) < 1e-6 {side = cross(k.direction, vec3f(1., 0., 0.));}
    side = normalize(side);
    let up = cross(k.direction, side);
    var light = vec3f(0.);
    var ambient = vec3f(0.);
    var seen = 0u;
    for (var s = 0u; s < SAMPLES; s++) {
        let z = 1. - (f32(s) + .5) / f32(SAMPLES) * (1. - c);
        let around = f32(s) * 2.39996323;
        let r = sqrt(max(1. - z * z, 0.));
        let n = k.direction * z + (side * cos(around) + up * sin(around)) * r;
        if dot(n, k.to_viewer) <= 0. {continue;}
        seen++;
        let single = spread_surface(n, 1., k.to_viewer, m);
        light += spread_light(single, k.to_light);
        ambient += spread_ambient(single);
    }
    let count = f32(max(seen, 1u));
    results[base + 1u] = vec4f(light / count, f32(seen) / f32(SAMPLES));
    results[base + 4u] = vec4f(ambient / count, 0.);

    // The model from the normal as an 8-bit atlas stores it: the average
    // normal packed as `n * 0.5 + 0.5`, one byte per axis. Its length is
    // read as `stored_length`, which adds the rounding's largest error so a
    // unit normal reads as 1; the raw length goes in slot 6.
    let stored = round((k.direction * k.mean_length * .5 + .5) * 255.) / 255. * 2. - 1.;
    let raw_length = length(stored);
    let stored_direction = select(k.direction, stored / raw_length, raw_length > 0.);
    let read_length = stored_length(raw_length);
    let read = spread_surface(stored_direction, read_length, k.to_viewer, m);
    let raw = spread_surface(stored_direction, raw_length, k.to_viewer, m);
    results[base + 2u] = vec4f(spread_light(read, k.to_light), raw_length);
    results[base + 5u] = vec4f(spread_ambient(read), 0.);
    results[base + 6u] = vec4f(spread_light(raw, k.to_light), 0.);
}
