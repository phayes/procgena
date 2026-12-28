// Models of open flowers, single petals, and flowers made of threads or small balls.
//
// Like the other models of flowers, each starts at the origin and points along +X.

import package::flora_paint_common::p as paint;
import package::flora_common::{p, PI, unit};
import package::flora_organ::{petal_count, petal_rim, petal_wave};
import package::flora_sprig_leaves::{above_petiole, cell_at};
import package::flora_sprig_mesh::{triangle, PETAL};
import package::flora_sprig_organs::{
    grow_stalk, organ_length, BABUL, BRUSH, FIREBUSH, FORSYTHIA, KING_PROTEA, POINSETTIA, SILK,
};
import package::surface::Point;

// Turn between neighbours in a spiral that never lines up.
const GOLDEN = 2.39996;

// Green for stalks, as a tint of the picture's colour.
const STALK = vec3f(0.42, 0.55, 0.3);

fn round_about(angle: f32) -> vec3f {
    return vec3f(0.0, cos(angle), sin(angle));
}

// A number from 0 to 1 that depends only on `i`.
fn vary(i: u32) -> f32 {
    return fract(sin(f32(i) * 12.9898 + 4.1) * 43758.547);
}

// Whether each flower has four round petals that overlap a crown of stamens.
fn four_petals() -> bool {
    return (paint.organ_flags & 16u) != 0u;
}

fn petals() -> u32 {
    return select(u32(petal_count()), 4u, four_petals());
}

// Where a point of petal `k` is painted: its angle in the picture, and its distance from
// the flower's centre. `r` runs from the centre to the tip, and `s` from -1 to 1 across.
fn petal_spot(tile: u32, k: u32, r: f32, s: f32) -> vec2f {
    let breadth = 0.5 + 0.42 * sin(PI * saturate(1.15 * r)) - 0.12 * r;
    if four_petals() {
        let angle = 0.5 * PI * f32(k) - 0.51 * f32(tile) + 0.3 * s * breadth;
        return vec2f(angle, 0.8 * r);
    }
    // The painter bends the petals a little, so close in on this one's angle.
    let q = f32(tile);
    let turn = select(f32(k), f32(k) - petal_count(), 2.0 * f32(k) > petal_count());
    let goal = 2.0 * PI * (turn + 0.5 * s * breadth);
    var angle = goal / petal_count();
    for (var i = 0u; i < 3u; i++) {
        angle += (goal - petal_wave(angle, q)) / petal_count();
    }
    return vec2f(angle, 0.96 * r * petal_rim(goal));
}

// How far the petals lean forward, and how far they spread, as fractions of the length.
fn cup() -> vec2f {
    switch paint.organ {
        // Magnolias are deep bowls.
        case 8u: {
            return vec2f(0.44, 0.44);
        }
        // Peas and other flowers of long clusters stay half closed.
        case 5u, 7u, 14u: {
            return vec2f(0.34, 0.42);
        }
        case 9u, 11u, 15u: {
            return vec2f(0.38, 0.5);
        }
        default: {
            return vec2f(0.17, 0.56);
        }
    }
}

fn petal_place(tile: u32, k: u32, r: f32, s: f32) -> vec3f {
    let spot = petal_spot(tile, k, r, s);
    let shape = cup();
    // Petals rise steeply at first and then open out. Their edges curl forward.
    let forward = 0.38 + shape.x * pow(r, 0.8) - 0.1 * r * r * r + 0.05 * s * s * r;
    return organ_length() * (vec3f(forward, 0, 0) + round_about(spot.x) * (shape.y * spot.y));
}

fn petal_point(tile: u32, k: u32, r: f32, s: f32) -> Point {
    let long = petal_place(tile, k, r + 0.04, s) - petal_place(tile, k, r - 0.04, s);
    let wide = petal_place(tile, k, r, s + 0.1) - petal_place(tile, k, r, s - 0.1);
    var normal = unit(cross(long, wide));
    normal *= select(-1.0, 1.0, normal.x >= 0.0);

    let spot = petal_spot(tile, k, r, s);
    let height = above_petiole(0.5 + spot.y * cos(spot.x) / select(1.74, 1.86, four_petals()));
    let cell = cell_at(tile, clamp(height, 0.01, 0.985), spot.y * sin(spot.x));
    return Point(petal_place(tile, k, r, s), normal, vec3f(0.86 + 0.2 * r), cell, 2u);
}

// An open flower: separate petals in a shallow cup, around a centre with stamens.
fn grow_blossom(tile: u32) {
    let rows = 3u - p.organ_detail;
    let steps = array<array<f32, 4>, 3>(
        array<f32, 4>(0.1, 0.45, 0.8, 1.0), array<f32, 4>(0.1, 0.65, 1.0, 1.0), array<f32, 4>(0.05, 0.95, 1.0, 1.0),
    )[p.organ_detail];
    for (var k = 0u; k < petals(); k++) {
        for (var j = 0u; j < rows; j++) {
            if p.organ_detail == 2u {
                let a = petal_point(tile, k, steps[j], 0.0);
                let b = petal_point(tile, k, 0.75, -1.0);
                let c = petal_point(tile, k, steps[j + 1u], 0.0);
                let d = petal_point(tile, k, 0.75, 1.0);
                triangle(a, b, c, PETAL, 0u);
                triangle(a, c, d, PETAL, 0u);
                continue;
            }
            for (var i = 0u; i < 2u; i++) {
                let s = f32(i) - 1.0;
                let a = petal_point(tile, k, steps[j], s);
                let b = petal_point(tile, k, steps[j], s + 1.0);
                let c = petal_point(tile, k, steps[j + 1u], s + 1.0);
                let d = petal_point(tile, k, steps[j + 1u], s);
                triangle(a, b, c, PETAL, 0u);
                triangle(a, c, d, PETAL, 0u);
            }
        }
    }
    if p.organ_detail == 2u {
        return;
    }

    // The centre, a low cone that closes the cup.
    grow_stalk(tile, 0.4, 0.016, STALK);
    let size = organ_length();
    let cell = cell_at(tile, above_petiole(0.5), 0.0);
    let gold = vec3f(1.15, 1.0, 0.5);
    for (var i = 0u; i < 5u; i++) {
        let a = 2.0 * PI * f32(i) / 5.0;
        let b = 2.0 * PI * f32(i + 1u) / 5.0;
        let front = vec3f(1, 0, 0);
        triangle(
            Point(size * vec3f(0.45, 0, 0), front, gold, cell, 2u),
            Point(size * (vec3f(0.41, 0, 0) + 0.07 * round_about(a)), unit(front + round_about(a)), gold, cell, 2u),
            Point(size * (vec3f(0.41, 0, 0) + 0.07 * round_about(b)), unit(front + round_about(b)), gold, cell, 2u),
            PETAL, 0u,
        );
    }
    if p.organ_detail > 0u {
        return;
    }
    let reach = 0.12 + 0.55 * cup().x;
    for (var i = 0u; i < 9u; i++) {
        let out = round_about(GOLDEN * f32(i) + 0.3);
        let top = vec3f(0.42 + reach * (0.8 + 0.4 * vary(i)), 0, 0) + out * (0.06 + 0.09 * vary(i + 9u));
        thread(tile, vec3f(0.42, 0, 0) + 0.03 * out, top, 0.0, 0.012, gold);
    }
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

// The dense flower spike of a banksia: a cylinder with a rounded tip, about twice as long
// as it is wide, on a short stalk. Fine threads cover all of it and hide its core.
fn grow_spiked_flower(tile: u32) {
    // Keep these in step with `organ_triangles` in `src/flora/sprigs.rs`.
    let count = array<u32, 3>(260u, 110u, 40u)[p.organ_detail];
    let width = array<f32, 3>(0.0095, 0.015, 0.027)[p.organ_detail];
    let start = 0.3;
    let radius = 0.17;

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
    if paint.cutout == BABUL {
        grow_stalk(tile, 0.45, 0.013, STALK);
        ball(tile, vec3f(0.64, 0, 0), vec3f(0.26), vec2f(0.0, 0.64), vec2f(0.12, 0.05), vec3f(1.1));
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

// Half-width of a dense head of flowers or berries at fraction `f` of its height, and
// the heights where it starts and ends.
fn head_radius(f: f32) -> f32 {
    let h = (f - 0.71) / select(0.29, 0.155, paint.head == 3u);
    switch paint.head {
        case 1u: {
            return 0.34;
        }
        case 4u: {
            return 0.8 * (1.0 - f * f);
        }
        default: {
            return 0.94 * sqrt(max(0.0, 1.0 - h * h));
        }
    }
}

fn head_span() -> vec2f {
    switch paint.head {
        case 1u: {
            return vec2f(0.2, 0.95);
        }
        case 2u: {
            return vec2f(0.45, 0.96);
        }
        case 3u: {
            return vec2f(0.6, 0.83);
        }
        default: {
            return vec2f(0.17, 0.93);
        }
    }
}

// A head of many small flowers or berries on one stem, as elders and sumacs have.
fn grow_head(tile: u32) {
    let count = array<u32, 3>(44u, 24u, 12u)[p.organ_detail];
    let lump = array<f32, 3>(0.058, 0.08, 0.11)[p.organ_detail];
    let width = select(0.5, 0.19, paint.head == 4u);
    let span = head_span();
    grow_stalk(tile, mix(span.x, span.y, 0.6), 0.014, STALK);
    for (var i = 0u; i < count; i++) {
        let f = mix(span.x, span.y, (f32(i) + 0.5) / f32(count));
        let radius = head_radius(f);
        // Fill the inside of flat heads as well as their rim.
        let inner = select(1.0, 0.55 + 0.45 * vary(i), paint.head != 4u);
        let angle = GOLDEN * f32(i);
        let centre = vec3f(f, 0, 0) + round_about(angle) * (width * radius * inner);
        let half = lump * (0.8 + 0.4 * vary(i + 50u)) * select(1.0, 0.7, paint.head == 4u);
        let shade = vec3f(0.85 + 0.25 * vary(i + 99u));
        ball(tile, centre, vec3f(half), vec2f(0.5 * radius * sin(angle), clamp(f, 0.2, 0.8)), vec2f(0.05, 0.02), shade);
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
