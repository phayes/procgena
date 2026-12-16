import package::flora_paint_common::{p, Texel, surface_noise, cells};

// Weathered granular stone with shallow spalls and clusters of feldspar.
fn paint_grained(uv: vec2f) -> Texel {
    let diagonal = vec2f(uv.x + uv.y, uv.y - uv.x);
    let bend = vec2f(surface_noise(uv, 11.), surface_noise(diagonal, 9.));
    let chip = vec2f(surface_noise(diagonal, 34.), surface_noise(uv, 61.));
    let sand = surface_noise(uv, 148.);
    let dust = surface_noise(uv.yx + 0.18, 431.);
    // Jitter the diagonals so the finest crystals don't form a crosshatch.
    let quartz = surface_noise(diagonal + 0.003*vec2f(sand,dust), 203.);
    let grit = p.grain * (0.89*sand + 0.81*dust + 0.71*quartz);
    let q = uv + p.groove_scale * (0.046*bend + 0.011*chip + 0.002*vec2f(sand,dust));
    let cloud = surface_noise(q, 5.) + 0.62*surface_noise(q.yx, 9.);
    let mottle = surface_noise(q + 0.31, 18.) + 0.57*surface_noise(q, 39.);
    let stain = cloud + 0.49*mottle + 0.27*chip.y;

    // A narrow eroded lip follows the boundary of the missing layer.
    let weak = surface_noise(q.yx + 0.23, 10.) + 0.29*surface_noise(q, 24.) + 0.05*chip.x;
    let depth = weak + 0.35*p.scars - 0.52;
    let flake = smoothstep(-0.04, 0.04, depth);
    let lip = 1. - smoothstep(0., 0.027, abs(depth + 0.034));
    let n = u32(round(5. / p.groove_scale));
    let seam = (1. - smoothstep(0., 0.024, cells(q,n,n)))
        * smoothstep(0.04, 0.37, mottle) * p.cracks;
    let pit = smoothstep(0.61, 0.83, sand + 0.63*chip.y + 0.35*mottle) * p.scars;

    let deposit = surface_noise(q + 0.51, 7.) + 0.46*mottle + 0.5*chip.x + 0.52*grit;
    let pale = smoothstep(0.73, 1.02, deposit + p.coverage);
    let oxide = smoothstep(0.19, 0.48, chip.y + 0.49*grit) * pale * p.lichen;
    let feldspar = mix(p.accent, p.highlight, oxide);
    // Dark minerals concentrate in irregular streaks within the cloudy matrix.
    let clusters = surface_noise(q + 0.18, 43.) + 0.34*chip.x + 0.68*grit;
    let dark = smoothstep(0.20, 0.53, -0.68*stain + clusters);
    let tone = 0.082*stain + 0.064*mottle + 0.071*chip.x + (0.185+0.122*p.grain)*grit
        - 0.147*dark + 0.028
        + p.weathering*(0.128*lip - 0.066*flake) - 0.21*seam - 0.49*pit;
    let stone = mix(p.bark, feldspar, pale*0.76);
    let rgb = p.bark + p.contrast*(stone - p.bark + tone);

    // The broad substrate carries most of the displacement. Mineral
    // clusters affect colour and roughness more than the surface slope.
    let mass = surface_noise(uv, 4.) + 0.52*surface_noise(diagonal, 5.);
    let h = 0.51 + 0.65*mass + 0.25*bend.y + 0.136*mottle + 0.048*chip.x
        + 0.04*grit - 0.017*dark + 0.038*pale - 0.175*p.weathering*flake - 0.094*seam - 0.36*pit;
    let ao = 0.976 + 0.044*mottle + 0.035*grit - 0.049*dark - 0.061*flake - 0.19*seam - 0.42*pit;
    let rough = p.roughness - 0.77*tone - 0.12*pale + 0.036;
    return Texel(vec4f(rgb,1.),vec3f(ao,rough,0.),h*p.ridges);
}
