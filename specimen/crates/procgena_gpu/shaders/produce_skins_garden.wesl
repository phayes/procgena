// The skins of roots, bulbs, heads, maize and mushrooms, as produce_skins.wesl paints those of
// fruit. After ProcThreeTree 2.31.0, nature/produce-texture.js. See fruit/LICENSE-TreeGen.
import package::produce_figure::{f, kernel, kernel_own, nearest, ramp, rib, solid, PI, TAU};
import package::produce_paint::{look, ink, relief, rough, fill, to, light, hex, squared, stage, ripe, fbm, folds,
    corner, noise, crack, Painted};
import package::produce_skins::{begin, finish, BROWN};

@vertex
fn cover(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return corner(i); }

@fragment
fn maize(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let here = kernel(o.u, o.t);
    let tone = kernel_own(here.id + 3u);
    let soft = kernel_own(here.id + 2u);
    let sunk = select(0.0, 0.5 + 0.5 * tone, kernel_own(here.id + 1u) < 0.3);
    let at = here.at;

    // Neighbours press most kernels into rounded blocks. Some stay nearly square.
    let power = 2.05 + 1.7 * pow(soft, 2.5);
    let reach = pow(pow(abs(at.x * 1.02), power) + pow(abs(at.y * 1.05), power * 1.08), 1.0 / power);
    let dome = sqrt(max(0.0, 1.0 - pow(reach, 2.4)));
    let grown = ramp(0.0, 0.09, o.t);
    let cloud = fbm(o.p * vec3f(0.5, 0.4, 0.5));
    let fine = solid(o.p * 11.0) - 0.5;
    fill(stage(hex(0xf0e6a8u), hex(0xc9821au)));
    light(0.86 + 0.26 * tone + 0.16 * cloud + 0.05 * fine - 0.27 * sunk);
    to(hex(0xfbe79au), 0.5 * ramp(0.62, 1.0, dome) * (0.25 + tone));

    // Skin thins towards the cob and darkens at the sides.
    to(hex(0xcf8a18u), 0.7 * ramp(0.72, 0.25, dome) * (0.75 + 0.5 * sunk));
    to(hex(0x6f4a14u), 0.86 * ramp(0.34, 0.02, dome));

    // A pale crescent marks the germ of some of them.
    if soft > 0.45 {
        let crescent = (length(at + vec2f(0.0, 0.5)) - 0.5) / 0.14;
        to(hex(0xfff0bdu), 0.3 * exp(-squared(crescent)) * ramp(0.5, 0.8, dome));
    }
    to(hex(0xe6d59au), 0.75 * (1.0 - grown));
    let dent = ramp(0.38, 0.0, length(at));
    relief = (0.2 * dome * (0.4 + 0.6 * grown) * (0.8 + 0.4 * tone) - 0.02 * dent * soft - 0.1) * (1.0 - 0.35 * sunk)
        - 0.05 * sunk - 0.07 * f.old * dent;
    rough += 0.4 * ramp(0.55, 0.1, dome) + 0.1 * (tone - 0.5) + 0.05 * fine;
    return finish(o, texel);
}

@fragment
fn potato(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let p = o.p;
    let cloud = fbm(p * 0.45);
    let fine = solid(p * 9.0) - 0.5;

    // Flaking, netted cork.
    let net = solid(vec3f(p.x * 4.0 + 2.0 * fine, p.y * 2.6, p.z * 4.0 + 2.0 * fine));
    let small = solid(p * vec3f(11.0, 8.0, 11.0) + vec3f(3.0, 0.0, 0.0));
    fill(stage(mix(look.base, hex(0xdbbd7cu), 0.7), mix(look.base, hex(0x8a8a4au), 0.35)));
    light(0.96 + 0.26 * cloud + 0.16 * fine);
    to(look.accent, 0.26 * ramp(0.55, 0.9, net) + 0.24 * ramp(0.6, 0.9, small) + 0.3 * ramp(0.08, 0.32, cloud * f.vary));
    let soil = ramp(0.1, 0.34, fbm(p * 0.7 + vec3f(4.0, 0.0, 2.0)) + 0.24 * fine) * (0.75 - 0.45 * f.unripe);
    to(hex(0x5a4431u), 0.62 * soil);
    relief = 0.014 * cloud - 0.008 * ramp(0.5, 0.9, net) + 0.008 * fine + 0.02 * soil * (0.6 + fine)
        - 0.08 * folds(p * vec3f(1.6, 1.1, 1.6));
    rough += 0.1 * soil + 0.06 * fine;
    return finish(o, texel);
}

@fragment
fn carrot(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let p = o.p;
    let t = o.t;
    let cloud = fbm(p * vec3f(0.7, 0.35, 0.7));
    let fine = solid(p * 9.0) - 0.5;

    // Growth rings close round the root, broken and never quite level.
    let wave = p.y * 1.9 + 1.5 * (solid(p * vec3f(0.9, 0.8, 0.9)) - 0.5);
    let ring = solid(vec3f(3.1 + p.x * 0.6, wave * 1.3, 7.7 + p.z * 0.6)) - 0.5;
    let split = 1.0 - abs(2.0 * solid(vec3f(9.0 + p.x * 0.8, wave * 2.3, 1.7 + p.z * 0.8)) - 1.0);
    let thin = solid(p * vec3f(0.7, 9.0, 0.7)) - 0.5;
    let skin = solid(p * vec3f(5.0, 2.4, 5.0)) - 0.5;
    let slit = ramp(0.86, 0.99, split) * ramp(0.42, 0.6, solid(p * vec3f(0.8, 1.7, 0.8) + vec3f(4.0, 0.0, 0.0)));
    fill(stage(hex(0xeda04au), hex(0xa95f2cu)));
    light(0.97 + 0.26 * cloud * f.vary + 0.08 * fine + 0.08 * skin);
    to(hex(0xb8571cu), 0.42 * ramp(0.0, -0.35, ring + 0.5 * thin));
    to(hex(0xf0a765u), 0.42 * ramp(0.05, 0.4, ring + 0.6 * cloud));
    to(hex(0x8a451au), 0.55 * slit);

    // Pale film where the skin was rubbed when it was washed.
    let rubbed = fbm(p * vec3f(1.1, 0.8, 1.1) + vec3f(3.0, 0.0, 0.0)) + 0.2 * fine;
    to(hex(0xf3c79au), 0.36 * ramp(0.12, 0.34, rubbed));

    // The thin end never coloured up, and green light reached the shoulder.
    let tip = 1.0 - min(1.0, p.y / (0.2 * f.top));
    to(hex(0xecd3a4u), 0.85 * ramp(0.12, 0.85, tip + 0.3 * cloud));
    to(hex(0x8d8a3eu), 0.62 * ramp(0.9, 0.975, t + 0.09 * cloud + 0.05 * thin));

    // A dark corky rim holds the stub of the leaves.
    let rim = o.r / f.wide;
    if t > 0.9 {
        to(hex(0x3f3022u), 0.88 * ramp(0.44, 0.33, rim + 0.05 * fine + 0.04 * sin(o.u * 40.0)));
        to(look.accent, 0.7 * ramp(0.2, 0.1, rim));
        rough += 0.25 * ramp(0.44, 0.33, rim);
    }
    relief = 0.035 * ring + 0.022 * thin + 0.006 * fine + 0.012 * skin - 0.05 * slit
        - 0.07 * f.old * abs(noise(o.u, t, 23, 3) - 0.5);
    rough += 0.1 * cloud + 0.06 * fine + 0.12 * slit;
    return finish(o, texel);
}

@fragment
fn beetroot(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let p = o.p;
    let cloud = fbm(p * 0.5);
    let fine = solid(p * 8.0) - 0.5;
    let ring = solid(vec3f(p.x * 0.35, p.y * 3.4 + 0.8 * cloud, p.z * 0.35)) - 0.5;
    fill(stage(mix(look.base, look.accent, 0.5), look.base));
    to(look.accent, 0.55 * ramp(0.02, 0.36, cloud * f.vary + 0.4 * ring));
    light(0.94 + 0.35 * cloud + 0.18 * fine);
    let net = solid(vec3f(p.x * 5.0 + fine, p.y * 6.0, p.z * 5.0 + fine));
    let patches = ramp(0.06, 0.32, fbm(p * vec3f(0.6, 0.8, 0.6) + vec3f(5.0, 0.0, 0.0)));
    let crust = max(max(patches, ramp(0.8, 0.97, o.t + 0.18 * cloud)), 0.7 * ramp(0.3, 0.12, o.t));
    to(hex(0x6a5140u), (0.32 + 0.34 * ramp(0.6, 0.95, net)) * crust);
    relief = 0.03 * ring + 0.013 * fine * (0.5 + crust) + 0.02 * cloud - 0.008 * ramp(0.85, 1.0, net) * crust;
    rough += 0.14 * crust + 0.06 * fine - 0.05;
    return finish(o, texel);
}

@fragment
fn onion(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let t = o.t;
    let ground = stage(mix(look.base, hex(0xd9c48au), 0.6), look.base);
    let cloud = fbm(o.p * 0.4);
    let line = noise(o.u, t, 63, 1) - 0.5;
    let fine = noise(o.u + 0.003 * cloud, t, 197, 2) - 0.5;

    // Dry outer scales tear away and show a fresher one beneath.
    let tear = ramp(0.0, 0.035, fbm(o.p * vec3f(0.33, 0.22, 0.33) + vec3f(11.0, 0.0, 0.0)) - 0.1 + 0.05 * line);
    fill(ground);
    to(hex(0xe0a552u), 0.55 * ramp(-0.02, -0.4, cloud * f.vary + 0.4 * line));
    light(0.97 + 0.22 * line + 0.2 * fine + 0.12 * cloud);
    to(look.accent, 0.45 * ramp(0.1, 0.42, line + 0.7 * fine) + 0.3 * ramp(0.05, 0.35, cloud));
    to(mix(ground, hex(0xcf8a40u), 0.5), 0.5 * tear);
    light(1.0 + 0.05 * tear);
    to(hex(0xc9a464u), 0.75 * ramp(0.78, 0.9, t + 0.06 * line));
    to(hex(0x9a7a4au), 0.7 * ramp(0.075, 0.03, t));
    relief = 0.014 * line + 0.008 * fine - 0.02 * tear + 0.05 * line * ramp(0.72, 0.88, t);
    rough += 0.12 * cloud - 0.06 * tear + 0.3 * ramp(0.76, 0.88, t) + 0.25 * ramp(0.08, 0.03, t);
    return finish(o, texel);
}

@fragment
fn garlic(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let u = o.u;
    let t = o.t;
    let cloud = fbm(o.p * 0.6);
    let line = noise(u, t, 58, 1) - 0.5;
    let fine = noise(u + 0.004 * cloud, t, 181, 3) - 0.5;
    let wrinkle = noise(u + 0.02 * cloud, t, 107, 11) - 0.5;
    fill(stage(look.base, mix(look.base, hex(0xcdb98au), 0.6)));
    light(0.985 + 0.09 * line + 0.1 * fine + 0.07 * cloud);

    // Violet veins fade out over the paper.
    to(look.accent, (0.6 * ramp(0.08, 0.4, line + 0.35 * fine + 0.55 * cloud * f.vary) + 0.12) * ramp(0.98, 0.5, t)
        * (0.8 + 0.4 * f.unripe));
    to(hex(0xb59a72u), 0.4 * ramp(0.45, 0.05, rib(u)) * ramp(0.12, 0.3, t) * ramp(0.85, 0.6, t));
    to(hex(0xb89c6cu), 0.75 * ramp(0.14, 0.045, t + 0.05 * line) + 0.55 * ramp(0.8, 1.0, t + 0.1 * line));
    let flake = ramp(0.0, 0.2, fbm(o.p * vec3f(0.7, 0.5, 0.7) + vec3f(3.0, 0.0, 0.0)) - 0.09);
    light(1.0 - 0.03 * flake);
    relief = 0.01 * line + 0.012 * wrinkle + 0.006 * fine + 0.04 * line * ramp(0.65, 0.85, t);
    rough += 0.1 * cloud + 0.12 * flake;
    return finish(o, texel);
}

@fragment
fn leek(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let u = o.u;
    let t = o.t;
    let cloud = fbm(o.p * vec3f(0.6, 0.25, 0.6));
    let line = noise(u, t, 71, 1) - 0.5;
    let fine = noise(u + 0.003 * cloud, t, 211, 3) - 0.5;
    fill(stage(hex(0xdfe8bfu), hex(0xd9cc9au)));
    light(0.97 + 0.1 * line + 0.09 * fine + 0.06 * cloud);
    to(hex(0xb9cf84u), 0.8 * ramp(0.48, 0.78, t + 0.12 * cloud * f.vary + 0.08 * line));
    to(look.accent, 0.72 * ramp(0.72, 1.02, t + 0.12 * cloud + 0.1 * line));

    // The edge of the outer sheath runs up the shaft.
    let edge = abs(u - 0.31 - 0.05 * sin(5.0 * t));
    light(1.0 - 0.16 * exp(-squared(edge / 0.006)));
    to(hex(0xb59a6cu), 0.6 * ramp(0.12, 0.05, t + 0.03 * line));
    relief = 0.02 * line + 0.01 * fine - 0.03 * exp(-squared(edge / 0.007));
    rough += 0.1 * cloud;
    return finish(o, texel);
}

@fragment
fn mushroom(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let y = o.p.y;
    let cloud = fbm(o.p * 0.8);
    let fine = solid(o.p * 9.0) - 0.5;
    let silk = noise(o.u, o.t, 113, 5) - 0.5;
    fill(stage(hex(0xf6f1e8u), hex(0xb59674u)));
    light(0.97 + 0.1 * cloud * f.vary + 0.05 * fine);
    if y > 2.3 && y < 2.75 && o.r > 0.95 && o.r < 2.5 {
        // Gills stand close together under the cap.
        let gill = 0.5 + 0.5 * sin(o.u * TAU * 78.0);
        to(look.accent, ramp(0.95, 1.1, o.r) * ramp(2.5, 2.3, o.r) * (0.6 + 0.4 * gill));
        relief = -0.07 * gill;
        rough += 0.1;
        return finish(o, texel);
    }

    // Flat scales tear up on the cap, fibres run up the stem.
    let cap = ramp(2.6, 3.0, y);
    let scale = ramp(0.5, 0.95, 0.6 * solid(o.p * 2.6) + 0.55 * solid(o.p * 8.0)) * cap;
    to(hex(0xc4a47eu), 0.5 * scale + 0.25 * cap * ramp(3.6, 5.0, y));
    to(hex(0xb3916au), 0.7 * ramp(0.5, 0.1, y + 0.4 * silk));
    light(1.0 + 0.12 * silk * (1.0 - cap));
    relief = 0.014 * scale + 0.012 * silk * (1.0 - cap) + 0.005 * fine;
    rough += 0.06 * fine;
    return finish(o, texel);
}

// Here the skin is a single leaf, seen from both sides, with a stout midrib.
@fragment
fn cabbage(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let u = o.u;
    let t = o.t;
    let x = abs(fract(u * 2.0) - 0.5) * 2.0;
    let left = fract(u * 2.0) < 0.5;
    let warp = noise(u, t, 12, 9) - 0.5;
    let cloud = noise(u, t, 7, 5) - 0.5;
    let fine = noise(u, t, 230, 170) - 0.5;
    let middle = exp(-squared(x / (0.012 + 0.075 * pow(1.0 - t, 1.4))));

    // Side veins leave the midrib in turn on either side, and branch again.
    let v = t * 9.0 - x * (2.6 + 1.4 * x) + 0.55 * warp + select(0.0, 0.5, left);
    let d = abs(v - nearest(v));
    let side = exp(-squared(d / (0.045 + 0.085 * (1.0 - x) * (1.0 - 0.5 * t)))) * ramp(1.0, 0.75, x);
    let web = exp(-crack(u + 0.006 * warp, t, 34, 22) * 9.0);
    let small = exp(-crack(u, t + 0.01 * warp, 84, 56) * 8.0);

    // The leaves carry their own green. A young head is brighter and more yellow.
    fill(vec3f(236.0 + 4.0 * f.unripe, 240.0 + 10.0 * f.unripe, 226.0 - 40.0 * f.unripe) / 255.0);
    light(0.9 + 0.16 * cloud + 0.05 * fine);
    let vein = max(max(middle, side * 0.85), max(0.46 * web, 0.22 * small));
    to(vec3f(1.0, 1.0, 246.0 / 255.0), 0.85 * vein);
    light(1.0 - 0.09 * (1.0 - vein));
    to(hex(0xc4b06eu), 0.7 * ripe() * ramp(0.7, 1.0, max(x, t) + 0.3 * warp));
    relief = 0.22 * middle + 0.13 * side + 0.05 * web + 0.02 * small + 0.05 * cloud;
    rough += 0.1 * cloud - 0.05 * vein;
    return finish(o, texel);
}

// What shows between the flower buds of broccoli.
@fragment
fn broccoli(@builtin(position) texel: vec4f) -> Painted {
    let o = begin(texel);
    let cloud = fbm(o.p * 0.9);
    let gap = solid(o.p * 2.6);
    fill(stage(hex(0x4f8040u), hex(0xb5a53au)) * 0.5);
    to(look.accent, 0.7 * ramp(0.42, 0.06, o.t));
    light(0.85 + 0.5 * cloud + 0.3 * (gap - 0.5));
    relief = -0.05;
    rough += 0.08;
    return finish(o, texel);
}
