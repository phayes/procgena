import package::flora_paint_common::{p, Texel, surface_noise, rand};

// Scatter inclusions independently so a run of high lattice values
// cannot form a continuous winding ridge.
fn breccia_core(uv:vec2f)->f32 {
    let n = i32(round(26.0 / p.groove_scale));
    let at = fract(uv) * f32(n);
    var core = -1.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let offset = vec2i(x, y);
            let cell = (vec2i(at) + offset + vec2i(n)) % vec2i(n);
            let k = u32(cell.y * n + cell.x) * 3u;
            let center = vec2f(rand(p.seed, k), rand(p.seed, k + 1u));
            let distance_to_core = length(vec2f(offset) + center - fract(at));
            core = max(core, 0.27 + 0.46 * rand(p.seed, k + 2u) - distance_to_core);
        }
    }
    return core;
}

fn paint_breccia(uv:vec2f)->Texel {
    let warp = vec2f(surface_noise(uv, 15.0), surface_noise(uv.yx + 0.23, 19.0));
    let chip = vec2f(surface_noise(uv, 86.0), surface_noise(uv.yx + 0.37, 94.0));
    let q = uv + p.groove_scale * (warp * 0.018 + chip * 0.005);
    let bed = surface_noise(q, 6.0) + 0.61 * surface_noise(q + 0.17, 13.0);
    let diag = vec2f(uv.x - uv.y, uv.x + uv.y);
    let sand = surface_noise(diag, 141.0);
    let dust = surface_noise(uv + 0.41, 463.0);
    let grit = p.grain * (0.81 * sand + 0.78 * dust + 0.69 * surface_noise(uv, 121.0) + 0.52 * surface_noise(diag + 0.19, 223.0));

    // Erosion exposes hard fragments above the softer matrix.
    let cluster = surface_noise(q + 0.31, 10.0);
    let edge = breccia_core(q) + 0.38 * cluster + 0.17 * chip.x
        + 0.14 * grit + 0.55 * (p.coverage - 0.5);
    let fragment = smoothstep(0.26, 0.41, edge);
    let border = 1.0 - smoothstep(0.0, 0.07, abs(edge - 0.32));
    let dark = fragment * p.scars * smoothstep(-0.41, 0.12, warp.x + 0.36 * chip.y);
    let vein = smoothstep(0.24, 0.44, cluster + 0.27 * chip.y)
        * (1.0 - smoothstep(0.0, 0.028, abs(warp.y))) * p.cracks;

    // Granular deposits gather around exposed edges. Oxide stains follow
    // separate patches of fine grains in the surrounding matrix.
    let deposit = 0.34 * fragment + 0.49 * warp.y + 0.48 * chip.x + grit;
    let flake = smoothstep(0.29, 0.72, deposit) * p.weathering;
    let oxide = smoothstep(0.28, 0.52, surface_noise(q, 9.0) + 0.35 * chip.y)
        * smoothstep(0.05, 0.39, grit - 0.51 * sand) * p.weathering;
    let pale = smoothstep(0.39, 0.55, warp.x + 0.32 * grit) * p.lichen;
    let tone = 0.06 * bed + 0.08 * chip.y + 0.19 * grit - 0.24 * dark - 0.21 * vein;
    let stone = mix(p.bark + tone, p.accent + 0.09 * grit, 0.61 * flake);
    let color = mix(stone, p.highlight, oxide) + pale * vec3f(0.58, 0.64, 0.63);
    let h = 0.552 + 0.21 * bed + 0.058 * warp.x + 0.03 * chip.y
        + 0.061 * fragment + (0.061 + 0.038 * fragment) * grit - 0.06 * vein;
    let ao = 0.84 + 0.11 * grit - 0.15 * fragment - 0.14 * border - 0.32 * vein;
    let rough = p.roughness + 0.14 * dark + 0.054 * flake - 0.033 * grit;
    return Texel(vec4f(mix(p.bark, color, p.contrast), 1.0), vec3f(ao, rough, 0.0), h * p.ridges);
}
