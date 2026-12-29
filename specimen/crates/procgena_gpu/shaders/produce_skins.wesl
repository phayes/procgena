// The skins of whole fruit: colour, relief and roughness at each point. Marks of a known size,
// such as pores and scars, are drawn over them by produce_marks.wesl. After ProcThreeTree
// 2.31.0, nature/produce-texture.js. See fruit/LICENSE-TreeGen.
import package::produce_figure::{f, crease, eye, rand, ramp, rib, solid, suture, nearest, PI, TAU, LEMON, LIME, ORANGE};
import package::produce_paint::{look, ink, relief, rough, fill, to, light, hex, squared, stage, ripe, fbm, folds,
    corner, noise, spot, steep, Painted, Spot};

@vertex
fn cover(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return corner(i); }

const BROWN=0x6b4a2bu;
const SOOT=0x2c1f17u;
const UMBER=0x4a3322u;

fn begin(texel: vec4f) -> Spot {
    relief = 0.0;
    rough = look.roughness;
    return spot(texel.xy);
}
fn finish(o: Spot, texel: vec4f) -> Painted {
    // Past its best a skin only darkens.
    if f.old > 1.0 {
        let rotten = mix(hex(BROWN), hex(SOOT), 0.45);
        let mould = solid(o.p * 1.6 / f.wide + vec3f(31.0, 0.0, 0.0));
        to(rotten, 0.5 * (f.old - 1.0) * (0.35 + 0.9 * ramp(0.35, 0.7, mould)));
    }
    return Painted(vec4f(ink, 1.0), vec4f(relief * steep(texel.y), rough, 1.0, 0.0));
}

@fragment
fn apple(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let u = o.u;
    let t = o.t;
    let cloud = fbm(o.p * 0.42);
    let fine = solid(o.p * 9.0) - 0.5;
    let speck = solid(o.p * 21.0) - 0.5;
    let side = 0.5 + 0.5 * cos(u * TAU - f.phase);
    let ground = stage(hex(0x8fae3au), hex(0xd3a544u));
    fill(ground);
    to(hex(0xa9b552u), (0.45 * ramp(0.05, -0.35, cloud) + 0.55 * ramp(0.84, 0.99, t)) * (1.0 - 0.6 * ripe()));

    // The blush is a wash first. Short broken streaks only show where it thins out.
    let bent = u + 0.012 * cloud + 0.004 * fine;
    let streak = 0.5 * noise(bent, t * 0.8, 151, 4) + 0.3 * noise(bent, t, 67, 7) + 0.2 * noise(bent, t, 256, 13);
    let blush = (0.56 + 0.62 * side + 1.15 * cloud * f.vary) * ramp(-0.03, 0.2, t) * ramp(1.05, 0.88, t)
        * (1.0 - 0.62 * f.unripe);
    to(mix(ground, look.accent, 0.55), 0.85 * ramp(0.12, 0.82, blush + 0.3 * (streak - 0.5) + 0.12 * fine));
    to(look.accent, 0.94 * ramp(0.4, 0.92, blush + 0.55 * (streak - 0.5) + 0.1 * speck));
    to(look.accent * 0.62, 0.5 * ramp(0.95, 1.5, blush + 0.75 * (streak - 0.5) + 0.35 * cloud));
    light(0.985 + 0.09 * cloud + 0.05 * fine + 0.05 * speck);

    // Russet round the stalk, and the dark eye at the other end.
    var rust = 0.0;
    if t > 0.5 { rust = ramp(1.55, 0.6, o.r + 0.9 * (noise(u, 0.3, 31, 3) - 0.5) + 0.8 * cloud); }
    to(hex(0xa3824au), 0.62 * rust * (0.6 + 0.8 * solid(o.p * 12.0)));
    let end = ramp(0.06, 0.02, t);
    to(hex(BROWN), 0.6 * end);
    relief = 0.014 * cloud + 0.0016 * fine + 0.004 * rust * speck - 0.03 * folds(o.p * vec3f(2.0, 0.7, 2.0));

    // Wax is rubbed thin in places, which breaks up the shine.
    rough += 0.05 + 0.16 * ramp(0.42, 0.7, solid(o.p * 1.4 + vec3f(5.0, 0.0, 0.0))) + 0.06 * fine + 0.35 * rust
        + 0.2 * end + 0.15 * ripe();
    return finish(o, texel);
}

@fragment
fn pear(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let t = o.t;
    let cloud = fbm(o.p * 0.45);
    let fine = solid(o.p * 11.0) - 0.5;
    fill(stage(mix(look.base, hex(0x7f9a35u), 0.85), mix(look.base, hex(0xc9a23au), 0.7)));
    to(hex(0x8ea43au), 0.6 * ramp(0.12, -0.3, cloud));
    to(look.accent, 0.5 * ramp(0.35, 1.0, 0.5 + 0.5 * cos(o.u * TAU - f.phase) + cloud) * ramp(0.1, 0.35, t)
        * ramp(1.0, 0.7, t));
    light(0.98 + 0.16 * cloud + 0.05 * fine);
    let patches = 0.75 * ramp(0.16, 0.3, fbm(o.p * 0.9 + vec3f(7.0, 0.0, 0.0)) * f.vary);
    let rust = max(max(ramp(0.13, 0.03, t + 0.12 * cloud), ramp(0.88, 0.97, t + 0.2 * cloud)), patches);
    to(hex(0x9a713au), 0.62 * rust * (0.75 + 0.8 * fine));
    relief = 0.016 * cloud + 0.006 * fine * (0.3 + rust);
    rough += 0.1 * cloud + 0.28 * rust;
    return finish(o, texel);
}

@fragment
fn peach(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let u = o.u;
    let t = o.t;
    let cloud = fbm(o.p * 0.55);
    let down = solid(o.p * 17.0) - 0.5;
    let stipple = solid(o.p * 7.0) - 0.5;
    let deep = look.accent * 0.58;
    fill(stage(mix(look.base, hex(0xa9b558u), 0.75), look.base));
    to(hex(0xf3c766u), 0.45 * ramp(-0.05, -0.35, cloud));
    let side = 0.5 + 0.5 * cos(u * TAU - f.phase);
    let blush = (1.0 - 0.55 * f.unripe) * ramp(0.2, 1.0, 0.36 + 0.6 * side + 1.05 * cloud * f.vary + 0.34 * stipple
        + 0.24 * (noise(u, t, 61, 5) - 0.5));
    to(look.accent, blush * 0.9);
    to(deep, 0.62 * ramp(0.72, 1.25, blush + 0.8 * cloud + 0.4 * stipple));
    to(hex(0xc9ad4eu), 0.7 * ramp(0.9, 0.985, t));
    to(deep, 0.3 * squared(suture(u)) * ramp(0.02, 0.2, t));

    // Down on the skin scatters light and greys the colour a little.
    to(hex(0xe8b9a4u), 0.13 + 0.08 * down);
    light(0.98 + 0.07 * down);
    relief = 0.002 * down + 0.008 * cloud;
    rough += 0.06 * down;
    return finish(o, texel);
}

// Oil glands swell and sink under a leathery peel.
struct Peel {
    unripe: u32,
    old: u32,
    // A deeper tone of the peel.
    shade: u32,
    rise: f32,
    // How fine its cushions are.
    grain: f32,
    // Strength of the second colour at the stalk and in pale patches.
    green: f32,
    pale: f32,
}
@fragment
fn citrus(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let t = o.t;
    var peel = Peel(0x6f9a2eu, 0xc9701au, 0xd8660au, 0.05, 1.0, 0.2, 0.0);
    if f.form == LEMON { peel = Peel(0x7fa032u, 0xd8a526u, 0xe0ac12u, 0.062, 0.9, 0.3, 0.0); }
    if f.form == LIME { peel = Peel(0x3f6b1fu, 0xc2b340u, 0x426f1cu, 0.03, 1.25, 0.2, 0.5); }
    let ground = stage(hex(peel.unripe), hex(peel.old));
    let deep = mix(ground, hex(peel.shade), 0.9);

    // Cushions between the glands at two scales, and a grain finer than both.
    let cloud = fbm(o.p * 0.45);
    let bump = solid(o.p * 1.5) - 0.5;
    let pad = solid(o.p * 4.6 * peel.grain) - 0.5;
    let pebble = solid(o.p * 9.0 * peel.grain + vec3f(7.0, 0.0, 0.0)) - 0.5;
    let fine = solid(o.p * 19.0) - 0.5;
    let net = abs(2.0 * solid(o.p * 6.4 * peel.grain + vec3f(0.0, 3.0, 0.0)) - 1.0);
    fill(ground);
    to(deep, 0.6 * ramp(0.0, 0.34, cloud * f.vary) + 0.2 * ramp(0.05, -0.3, pad + 0.6 * pebble));
    to(mix(ground, hex(0xefe3bdu), 0.22), 0.5 * ramp(0.05, 0.4, pad + 0.5 * pebble));
    to(look.accent, peel.pale * ramp(-0.02, -0.34, cloud * f.vary));
    to(look.accent, peel.green * (ramp(0.86, 0.99, t + 0.15 * cloud) + 0.6 * ramp(0.1, 0.02, t)));
    light(0.985 + 0.08 * bump + 0.1 * pad + 0.09 * pebble + 0.05 * fine);

    // Folds run out from the stalk and darken where they are deepest.
    let fold = crease(o.u, t) / 0.05;
    let thin = ramp(0.8, 0.95, t) * (noise(o.u, 0.5, 29, 2) - 0.5) + ramp(0.12, 0.03, t) * (noise(o.u, 0.2, 23, 2) - 0.5);
    to(deep * 0.72, 0.42 * min(1.0, fold));
    relief = 0.03 * bump + peel.rise * (0.55 * pad + 0.42 * pebble - 0.14 * squared(1.0 - net) + 0.13 * fine)
        + 0.06 * thin - 0.03 * fold - 0.06 * folds(o.p * 1.4);
    rough += 0.08 * cloud - 0.1 * pad + 0.08 * fine + 0.12 * min(1.0, fold);
    return finish(o, texel);
}

@fragment
fn banana(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let u = o.u;
    let t = o.t;
    let freckle = hex(0x6a4420u);
    let cloud = fbm(o.p * vec3f(0.6, 0.3, 0.6));
    let fibre = noise(u, t, 83, 9) - 0.5;
    fill(stage(mix(look.base, hex(0x86a82eu), 0.9), mix(look.base, hex(0xd59a22u), 0.55)));
    light(0.985 + 0.12 * cloud + 0.045 * fibre);
    to(hex(0xb5bf4au), (0.55 - 0.45 * ripe()) * (ramp(0.76, 0.93, t + 0.1 * cloud) + 0.7 * ramp(0.24, 0.15, t)));

    // The five edges dry out first.
    let edge = ramp(0.16, 0.02, abs(sin(2.5 * TAU * u)));
    to(freckle, edge * (0.32 + 0.43 * ripe()) * ramp(0.42, 0.72, noise(u, t, 40, 27) + 0.2 * cloud) * ramp(0.1, 0.2, t));
    if f.old > 0.0 {
        to(freckle, 0.8 * ripe() * ramp(0.07, 0.26, fbm(o.p * vec3f(0.8, 0.5, 0.8) + vec3f(3.0, 0.0, 0.0))));
    }
    to(look.accent, 0.95 * ramp(0.15, 0.1, t + 0.05 * fibre));
    to(hex(SOOT), 0.8 * ramp(0.1, 0.06, t));
    relief = 0.006 * fibre + 0.02 * cloud;
    rough += 0.09 * cloud + 0.25 * ramp(0.14, 0.1, t);
    return finish(o, texel);
}

@fragment
fn pineapple(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let e = eye(o.u, o.t);
    let cloud = fbm(o.p * 0.3);
    let fine = solid(o.p * 6.0) - 0.5;
    let own = rand(f.seed + 911u, e.id) - 0.5;
    let d = length(vec2f(e.at.x, e.at.y * 1.15));
    fill(stage(look.base, mix(look.base, hex(0xa8621fu), 0.5)));
    to(mix(hex(0x6d7433u), hex(0x4f6b33u), f.unripe), ramp(0.35, 0.95, 0.24 + 0.42 * o.t + 0.45 * own + 0.9 * cloud
        + 0.5 * f.unripe + 0.25 * e.dome));
    light(0.88 + 0.3 * own + 0.3 * fine + 0.12 * e.dome);

    // Dark seams, a puckered field and a dry bract that ends in a small thorn.
    let seam = ramp(0.3, 0.0, e.edge);
    to(hex(UMBER), 0.82 * seam);
    let pucker = sin(atan2(e.at.y, e.at.x) * 14.0 + own * 20.0) * ramp(0.25, 0.7, d);
    light(1.0 + 0.07 * pucker);
    let bract = ramp(0.62, 0.36, d + 0.22 * max(0.0, -e.at.y) + 0.12 * fine);
    to(hex(0x8f7a5cu), 0.72 * bract);
    light(1.0 + bract * 0.24 * sin(e.at.x * 26.0));
    let thorn = ramp(0.17, 0.05, length(vec2f(e.at.x, (e.at.y + 0.1) * 0.55)));
    to(hex(SOOT), 0.75 * thorn);
    relief = 0.2 * ramp(0.0, 0.75, e.edge) + 0.02 * pucker + 0.07 * bract * (0.5 - 0.6 * e.at.y) + 0.1 * thorn
        + 0.03 * fine - 0.16;
    rough += 0.24 * bract + 0.2 * seam + 0.1 * fine;
    return finish(o, texel);
}

@fragment
fn mango(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let t = o.t;
    let cloud = fbm(o.p * 0.28);
    let fine = solid(o.p * 9.0) - 0.5;
    let side = 0.5 + 0.5 * cos(o.u * TAU - 0.6);
    fill(stage(mix(look.base, hex(0x6f9438u), 0.85), mix(look.base, hex(0xdd9420u), 0.7)));
    to(hex(0x8c9c3cu), 0.8 * ramp(0.62, 0.2, side + 0.9 * cloud * f.vary + 0.35 * t) * (1.0 - 0.7 * ripe()));
    to(look.accent, (0.92 - 0.57 * f.unripe) * ramp(0.62, 1.2, side * 0.85 + 0.45 * t + 1.1 * cloud * f.vary));
    to(look.accent * 0.6, 0.45 * ramp(1.0, 1.5, side * 0.85 + 0.55 * t + 1.1 * cloud));
    light(0.98 + 0.1 * cloud + 0.03 * fine);
    relief = 0.03 * cloud - 0.05 * folds(o.p * vec3f(1.2, 0.5, 1.2));
    rough += 0.1 * cloud + 0.05 * fine;
    return finish(o, texel);
}

@fragment
fn avocado(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let cloud = fbm(o.p * 0.5);
    let large = solid(o.p * 4.4);
    let small = solid(o.p * 8.5 + vec3f(3.0, 0.0, 0.0));
    let fine = solid(o.p * 18.0);

    // Pebbled leather: rounded knobs with narrow creases between them.
    let knob = 1.0 - pow(abs(2.0 * large - 1.0), 1.3) * 0.7 - abs(2.0 * small - 1.0) * 0.5;
    fill(stage(mix(look.base, hex(0x4f7030u), 0.85), mix(look.base, hex(0x211a1au), 0.8)));
    to(hex(0x4d5a2au), 0.75 * ramp(-0.02, 0.3, cloud * f.vary) * (1.0 - 0.8 * ripe()));
    to(hex(0x3a2230u), 0.55 * ramp(0.02, -0.3, cloud));
    light(0.78 + 0.5 * knob + 0.12 * (fine - 0.5));
    to(look.accent, 0.45 * ramp(0.72, 1.0, knob) * ramp(0.4, 0.7, fine));
    to(hex(BROWN), 0.6 * ramp(0.95, 0.99, o.t));
    relief = 0.055 * knob + 0.01 * fine - 0.03;
    rough += 0.16 * (0.5 - knob) + 0.1 * cloud;
    return finish(o, texel);
}

// One mat of strands, combed a little off the axis. Coir is read in space, so its strands keep
// one thickness from end to end.
fn mat(p: vec3f, close: f32, long: f32, slant: f32, sway: vec2f) -> f32 {
    let at = vec3f((p.x + slant * p.y) * close + sway.x, p.y * long + sway.y, (p.z - slant * p.y) * close + sway.x);
    return 1.0 - abs(2.0 * solid(at) - 1.0);
}
@fragment
fn coconut(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let p = o.p;
    let cloud = fbm(p * 0.35);
    let sway = vec2f(1.4 * (solid(p * 0.5) - 0.5), 1.6 * (solid(p * 0.8 + vec3f(9.0, 0.0, 0.0)) - 0.5));
    let strand = 0.36 * pow(mat(p, 8.0, 0.5, 0.22, sway), 2.2) + 0.42 * pow(mat(p, 13.0, 0.62, -0.3, sway), 2.6)
        + 0.5 * pow(mat(p, 20.0, 0.9, 0.06, sway), 2.8);
    let fuzz = solid(p * vec3f(19.0, 12.0, 19.0)) - 0.5;

    // The husk leaves a fresh nut pale. It darkens as it dries.
    fill(stage(hex(0xa9804fu), look.base * 0.72));
    light(0.62 + 0.72 * strand + 0.34 * fuzz + 0.35 * cloud * f.vary);
    to(mix(look.accent, hex(0xd2ab74u), 0.5), 0.62 * ramp(0.42, 0.98, strand + 0.2 * fuzz + 0.25 * cloud));
    to(hex(SOOT), 0.36 * ramp(0.3, 0.06, strand + 0.15 * fuzz));

    // Bare shell where the fibre has come off.
    let bald = ramp(0.16, 0.34, fbm(p * 0.4 + vec3f(5.0, 0.0, 0.0)));
    to(hex(0x5a3c26u), 0.45 * bald);
    relief = (0.11 * strand + 0.03 * fuzz - 0.05) * (1.0 - 0.55 * bald);
    rough += 0.04 * fuzz - 0.1 * bald;
    return finish(o, texel);
}

@fragment
fn pomegranate(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let cloud = fbm(o.p * 0.4);
    let fine = solid(o.p * 8.0) - 0.5;
    fill(stage(mix(look.base, hex(0xa3a04au), 0.8), look.base));
    to(hex(0xe6b85eu), 0.55 * ramp(0.0, -0.3, cloud));
    let red = 0.62 + 0.3 * cos(o.u * TAU - f.phase) + 1.3 * cloud * f.vary + 0.3 * (noise(o.u, o.t, 57, 5) - 0.5);
    to(look.accent, (0.93 - 0.53 * f.unripe) * ramp(0.12, 0.72, red));
    to(look.accent * 0.6, 0.6 * ramp(0.75, 1.3, red));
    light(0.98 + 0.08 * fine + 0.12 * cloud);
    to(hex(0x8f4a2cu), 0.3 * ramp(0.35, 0.08, rib(o.u)) * ramp(0.2, 0.4, o.t));
    relief = 0.035 * cloud + 0.01 * fine;
    rough += 0.14 * cloud + 0.06 * fine;
    return finish(o, texel);
}

@fragment
fn strawberry(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let cloud = fbm(o.p * 1.4);
    fill(stage(mix(look.base, hex(0xd5dda0u), 0.88), look.base * 0.72));
    light(0.96 + 0.25 * cloud);
    to(hex(0xf0b48au), 0.62 * ramp(0.85, 0.99, o.t + 0.1 * cloud));
    to(look.base * 0.62, 0.35 * ramp(0.05, 0.3, cloud));
    relief = 0.012 * cloud + 0.002 * solid(o.p * 30.0);
    rough += 0.08 * cloud;
    return finish(o, texel);
}

@fragment
fn watermelon(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let p = o.p;
    let t = o.t;
    let cloud = fbm(p * 0.12);
    let fine = solid(p * 2.6) - 0.5;
    let net = solid(p * 1.1);
    fill(stage(mix(look.base, hex(0xa9c47au), 0.4), look.base));
    light(0.97 + 0.2 * cloud + 0.1 * fine);

    // Pale veins between the stripes branch from their feathered edges.
    let vein = 1.0 - abs(2.0 * solid(vec3f(p.x * 0.75 + fine, p.y * 0.55 + fine, p.z * 0.75)) - 1.0);
    to(hex(0x57793au), 0.34 * ramp(0.6, 0.98, vein) * ramp(0.3, 0.7, net) + 0.22 * ramp(0.55, 0.8, net));

    // Ten stripes, each with a width of its own.
    let s = o.u * 10.0 + 0.55 * (solid(p * 0.16 + vec3f(3.0, 0.0, 0.0)) - 0.5);
    let i = u32(nearest(s) + 10.0) % 10u;
    let width = 0.2 + 0.07 * rand(f.seed + 911u, i);
    let sway = 9.0 * rand(f.seed + 911u, 10u + i);
    let jag = 0.2 * (solid(vec3f(p.x * 0.62, p.y * 0.42 + sway, p.z * 0.62)) - 0.5)
        + 0.13 * (solid(p * vec3f(1.7, 0.85, 1.7)) - 0.5) + 0.07 * (solid(p * vec3f(4.2, 2.0, 4.2)) - 0.5);
    let ends = ramp(0.01, 0.12, t) * ramp(0.995, 0.93, t);
    let body = width * (0.62 + 0.38 * ends) + jag * f.vary;
    let dark = ramp(0.05, -0.035, abs(s - nearest(s)) - body);
    to(look.accent, 0.94 * dark);

    // Light flecks inside the dark stripes.
    to(hex(0x3f6a33u), 0.55 * dark * ramp(0.62, 0.85, solid(p * vec3f(1.3, 0.7, 1.3) + vec3f(8.0, 0.0, 0.0))));
    light(1.0 - 0.08 * dark * fine);

    // It ripened on this side and never saw the sun.
    let lain = ramp(0.6, 0.95, 0.5 - 0.5 * cos(o.u * TAU) + 0.35 * cloud) * ramp(0.12, 0.35, t) * ramp(0.95, 0.72, t);
    to(hex(0xe3c878u), 0.9 * lain * (1.0 - 0.35 * dark));
    to(hex(UMBER), 0.55 * ramp(0.022, 0.012, t) + 0.4 * ramp(0.985, 0.995, t));
    relief = 0.02 * cloud + 0.004 * fine;
    rough += 0.12 * cloud + 0.14 * lain + 0.04 * fine;
    return finish(o, texel);
}

@fragment
fn pumpkin(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let u = o.u;
    let t = o.t;
    let ground = stage(mix(look.base, hex(0x6f8436u), 0.8), mix(look.base, hex(0xb9641eu), 0.6));
    let back = rib(u);
    let cloud = fbm(o.p * 0.11);
    let fine = solid(o.p * 2.4) - 0.5;

    // A shallower crease runs down the middle of every rib.
    let way = fract(u * f.ribs) - 0.5 + 0.05 * (solid(vec3f(3.0, o.p.y * 0.2, u * 20.0)) - 0.5);
    let middle = exp(-squared(way / 0.07));
    let streak = 0.6 * noise(u + 0.01 * cloud, t, 97, 4) + 0.4 * noise(u, t, 211, 9) - 0.5;
    fill(ground);
    to(mix(ground, hex(0xf0b45au), 0.75), 0.65 * ramp(0.02, 0.4, streak + 0.7 * cloud * f.vary));
    to(mix(ground, hex(0xa8420cu), 0.7), 0.7 * ramp(0.75, 0.15, back) + 0.3 * middle
        + 0.5 * ramp(0.02, -0.34, streak + 0.5 * cloud));
    light(0.99 + 0.07 * fine + 0.12 * cloud);
    to(hex(0x8a8a3au), 0.6 * ramp(0.89, 0.985, t + 0.06 * streak));
    to(hex(0xe8c074u), 0.55 * ramp(0.2, 0.05, t + 0.15 * cloud));
    to(hex(UMBER), 0.6 * ramp(0.02, 0.008, t));
    relief = 0.11 * streak + 0.02 * fine - 0.2 * middle * ramp(0.03, 0.2, t) * ramp(1.0, 0.86, t) + 0.05 * cloud;
    rough += 0.13 * cloud + 0.08 * fine + 0.1 * (1.0 - back);
    return finish(o, texel);
}

@fragment
fn butternut(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let t = o.t;
    let cloud = fbm(o.p * vec3f(0.2, 0.14, 0.2));
    let fine = solid(o.p * 4.0) - 0.5;
    let streak = 0.5 * noise(o.u, t, 53, 4) + 0.5 * noise(o.u, t, 131, 9) - 0.5;
    fill(stage(mix(look.base, hex(0xa9b572u), 0.75), mix(look.base, hex(0xb9803fu), 0.55)));
    to(hex(0xefcf98u), 0.55 * ramp(0.0, 0.36, streak + 0.9 * cloud * f.vary));
    to(hex(0xbf7f3eu), 0.4 * ramp(0.0, -0.36, streak + 0.8 * cloud));
    light(0.985 + 0.07 * fine);
    to(hex(0x8a9150u), 0.4 * ramp(0.93, 0.985, t + 0.1 * streak));
    to(hex(BROWN), 0.6 * ramp(0.035, 0.015, t));
    relief = 0.022 * streak + 0.008 * fine + 0.04 * cloud;
    rough += 0.12 * cloud + 0.06 * fine;
    return finish(o, texel);
}

@fragment
fn tomato(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let t = o.t;
    let cloud = fbm(o.p * 0.4);
    fill(stage(mix(look.base, hex(0x7f9e3au), 0.93), look.base * 0.84));
    to(mix(hex(0xe2571au), hex(0x4f7a2au), f.unripe),
        0.45 * ramp(0.02, 0.35, cloud * f.vary) + 0.75 * ramp(0.8, 0.97, t + 0.12 * cloud));
    to(hex(0xc9a03au), 0.35 * ramp(0.945, 0.99, t + 0.05 * (noise(o.u, 0.4, 41, 3) - 0.5)));
    light(0.98 + 0.12 * cloud);
    to(hex(BROWN), 0.6 * ramp(0.012, 0.004, t));
    relief = 0.012 * cloud - 0.06 * folds(o.p * vec3f(1.1, 0.8, 1.1));
    rough += 0.06 * cloud;
    return finish(o, texel);
}

@fragment
fn aubergine(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let t = o.t;
    let cloud = fbm(o.p * vec3f(0.3, 0.2, 0.3));
    let streak = noise(o.u, t, 89, 4) - 0.5;
    fill(stage(mix(look.base, hex(0x6a3a6au), 0.6), mix(look.base, hex(0x3f2718u), 0.45)));
    to(hex(0x4a1c3cu), 0.55 * ramp(0.0, 0.4, cloud * f.vary + 0.4 * streak));
    light(0.95 + 0.3 * cloud + 0.14 * streak);

    // Skin that the calyx has covered stays pale.
    to(hex(0xb59a9au), 0.7 * ramp(0.79, 0.86, t + 0.05 * streak));
    to(hex(BROWN), 0.75 * ramp(0.022, 0.008, t));
    relief = 0.02 * cloud + 0.006 * streak - 0.07 * folds(o.p * vec3f(1.2, 0.35, 1.2));
    rough += 0.07 * cloud + 0.2 * ramp(0.02, 0.01, t);
    return finish(o, texel);
}

@fragment
fn pepper(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let t = o.t;
    let ground = stage(mix(look.base, hex(0x3f7a24u), 0.97), look.base * 0.8);
    let cloud = fbm(o.p * 0.4);
    fill(ground);
    to(ground * 0.72, 0.5 * ramp(0.02, -0.35, cloud * f.vary) + 0.3 * ramp(0.5, 0.1, rib(o.u)));
    to(mix(hex(0xe0561au), hex(0x6f9c3au), f.unripe), 0.4 * ramp(0.1, 0.4, cloud) + 0.3 * ramp(0.84, 0.96, t));
    light(0.99 + 0.08 * cloud);
    to(hex(0x8a7a3au), 0.6 * ramp(0.02, 0.005, t));
    relief = 0.05 * cloud + 0.018 * (solid(o.p * vec3f(1.6, 1.1, 1.6)) - 0.5) - 0.08 * folds(o.p * vec3f(1.3, 0.4, 1.3));
    rough += 0.06 * cloud;
    return finish(o, texel);
}

@fragment
fn cucumber(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let u = o.u;
    let t = o.t;
    let cloud = fbm(o.p * vec3f(0.35, 0.2, 0.35));
    let fine = solid(o.p * 7.0) - 0.5;

    // Pale lines start at the flower end and fade towards the stalk.
    let strip = ramp(0.5, 0.78, noise(u, t, 21, 2) + 0.5 * ramp(0.45, 0.0, t) - 0.22 + 0.2 * (noise(u, t, 70, 30) - 0.5));
    fill(stage(mix(look.base, hex(0x3f7a2cu), 0.6), mix(look.base, hex(0xb3a238u), 0.65)));
    light(0.95 + 0.4 * cloud * f.vary + 0.12 * fine);
    to(look.accent, 0.62 * strip * ramp(0.72, 0.1, t) + 0.35 * ramp(0.07, 0.01, t));
    to(hex(0x4f7a33u), 0.4 * ramp(0.05, 0.3, cloud));

    // The side on the ground stays light.
    to(hex(0xa8b865u), 0.5 * ramp(0.75, 1.0, 0.5 - 0.5 * cos(u * TAU) + 0.3 * cloud));
    to(hex(BROWN), 0.6 * ramp(0.012, 0.004, t));
    relief = 0.03 * (noise(u, t, 17, 5) - 0.5) + 0.012 * cloud + 0.004 * fine;
    rough += 0.1 * cloud + 0.06 * fine;
    return finish(o, texel);
}

@fragment
fn courgette(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let u = o.u;
    let t = o.t;
    let cloud = fbm(o.p * vec3f(0.35, 0.22, 0.35));
    let fine = solid(o.p * 8.0) - 0.5;
    let line = ramp(0.55, 0.9, 0.5 + 0.5 * cos(10.0 * TAU * u) + 0.6 * (noise(u, t, 60, 14) - 0.5));
    fill(stage(mix(look.base, hex(0x4f8436u), 0.6), mix(look.base, hex(0x6a6a2cu), 0.5)));
    light(0.94 + 0.4 * cloud * f.vary + 0.1 * fine);
    to(look.accent, 0.24 * line);
    to(hex(0xa9b56cu), 0.55 * ramp(0.95, 0.985, t) + 0.5 * ramp(0.05, 0.012, t));
    to(hex(0x8ea45au), 0.35 * ramp(0.8, 1.0, 0.5 - 0.5 * cos(u * TAU) + 0.3 * cloud));
    relief = 0.012 * (line - 0.5) + 0.012 * cloud;
    rough += 0.1 * cloud;
    return finish(o, texel);
}

@fragment
fn chilli(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let ground = stage(hex(0x3f7a24u), hex(0x5f140fu));
    let cloud = fbm(o.p * vec3f(0.9, 0.4, 0.9));
    let line = noise(o.u, o.t, 31, 4) - 0.5;
    fill(ground);
    to(ground * 0.66, 0.5 * ramp(0.0, -0.35, cloud * f.vary));
    to(hex(0xe0501cu), 0.3 * ramp(0.1, 0.4, cloud + 0.3 * line) * (1.0 - f.unripe));
    light(0.99 + 0.07 * line);
    relief = 0.02 * cloud + 0.012 * line - 0.05 * folds(o.p * vec3f(2.4, 0.5, 2.4));
    rough += 0.06 * cloud;
    return finish(o, texel);
}

@fragment
fn bean_pod(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let t = o.t;
    let cloud = fbm(o.p * vec3f(1.2, 0.6, 1.2));
    let fine = solid(o.p * vec3f(15.0, 9.0, 15.0)) - 0.5;
    let line = noise(o.u, t, 37, 6) - 0.5;

    // The seeds swell the pod one behind the other, and a seam runs down each edge.
    let c = (t - 0.12) * 9.5;
    let bean = select(0.0, cos((fract(c) - 0.5) * PI), c > 0.0 && c < 7.4);
    let seam = exp(-squared(sin(o.u * TAU) / 0.09));
    fill(stage(hex(0x7fae45u), hex(0xb3a05cu)));
    light(0.93 + 0.3 * cloud * f.vary + 0.1 * fine + 0.12 * line + 0.1 * bean);
    to(look.accent, 0.45 * seam + 0.25 * ramp(0.06, 0.01, t));
    to(look.base * 0.7, 0.25 * ramp(0.2, 0.0, bean) * ramp(0.1, 0.2, t));
    relief = 0.05 * bean + 0.02 * seam + 0.006 * fine + 0.008 * line;
    rough += 0.08 * cloud + 0.06 * fine;
    return finish(o, texel);
}

@fragment
fn kiwi(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let t = o.t;
    let cloud = fbm(o.p * 0.6);
    let fuzz = 0.55 * (1.0 - abs(2.0 * solid(o.p * vec3f(24.0, 9.0, 24.0)) - 1.0))
        + 0.45 * solid(o.p * vec3f(15.0, 5.0, 15.0) + vec3f(4.0, 0.0, 0.0));
    let fine = solid(o.p * 21.0) - 0.5;
    fill(stage(hex(0x8d8a4au), hex(0x4f3820u)));
    light(0.8 + 0.34 * cloud * f.vary + 0.3 * fuzz + 0.16 * fine);
    to(look.accent, 0.3 * ramp(0.6, 0.95, fuzz));
    to(hex(0x6f7a3cu), 0.3 * ramp(0.05, 0.35, cloud));
    to(hex(BROWN), 0.6 * (ramp(0.95, 0.99, t) + ramp(0.05, 0.02, t)));
    relief = 0.018 * fuzz + 0.01 * fine + 0.02 * cloud;
    rough += 0.05 * fine;
    return finish(o, texel);
}

@fragment
fn dragon_fruit(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let cloud = fbm(o.p * 0.4);
    let fine = solid(o.p * 8.0) - 0.5;
    let line = noise(o.u, o.t, 47, 5) - 0.5;
    fill(stage(hex(0x7f9f3cu), hex(0x8d2a48u)));
    to(hex(0xea5a92u), 0.55 * ramp(-0.02, 0.35, cloud * f.vary + 0.4 * line));
    to(look.base * 0.7, 0.4 * ramp(0.0, -0.35, cloud));
    to(look.accent, 0.55 * ramp(0.88, 0.99, o.t));
    light(0.97 + 0.08 * fine + 0.1 * line);
    relief = 0.03 * cloud + 0.02 * line + 0.005 * fine;
    rough += 0.1 * cloud + 0.05 * fine;
    return finish(o, texel);
}

@fragment
fn lychee(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let e = eye(o.u, o.t);
    let cloud = fbm(o.p * 0.9);
    let fine = solid(o.p * 14.0) - 0.5;
    let tip = ramp(0.16, 0.03, length(e.at));
    fill(stage(hex(0x9da04au), hex(0x6a3a26u)));
    to(look.accent, 0.55 * ramp(0.02, 0.36, cloud * f.vary) + 0.35 * ramp(0.09, 0.0, e.edge));
    to(look.base * 0.62, 0.5 * ramp(0.05, -0.3, cloud));
    light(0.86 + 0.24 * e.dome + 0.16 * fine);
    to(hex(0x5a2620u), 0.6 * tip);
    relief = 0.06 * sqrt(e.dome) + 0.035 * tip + 0.008 * fine - 0.05;
    rough += 0.08 * fine + 0.1 * (1.0 - e.dome);
    return finish(o, texel);
}

@fragment
fn fig(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let t = o.t;
    let cloud = fbm(o.p * vec3f(0.55, 0.4, 0.55));
    let line = 0.6 * noise(o.u + 0.01 * cloud, t, 41, 2) + 0.4 * noise(o.u, t, 97, 4) - 0.5;
    let fine = solid(o.p * 9.0) - 0.5;
    fill(stage(hex(0x7f9a48u), hex(0x2a1c22u)));

    // Ribs stay green longest, near the neck most of all.
    to(look.accent, (0.75 - 0.3 * f.unripe) * ramp(0.05, 0.5, line + 0.9 * (t - 0.62) + 0.5 * cloud * f.vary));
    to(look.base * 0.6, 0.4 * ramp(0.02, -0.35, line + cloud));

    // Bloom dulls the skin unevenly.
    to(hex(0x8c86a0u), 0.24 * ramp(-0.1, 0.3, cloud + 0.4 * fine));
    light(0.97 + 0.1 * fine);
    to(hex(0xa8553fu), 0.7 * ramp(0.035, 0.012, t));
    relief = 0.035 * line + 0.02 * cloud + 0.004 * fine;
    rough += 0.12 * cloud + 0.05 * fine;
    return finish(o, texel);
}

@fragment
fn grapes(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let dark = look.base.x + look.base.y < 160.0 / 255.0;
    let cloud = fbm(o.p * 0.7);
    let fine = solid(o.p * 9.0) - 0.5;
    fill(stage(hex(0x8da84au), hex(select(0xb58f45u, 0x3a2420u, dark))));
    to(hex(select(0xd3cf7cu, 0x6a2a4au, dark)), 0.5 * ramp(0.0, 0.35, cloud * f.vary));

    // Light passes the rim of a berry, and wax greys the rest.
    to(hex(select(0xdfe3b4u, 0x8f8fb0u, dark)),
        select(0.24, 0.42, dark) * ramp(-0.4, 0.45, cloud + 0.35 * fine + 0.2 * cos(o.u * TAU)));
    to(hex(BROWN), 0.7 * ramp(0.035, 0.012, o.t) + 0.35 * ramp(0.95, 0.99, o.t));
    light(0.98 + 0.05 * fine);
    relief = 0.004 * cloud;
    rough += 0.2 * ramp(-0.12, 0.25, cloud) + 0.05 * fine;
    return finish(o, texel);
}
