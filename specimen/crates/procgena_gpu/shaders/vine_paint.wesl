// Paints the pictures of the maps of a vine: two leaves, a flower and a pale stem for each plant.
// Colours are sRGB from 0 to 1. After ProcThreeTree 2.31.0, hanging/texture.js. See
// flora/LICENSE-TreeGen.

import package::vine_common::{shuffle, PINWHEEL, BRACTS, TRUMPET, PETALS, TAU};

// `Leaf` in src/vine/maps.rs.
struct Leaf {
    base: vec3f,
    roughness: f32,
    vein: vec3f,
    // How strongly the veins stand out.
    rib: f32,
    // Colours of the rim, the patches and the streaks. The last number is 0 for none.
    margin: vec4f,
    patches: vec4f,
    streaks: vec4f,
    // For a flower, the colour of its middle and its form, as in vine_common.wesl.
    centre: vec4f,
    // The first line of the outline, of the main veins and of the side veins, and the end.
    lines: vec4u,
}
// A line from `start` along `way`. Its width shrinks from `wide` at 0 to a quarter at 1 of `along`.
struct Line {
    start: vec2f,
    way: vec2f,
    along: vec2f,
    wide: f32,
    length_squared: f32,
}
struct Atlas {
    // Texels along each side of the maps, and pictures along it.
    size: f32,
    side: u32,
    margin: f32,
    plants: u32,
}
@group(0) @binding(0) var<uniform> atlas: Atlas;
// The leaf and the flower of each plant.
@group(0) @binding(1) var<storage, read> kinds: array<Leaf>;
@group(0) @binding(2) var<storage, read> lines: array<Line>;

@vertex
fn cover(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

fn grain_at(cell: vec2i, seed: u32) -> f32 {
    return f32(shuffle(vec3u(vec2u(cell), seed)).x >> 8u) / 16777216.0;
}
// Smooth noise from 0 to 1.
fn grain(x: f32, y: f32, seed: u32) -> f32 {
    let p = vec2f(x, y);
    let cell = vec2i(floor(p));
    let a = smoothstep(vec2f(0.0), vec2f(1.0), fract(p));
    return mix(mix(grain_at(cell, seed), grain_at(cell + vec2i(1, 0), seed), a.x),
        mix(grain_at(cell + vec2i(0, 1), seed), grain_at(cell + vec2i(1, 1), seed), a.x), a.y);
}
// From 0 at `a` to 1 at `b`, which may be below `a`.
fn smooth_to(a: f32, b: f32, x: f32) -> f32 {
    let t = saturate((x - a) / (b - a));
    return t * t * (3.0 - 2.0 * t);
}

// The distance to the closest of the lines from `first` up to `end`.
fn distance_to(first: u32, end: u32, p: vec2f) -> f32 {
    var best = 9.0;
    for (var i = first; i < end; i++) {
        let line = lines[i];
        let t = saturate(dot(p - line.start, line.way) / line.length_squared);
        let wide = line.wide * (1.0 - 0.75 * mix(line.along.x, line.along.y, t));
        best = min(best, distance(p, line.start + line.way * t) - wide);
    }
    return best;
}
fn inside(first: u32, end: u32, p: vec2f) -> bool {
    var within = false;
    for (var i = first; i < end; i++) {
        let a = lines[i].start;
        let b = a + lines[i].way;
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            within = !within;
        }
    }
    return within;
}

struct Paint {
    @location(0) colour: vec4f,
    // Height, roughness and occlusion.
    @location(1) surface: vec4f,
}

fn leaf(kind: Leaf, p: vec2f, seed: u32) -> vec4f {
    // Beyond its outline, a leaf keeps the colour of its rim, for the smaller levels of the maps.
    let rim = distance_to(kind.lines.x, kind.lines.y, p);
    let depth = select(-rim, rim, inside(kind.lines.x, kind.lines.y, p));
    let main = distance_to(kind.lines.y, kind.lines.z, p);
    let side = distance_to(kind.lines.z, kind.lines.w, p);
    let x = p.x;
    let y = p.y;
    let fine = grain(x * 46.0 + 39.0, y * 46.0 + 3.0, seed);
    var c = kind.base * (0.86 + 0.24 * grain(x * 7.0 + 20.0, y * 7.0 + 20.0, seed) + 0.1 * (fine - 0.5));
    c = mix(c, kind.patches.rgb, kind.patches.a * 0.75 * smooth_to(0.45, 0.62, grain(x * 5.0 + 13.0, y * 5.0 + 41.0, seed)));
    let ragged = 0.055 + 0.075 * grain(x * 9.0 + 60.0, y * 9.0 + 11.0, seed);
    c = mix(c, kind.margin.rgb, kind.margin.a * (1.0 - smooth_to(ragged - 0.012, ragged + 0.012, depth)));

    // Streaks follow the side veins, from the midrib up and outwards.
    let u = abs(x);
    let run = y - 0.75 * u;
    let cut = 0.7 * grain(run * 21.0 + 151.0, 3.0 + u * 4.0 + select(0.0, 30.0, x < 0.0), seed)
        + 0.3 * grain(run * 60.0 + 60.0, u * 12.0, seed);
    c = mix(c, kind.streaks.rgb, kind.streaks.a * 0.92 * smooth_to(0.52, 0.62, cut));

    // Colour is a little deeper right beside each vein.
    c *= 1.0 - 0.13 * smooth_to(0.05, 0.012, main);
    c = mix(c, kind.vein, kind.rib * smooth_to(0.0065, 0.0005, main));
    c = mix(c, kind.vein, kind.rib * 0.55 * smooth_to(0.0065, 0.0015, side));
    c = mix(c, kind.vein, 0.25 * smooth_to(0.012, 0.002, depth));
    let height = 0.55 * smooth_to(0.0, 0.045, main) + 0.35 * smooth_to(0.0, 0.028, side) + 0.05 * fine;
    return vec4f(c, height);
}

// Five petals around (0, 0.5). Their outline is cut from the mesh, so colour fills the picture.
fn petals(kind: Leaf, form: u32, p: vec2f) -> vec4f {
    let q_from = p - vec2f(0.0, 0.5);
    let r = length(q_from);
    let a = atan2(q_from.x, q_from.y);
    // How far across its petal the point is, from 0 at the middle to 1 at the side, and how far out.
    let turned = select(0.0, 1.15 * r, form == PINWHEEL);
    let q = abs(fract((a - turned) * 5.0 / TAU + 8.0) - 0.5) * 2.0;
    let t = r / 0.47;
    let fine = grain(a * 14.0 + 60.0, r * 9.0, 107u);
    let pale = mix(kind.base, vec3f(1.0), 0.24);
    var c = mix(kind.base, pale, 0.65 * smooth_to(0.45, 1.0, t) + 0.18 * (fine - 0.5));
    if form == TRUMPET {
        // Dark lines run into a dark throat.
        c = mix(c, kind.centre.rgb, 0.55 * smooth_to(0.13, 0.02, q * t) * smooth_to(1.0, 0.2, t));
        c = mix(c, kind.centre.rgb, smooth_to(0.3, 0.12, t));
        c *= 1.0 - 0.14 * smooth_to(0.75, 1.0, q);
    } else if form == PETALS {
        // Two dark feathers guide bees along the upper petals.
        let feather = smooth_to(0.1, 0.02, abs(q - 0.25)) * smooth_to(0.75, 0.35, t) * smooth_to(0.12, 0.25, t);
        c = mix(c, kind.centre.rgb, 0.8 * feather * select(0.0, 1.0, abs(a) < 1.3));
        c = mix(c, pale, smooth_to(0.16, 0.08, t));
    } else {
        c = mix(c, kind.centre.rgb, smooth_to(0.24, 0.13, t));
    }
    c *= 1.0 - 0.13 * smooth_to(0.55, 1.0, q);
    return vec4f(c, 0.6 * (1.0 - 0.8 * q * min(t, 1.0)) + 0.08 * fine);
}

fn stem(p: vec2f) -> vec4f {
    let v = 205.0 + 40.0 * grain(p.x * 30.0 + 40.0, p.y * 5.0, 5u)
        - 34.0 * smooth_to(0.6, 0.85, grain(p.x * 9.0 + 8.0, p.y * 34.0, 5u));
    return vec4f(vec3f(v / 255.0), grain(p.x * 22.0 + 40.0, p.y * 6.0, 5u));
}

@fragment
fn paint(@builtin(position) texel: vec4f) -> Paint {
    let at = texel.xy / atlas.size * f32(atlas.side);
    let cell = vec2u(at);
    let picture = cell.y * atlas.side + cell.x;
    let is_flower = picture % 4u == 2u;
    let kind = kinds[2u * min(picture / 4u, atlas.plants - 1u) + select(0u, 1u, is_flower)];
    let form = u32(kind.centre.a);
    let inner = (fract(at) - atlas.margin) / (1.0 - 2.0 * atlas.margin);
    let p = vec2f(inner.x - 0.5, inner.y);
    var c: vec4f;
    if picture % 4u == 3u {
        c = stem(p);
    } else if is_flower && form != 0u && form != BRACTS {
        c = petals(kind, form, p);
    } else {
        c = leaf(kind, p, select(11u, 29u, picture % 4u == 1u));
    }
    // The slope of the relief is the same whatever the number of pictures.
    let height = c.a * 0.65 / f32(atlas.side);
    return Paint(vec4f(c.rgb, 1.0), vec4f(height, kind.roughness, 1.0, 0.0));
}
