// Leaf atlas for English Oak and Salal, ported from ProcThreeTree's
// `paintLeaves` (`src/maps.js`) and `outlineWidth` (`src/leaf-design.js`).
//
// The atlas is square and has four quadrants. English Oak fills all four with
// differently shaped and blemished leaves. Salal keeps two leaves in the lower
// rows and puts its flowers in the other two, so one draw covers both.
//
// The arithmetic keeps the operand order of the JavaScript source, so that the
// two can be compared texel by texel.

import package::flora_paint_common::{p, Texel, noise, rand, PI};

const SALAL: u32 = 2u;

// Marks a setting that the recipe leaves to the species.
const UNSET: f32 = -1.0;

const RUST_COLOUR: vec3f = vec3f(0.47, 0.25, 0.106);

// A texel's position on its leaf.
struct Point {
    // Quadrant, 0 to 3, which also varies the leaf's shape.
    variant: f32,
    // Distance along the blade from the petiole (0) to the tip (1).
    f: f32,
    // Signed distance from the midrib, and its absolute value.
    across: f32,
    x: f32,
    // Side of the midrib: -1, 0 or 1.
    side: f32,
}

// Cutout and vein strength of one texel.
struct Cover {
    inside: bool,
    vein: f32,
}

// The donor selects the blade. The host determines the flower's shape.
fn paint_leaves(pixel: vec2u) -> Texel {
    let salal_blade = p.leaf_source == SALAL;
    let blooms = p.blooms != 0u;
    let ribs = setting(p.leaf_ribs, select(4.0, 9.0, salal_blade));
    let bend = setting(p.leaf_bend, 0.0);
    // The petiole's end, the blade's length and the stem's half-width. Only
    // English Oak has a measured petiole. Salal uses the source's fallbacks.
    let petiole = select(0.055, 0.069, salal_blade);
    let blade_length = select(0.999 - 0.055, 0.93, salal_blade);
    let stem_width = select(0.022, 0.029, salal_blade);

    let size = f32(p.size);
    let atlas = (vec2f(pixel) + 0.5) / size;
    let grain = rand(p.seed, pixel.y * p.size + pixel.x) - 0.5;
    let mottled = noise(atlas, 25u, 28u);
    let speck = noise(atlas, 151u, 167u);
    let mottling = noise(atlas, 64u, 51u);

    // Move from atlas to leaf coordinates, with a small margin above and below
    // each leaf.
    let tile = vec2u(atlas * 2.0);
    let quadrant = tile.x + 2u * tile.y;
    let variant = f32(quadrant);
    let u = fract(atlas.x * 2.0);
    let v = (fract(atlas.y * 2.0) - 0.021) / 0.958;
    let sweep = select(-1.0, 1.0, tile.x == 1u);
    let across = 2.0 * u - 1.0
        + sin(v * PI) * (0.035 * sin(v * 4.0 + variant * 3.0) + bend * sweep);
    let f = saturate((v - petiole) / blade_length);
    let x = abs(across);
    let side = sign(across);
    let at = Point(variant, f, across, x, side);

    var outline: f32;
    var lateral: f32;
    if salal_blade {
        outline = ovate_outline(at, setting(p.leaf_teeth, 22.0), bend, speck);
        lateral = f - x * (0.22 + 0.075 * variant) - 0.086 * x * x + 0.012 * side;
    } else {
        outline = oak_outline(at, setting(p.leaf_lobes, 4.0), setting(p.lobe_depth, 0.61));
        lateral = f - 0.12 * x
            + (0.17 * side + 0.083 * variant + 0.074 * sin(16.0 * f + variant)) / ribs;
    }

    let rib = exp(-x * 66.0);
    let flower = blooms && quadrant >= 2u;
    var cover: Cover;
    var petal_tint = 0.0;
    if flower && p.species == SALAL {
        cover = salal_flower(at, v, rib);
    } else if flower {
        // Native bloom on a non-shrub host uses the five-petalled outline.
        let dy = (f - 0.5) * 1.74;
        let angle = atan2(across, dy);
        let wave = angle * 5.0 + 0.105 * sin(angle * 5.0 + variant);
        let radius = length(vec2f(across, dy));
        let rim = 0.693 + 0.132 * cos(wave) - 0.038 * cos(2.0 * wave);
        let stem = x < stem_width && v >= 0.0 && v < 0.49;
        cover.inside = stem || (f > 0.0 && f < 1.0 && radius < rim);
        cover.vein = 0.48 * exp(-abs(sin(wave * 0.5)) * radius * 39.0)
            + 0.23 * exp(-abs(sin(angle * 20.0)) * radius * 8.0);
        petal_tint = 0.31 * saturate(radius * 1.45);
    } else {
        let stem = x < stem_width && v >= 0.0 && v < 0.49;
        // The oak's basal lobes part where they meet the petiole.
        let notched = !salal_blade && !stem && f < 0.042 * exp(-x * 7.0);
        cover.inside = ((f > 0.0 && f < 1.0 && x < outline) || stem) && !notched;

        let along = lateral * ribs;
        let dist = abs(along - round(along));
        let network = abs(sin(lateral * 142.0 - 31.0 * x + speck * 0.76 + 1.7 * mottling));
        cover.vein = rib
            + 0.73 * exp(-dist * 23.0) * (1.0 - 0.78 * x)
            + 0.23 * exp(-network * 9.0);
        if p.vein_width != 1.0 {
            cover.vein = positive_pow(cover.vein, 1.0 / p.vein_width);
        }
    }
    // A transparent texel at every edge keeps neighbouring quadrants out of the
    // alpha test at every resolution.
    let border = 2.0 / size;
    let visible = cover.inside && u >= border && u <= 1.0 - border && v > 0.0 && v < 1.0;

    let freckles =
        ease(saturate((0.47 * mottled + 0.38 * mottling + 0.15 * speck - 0.69) * 12.0)) * p.spots;
    let edge = saturate((x - outline + 0.065) * 14.0) * 0.08;
    let vein = cover.vein * p.veins;
    let mottle = 0.136 * (mottled - 0.5)
        + 0.092 * (mottling - 0.5)
        + 0.053 * (speck - 0.5)
        + 0.048 * grain;
    let height = 0.093 * (1.0 - x) + 0.059 * vein + 0.165 * mottle - 0.031 * freckles
        + 0.01 * sin(45.0 * x + f * 15.0);

    // How far the colour moves from the leaf to the tip colour. On a flowering
    // plant the tip colour belongs to the petals.
    var blend = saturate(petal_tint + 0.36 * v + 0.24 * vein + 0.07 * variant + 0.43 * mottle + edge);
    if blooms {
        blend = select(0.055 * blend, 0.96 + 0.04 * blend, flower);
    }
    let occlusion = 0.81 + 0.18 * f - 0.19 * freckles;
    let rough = p.leaf_roughness - 0.12 * vein + 0.12 * grain + 0.15 * freckles;
    let value = 0.82 + 0.18 * f + mottle + 0.226 * vein - 0.25 * freckles;

    var colour = mix(p.leaf, p.tips, blend);
    if flower {
        if quadrant == 3u && p.species == SALAL {
            // The last quadrant is the green calyx.
            colour = p.leaf;
        } else {
            let blush = 0.06 + 0.26 * saturate(0.5 + sin(v * 8.0) * 0.5);
            colour = mix(colour, vec3f(1.0), blush);
        }
    }
    // Fade broad leaves toward a pale atlas so the vertex pigments can
    // turn amber. Keep the original colours on blossom quadrants.
    if p.autumn>0.0 && !flower {
        let age = smoothstep(0.0,1.0,0.61 + mottle*9.0 + (f-0.65)*0.67 + 0.38*x - 1.65*vein);
        let fade = vec3f(0.91,1.19,1.19) + vec3f(0.12,-0.46,-0.61)*age;
        let parchment = vec3f(0.94,0.88,0.69)*(0.93+0.17*blend+mottle)*fade;
        colour = mix(colour,parchment,smoothstep(0.0,0.32,p.autumn));
    }
    colour = mix(colour, RUST_COLOUR, freckles * 0.84);

    return Texel(
        vec4f(saturate(value * colour), select(0.0, 1.0, visible)),
        vec3f(saturate(occlusion), saturate(rough), 0.0),
        height,
    );
}

// Half-width of an English Oak blade. The lobes turn towards the tip, and the
// sinuses on opposite sides are offset without moving the midrib.
fn oak_outline(at: Point, lobes: f32, depth: f32) -> f32 {
    let f = at.f;
    let side = at.side;
    let variant = at.variant;
    let phase = (f - 0.12 * at.x) * lobes
        + 0.17 * side
        + 0.074 * sin(16.0 * f + variant)
        + 0.083 * variant
        + 0.053 * sin(f * 27.0 + 1.3 * side)
        + 0.036 * side * sin(f * 11.0 + variant);
    let d = abs(phase - round(phase)) * 2.0;
    let wave = positive_pow(1.0 - d * d, 0.65);
    var outline = positive_pow(sin(f * PI), 0.43)
        * (0.73 + 0.32 * f)
        * (1.0 - depth + depth * wave);
    outline *= 1.0
        + 0.057 * sin(11.0 * f + side + variant)
        + 0.038 * sin(23.0 * f + side * 2.0);
    // The first pair of lobes turns back around the short petiole.
    let ear = (f - 0.055 - 0.012 * side) / 0.062;
    return min(0.974, max(outline, 0.43 * sqrt(max(0.0, 1.0 - ear * ear))));
}

// Half-width of a Salal blade: ovate, with a finely toothed margin.
fn ovate_outline(at: Point, teeth: f32, bend: f32, speck: f32) -> f32 {
    let f = at.f;
    var tooth = 0.0;
    if teeth != 0.0 {
        tooth = 0.026 * cos(f * PI * 2.0 * teeth + 0.44 * at.side + at.variant)
            + 0.012 * cos(f * PI * 4.0 * teeth + at.variant);
    }
    let arch = sin(PI * f);
    let outline = 0.91 * positive_pow(arch, 0.64) * (1.29 - 0.61 * f);
    // The second limit applies when the blade bends backwards.
    return min(0.974, min(0.94 - bend * arch, outline + tooth + 0.004 * (speck - 0.5)));
}

// Salal's flowers: an urn-shaped bell with a scalloped lip in the third
// quadrant and its calyx in the fourth.
fn salal_flower(at: Point, v: f32, rib: f32) -> Cover {
    if at.variant == 3.0 {
        return Cover(v > 0.0 && v < 1.0 && at.x < 0.47 - 0.21 * at.f, rib);
    }
    let neck = 0.38 + 0.51 * positive_pow(sin(PI * at.f), 0.67);
    let lip = 0.048 * cos(at.across * PI * 2.6 + at.variant);
    return Cover(
        v > 0.0 && v < 0.955 + lip && at.x < neck,
        0.39 * rib + 0.17 * cos(at.across * 11.0),
    );
}

fn setting(value: f32, species_value: f32) -> f32 {
    return select(value, species_value, value == UNSET);
}

// `pow` for bases that reach zero, such as `sin(PI * f)` at either end of a
// blade. In `f32` that sine is slightly negative at the tip, and WGSL leaves
// `pow` undefined below zero and imprecise at it.
fn positive_pow(base: f32, exponent: f32) -> f32 {
    return pow(max(base, 1e-12), exponent);
}

fn ease(x: f32) -> f32 {
    return x * x * (3.0 - 2.0 * x);
}
