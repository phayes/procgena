import package::flora_paint_common::{p, Texel, noise};

fn metal_frequency(rate:f32) -> u32 {
    return u32(round(rate / p.groove_scale));
}

fn paint_metal(uv:vec2f) -> Texel {
    let broad = metal_frequency(7.0);
    let mid = metal_frequency(29.0);
    let fine = metal_frequency(108.0);
    let grit = metal_frequency(380.0);

    // Brushing runs vertically. Keep the long direction on the short noise axis.
    let haze = noise(uv, broad, broad) - 0.5;
    let mottling = noise(uv + vec2f(0.31,0.67), mid, mid) - 0.5;
    let brush = noise(uv.yx, mid, grit) - 0.5;
    let streaks = noise(uv.yx + vec2f(0.72,0.15), broad, fine) - 0.5;
    let dust = noise(uv, grit, grit) - 0.5;
    let finish = 0.084*haze + 0.055*mottling + p.grain*(0.077*brush + 0.061*streaks + 0.052*dust);

    // Irregular clusters of pinholes sit inside broader dull areas.
    let tarnish = 0.36*noise(uv, mid, mid) + 0.27*noise(uv, fine, fine)
                + 0.37*(dust + 0.5);
    let wear = tarnish + 0.24*(p.weathering - 0.5);
    let pits = smoothstep(0.707, 0.823, wear);
    let dull = smoothstep(0.54, 0.84, wear);

    // An integer shear keeps the diagonal scratches continuous across the tile.
    let diagonal = vec2f(uv.x, uv.x + uv.y);
    let scratches = p.scars * smoothstep(0.86, 0.99, noise(diagonal, broad, grit));
    let tone = mix(p.bark + vec3f(finish + 0.09*scratches), p.accent, pits);
    let srgb = clamp(p.bark + p.contrast*(tone - p.bark), vec3f(0.0), vec3f(1.0));
    let rough = p.roughness + 0.35*(dull - 0.11) - finish + 0.31*scratches;
    // The sheet undulates over a larger scale than the brush lines.
    let plate = 0.045*mottling + 0.026*haze - 0.022*(dull-0.11);
    let height = 0.52 + plate + 0.003*p.grain*(dust + brush) - 0.011*pits - 0.004*scratches;
    return Texel(vec4f(srgb,1.0), vec3f(1.0 - 0.03*pits, clamp(rough,0.0,1.0), 1.0), height*p.ridges);
}
