import package::flora_paint_common::{p, Texel, surface_noise, noise};

fn paint_aggregate(uv:vec2f)->Texel {
    let bend = vec2f(surface_noise(uv, 13.0), surface_noise(uv.yx + 0.41, 15.0));
    let chip = vec2f(surface_noise(uv, 72.0), surface_noise(uv.yx + 0.12, 83.0));
    let q = uv + p.groove_scale * (0.021 * bend + 0.004 * chip);
    let mass = surface_noise(uv, 6.0) + 0.52 * surface_noise(uv + bend * 0.009, 12.0);
    let bed = surface_noise(q, 23.0);
    // Rotate the finer grain independently so compression of a bed
    // does not stretch its grains into parallel streaks.
    let diagonal = vec2f(uv.x + uv.y, uv.x - uv.y);
    let grit = surface_noise(diagonal, 104.0);
    let sand = surface_noise(uv + 0.18, 231.0);
    let dust = surface_noise(diagonal + 0.31, 257.0);
    let facet = 0.5 - abs(surface_noise(uv + 0.27, 146.0)) * 2.9;
    let fleck = p.grain * (0.52 * grit + 0.83 * sand + 1.11 * dust + 0.49 * facet);

    // Mineral-rich bands break up into narrow rims and scattered fragments.
    let band = 0.6 * surface_noise(q, 9.0) + bed + 0.45 * chip.x;
    let rim = 0.5 - abs(band) * 2.0;
    let mineral = smoothstep(0.47, 0.87, p.coverage + 0.37 * rim + 0.75 * fleck + 0.19 * chip.y);
    let pale = smoothstep(0.46, 0.81, surface_noise(q + 0.24, 17.0)
        + 0.35 * chip.y + 0.41 * fleck) * p.weathering;

    // Dissolution follows weak patches and short bedding fractures.
    let weak = surface_noise(q + 0.57, 28.0) + 0.66 * bed - 0.32 * mass;
    let fracture = surface_noise(q + 0.73, 55.0) + 0.49 * chip.y + 0.61 * grit;
    let pit = smoothstep(0.58, 0.90, weak + 0.42 * p.scars + 0.45 * fracture + 0.28 * fleck);
    let seam = noise(uv + bend * 0.006 + chip * 0.003, 9u, 88u);
    let cut = smoothstep(0.32, 0.54, surface_noise(q, 7.0) + 0.25 * bed)
        * smoothstep(0.64, 0.94, seam + 0.12 * fleck) * p.cracks;
    let cavity = max(pit, cut);
    let stain = smoothstep(0.03, 0.47, weak + 0.39 * fracture + 0.23 * fleck);
    let lip = smoothstep(0.1, 0.29, cavity) * (1.0 - smoothstep(0.29, 0.46, cavity));
    let tone = 0.131 * mass + 0.111 * band + 0.11 * fleck + 0.16 * lip
        + 0.033 * facet + 0.065 * fracture - (0.18 + 0.25 * p.scars) * cavity - 0.135 * (stain - 0.3);
    let stone = mix(mix(p.bark, p.accent, mineral), p.highlight, pale);
    let rgb = p.bark + p.contrast * (stone - p.bark + tone);
    let h = 0.56 + 0.34 * mass + 0.13 * bed + 0.071 * chip.x
        + 0.043 * grit + 0.035 * sand + 0.021 * dust + 0.018 * facet
        - 0.051 * stain - 0.13 * cavity + 0.024 * lip;
    let ao = saturate(0.958 + 0.125 * fleck + 0.05 * band - 0.28 * cavity);
    let rough = p.roughness - 0.105 * fleck - 0.075 * band + 0.12 * cavity;
    return Texel(vec4f(rgb, 1.0), vec3f(ao, rough, 0.0), h * p.ridges);
}
