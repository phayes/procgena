// The Marlborough rock daisy: rosettes of leathery leaves with white felt below, and daisies on
// long woolly stalks. Ported from nature/new-zealand-alpine.js of ProcThreeTree 2.31. Lengths
// are in metres.
import package::flora_brush::{add_hoops, add_leaf, add_sheet, add_twig, curve_at, curve_dir, hoop, ink, leaf, Curve, Hoop, Sheet};
import package::flora_common::{radial, unit, UP};
import package::flora_plants_surfaces::{accent, attach, base, bead, count, jitter, phase, rand, ring, vary, width, TAU, TURN};

// Pale petals and felt let the light of the sky through, which cools their shaded sides.
fn lit(c: vec3f) -> vec3f {
    let least = min(c.r, min(c.g, c.b));
    let most = max(max(c.r, max(c.g, c.b)), 1e-4);
    return c * (1.0 + vec3f(0.12, 0.2, 0.38) * saturate((least / most - 0.45) / 0.35));
}

// Colour of the felt under the leaves.
fn felt_below() -> vec3f {
    return 1.25 * ink(0xbfdaf0u);
}

// Colour of the wool on stalks and buds.
fn wool() -> vec3f {
    return mix(felt_below(), ink(0xc9bfa6u), 0.35);
}

// Shoot `i`, with the rosette at its end and perhaps a flower or a bud.
fn rock_daisy(i: u32) {
    let q = pow((f32(i) + 0.3) / f32(count()), 0.4);
    let heading = phase + f32(i) * TURN;
    let out = radial(heading);
    let end = out * (0.4 * q) + UP * (0.05 + 0.3 * (1.0 - q * q * q) + 0.03 * jitter());
    let foot = out * (0.05 * q);
    attach(3u, foot, end);

    // The woody shoot turns woolly towards its end.
    let shoot = Curve(foot, 0.5 * (foot + end) + 0.12 * q * out + 0.04 * UP, end);
    var last: Hoop;
    for (var j = 0u; j <= 6u; j++) {
        let t = f32(j) / 6.0;
        let colour = mix(ink(0x8a7a66u), wool(), saturate(3.0 * t - 1.8));
        let next = hoop(curve_at(shoot, t), curve_dir(shoot, t), 0.0075 - 0.003 * t, colour, t);
        if j > 0u {
            add_hoops(last, next, 6u, 0u);
        }
        last = next;
    }

    let axis = unit(out * (1.25 * pow(q, 1.6)) + UP);
    let spin = TAU * rand();
    for (var k = 0u; k < 8u; k++) {
        let age = f32(k) / 7.0;
        let reach = width() * (0.9 + 0.2 * rand()) * (1.0 - 0.32 * age);
        leather(end - axis * (0.05 * (1.0 - age)), axis, ring(axis, spin + f32(k) * TURN), reach, 1.42 - 0.35 * age);
    }

    // Folded young leaves at the tip are still white all over.
    for (var k = 0u; k < 3u; k++) {
        let dir = ring(axis, spin + 1.0 + f32(k) * TAU / 3.0);
        add_sheet(Sheet(
            end, dir, axis, 0.034 + 0.01 * rand(), 0.0095, 0.35, 0.2, 0.5, 0.6, 0.6, 0.7, 0.0, 0.0, 0.0, 4u, 2u, 1u,
            1.2 * felt_below(), vec2f(0.8, 1.06), vec3f(0.0), 0.0,
        ));
    }
    if i % 2u == 1u {
        return;
    }

    let way = heading + 0.8 * jitter();
    let head = end + radial(way) * (0.03 + 0.09 * q) + UP * (0.15 + 0.05 * rand());
    let bow = 0.5 * (end + head) + UP * (0.08 * distance(end, head));
    add_twig(Curve(end, bow, head), 0.0036, 0.0032, wool(), 6u, 6u);
    let face = unit(0.55 * radial(way) + UP + 0.35 * radial(1.3));
    if i % 8u == 4u {
        bud(head, face);
    } else {
        daisy(head + face * 0.008, face, 0.034 + 0.003 * rand());
    }
}

// A thick oval leaf that leans `tilt` radians from `axis` in the direction `dir`.
fn leather(at: vec3f, axis: vec3f, dir: vec3f, reach: f32, tilt: f32) {
    // A leaf that would dip into the soil is held higher.
    var lean = tilt;
    for (var k = 0u; k < 8u; k++) {
        if at.y + (reach + 0.02) * (sin(lean + 0.2) * dir.y + cos(lean + 0.2) * axis.y) < 0.012 {
            lean -= 0.12;
        }
    }
    let colour = mix(base, ink(0x7c8f45u), 0.35 * rand()) * vary(0.22);
    let half = reach * (0.3 + 0.035 * rand());
    let foot = at + dir * (0.022 * sin(lean)) + axis * (0.022 * cos(lean));
    add_twig(Curve(at, 0.5 * (at + foot), foot), 0.0034, 0.003, wool(), 1u, 5u);

    var s = Sheet(
        foot, dir, axis, reach, half, lean, lean + 0.3, 0.56, 0.3, 0.5, 0.05, 0.05, 0.22 * jitter(), 0.0,
        7u, 4u, 1u, colour, vec2f(0.9, 1.06), lit(ink(0xdfe5dfu)), 0.3,
    );
    add_sheet(s);

    // The felted underside is a little wider, which leaves a thin white margin.
    s.length *= 1.02;
    s.half *= 1.045;
    s.lift = -0.045;
    s.colour = felt_below();
    s.light = vec2f(0.96, 1.06);
    s.rib_mix = 0.0;
    add_sheet(s);
}

// A round bud on its stalk, covered in overlapping woolly scales.
fn bud(at: vec3f, axis: vec3f) {
    let r = 0.015;
    let middle = at + axis * (0.7 * r);
    bead(middle, axis, r, 0.95 * r, 1.0, wool(), 3u, 10u, 6u);
    for (var k = 0u; k < 44u; k++) {
        let z = -0.8 + 1.75 * f32(k) / 44.0;
        let out = unit(ring(axis, f32(k) * TURN) * sqrt(max(0.0, 1.0 - z * z)) + axis * z);
        let up = unit(axis - out * dot(axis, out));
        let colour = mix(wool(), ink(0x7d6a5cu), 0.35 * rand());
        add_sheet(Sheet(
            middle + out * (0.9 * r), up, out, 0.5 * r, 0.16 * r, 1.1, 1.7, 0.55, 0.2, 0.8, 0.2, 0.0, 0.0, 0.0, 2u, 2u, 0u,
            colour, vec2f(0.8, 1.06), vec3f(0.0), 0.0,
        ));
    }
}

// Two rows of narrow white rays around a domed disc of small golden flowers.
fn daisy(at: vec3f, axis: vec3f, r: f32) {
    let q = 0.4 * r;
    let white = mix(lit(accent), 1.2 * felt_below(), 0.2);
    let gold = ink(0xf6b81du);
    let heart = ink(0xd07f12u);
    let spin = TAU * rand();
    bead(at - axis * (0.1 * r), axis, 1.02 * q, 0.2 * r, 1.0, wool(), 0u, 9u, 4u);

    for (var i = 0u; i < 40u; i++) {
        let out = ring(axis, spin + (f32(i) + 0.3 * jitter()) * TAU / 40.0);
        let short = i % 2u == 1u;
        let reach = (r - 0.8 * q) * (0.93 + 0.1 * rand()) * select(1.0, 0.84, short);
        let rise = r * (0.12 + select(0.035, 0.0, short) + 0.06 * jitter());
        let along = out * reach + axis * rise;
        var ray = leaf(at + out * (0.8 * q) + axis * (0.02 * r), unit(along), length(along), 0.058 * r, white * vary(0.12), 0.0, 0.0);
        ray.face = unit(axis - ray.dir * dot(axis, ray.dir));
        ray.sag = axis * (-0.12 * r);
        ray.rows = 3u;
        ray.outline = array<f32, 9>(0.63, 0.89, 1.0, 0.61, 0.0, 0.0, 0.0, 0.0, 0.0);
        ray.fold = 0.2;
        ray.tile = 2u;
        ray.light = vec2f(0.93, 1.05);
        ray.ridge = 1.0;
        add_leaf(ray);
    }

    bead(at + axis * (0.02 * r), axis, q, 0.14 * r, 1.0, heart, 3u, 10u, 5u);
    for (var i = 0u; i < 60u; i++) {
        let k = sqrt((f32(i) + 0.5) / 60.0);
        let foot = at + ring(axis, f32(i) * TURN) * (0.96 * q * k) + axis * (r * (0.02 + 0.14 * sqrt(max(0.0, 1.0 - 0.94 * k * k))));
        add_hoops(
            hoop(foot, axis, 0.02 * q, 0.7 * heart, 0.0),
            hoop(foot + axis * (0.06 * r), axis, 0.15 * q, gold * (0.9 + 0.25 * rand()), 1.0), 5u, 2u,
        );
    }
}
