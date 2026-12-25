// Rounded models of a plant's flowers, flower stalks and fruit. Each one is the
// outline of its painted picture, turned about its own axis.
//
// A model starts at the origin and points along +X.

import package::flora_paint_common::p as paint;
import package::flora_common::{p, PI, unit};
import package::flora_organ::fruit;
import package::flora_sprig_mesh::{triangle, FLOWER_STALK, FRUIT, PETAL};
import package::surface::Point;

// Rings along the model and sides around it. Keep in step with `src/flora/sprigs.rs`.
const ORGAN_ROWS = 7u;
const ORGAN_SIDES = 6u;

// Length in metres of a flower or fruit model. Placements scale it to the size
// that each one grows to.
fn organ_length() -> f32 {
    return p.height * p.leaf_size * 0.1;
}

struct Outline {
    // Heights in the picture where the model starts and ends, from 0 at the base.
    low: f32,
    high: f32,
    // Half the picture's width, as a fraction of its height.
    width: f32,
    part: u32,
}

fn outline_of(tile: u32) -> Outline {
    if fruit() {
        return Outline(0.54 - 0.426, 0.54 + 0.426, 0.415, FRUIT);
    }
    if catkin() {
        return Outline(0.0, 1.0, 0.25, PETAL);
    }
    if tile == 3u {
        return Outline(0.0, 1.0, 0.086, FLOWER_STALK);
    }
    return Outline(0.0, 0.94, 0.34, PETAL);
}

// Whether the flowers are catkins: soft closed spikes. `shrub_bloom` in
// `src/flora/woody.rs` numbers the kinds of flower.
fn catkin() -> bool {
    return p.s.flower == 24u;
}

// Radius of the model at height `v`, as a fraction of half the picture's width.
fn organ_radius(tile: u32, v: f32) -> f32 {
    if fruit() {
        let y = (v - 0.54) * 2.19;
        return 0.93 * sqrt(max(0.0, 1.0 - y * y / 0.87));
    }
    if catkin() {
        // An egg that is fullest below its middle.
        return 0.95 * pow(max(0.0, sin(PI * pow(saturate(v), 0.8))), 0.6);
    }
    if tile == 3u {
        return 0.47 - 0.21 * v;
    }
    // A bell swells below its mouth.
    return 0.38 + 0.51 * pow(max(0.0, sin(PI * v)), 0.67);
}

fn organ_point(tile: u32, shape: Outline, row: u32, side: u32) -> Point {
    let v = mix(shape.low, shape.high, f32(row) / f32(ORGAN_ROWS));
    let angle = 2.0 * PI * f32(side) / f32(ORGAN_SIDES);
    let radius = organ_radius(tile, v);
    let around = vec3f(0.0, sin(angle), cos(angle));

    // Tilt the normal by how quickly the outline widens or narrows.
    let step = 0.02 * (shape.high - shape.low);
    let slope = shape.width * (organ_radius(tile, v + step) - organ_radius(tile, v - step)) / (2.0 * step);
    let normal = unit(around - vec3f(clamp(slope, -4.0, 4.0), 0, 0));

    // Both halves of the model show the same picture.
    let quadrant = vec2f(f32(tile % 2u), f32(tile / 2u));
    var cell = vec2f(0.5 + 0.48 * cos(angle) * radius, 0.021 + 0.958 * v);
    if catkin() {
        // The picture shows open petals. Stay near the middle, where they join.
        cell = mix(vec2f(0.5), cell, 0.3);
    } else if fruit() {
        // Painted fruit is dented at its stalk and base, so stay clear of both.
        cell = mix(vec2f(0.5, 0.54), cell, 0.84);
    }
    let place = organ_length() * (vec3f(v, 0, 0) + around * (shape.width * radius));
    return Point(place, normal, vec3f(1), (quadrant + cell) * 0.5, 2u);
}

// Adds the model of the flower or fruit painted in picture `tile`, 2 or 3.
fn grow_organ(tile: u32) {
    let shape = outline_of(tile);
    for (var row = 0u; row < ORGAN_ROWS; row++) {
        for (var side = 0u; side < ORGAN_SIDES; side++) {
            let a = organ_point(tile, shape, row, side);
            let b = organ_point(tile, shape, row, side + 1u);
            let c = organ_point(tile, shape, row + 1u, side + 1u);
            let d = organ_point(tile, shape, row + 1u, side);
            triangle(a, b, c, shape.part, 0u);
            triangle(a, c, d, shape.part, 0u);
        }
    }
}
