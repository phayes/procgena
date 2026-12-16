import package::flora_paint_common::{p, Texel, surface_noise};

// Porous stone. Fine chips break the walls of larger gas pockets.
fn paint_pumice(uv: vec2f) -> Texel {
    let diagonal = vec2f(uv.x + uv.y, uv.x - uv.y);
    let sand = surface_noise(uv, 218.);
    let dust = surface_noise(diagonal + 0.3, 321.);
    let chip = vec2f(surface_noise(diagonal, 76.), surface_noise(uv, 129.));
    let bend = vec2f(surface_noise(uv, 51.), surface_noise(diagonal, 43.));
    let q = uv + p.groove_scale * p.weathering *
        (0.019 * bend + 0.009 * chip + 0.003 * vec2f(sand, dust));
    let mass = surface_noise(q, 28.) + 0.66 * surface_noise(q.yx + 0.23, 46.);
    let bed = surface_noise(q + 0.47, 16.) + 0.74 * surface_noise(q, 71.);
    let wall = mass + 0.63 * bed + 0.39 * chip.x + 0.22 * sand;
    let pit = smoothstep(0.45, 0.82, -wall + 0.3 * p.scars);
    let edge = 1. - smoothstep(0., 0.13, abs(wall + 0.39));
    let grit = p.grain * (0.67 * chip.y + sand + 1.22 * dust);
    let salt = smoothstep(0.79, 1.12, chip.x + 0.53 * grit + 0.45 * bend.y);
    let mineral = smoothstep(0.12, 0.89, p.coverage + bend.x + 0.64 * chip.y + 0.39 * grit);
    let stone = mix(mix(p.bark, p.accent, mineral), p.highlight, salt);
    let tone = 0.035 * mass + 0.022 * bed + 0.083 * grit
        + 0.041 * chip.x + 0.024 * edge - 0.034 * pit;
    let rgb = p.bark + p.contrast * (stone - p.bark + tone);
    let h = 0.52 + 0.26 * mass + 0.135 * bed + 0.076 * chip.x
        + 0.052 * grit - 0.049 * pit + 0.019 * edge;
    let ao = 0.96 + 0.041 * grit - 0.17 * pit + 0.034 * wall;
    let rough = p.roughness - 0.72 * tone - 0.055 * salt;
    return Texel(vec4f(rgb, 1.), vec3f(ao, rough, 0.), h * p.ridges);
}
