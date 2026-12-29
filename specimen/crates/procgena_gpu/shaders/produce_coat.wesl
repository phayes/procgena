// What lies over a painted skin, soil and shade in its hollows, and the two small parts of the
// maps for stalks and leaves. After ProcThreeTree 2.31.0, nature/produce-texture.js. See
// fruit/LICENSE-TreeGen.
import package::produce_figure::{f, ramp, solid, WHOLE, PINEAPPLE, MAIZE, ONION, LEEK, TAU};
import package::produce_paint::{look, ink, relief, rough, to, hex, squared, fbm, corner, noise, crack, spot,
    steep, Painted};

@vertex
fn cover(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return corner(i); }

// A painted skin with its marks.
@group(1) @binding(0) var skin_colour: texture_2d<f32>;
@group(1) @binding(1) var skin_surface: texture_2d<f32>;

@fragment
fn coat(@builtin(position) texel: vec4f) -> Painted {
    let at = vec2i(texel.xy);
    let surface = textureLoad(skin_surface, at, 0);
    let steepness = steep(texel.y);
    ink = textureLoad(skin_colour, at, 0).rgb;
    relief = surface.x / steepness;
    rough = saturate(surface.y);
    if look.dirt > 0.0 { soil(spot(texel.xy).p); }

    // Cavities catch less light than the skin around them.
    let shade = clamp(1.0 + min(0.0, relief) * 2.2 / sqrt(f.wide), 0.55, 1.0);
    return Painted(vec4f(ink, 1.0), vec4f(relief * steepness, clamp(rough, 41.0 / 255.0, 1.0), shade, 0.0));
}

// Soil stays in hollows and dries on one side in crusts with a ragged edge.
fn soil(p: vec3f) {
    let wet = hex(0x563c26u);
    let dry = hex(0x957552u);
    let q = 1.1 / sqrt(f.wide);

    // Bent coordinates hide the lattice of the noise.
    let bend = 0.9 * (solid(p * q * 2.3 + vec3f(0.0, 0.0, 5.0)) - 0.5);
    let wide = 0.5 + fbm(vec3f(p.x * q + 17.0 + bend, p.y * q * 0.8 - bend, p.z * q + bend));
    let fine = solid(p * q * 6.0 + vec3f(bend, 0.0, 0.0));
    let dust = solid(p * 13.0);
    let deep = min(0.0, relief) / sqrt(f.wide);
    let want = 1.12 * look.dirt - 0.14 - 0.95 * wide - 0.26 * fine - 2.2 * deep * look.dirt;
    let crust = ramp(-0.16, 0.16, want + 0.12 * (dust - 0.5));
    let film = min(1.0, 0.3 * look.dirt + 0.55 * ramp(-0.6, 0.0, want)) * look.dirt;
    to(dry, 0.62 * film * (0.55 + 0.7 * dust));
    to(mix(wet, dry, 0.15 + 0.7 * dust), 0.92 * crust);
    relief += crust * (0.012 + 0.02 * dust) * sqrt(f.wide);
    rough += (235.0 / 255.0 - rough) * min(1.0, crust + 0.6 * film);
}

// Width of the part for stalks, and of the one for leaves beside it.
fn part_width() -> f32 { return look.size * select(0.25, 0.5, f.cut == WHOLE); }
fn part_place(texel: vec2f) -> vec2f {
    return vec2f(fract(texel.x / part_width()), (texel.y - look.split) / (look.size - look.split));
}
fn part(tone: f32, height: f32, roughness: f32) -> Painted {
    return Painted(vec4f(vec3f(1.0, 1.0, 0.985) * tone, 1.0), vec4f(height, roughness, 230.0 / 255.0, 0.0));
}

// The mesh colours stalks and leaves, so their parts stay pale. This one is the grain of a
// stalk, from its foot to its end.
@fragment
fn stalk(@builtin(position) texel: vec4f) -> Painted {
    let at = part_place(texel.xy);
    let u = at.x;
    let v = at.y;
    let grain = noise(u, v, 97, 61) - 0.5;
    let cloud = noise(u, v, 9, 7) - 0.5;
    let fibre = noise(u + 0.02 * cloud, v, 46, 5) - 0.5;
    let fine = noise(u + 0.02 * cloud, v, 107, 13) - 0.5;
    let split = exp(-crack(u + 0.03 * cloud, v, 19, 4) * 9.0);
    return part(0.93 + 0.2 * fibre + 0.16 * fine + 0.1 * grain - 0.2 * split,
        0.05 * fibre + 0.04 * fine - 0.035 * split, 0.76 + 0.15 * cloud);
}

// The veins of a leaf, twice around: parallel ones, or side veins with a net between them.
@fragment
fn leaf(@builtin(position) texel: vec4f) -> Painted {
    let at = part_place(texel.xy);
    let u = at.x;
    let v = at.y;
    let grain = noise(u, v, 97, 61) - 0.5;
    let cloud = noise(u, v, 9, 7) - 0.5;
    let w = fract(u * 2.0);
    let d = abs(w - 0.5) * 2.0;
    let middle = exp(-d * 24.0);

    var side = pow(max(0.0, cos(TAU * w * 13.0)), 3.0) * 0.55;
    var net = 0.0;
    if f.form != PINEAPPLE && f.form != MAIZE && f.form != ONION && f.form != LEEK {
        side = pow(max(0.0, cos(TAU * (v * 7.0 - d * 1.1))), 10.0) * (1.0 - 0.6 * d);
        net = exp(-crack(u, v, 26, 16) * 11.0);
    }
    return part(0.92 + 0.13 * middle + 0.11 * side + 0.07 * net + 0.12 * cloud + 0.09 * grain,
        0.028 * middle + 0.02 * side + 0.012 * net + 0.01 * grain, 0.62 + 0.12 * cloud);
}
