// Paints bark, translated from ProcThreeTree.
//
// The shape of the bark comes from `flora_bark_forms.wesl`. This file colours it, wears it
// and grows lichen on it.
import package::flora_paint_common::{p, Texel, noise, cells, rand, PI};
import package::flora_bark_fields::{BarkSample, smooth_unit};
import package::flora_bark_forms::sample_bark;

// Values of `p.bark_form.coat`, in the order of `Coat` in `flora_maps/barks.rs`.
const WEATHERED: u32 = 0u;
const SKIN: u32 = 1u;
const PAPER: u32 = 2u;
const RAINBOW: u32 = 3u;
const RINGED: u32 = 4u;
const PLAIN: u32 = 5u;

// Bits of `p.bark_form.traits`. See `Trait` in `flora_maps/barks.rs`.
const EDGED: u32 = 16u;
const BLEACHED: u32 = 32u;
const SHREDDED: u32 = 64u;
const RUSTY: u32 = 128u;
const POWDERED: u32 = 256u;
const TWIGGY: u32 = 512u;

// Tints of the strips of a rainbow eucalyptus. Fresh green skin turns blue, purple, orange
// and maroon as it ages.
const RAINBOW_TINTS: array<vec3f, 6> = array<vec3f, 6>(
    vec3f(0.79, 1.03, 0.66),
    vec3f(0.55, 0.82, 0.6),
    vec3f(0.55, 0.74, 1.13),
    vec3f(0.78, 0.63, 0.98),
    vec3f(1.36, 0.77, 0.47),
    vec3f(0.82, 0.48, 0.56),
);

// Colours of lichen and of its raised, pale margin.
const LICHEN: vec3f = vec3f(0.28, 0.34, 0.18);
const CRUST: vec3f = vec3f(0.71, 0.71, 0.625);

// Noise too fine to shape the bark, centred on zero.
struct Grains {
    dust: f32,
    fibre: f32,
    thread: f32,
    flake: f32,
    pore: f32,
    streak: f32,
    mottling: f32,
}

// The bark before wear.
struct Coat {
    // Height of the surface.
    h: f32,
    // Brightness.
    value: f32,
    // Amount of warm inner bark, from 0 to 1.
    exposed: f32,
    // How sheltered the point is, from 0 to 1.
    cavity: f32,
    // Amount of grey weathering.
    ash: f32,
    // Multiplies the bark's colour.
    tint: vec3f,
}

// Whether the bark has one of the traits above.
fn has(trait_bit: u32) -> bool {
    return (p.bark_form.traits & trait_bit) != 0u;
}

// How strongly fine detail shows. Only some texture recipes change it.
fn micro_strength() -> f32 {
    return select(1.0, 2.0 * p.grain, p.pattern >= 19u && p.pattern <= 27u);
}

// Darkens the cracks, exposes inner bark and greys the weathered faces.
fn weathered(s: BarkSample, g: Grains) -> Coat {
    let form = p.bark_form;
    let micro = micro_strength();
    let strength = micro * form.fibre;
    let fissure = smooth_unit((s.groove - 0.36) * 2.4);
    let fibres = strength * (0.21 * g.fibre + form.thread * g.thread + 0.1 * g.streak);
    var c: Coat;
    c.h = 0.46 + s.relief + fibres + 0.07 * g.pore * micro - 0.12 * fissure;
    c.cavity = saturate(0.51 * s.groove + 0.39 * fissure + 0.1 * g.flake * strength);
    c.exposed = saturate(0.48 * s.groove + 0.72 * s.fleck + 0.11 * s.grain);
    c.ash = saturate(0.21 + 0.29 * s.grain + 0.27 * s.drift - 0.51 * c.cavity) * form.ash;
    c.value = 0.94
        + s.stain
        + 0.16 * s.grain
        + 0.11 * s.drift
        + fibres
        + 0.11 * g.flake * micro
        + 0.12 * s.chip
        + 0.32 * s.relief;
    c.tint = s.tint * (form.tint + form.inner_tint * s.fleck);
    if has(RUSTY) {
        let rust = smooth_unit((s.chip + 0.32 * s.grit - 0.36) * 8.0);
        c.tint += rust * vec3f(0.09, 0.0, -0.07);
    }
    return c;
}

// Pale new skin, grey older sheets and warm intermediate streaks.
fn skin(s: BarkSample, g: Grains) -> Coat {
    let warm = p.bark_form.warm * (1.0 - s.fleck);
    let cool = p.bark_form.cool * smooth_unit(s.fleck);
    var c: Coat;
    c.tint = vec3f(1.0 + warm - cool * 0.54, 1.0 - 0.4 * warm, 1.0 - warm + cool)
        * (1.0 - vec3f(0.1, 0.38, 0.56) * s.ink);
    c.h = 0.48 + s.relief + 0.016 * g.fibre + 0.019 * g.streak + 0.017 * g.pore;
    c.cavity = s.groove * 0.57;
    c.exposed = 0.09 + 0.24 * s.groove;
    c.value = select(0.987, 0.952, has(POWDERED)) + s.stain + 0.11 * s.drift + 0.061 * s.grain
        + 0.052 * g.streak + 0.033 * s.chip;
    return c;
}

// Dark horizontal pores and torn edges in overlapping pale sheets.
fn paper(uv: vec2f, s: BarkSample, g: Grains) -> Coat {
    let along = uv.y + 0.022 * s.drift + 0.008 * s.grain + 0.002 * s.grit;
    let slit = smooth_unit(
        (noise(vec2f(uv.x + 0.01 * s.chip, along), 22u, 173u) + 0.1 * g.dust + 0.16 * g.flake
            - 0.735) * 7.0
    );
    let peel = noise(vec2f(s.position.x, along), 9u, 18u) + 0.31 * s.chip + 0.21 * s.grit
        + 0.14 * g.pore;
    let scar = smooth_unit((peel - 0.71) * 11.0);
    let crease = noise(vec2f(uv.x, along + 0.002 * g.pore), 7u, 89u);
    let strip = smooth_unit((crease + s.chip * 0.24 - 0.72) * 12.0);
    let curl = (1.0 - smooth_unit(abs(crease - 0.77) * 19.0))
        * smooth_unit(0.47 + s.grain + s.chip);
    let lip = 1.0 - smooth_unit(abs(peel - 0.69) * 22.0);
    var c: Coat;
    c.h = 0.48 + s.scar + 0.14 * s.grain - 0.31 * slit - 0.4 * scar + 0.19 * lip
        + 0.055 * g.fibre + 0.17 * curl - 0.11 * strip;
    c.cavity = saturate(0.88 * scar + 0.63 * slit + 0.24 * strip);
    c.exposed = 0.52 * scar + 0.24 * slit + 0.18 * strip;
    c.value = 1.01 + 0.26 * s.drift + 0.13 * s.chip + 0.17 * lip - 0.19 * scar + 0.19 * curl;
    c.tint = vec3f(1.0);
    return c;
}

// Strips that peel one after another, each from its own part of the stem. Every strip is
// long, tapers at both ends and covers the ones before.
fn rainbow(s: BarkSample, g: Grains) -> Coat {
    var top = 0u;
    var near = 1.0;
    for (var i = 1u; i < 6u; i++) {
        let k = f32(i);
        let strip = 0.46 * noise(s.position + k * vec2f(0.171, 0.37), 9u, 2u)
            + 0.54 * noise(s.position + k * vec2f(0.31, 0.23), 27u, 2u)
            + 0.13 * g.streak + 0.09 * g.fibre + 0.02 * g.flake;
        let past = strip - 0.585 - 0.012 * k;
        if past > 0.0 {
            top = i;
            near = past;
        } else {
            near = min(near, -past);
        }
    }
    let edge = 1.0 - smooth_unit(near * 34.0);
    var tints = RAINBOW_TINTS;
    var c: Coat;
    c.tint = tints[top];
    c.h = 0.57 + s.scar - 0.021 * f32(top) + 0.08 * edge + 0.05 * g.fibre + 0.03 * g.thread;
    c.cavity = 0.13 * edge;
    c.value = 0.99 + 0.2 * s.drift + 0.16 * s.grain + 0.42 * g.streak + 0.2 * g.fibre;
    return c;
}

// The rings that old leaves leave on a palm's stem.
fn ringed(uv: vec2f, s: BarkSample, g: Grains) -> Coat {
    let ring = uv.y * 13.0
        + 0.23 * sin(uv.y * 12.0 * PI)
        + 0.11 * sin(uv.y * 4.0 * PI)
        + 0.26 * s.drift + 0.13 * s.grain + 0.075 * s.chip + 0.035 * s.grit;
    let seam = fract(ring);
    let scar = 1.0 - smooth_unit(seam * 4.7);
    let tear = smooth_unit((g.fibre + g.thread * 0.35 + 0.24 * s.chip - 0.27) * 8.0);
    var c: Coat;
    c.h = 0.32 + s.scar + 0.29 * seam - 0.37 * scar + 0.18 * g.fibre - 0.14 * tear;
    c.cavity = 0.68 * scar + 0.24 * tear;
    c.exposed = 0.39 * tear + 0.28 * scar;
    c.value = 0.79 + 0.36 * seam + 0.31 * s.grain + 0.18 * g.thread + 0.26 * g.fibre
        + 0.24 * g.flake;
    c.tint = vec3f(1.0);
    return c;
}

// Smooth bark with short lines along it and scars across.
fn plain(s: BarkSample, g: Grains) -> Coat {
    let line = (1.0 - smooth_unit(abs(g.fibre + 0.05 * g.thread) * 14.0))
        * smooth_unit(2.0 * s.chip + 0.57);
    let scar = smooth_unit((noise(s.position, 14u, 92u) + 0.12 * s.grit - 0.77) * 7.0);
    var c: Coat;
    c.h = 0.44 + s.scar + 0.16 * s.grain + 0.19 * g.streak + 0.09 * g.fibre + 0.09 * g.thread
        - 0.17 * line - 0.14 * scar;
    c.cavity = 0.34 * line + 0.23 * scar;
    c.ash = 0.31 + 0.43 * s.drift;
    c.value = 0.97 + 0.36 * s.drift + 0.2 * s.chip + 0.19 * s.grain + 0.18 * g.streak
        + 0.12 * g.flake;
    c.tint = vec3f(1.0);
    return c;
}

// Paints one texel of a plant's bark, or of a texture recipe with furrows or scales. `ink` is
// the share of the texel that a moth larva's tunnel covers.
fn paint_bark(pixel: vec2u, ink: f32) -> Texel {
    let uv = (vec2f(pixel) + 0.5) / f32(p.size);
    var s = sample_bark(uv, ink);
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

// Colours the bark `s` at `uv`, wears it and grows lichen on it.
fn finish_bark(pixel: vec2u, uv: vec2f, s: BarkSample) -> Texel {
    let form = p.bark_form;
    let position = s.position;
    let custom = p.pattern >= 19u && p.pattern <= 27u;
    let micro = micro_strength();
    let wear = micro * form.wear;

    // ProcThreeTree draws one random number per texel, row by row.
    var g: Grains;
    g.dust = rand(p.seed, pixel.y * p.size + pixel.x) - 0.5;
    g.fibre = noise(position, 98u, 18u) - 0.5;
    g.thread = noise(position + vec2f(0.002 * s.grit, 0.0), 237u, 48u) - 0.5;
    g.flake = noise(position, 86u, 93u) - 0.5;
    g.pore = noise(position, 213u, 237u) - 0.5;
    g.streak = noise(position, 42u, 7u) - 0.5;
    g.mottling = noise(uv, 7u, 10u) - 0.5;

    var c: Coat;
    switch form.coat {
        case SKIN: { c = skin(s, g); }
        case PAPER: { c = paper(uv, s, g); }
        case RAINBOW: { c = rainbow(s, g); }
        case RINGED: { c = ringed(uv, s, g); }
        case PLAIN: { c = plain(s, g); }
        default: { c = weathered(s, g); }
    }

    // Short chips follow the grain. Pores break through the dried outer scales.
    let fleck = noise(position * 2.0, 223u, 177u) - 0.5;
    let hair = noise(vec2f((position.x + 0.0016 * g.pore) * 3.0, position.y), 227u, 109u) - 0.5;
    let fine = 0.41 * fleck + 0.29 * hair + 0.3 * g.dust;
    let pit = smooth_unit((g.pore + 0.63 * fine + 0.22 * s.grit - 0.33) * 10.0);
    let crack = (1.0 - smooth_unit(abs(g.thread + 0.46 * hair + 0.14 * g.dust) * 10.0))
        * smooth_unit((s.grain + g.fibre + 0.32) * 2.0);
    let worn = smooth_unit(
        0.48 + 0.74 * g.mottling + 1.1 * s.chip + 0.97 * g.streak + 0.61 * fine
    );
    let scuff = smooth_unit((g.flake + 0.6 * g.pore + 0.62 * s.grit + fine * 0.62 - 0.31) * 10.0)
        * worn;
    let splinters = 0.36 * hair + 0.28 * fleck + 0.18 * g.dust - 0.27 * crack - 0.39 * pit
        + 0.28 * scuff;
    let strength = wear * (0.48 + 0.54 * worn) * (1.0 - 0.55 * c.cavity);
    c.h += (0.26 * splinters + 0.11 * scuff) * strength + 0.09 * s.rings;
    c.value += (splinters + 0.13 * scuff) * strength + 0.13 * s.rings + 0.17 * s.collar
        - 0.21 * s.core;
    c.cavity = saturate(c.cavity + 0.42 * s.wound + 0.34 * s.core + 0.18 * pit * wear);
    c.exposed = saturate(c.exposed + 0.24 * scuff + 0.46 * s.core + 0.19 * s.collar);

    if has(BLEACHED) {
        // Bleached outer plates split to expose rusty inner bark.
        let gap = cells(position + vec2f(0.014 * g.streak, 0.012 * s.grain), 11u, 5u);
        let broken = smooth_unit((0.104 + 0.071 * s.chip + 0.087 * s.grit - gap) * 15.0);
        let outer = smooth_unit(
            0.68 + 1.9 * g.mottling + 1.2 * g.fibre + 0.73 * g.flake - 1.27 * broken
        );
        c.h += (0.12 * outer - 0.22 * broken) * p.groove_depth;
        c.cavity = max(c.cavity, 0.69 * broken);
        c.ash += 0.42 * outer;
        c.exposed += 0.89 * (1.0 - outer);
    }

    // Lichen grows in islands with broken, raised and paler margins. Pores and
    // cracks stay visible in the centre.
    var island = 0.61 * noise(uv, 11u, 13u)
        + 0.24 * noise(uv, 34u, 39u)
        + 0.15 * noise(uv, 71u, 85u);
    if p.pattern != 0u {
        // Surface lichen tends to follow the damp side of a trunk.
        let damp = noise(position, 5u, 2u);
        island = mix(island, damp, 0.43) + 0.12 * s.drift + 0.08 * g.pore;
    }
    let border = island + 0.14 * s.grit + 0.11 * fine + 0.05 * g.pore - (0.83 - p.lichen * 0.39);
    let spread = min(p.lichen * 4.0, 1.0) * (1.0 - 0.78 * c.cavity);
    let colony = smooth_unit(border * 28.0) * spread;
    let margin = (1.0 - smooth_unit(abs(border - 0.022) * 29.0)) * spread;
    let chalk = saturate(
        0.41 + 0.9 * g.flake + 0.42 * g.pore + 0.6 * g.mottling + 0.43 * margin + 0.7 * fine
    );

    let speckle = micro * (0.115 * s.grit + 0.16 * g.pore + 0.09 * g.dust + 0.09 * g.flake);
    let faded = p.weathering
        * smooth_unit(0.56 + 1.4 * s.drift + 0.85 * g.mottling + 0.66 * g.thread - 0.61 * c.cavity);
    let tone = (c.value + speckle + 0.21 * c.ash + 0.17 * faded) * (1.0 - c.cavity * 0.58);
    let warmth = 0.19 * c.exposed - 0.115 * c.ash - 0.21 * faded;
    // Warmth raises red and lowers blue.
    let base = p.bark * c.tint * (1.0 + vec3f(1.0, 0.0, -1.0) * warmth);
    var lichen = LICHEN + 0.43 * chalk;
    var crust = CRUST + 0.13 * fine;
    if p.pattern != 0u {
        lichen = p.highlight + 0.37 * (chalk - 0.54);
        crust = mix(lichen, p.bark, 0.31) + 0.16 * fine + 0.067;
    }
    var pigment = tone * base;
    if custom {
        let shade = 1.0 + p.contrast * (tone - 1.0);
        var tint = mix(p.bark, p.accent, saturate(2.0 * p.coverage * c.cavity));
        tint = mix(tint, p.highlight, saturate(0.35 * s.fleck + 0.22 * c.ash + 0.19 * scuff));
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

    // Some bark is darker along the edges of its plates, or hangs in shreds.
    var contrast = 1.0;
    if has(EDGED) {
        contrast = 0.44 + 0.83 * smooth_unit(s.edge * 5.0);
    }
    if has(SHREDDED) {
        let peel = cells(position + vec2f(0.008 * g.thread, 0.0), 13u, 1u);
        contrast = 0.57 + 0.45 * smooth_unit(peel * 9.0) + 0.49 * exp(-abs(peel - 0.105) * 52.0);
    }

    // Small pale pores interrupt the coloured skin of young stems.
    var pale = 0.0;
    if form.pores.z > 0.0 {
        let size = vec2u(form.pores.xy);
        let pore = noise(uv + vec2f(0.008 * s.chip, 0.0), size.x, size.y);
        pale = smooth_unit((pore + 0.047 * s.grit - 0.824) * 13.0) * form.pores.z;
        c.h += 0.14 * pale;
        if has(TWIGGY) {
            c.exposed += 0.43 * smooth_unit(0.51 + 1.6 * s.grain + s.drift);
        }
    }

    let colour = pigment * (1.0 - 0.89 * colony) + 0.89 * colony * (lichen + speckle);
    let surface = (colour + (crust - colour) * margin * 0.76) * contrast;
    let albedo = saturate(mix(surface, vec3f(0.89, 0.816, 0.742), pale));

    let elevation = c.h + 0.14 * speckle + 0.084 * margin + 0.138 * colony;
    let occlusion = saturate(0.99 - 0.39 * c.cavity + 0.05 * s.grit);
    let roughness = saturate(
        p.roughness + s.rough + 0.16 * c.cavity
            - 0.19 * c.exposed * select(1.0, 0.25, p.pattern == 22u)
            + 0.13 * c.ash + speckle + 0.12 * fine * micro
            - 0.12 * colony
    );

    var texel: Texel;
    texel.albedo = vec4f(albedo, 1.0);
    texel.orm = vec3f(occlusion, roughness, 0.0);
    texel.height = elevation * p.ridges;
    return texel;
}
