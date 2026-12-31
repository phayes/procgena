// Models of single petals, and of flowers made of threads or small balls. Flowers with
// petals are in `flora_sprig_petals.wesl`.
//
// Like the other models of flowers, each starts at the origin and points along +X.

import package::flora_paint_common::p as paint;
import package::flora_common::{p, PI, unit};
import package::flora_sprig_leaves::{above_petiole, cell_at};
import package::flora_sprig_mesh::{triangle, PETAL};
import package::flora_sprig_organs::{
    grow_stalk, organ_length, BRUSH, FIREBUSH, FIREWOOD_BANKSIA, FORSYTHIA, KING_PROTEA, POINSETTIA, SILK,
};
import package::flora_sprig_seeds::{stream_unit, FLOWERS};
import package::surface::Point;

// Turn between neighbours in a spiral that never lines up.
const GOLDEN = 2.39996;

// Green for stalks, as a tint of the picture's colour.
const STALK = vec3f(0.42, 0.55, 0.3);

fn round_about(angle: f32) -> vec3f {
    return vec3f(0.0, cos(angle), sin(angle));
}

// A number from 0 to 1 that depends on `i`, and on the base seed.
fn vary(i: u32) -> f32 {
    return stream_unit(FLOWERS, i);
}

// Adds a curved, tapering thread, three triangles long. Its ends and width are fractions
// of the flower's length, and `bend` moves its middle outwards.
fn thread(tile: u32, foot: vec3f, tip: vec3f, bend: f32, width: f32, colour: vec3f) {
    let size = organ_length();
    let dir = unit(tip - foot);
    let out = unit(vec3f(0.0, tip.y, tip.z) + vec3f(0, 1e-4, 0));
    let side = unit(cross(dir, select(out, vec3f(0, 0, 1), abs(dot(dir, out)) > 0.98)));
    // Light the threads as parts of a rounded flower.
    let normal = unit(cross(side, dir) * 0.6 + out * 0.6 + dir);
    let middle = mix(foot, tip, 0.55) + bend * unit(out - 0.5 * dir);

    // Take the colours of the painted stalk, which runs into the flower.
    let low = cell_at(tile, 0.1, 0.0);
    let high = cell_at(tile, 0.46, 0.0);
    let shade = 0.75 * colour;
    let a = Point(size * (foot - side * width), normal, shade, low, 2u);
    let b = Point(size * (foot + side * width), normal, shade, low, 2u);
    let c = Point(size * (middle + side * width * 0.8), normal, colour, mix(low, high, 0.6), 2u);
    let d = Point(size * (middle - side * width * 0.8), normal, colour, mix(low, high, 0.6), 2u);
    triangle(a, b, c, PETAL, 0u);
    triangle(a, c, d, PETAL, 0u);
    triangle(d, c, Point(size * tip, normal, 1.15 * colour, high, 2u), PETAL, 0u);
}

// A flower whose long stamens burst from its middle, as on gums and silk trees.
fn grow_burst(tile: u32) {
    let count = array<u32, 3>(56u, 24u, 10u)[p.organ_detail];
    let width = array<f32, 3>(0.011, 0.02, 0.036)[p.organ_detail];
    let widest = select(1.42, 1.2, paint.organ == FIREBUSH);
    let base = vec3f(0.12, 0, 0);
    if p.organ_detail < 2u {
        grow_stalk(tile, 0.16, select(0.02, 0.05, (paint.organ_flags & 4u) != 0u), STALK);
    }
    for (var i = 0u; i < count; i++) {
        let lean = widest * sqrt((f32(i) + 0.5) / f32(count));
        let out = round_about(GOLDEN * f32(i));
        let dir = vec3f(cos(lean), 0, 0) + out * sin(lean);
        let reach = (0.62 + 0.18 * vary(i)) * select(1.0, 1.12, paint.organ == BRUSH);
        thread(tile, base + 0.02 * dir, base + dir * reach, 0.05 * lean, width, vec3f(1));
    }
}

// A small tuft of threads. Many of them make up a bottlebrush or a powder puff.
fn grow_tuft(tile: u32) {
    let count = array<u32, 3>(12u, 6u, 3u)[p.organ_detail];
    let width = array<f32, 3>(0.014, 0.022, 0.036)[p.organ_detail];
    for (var i = 0u; i < count; i++) {
        let lean = 0.36 * sqrt((f32(i) + 0.3) / f32(count));
        let dir = vec3f(cos(lean), 0, 0) + round_about(GOLDEN * f32(i)) * sin(lean);
        thread(tile, vec3f(0), dir * (0.8 + 0.2 * vary(i)), 0.03, width, vec3f(1));
    }
}

// The dense flower spike of a banksia: a cylinder with a rounded tip, up to twice as long
// as it is wide, on a short stalk. Fine threads cover all of it and hide its core.
fn grow_spiked_flower(tile: u32) {
    // Keep these in step with `organ_triangles` in `src/flora/sprigs.rs`.
    let count = array<u32, 3>(260u, 110u, 40u)[p.organ_detail];
    let width = array<f32, 3>(0.0095, 0.015, 0.027)[p.organ_detail];
    let start = 0.3;
    // Firewood banksias have fatter spikes.
    let radius = select(0.17, 0.22, paint.cutout == FIREWOOD_BANKSIA);

    grow_stalk(tile, start, 0.016, STALK);
    ball(tile, vec3f(0.57, 0, 0), vec3f(0.31, 0.085, 0.085), vec2f(0.0, 0.5), vec2f(0.2, 0.2), vec3f(0.5));

    // Equal steps along the axis spread the threads evenly over the sides and the tip.
    let bend = 1.0 - radius;
    for (var i = 0u; i < count; i++) {
        let x = mix(start, 1.0, (f32(i) + 0.5) / f32(count));
        let lean = max(0.0, x - bend) / radius;
        let out = vec3f(lean, 0, 0) + round_about(GOLDEN * f32(i)) * sqrt(1.0 - lean * lean);
        let middle = vec3f(min(x, bend), 0, 0);
        let reach = radius * (0.9 + 0.1 * vary(i));
        hair(tile, i, middle + 0.06 * out, middle + reach * out, width);
    }
}

// One of the pieces of a sickle bush's flower, which hang one below another: long, wavy
// pink threads for picture 2, or a short section of the dense yellow spike for picture 3.
fn grow_sickle_flower(tile: u32) {
    // Keep these in step with `organ_triangles` in `src/flora/sprigs.rs`.
    let spike = tile == 3u;
    let count = array<u32, 3>(24u, 10u, 4u)[p.organ_detail] * select(1u, 2u, spike);
    let width = array<f32, 3>(0.011, 0.018, 0.034)[p.organ_detail];
    if spike {
        ball(tile, vec3f(0), vec3f(0.26), vec2f(0.0, 0.5), vec2f(0.05, 0.05), vec3f(0.6));
    }
    for (var i = 0u; i < count; i++) {
        let lean = select(1.25, 1.7, spike) * sqrt((f32(i) + 0.3) / f32(count));
        let dir = vec3f(cos(lean), 0, 0) + round_about(GOLDEN * f32(i)) * sin(lean);
        if spike {
            hair(tile, i, 0.2 * dir, dir * (0.36 + 0.07 * vary(i)), 1.5 * width);
        } else {
            thread(tile, vec3f(0), dir * (0.75 + 0.3 * vary(i)), 0.12 * vary(i + 11u) - 0.05, width, vec3f(1));
        }
    }
}

// Adds thread `i` of a spike from `foot` to `tip`. It bows towards the end of the spike,
// and is darker at its foot. Lengths are fractions of the flower's.
fn hair(tile: u32, i: u32, foot: vec3f, tip: vec3f, width: f32) {
    let size = organ_length();
    let dir = unit(tip - foot);

    // Turn each thread about its length, so that some face the viewer from any side.
    let level = unit(cross(dir, select(vec3f(0, 1, 0), vec3f(0, 0, 1), abs(dir.y) > 0.7)));
    let turn = PI * vary(i + 7u);
    let side = level * cos(turn) + cross(dir, level) * sin(turn);
    let normal = unit(dir + 0.35 * cross(side, dir));
    let middle = mix(foot, tip, 0.6) + vec3f(0.012, 0, 0);

    // One spot of the picture colours the whole thread, as stripes would show on it.
    let cell = cell_at(tile, above_petiole(0.35 + 0.3 * vary(i + 31u)), 0.0);
    let shade = vec3f(0.9 + 0.2 * vary(i + 63u));
    let a = Point(size * (foot - side * width), normal, 0.5 * shade, cell, 2u);
    let b = Point(size * (foot + side * width), normal, 0.5 * shade, cell, 2u);
    let c = Point(size * (middle + side * width * 0.75), normal, 0.9 * shade, cell, 2u);
    let d = Point(size * (middle - side * width * 0.75), normal, 0.9 * shade, cell, 2u);
    triangle(a, b, c, PETAL, 0u);
    triangle(a, c, d, PETAL, 0u);
    triangle(d, c, Point(size * tip, normal, 1.15 * shade, cell, 2u), PETAL, 0u);
}

// Adds a rounded lump at `centre`, as a fraction of the length, with its half sizes along
// each axis. `at` and `spread` are the middle of the painted patch that colours it and
// how far from there it may stray: distance from the central vein, then height.
fn ball(tile: u32, centre: vec3f, half: vec3f, at: vec2f, spread: vec2f, colour: vec3f) {
    let sides = array<u32, 3>(6u, 5u, 3u)[p.organ_detail];
    let rows = array<u32, 3>(4u, 3u, 2u)[p.organ_detail];
    for (var row = 0u; row < rows; row++) {
        for (var side = 0u; side < sides; side++) {
            var corners: array<Point, 4>;
            for (var i = 0u; i < 4u; i++) {
                let polar = PI * f32(row + i / 2u) / f32(rows);
                let angle = 2.0 * PI * (f32(side + (i % 2u)) + 0.5 * f32(row + i / 2u)) / f32(sides);
                let out = vec3f(-cos(polar), 0, 0) + round_about(angle) * sin(polar);
                let spot = at + spread * vec2f(out.z, out.x);
                corners[i] = Point(
                    organ_length() * (centre + half * out), unit(out / half), colour,
                    cell_at(tile, above_petiole(spot.y), spot.x), 2u,
                );
            }
            triangle(corners[0], corners[1], corners[3], PETAL, 0u);
            triangle(corners[0], corners[3], corners[2], PETAL, 0u);
        }
    }
}

// Flowers that are fluffy balls on a stalk: one, or five along a wattle's spray.
fn grow_ball_flower(tile: u32) {
    if (paint.organ_flags & 8u) != 0u {
        // A flower on a long stalk of its own.
        grow_stalk(tile, 0.8, 0.012, STALK);
        ball(tile, vec3f(0.86, 0, 0), vec3f(0.1, 0.11, 0.11), vec2f(0.0, 0.85), vec2f(0.1, 0.05), vec3f(1));
        return;
    }
    grow_stalk(tile, 0.85, 0.012, STALK);
    for (var i = 0u; i < 5u; i++) {
        let f = (f32(i) + 0.5) / 5.0;
        let hand = select(-1.0, 1.0, i % 2u == 1u);
        let out = round_about(GOLDEN * f32(i));
        ball(tile, vec3f(f, 0, 0) + 0.13 * out, vec3f(0.105), vec2f(0.27 * hand, f), vec2f(0.06, 0.02), vec3f(1.1));
    }
}

// Half-width of a painted single petal or bract at fraction `f`.
fn bract_width(f: f32) -> f32 {
    let lobes = max(0.0, sin(PI * f));
    if paint.cutout == POINSETTIA && paint.custom_organ == 0u {
        return pow(lobes, 0.761) * (1.15 - 0.41 * f) * (1.0 + 0.094 * sin(f * PI * 6.0));
    }
    if paint.cutout == KING_PROTEA {
        return 0.94 * pow(lobes, 0.7) * (1.3 - 0.72 * f);
    }
    return 0.82 * pow(lobes, 0.69);
}

// Adds one petal from `foot` along `dir`, bent towards `up` by `curl`. Lengths are
// fractions of the flower's, and `width` is half the picture's width for a whole petal.
fn bract(tile: u32, foot: vec3f, dir: vec3f, up: vec3f, length: f32, width: f32, curl: f32) {
    let rows = array<u32, 3>(6u, 4u, 2u)[p.organ_detail];
    let side = unit(cross(up, dir));
    for (var hand = 0u; hand < 2u; hand++) {
        let way = f32(hand) * 2.0 - 1.0;
        var last: array<Point, 2>;
        for (var j = 0u; j <= rows; j++) {
            let f = mix(0.015, 0.985, f32(j) / f32(rows));
            let half = 0.95 * bract_width(f);
            let rise = curl * sin(PI * f) - 0.35 * curl * f * f;
            let slope = curl * (PI * cos(PI * f) - 0.7 * f);
            var next: array<Point, 2>;
            for (var i = 0u; i < 2u; i++) {
                let across = way * half * f32(i);
                let place = foot + length * (dir * f + side * (across * width) + up * (rise + 0.12 * width * across * across));
                let normal = unit(up - dir * slope - side * (0.24 * across));
                next[i] = Point(organ_length() * place, normal, vec3f(0.9 + 0.15 * f), cell_at(tile, above_petiole(f), across), 2u);
            }
            if j > 0u {
                triangle(last[0], last[1], next[1], PETAL, 0u);
                triangle(last[0], next[1], next[0], PETAL, 0u);
            }
            last = next;
        }
    }
}

// A single petal or bract, one of those that together make up a flower.
fn grow_bract(tile: u32) {
    let width = select(0.314, 0.234, paint.cutout == KING_PROTEA);
    bract(tile, vec3f(0), vec3f(1, 0, 0), vec3f(0, 1, 0), 1.0, width, 0.11);
}

// A golden bell: four long petals that open from a short tube.
fn grow_golden_bell(tile: u32) {
    for (var k = 0u; k < 4u; k++) {
        let out = round_about(0.5 * PI * f32(k) + 0.4);
        let dir = unit(vec3f(0.75, 0, 0) + 0.66 * out);
        let up = unit(vec3f(0.66, 0, 0) - 0.75 * out);
        bract(tile, vec3f(0.14, 0, 0) + 0.02 * out, dir, up, 0.85, 0.3, -0.06);
    }
    if p.organ_detail < 2u {
        grow_stalk(tile, 0.17, 0.02, STALK);
    }
}
