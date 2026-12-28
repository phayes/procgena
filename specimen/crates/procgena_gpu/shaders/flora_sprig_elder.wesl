// Models of an elder's flower heads: wide, nearly flat, and made of hundreds of tiny white
// flowers. The stem splits into rays, each ray splits again, and every branch ends in a
// small cluster, with gaps between the clusters.
//
// Like the other models of flowers, each starts at the origin and points along +X, with
// +Y up. Lengths are fractions of `organ_length`.

import package::flora_common::{p, PI, unit};
import package::flora_sprig_flowers::{round_about, vary, GOLDEN};
import package::flora_sprig_mesh::{triangle, FLOWER_STALK, PETAL};
import package::flora_sprig_organs::organ_length;
import package::surface::Point;

// Pictures in `flora_heads.wesl`, and the radius of the painted flower across its picture.
const FLOWER = 2u;
const BUD = 3u;
const PAINTED_RADIUS = 0.45;

// Pale green for stems, as a tint of a white petal.
const STEM = vec3f(0.27, 0.42, 0.12);

// Where the stem splits.
const FORK = 0.46;
// Rays from the stem: one in the middle and the rest around it.
const RAYS = 6u;

// Branches of each ray, and flowers on each branch. Keep them in step with
// `organ_triangles` in `src/flora/sprigs.rs`.
fn branches() -> u32 {
    return array<u32, 3>(7u, 5u, 4u)[p.organ_detail];
}
fn flowers() -> u32 {
    return array<u32, 3>(9u, 6u, 3u)[p.organ_detail];
}

// The point of the flat, slightly domed top above `spot`, which is measured from the axis.
fn top_at(spot: vec2f) -> vec3f {
    return vec3f(0.82 - 0.5 * dot(spot, spot), spot);
}

fn around(angle: f32) -> vec2f {
    return vec2f(cos(angle), sin(angle));
}

// Grows head `version`, from 0 to 3.
fn grow_elder_head(version: u32) {
    let size = array<f32, 3>(0.0245, 0.033, 0.055)[p.organ_detail];
    let fork = vec3f(FORK, 0, 0);
    stem(vec3f(0), fork, 0.011);

    for (var ray = 0u; ray < RAYS; ray++) {
        let seed = 500u * version + 80u * ray;
        // Rays differ in length, so that the outline of the head is uneven.
        var middle = vec2f(0);
        if ray > 0u {
            let turn = 2.0 * PI * (f32(ray) + 0.35 * vary(seed)) / f32(RAYS - 1u) + f32(version);
            middle = (0.27 + 0.06 * vary(seed + 1u)) * around(turn);
        }
        let split = mix(fork, top_at(middle), 0.56);
        stem(fork, split, 0.007);

        for (var i = 0u; i < branches(); i++) {
            let own = seed + 10u * i + 2u;
            let spread = 0.145 * sqrt((f32(i) + 0.3) / f32(branches()));
            let spot = middle + spread * around(GOLDEN * f32(i) + 6.0 * vary(seed + 3u));
            let tip = top_at(spot) - vec3f(0.05 + 0.03 * vary(own), 0, 0);
            strip(split, tip, 0.0035);
            grow_cluster(tip, spot, size, own);
        }
    }
}

// The flowers at the end of a branch that stops at `foot`, below point `spot` of the top.
fn grow_cluster(foot: vec3f, spot: vec2f, size: f32, seed: u32) {
    let count = flowers();
    for (var i = 0u; i < count; i++) {
        let own = 31u * seed + i;
        let away = 0.05 * sqrt((f32(i) + 0.4) / f32(count)) * around(GOLDEN * f32(i) + f32(seed));
        let centre = top_at(spot + away) + vec3f(0.025 * vary(own) - 2.5 * dot(away, away), 0, 0);
        let front = unit(vec3f(1, 0, 0) + vec3f(0, 0.5 * spot + 9.0 * away) + 0.35 * round_about(6.283 * vary(own + 5u)));
        stalk(foot, centre, 0.0022);
        // The odd one is still in bud.
        if vary(own + 11u) < 0.14 {
            grow_bud(centre, front, 0.42 * size);
        } else {
            grow_flower(centre, front, size * (0.88 + 0.24 * vary(own + 17u)), 6.283 * vary(own + 23u));
        }
    }
}

// A flower with five rounded petals and, on finer models, five pale stamens.
fn grow_flower(centre: vec3f, front: vec3f, radius: f32, turn: f32) {
    let u = unit(cross(front, vec3f(0.1, 0.3, 1)));
    let v = cross(front, u);
    for (var k = 0u; k < 5u; k++) {
        let angle = 0.4 * PI * f32(k);
        let heart = petal(centre, front, u, v, radius, turn, 0.0, angle);
        let left = petal(centre, front, u, v, radius, turn, 0.72, angle - 0.5);
        let tip = petal(centre, front, u, v, radius, turn, 1.0, angle);
        let right = petal(centre, front, u, v, radius, turn, 0.72, angle + 0.5);
        triangle(heart, left, tip, PETAL, 0u);
        triangle(heart, tip, right, PETAL, 0u);

        if p.organ_detail == 0u {
            let lean = angle + turn + 0.2 * PI;
            let out = u * cos(lean) + v * sin(lean);
            let across = 0.07 * radius * unit(cross(out, front));
            let top = centre + radius * (0.75 * front + 0.5 * out);
            let shade = vec3f(1, 0.96, 0.7);
            triangle(
                point(centre - across, front, shade, flower_cell(0.6, 0.0), 2u),
                point(centre + across, front, shade, flower_cell(0.6, 0.0), 2u),
                point(top, front, shade, flower_cell(0.6, 0.0), 2u), PETAL, 0u,
            );
        }
    }
}

// A point of a flower at fraction `r` of its radius and `angle` in its picture. Petals
// rise a little from the centre and bend back at their ends.
fn petal(centre: vec3f, front: vec3f, u: vec3f, v: vec3f, radius: f32, turn: f32, r: f32, angle: f32) -> Point {
    let out = u * cos(angle + turn) + v * sin(angle + turn);
    let rise = 0.35 * r - 0.42 * r * r;
    let normal = unit(front + 0.3 * r * out);
    return point(centre + radius * (r * out + rise * front), normal, vec3f(1), flower_cell(r, angle), 2u);
}

// A round, closed bud of eight triangles.
fn grow_bud(centre: vec3f, front: vec3f, radius: f32) {
    let u = unit(cross(front, vec3f(0.1, 0.3, 1)));
    let v = cross(front, u);
    for (var i = 0u; i < 4u; i++) {
        let a = u * cos(0.5 * PI * f32(i)) + v * sin(0.5 * PI * f32(i));
        let b = u * cos(0.5 * PI * f32(i + 1u)) + v * sin(0.5 * PI * f32(i + 1u));
        for (var end = 0u; end < 2u; end++) {
            let pole = front * select(1.0, -1.0, end == 1u);
            triangle(
                ball_point(centre, radius, a, u, v), ball_point(centre, radius, b, u, v),
                ball_point(centre, radius, pole, u, v), PETAL, 0u,
            );
        }
    }
}

fn ball_point(centre: vec3f, radius: f32, out: vec3f, u: vec3f, v: vec3f) -> Point {
    return point(centre + radius * out, out, vec3f(1), cell(BUD, vec2f(0.5) + 0.4 * vec2f(dot(out, u), dot(out, v))), 2u);
}

// A branch with three sides.
fn stem(foot: vec3f, tip: vec3f, radius: f32) {
    let along = unit(tip - foot);
    let u = unit(cross(along, vec3f(0.1, 0.3, 1)));
    let v = cross(along, u);
    for (var side = 0u; side < 3u; side++) {
        var corners: array<Point, 4>;
        for (var i = 0u; i < 4u; i++) {
            let angle = 2.0 * PI * f32(side + i % 2u) / 3.0;
            let out = u * cos(angle) + v * sin(angle);
            let place = select(foot, tip, i >= 2u) + select(1.0, 0.7, i >= 2u) * radius * out;
            corners[i] = green(place, out);
        }
        triangle(corners[0], corners[1], corners[3], FLOWER_STALK, 0u);
        triangle(corners[0], corners[3], corners[2], FLOWER_STALK, 0u);
    }
}

// A thin branch: a flat strip with half-width `width`.
fn strip(foot: vec3f, tip: vec3f, width: f32) {
    let along = unit(tip - foot);
    let side = width * unit(cross(along, vec3f(0.1, 0.3, 1)));
    let normal = unit(cross(side, along));
    let a = green(foot - side, normal);
    let b = green(foot + side, normal);
    let c = green(tip + side, normal);
    let d = green(tip - side, normal);
    triangle(a, b, c, FLOWER_STALK, 0u);
    triangle(a, c, d, FLOWER_STALK, 0u);
}

// The stalk of one flower: a single long triangle.
fn stalk(foot: vec3f, tip: vec3f, width: f32) {
    let along = unit(tip - foot);
    let side = width * unit(cross(along, vec3f(0.1, 0.3, 1)));
    let normal = unit(cross(side, along));
    triangle(green(foot - side, normal), green(foot + side, normal), green(tip, normal), FLOWER_STALK, 0u);
}

fn green(place: vec3f, normal: vec3f) -> Point {
    return point(place, normal, STEM, flower_cell(0.6, 0.0), 2u);
}

fn point(place: vec3f, normal: vec3f, colour: vec3f, at: vec2f, material: u32) -> Point {
    return Point(organ_length() * place, normal, colour, at, material);
}

// Position in the leaf pictures of a point of the painted flower.
fn flower_cell(r: f32, angle: f32) -> vec2f {
    return cell(FLOWER, vec2f(0.5) + PAINTED_RADIUS * r * around(angle));
}

// Position in the leaf pictures of point `at` of `picture`, from 0 to 1 across it.
fn cell(picture: u32, at: vec2f) -> vec2f {
    return 0.5 * (vec2f(f32(picture % 2u), f32(picture / 2u)) + at);
}
