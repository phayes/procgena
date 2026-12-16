// Furrowed and scaly bark, translated from ProcThreeTree.
//
// One periodic height field drives both the trunk mesh (`relief`) and the
// texture maps (`paint_bark`). Whole-number periods keep it seamless along
// both UV axes. The CPU reference is `bark.rs`.

import package::flora_paint_common::{p, Texel, noise, rand, PI};

const TAU: f32 = 2.0 * PI;

// Resolved bark type after donor selection.
const SCALY: u32 = 1u;

// Cells around and along the trunk that may each hold one branch socket.
const SOCKET_COLUMNS: u32 = 4u;
const SOCKET_ROWS: u32 = 3u;

// Strength of the transverse cracks in furrowed bark.
const CHECKS: f32 = 0.24;
// Raggedness of the furrow edges.
const ROUGH: f32 = 0.83;

// Divisor for the grain lean, rounded as in the source.
const LEAN_DIVISOR: f32 = 6.283185;

// Colours of lichen and of its raised, pale margin.
const LICHEN: vec3f = vec3f(0.28, 0.34, 0.18);
const CRUST: vec3f = vec3f(0.71, 0.71, 0.625);

// A healed branch socket, positioned within its own cell.
struct Socket {
    centre: vec2f,
    // Zero where the cell has no socket.
    size: f32,
    slant: f32,
    stretch: f32,
}

// The bark at one point of the trunk.
struct BarkSample {
    // Height of the surface, including any branch socket.
    relief: f32,
    // Trunk coordinates after bending the fibres.
    position: vec2f,
    // Noise from the broadest to the finest scale, centred on zero.
    drift: f32,
    grain: f32,
    chip: f32,
    grit: f32,
    // Noise along the fibres, from 0 to 1.
    face: f32,
    // Parts of a branch socket, all zero elsewhere.
    wound: f32,
    core: f32,
    rings: f32,
    collar: f32,
    // Height contributed by the socket alone.
    scar: f32,
    // Depth of the cracks, from 0 to 1.
    groove: f32,
    // Brightness offset.
    stain: f32,
    // Amount of exposed inner bark.
    fleck: f32,
}

// Smoothstep over the unit interval.
fn smooth_unit(value: f32) -> f32 {
    let x = saturate(value);
    return x * x * (3.0 - 2.0 * x);
}

// Distance to the nearest whole number, scaled to the unit interval.
fn ridge(t: f32) -> f32 {
    return abs(t - round(t)) * 2.0;
}

// A soft notch that is 1 at `d == 0` and fades out at `width`.
fn cut(d: f32, width: f32) -> f32 {
    return smooth_unit(1.0 - abs(d) / width);
}

// Scales a feature count by the groove size, keeping it a whole period.
// Halves round up as on the CPU. WGSL's `round` takes them to the even number.
fn period(count: f32) -> u32 {
    return u32(max(floor(count / p.groove_scale + 0.5), 2.0));
}

// A period of the bark structure, which is capped at 255.
fn structure_period(count: f32) -> u32 {
    return min(period(count), 255u);
}

// Random value `k` of a socket cell.
fn socket_rand(cell: vec2u, k: u32) -> f32 {
    let site = vec2f(cell + k * vec2u(5u, 7u));
    return noise(site / vec2f(89.0, 67.0), 89u, 67u);
}

// The sparse socket of one cell. It fits inside the cell, so the bent fibres
// and the raised rim both tile without seams.
fn socket_at(cell: vec2u) -> Socket {
    return Socket(
        vec2f(0.36 + socket_rand(cell, 2u) * 0.28, 0.38 + socket_rand(cell, 3u) * 0.24),
        (0.38 + 0.62 * socket_rand(cell, 4u))
            * smooth_unit((p.scars - socket_rand(cell, 1u)) * 6.0),
        (socket_rand(cell, 5u) - 0.5) * 0.7,
        0.81 + socket_rand(cell, 6u) * 0.34,
    );
}

// Opens long splits along the trunk. Their width and depth vary independently,
// so one split can taper out while its neighbour opens.
fn furrow(base: BarkSample) -> BarkSample {
    var s = base;
    let columns = structure_period(18.0);
    let rows = structure_period(5.0);
    let forks = structure_period(32.0);

    let splinter = noise(s.position, 83u, 14u) - 0.5;
    let ragged = ROUGH * (0.15 * s.chip + 0.078 * s.grit + 0.16 * splinter);
    let bend = noise(s.position, columns, rows) - 0.5;
    let axis = s.position.x * f32(columns) + 0.94 * bend + ragged + 0.33 * s.grain;
    let gap = abs(axis - round(axis));
    let width = 0.235 * (1.13 + 0.78 * s.grain + 0.52 * s.chip + 0.6 * splinter);
    let open = saturate(0.78 + 1.55 * (s.face - 0.5) + 0.75 * s.chip);
    let seam = cut(gap, width) * open;
    let lip = cut(gap - width, width) * open;

    // Narrower forks join the main splits, and short cross-checks arrest them
    // at uneven heights.
    let fork = s.position.x * f32(forks) + 1.54 * s.grain - 0.83 * bend + ragged;
    let branch = cut(ridge(fork), 0.41)
        * saturate(0.54 - 1.23 * (s.face - 0.5) + 0.62 * s.chip);
    let crossing = noise(s.position + vec2f(0.0, 0.016 * bend), columns, 32u)
        + 0.097 * s.grit
        + 0.09 * splinter;
    let check = cut(crossing - 0.48, 0.105)
        * saturate(0.64 + 1.08 * s.chip - 0.63 * s.grain);
    let split = max(max(seam, 0.63 * branch), CHECKS * check);
    let splinters = cut(splinter + 0.19 * s.grit, 0.127) * saturate(0.5 + s.grain + s.chip);
    let channel = saturate(split + 0.2 * splinters);
    let lift = 0.18 * lip + 0.23 * splinter + 0.19 * bend + 0.17 * ROUGH * s.chip;

    s.groove = channel;
    s.relief = s.scar + p.groove_depth * (lift + 0.18 * (s.face - 0.5) - 0.64 * channel);
    s.stain = 0.17 * s.grain + 0.12 * s.drift + 0.12 * splinter;
    s.fleck = CHECKS * check;
    return s;
}

// Lays out staggered scales with raised lips and narrow gaps between them.
fn scale(base: BarkSample) -> BarkSample {
    var s = base;
    let columns = structure_period(13.0);
    let rows = structure_period(9.0);

    let v = s.position.y * f32(rows);
    let side = ridge(s.position.x * f32(columns) + 0.26 * sin(TAU * v));
    let lip = ridge(v + 0.39 * (side * side) + 0.22 * s.chip);
    let channel = max(cut(lip, 0.26), 0.62 * cut(side, 0.23));
    let lift = 0.19 * s.face + 0.17 * cut(lip - 0.32, 0.31);

    s.groove = saturate(channel);
    s.relief = s.scar + p.groove_depth * (lift - 0.56 * channel + 0.1 * (s.face - 0.5));
    s.stain = 0.14 * cos(TAU * v);
    return s;
}

// Evaluates the bark at `uv.x` around and `uv.y` along the trunk. Both wrap at
// whole numbers.
fn bark_fields(uv: vec2f) -> BarkSample {
    let drift = noise(uv, 5u, 3u) - 0.5;
    let grain = noise(uv, 15u, 8u) - 0.5;
    let chip = noise(uv, 47u, 31u) - 0.5;
    let grit = noise(uv, 133u, 119u) - 0.5;
    var x = uv.x + 0.061 * drift + 0.024 * grain + 0.009 * chip + 0.003 * grit;
    x += (p.grain_lean * sin(TAU * uv.y)) / LEAN_DIVISOR;
    var y = uv.y + 0.058 * grain + 0.016 * chip + 0.005 * grit;

    var wound = 0.0;
    var core = 0.0;
    var rings = 0.0;
    var collar = 0.0;
    let grid = fract(uv) * vec2f(f32(SOCKET_COLUMNS), f32(SOCKET_ROWS));
    // A tiny negative coordinate can round up to the far edge of the last cell.
    let cell = min(vec2u(grid), vec2u(SOCKET_COLUMNS - 1u, SOCKET_ROWS - 1u));
    let site = socket_at(cell);
    if site.size > 0.0 {
        let offset = (grid - vec2f(cell) - site.centre) / site.size;
        let dy = offset.y;
        let dx = offset.x + dy * site.slant;
        let d2 = 1.44 * dx * dx + site.stretch * dy * dy;
        if d2 < 0.105 {
            // Bend the fibres outwards around the socket.
            let bend = 1.0 - smooth_unit(d2 / 0.105);
            x -= dx * bend * site.size * 0.188;
            y += dy * bend * site.size * 0.054;
            let d = max(sqrt(d2) * 7.6 + chip * 0.29 + grit * 0.17, 0.0);
            core = 1.0 - smooth_unit((d - 0.27) * 2.6);
            wound = 1.0 - smooth_unit(abs(d - 0.53) * 6.0);
            collar = (1.0 - smooth_unit(abs(d - 0.86) * 2.75)) * (0.91 + grain);
            rings = sin(d * 30.0 + 1.9 * grit) * (1.0 - smooth_unit(d * 0.74));
        }
    }

    var s: BarkSample;
    s.position = vec2f(x, y);
    s.drift = drift;
    s.grain = grain;
    s.chip = chip;
    s.grit = grit;
    s.face = noise(s.position, period(24.0), period(5.0));
    s.wound = wound;
    s.core = core;
    s.rings = rings;
    s.collar = collar;
    s.scar = 0.41 * collar - 0.39 * wound - 0.32 * core;
    return s;
}

fn sample_bark(uv: vec2f) -> BarkSample {
    let s = bark_fields(uv);
    if p.bark_type == SCALY {
        return scale(s);
    }
    return furrow(s);
}

// Height of the bark surface for displacing the trunk mesh.
fn relief(uv: vec2f) -> f32 {
    return sample_bark(uv).relief;
}

// Paints one texel of the bark maps.
fn paint_bark(pixel: vec2u) -> Texel {
    let uv = (vec2f(pixel) + 0.5) / f32(p.size);
    var s = sample_bark(uv);
    if p.pattern != 0u {
        // Groove depth already scales displacement. Match the painted openings.
        s.groove = saturate(s.groove * p.groove_depth);
    }
    let texel = finish_bark(pixel, uv, s);
    if p.pattern == 0u { return texel; }
    // Native bark recipes can soften grooves and expose a second colour
    // independently of the depth used to derive normals.
    let tone = mix(p.bark, texel.albedo.rgb, p.contrast);
    let tint = mix(tone, p.accent, saturate(s.groove * p.coverage * 0.55));
    let worn = smoothstep(0.56, 0.83, noise(uv, 9u, 15u) + 0.4 * s.grit);
    let pigment = mix(tint, p.highlight, worn * p.weathering * 0.45);
    let grit = noise(uv, 203u, 247u) - 0.5;
    return Texel(vec4f(pigment + (p.grain - 0.5) * grit * 0.23, 1.0),
                 texel.orm, texel.height + (p.grain - 0.5) * p.ridges * grit * 0.1);
}

fn finish_bark(pixel:vec2u, uv:vec2f, s:BarkSample)->Texel {
    let position = s.position;
    let custom = p.pattern >= 19u && p.pattern <= 27u;
    let fine_skin = p.pattern == 23u || p.pattern == 24u;
    let micro = select(1.0, 2.0 * p.grain, custom);
    let fibre_strength = micro * select(1.0, 0.24, fine_skin);
    let wear = micro * select(1.0, 0.25, fine_skin);
    // The CPU draws one random number per texel, in row order.
    let dust = rand(p.seed, pixel.y * p.size + pixel.x) - 0.5;
    let fibre = noise(position, 98u, 18u) - 0.5;
    let thread = noise(position + vec2f(0.002 * s.grit, 0.0), 237u, 48u) - 0.5;
    let flake = noise(position, 86u, 93u) - 0.5;
    let pore = noise(position, 213u, 237u) - 0.5;
    let streak = noise(position, 42u, 7u) - 0.5;
    let mottling = noise(uv, 7u, 10u) - 0.5;

    // Darken the cracks, expose inner bark and grey the weathered faces.
    let fissure = smooth_unit((s.groove - 0.36) * 2.4);
    let fibres = fibre_strength * (0.21 * fibre + 0.16 * thread + 0.1 * streak);
    var h = 0.46 + s.relief - s.scar + fibres + 0.07 * pore * micro - 0.12 * fissure;
    var cavity = saturate(0.51 * s.groove + 0.39 * fissure + 0.1 * flake * fibre_strength);
    var exposed = saturate(0.48 * s.groove + 0.72 * s.fleck + 0.11 * s.grain);
    let ash = saturate(0.21 + 0.29 * s.grain + 0.27 * s.drift - 0.51 * cavity) * 0.74;
    var value = 0.94
        + s.stain
        + 0.16 * s.grain
        + 0.11 * s.drift
        + fibres
        + 0.11 * flake * micro
        + 0.12 * s.chip
        + 0.32 * s.relief;
    h += s.scar;

    // Short chips follow the grain. Pores break through the dried outer scales.
    let fleck = noise(position * 2.0, 223u, 177u) - 0.5;
    let hair = noise(vec2f((position.x + 0.0016 * pore) * 3.0, position.y), 227u, 109u) - 0.5;
    let fine = 0.41 * fleck + 0.29 * hair + 0.3 * dust;
    let pit = smooth_unit((pore + 0.63 * fine + 0.22 * s.grit - 0.33) * 10.0);
    let crack = (1.0 - smooth_unit(abs(thread + 0.46 * hair + 0.14 * dust) * 10.0))
        * smooth_unit((s.grain + fibre + 0.32) * 2.0);
    let worn = smooth_unit(
        0.48 + 0.74 * mottling + 1.1 * s.chip + 0.97 * streak + 0.61 * fine
    );
    let scuff = smooth_unit((flake + 0.6 * pore + 0.62 * s.grit + fine * 0.62 - 0.31) * 10.0)
        * worn;
    let splinters = 0.36 * hair + 0.28 * fleck + 0.18 * dust - 0.27 * crack - 0.39 * pit
        + 0.28 * scuff;
    let weathered = wear * (0.48 + 0.54 * worn) * (1.0 - 0.55 * cavity);
    h += (0.26 * splinters + 0.11 * scuff) * weathered + 0.09 * s.rings;
    value += (splinters + 0.13 * scuff) * weathered + 0.13 * s.rings + 0.17 * s.collar
        - 0.21 * s.core;
    cavity = saturate(cavity + 0.42 * s.wound + 0.34 * s.core + 0.18 * pit * wear);
    exposed = saturate(exposed + 0.24 * scuff + 0.46 * s.core + 0.19 * s.collar);

    // Lichen grows in islands with broken, raised and paler margins. Pores and
    // cracks stay visible in the centre.
    var island = 0.61 * noise(uv, 11u, 13u)
        + 0.24 * noise(uv, 34u, 39u)
        + 0.15 * noise(uv, 71u, 85u);
    if p.pattern != 0u {
        // Surface lichen tends to follow the damp side of a trunk.
        let damp = noise(position, 5u, 2u);
        island = mix(island, damp, 0.43) + 0.12 * s.drift + 0.08 * pore;
    }
    let border = island + 0.14 * s.grit + 0.11 * fine + 0.05 * pore - (0.83 - p.lichen * 0.39);
    let spread = min(p.lichen * 4.0, 1.0) * (1.0 - 0.78 * cavity);
    let colony = smooth_unit(border * 28.0) * spread;
    let margin = (1.0 - smooth_unit(abs(border - 0.022) * 29.0)) * spread;
    let chalk = saturate(
        0.41 + 0.9 * flake + 0.42 * pore + 0.6 * mottling + 0.43 * margin + 0.7 * fine
    );

    let speckle = micro * (0.115 * s.grit + 0.16 * pore + 0.09 * dust + 0.09 * flake);
    let faded = p.weathering
        * smooth_unit(0.56 + 1.4 * s.drift + 0.85 * mottling + 0.66 * thread - 0.61 * cavity);
    let tone = (value + speckle + 0.21 * ash + 0.17 * faded) * (1.0 - cavity * 0.58);
    let warmth = 0.19 * exposed - 0.115 * ash - 0.21 * faded;
    // Warmth raises red and lowers blue.
    let base = p.bark * (1.0 + vec3f(1.0, 0.0, -1.0) * warmth);
    var lichen = LICHEN + 0.43 * chalk;
    var crust = CRUST + 0.13 * fine;
    if p.pattern != 0u {
        lichen = p.highlight + 0.37 * (chalk - 0.54);
        crust = mix(lichen, p.bark, 0.31) + 0.16 * fine + 0.067;
    }
    var pigment = tone * base;
    if custom {
        let shade = 1.0 + p.contrast * (tone - 1.0);
        var tint = mix(p.bark, p.accent, saturate(2.0 * p.coverage * cavity));
        tint = mix(tint, p.highlight, saturate(0.35 * s.fleck + 0.22 * ash + 0.19 * scuff));
        if p.pattern == 22u {
            // The youngest exposed patches are pale, with older, warmer skin below.
            tint = mix(p.bark, p.accent, saturate(2.0 * p.coverage * s.fleck));
            tint = mix(tint, p.highlight, smoothstep(0.72, 1.0, s.fleck) * p.coverage);
        }
        pigment = shade * tint * (1.0 + vec3f(1.0, 0.0, -1.0) * (0.25 * warmth));
    }
    if p.pattern != 0u {
        let streaks = noise(uv, 5u, 2u) - 0.5;
        pigment *= 1.0 + p.weathering * (0.65 * streaks + 0.34 * s.drift);
    }
    let colour = pigment * (1.0 - 0.89 * colony) + 0.89 * colony * (lichen + speckle);
    let albedo = saturate(colour + (crust - colour) * margin * 0.76);

    let elevation = h + 0.14 * speckle + 0.084 * margin + 0.138 * colony;
    let occlusion = saturate(0.99 - 0.39 * cavity + 0.05 * s.grit);
    let roughness = saturate(
        p.roughness + 0.16 * cavity - 0.19 * exposed * select(1.0, 0.25, p.pattern == 22u)
            + 0.13 * ash + speckle + 0.12 * fine * micro
            - 0.12 * colony
    );

    var texel: Texel;
    texel.albedo = vec4f(albedo, 1.0);
    texel.orm = vec3f(occlusion, roughness, 0.0);
    texel.height = elevation * p.ridges;
    return texel;
}
