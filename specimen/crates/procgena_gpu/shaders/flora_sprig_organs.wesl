// Models of a plant's flowers, flower stalks, fruit and cones. Each one takes its size
// and colours from its painted picture.
//
// A model starts at the origin and points along +X, with +Y up. Plants with very many
// flowers have simpler ones: `p.organ_detail` is 0 for the finest, 1 or 2.

import package::flora_paint_common::p as paint;
import package::flora_common::{p, PI, unit};
import package::flora_organ::{calyx, fruit, ELDER_HEADS, WATTLE_HEADS, WATTLE_SPIKES, WATTLE_SPRAYS};
import package::flora_sprig_elder::grow_elder_head;
import package::flora_sprig_wattle::{grow_wattle_heads, grow_wattle_spike, grow_wattle_spray};
import package::flora_sprig_flowers::{
    grow_ball_flower, grow_blossom, grow_bract, grow_burst, grow_golden_bell, grow_head, grow_spiked_flower, grow_tuft,
};
import package::flora_sprig_leaves::{above_petiole, cell_at};
import package::flora_sprig_mesh::{triangle, CONE, FLOWER_STALK, FRUIT, PETAL};
import package::surface::Point;

// Length in metres of a flower, fruit or cone model. Placements scale it to the size
// that each one grows to.
fn organ_length() -> f32 {
    return p.height * p.leaf_size * 0.1;
}

// Values of `paint.organ`.
const CONES = 4u;
const WATTLE = 6u;
const BRUSH = 10u;
const FIREBUSH = 12u;
const SILK = 13u;

// Values of `paint.bloom_style`: kinds of flower with a picture of their own.
const BELLS = 1u;
const TRUMPETS = 2u;
const PINCUSHION = 4u;
const FORSYTHIA = 5u;
const PENDANT = 6u;
const BRACTS = 7u;

// Values of `paint.cutout`: species with a picture of their own.
const COAST_BANKSIA = 4u;
const FIREWOOD_BANKSIA = 5u;
const SICKLE_BUSH = 7u;
const BUTTONBUSH = 8u;
const POINSETTIA = 9u;
const KING_PROTEA = 10u;

// Kinds of flower that `shrub_bloom` in `src/flora/woody.rs` numbers.
const SPHERE = 4u;
const CYLINDER = 15u;
const CATKIN = 24u;

// A shape turned about the model's axis.
struct Lathe {
    // Heights in the picture where the model starts and ends, from 0 at the base.
    low: f32,
    high: f32,
    // Half the picture's width, as a fraction of its height.
    width: f32,
    part: u32,
}

// Adds the model of the flower, fruit or cone in picture `tile`, 2 or 3. Plants where
// `varied_flowers` holds have `flower_models` of them instead, numbered from 2.
fn grow_organ(tile: u32) {
    switch paint.blossom {
        case WATTLE_SPRAYS: {
            grow_wattle_spray(tile - 2u);
            return;
        }
        case WATTLE_HEADS: {
            grow_wattle_heads(tile - 2u);
            return;
        }
        case WATTLE_SPIKES: {
            grow_wattle_spike(tile - 2u);
            return;
        }
        case ELDER_HEADS: {
            grow_elder_head(tile - 2u);
            return;
        }
        default: {}
    }
    if paint.organ == CONES {
        grow_cone(tile);
        return;
    }
    if fruit() {
        grow_fruit(tile);
        return;
    }
    if paint.head != 0u {
        grow_head(tile);
        return;
    }
    if (paint.organ_flags & 4u) != 0u || paint.organ == FIREBUSH {
        grow_burst(tile);
        return;
    }
    if paint.organ == BRUSH || paint.organ == SILK {
        if paint.cutout == COAST_BANKSIA || paint.cutout == FIREWOOD_BANKSIA {
            grow_spiked_flower(tile);
        } else {
            grow_burst(tile);
        }
        return;
    }
    if paint.organ == WATTLE {
        grow_ball_flower(tile);
        return;
    }
    if paint.organ != 1u {
        grow_blossom(tile);
        return;
    }

    // Flowers of shrubs, and those that a recipe adds.
    let style = paint.bloom_style;
    let native = paint.custom_organ == 0u;
    if native && p.s.flower == CATKIN {
        grow_lathe(tile, Lathe(0.0, 1.0, 0.25, PETAL));
    } else if calyx(f32(tile)) {
        grow_lathe(tile, Lathe(0.0, 1.0, 0.086, FLOWER_STALK));
    } else if style == BELLS {
        grow_lathe(tile, Lathe(0.0, 0.9, 0.34, PETAL));
    } else if style == TRUMPETS {
        grow_lathe(tile, Lathe(0.0, 0.9, 0.24, PETAL));
    } else if style == PENDANT {
        grow_lathe(tile, Lathe(0.0, 0.98, 0.29, PETAL));
    } else if style == PINCUSHION {
        grow_lathe(tile, Lathe(0.0, 1.0, 0.06, PETAL));
    } else if paint.cutout == KING_PROTEA && tile == 3u {
        grow_lathe(tile, Lathe(0.0, 1.0, 0.112, PETAL));
    } else if paint.cutout == BUTTONBUSH {
        grow_tuft(tile);
    } else if paint.cutout == SICKLE_BUSH {
        grow_lathe(tile, Lathe(0.0, 1.0, 0.29, PETAL));
    } else if style == FORSYTHIA {
        grow_golden_bell(tile);
    } else if style == BRACTS || paint.cutout == KING_PROTEA || (paint.cutout == POINSETTIA && native) {
        grow_bract(tile);
    } else if (paint.organ_flags & 8u) != 0u {
        grow_ball_flower(tile);
    } else if native && (p.s.flower == CYLINDER || p.s.flower == SPHERE) {
        grow_tuft(tile);
    } else {
        grow_blossom(tile);
    }
}

// Whether the shape is a thin thread, stalk or strap.
fn slender(shape: Lathe) -> bool {
    return shape.width < 0.2;
}

// Whether the end of a tube is open, with a lobed lip.
fn lipped(shape: Lathe) -> bool {
    return shape.high == 0.9 || ((paint.organ_flags & 2u) != 0u && paint.bloom_style == PENDANT);
}

// Radius of the shape at height `v`, as a fraction of half the picture's width.
fn lathe_radius(tile: u32, v: f32) -> f32 {
    let f = saturate((v - paint.petiole) / (0.999 - paint.petiole));
    let lobes = max(0.0, sin(PI * f));
    let style = paint.bloom_style;
    if p.s.flower == CATKIN && paint.custom_organ == 0u {
        // An egg that is fullest below its middle.
        return 0.95 * pow(max(0.0, sin(PI * pow(saturate(v), 0.8))), 0.6);
    }
    if calyx(f32(tile)) {
        return 0.47 - 0.21 * v;
    }
    if style == BELLS {
        return 0.38 + 0.51 * pow(lobes, 0.67);
    }
    if style == TRUMPETS {
        return 0.26 + 0.62 * f * f;
    }
    if style == PINCUSHION {
        return select(0.63 + 0.21 * lobes, pow(lobes, 0.61), tile == 3u);
    }
    if style == PENDANT {
        if (paint.organ_flags & 2u) != 0u {
            return 0.179 + 0.274 * f + 0.512 * pow(f, 4.0);
        }
        return select(0.92 * pow(lobes, 0.46), 0.9 * pow(lobes, 0.78), tile == 2u);
    }
    if paint.cutout == SICKLE_BUSH {
        return 0.68 * pow(lobes, 0.54);
    }
    return 0.91 - 0.16 * f;
}

fn lathe_point(tile: u32, shape: Lathe, t: f32, angle: f32) -> Point {
    let v = mix(shape.low, shape.high, t);
    let radius = lathe_radius(tile, v);
    let around = vec3f(0.0, sin(angle), cos(angle));

    // Tilt the normal by how quickly the outline widens or narrows.
    let step = 0.02 * (shape.high - shape.low);
    let slope = shape.width * (lathe_radius(tile, v + step) - lathe_radius(tile, v - step)) / (2.0 * step);
    let normal = unit(around - vec3f(clamp(slope, -4.0, 4.0), 0, 0));

    // The mouth of a tube opens in rounded lobes.
    let open = select(0.0, pow(t, 6.0) * (0.13 + 0.13 * cos(5.0 * angle)), lipped(shape));
    let place = organ_length() * (vec3f(v, 0, 0) + around * (shape.width * (radius + open)));

    // Both halves of the model show the same picture. A catkin's shows open petals, so
    // stay near the middle, where they join.
    var across = 0.9 * cos(angle) * radius;
    var height = v;
    if p.s.flower == CATKIN && paint.custom_organ == 0u {
        across *= 0.3;
        height = mix(0.5, v, 0.3);
    }
    return Point(place, normal, vec3f(1), cell_at(tile, clamp(height, 0.004, 0.99), across), 2u);
}

// Adds a shape that is turned about its axis.
fn grow_lathe(tile: u32, shape: Lathe) {
    var sides = array<u32, 3>(10u, 6u, 4u)[p.organ_detail];
    var rows = array<u32, 3>(6u, 4u, 2u)[p.organ_detail];
    if slender(shape) {
        sides = 3u;
        rows = 3u - min(2u, p.organ_detail);
    }
    for (var row = 0u; row < rows; row++) {
        let low = f32(row) / f32(rows);
        let high = f32(row + 1u) / f32(rows);
        for (var side = 0u; side < sides; side++) {
            let near =2.0 * PI * f32(side) / f32(sides);
            let far =2.0 * PI * f32(side + 1u) / f32(sides);
            let a = lathe_point(tile, shape, low, near);
            let b = lathe_point(tile, shape, low, far);
            let c = lathe_point(tile, shape, high, far);
            let d = lathe_point(tile, shape, high, near);
            triangle(a, b, c, shape.part, 0u);
            triangle(a, c, d, shape.part, 0u);
        }
    }
}

// Whether the fruit has a dent at its stalk and at its far end, as apples do.
fn dimpled() -> bool {
    return paint.organ == 2u && (paint.organ_flags & 1u) == 0u && paint.cutout == 0u;
}

// A point on a round fruit. `polar` runs from 0 at the stalk to pi at the far end.
fn fruit_point(tile: u32, polar: f32, angle: f32) -> Point {
    let r = sin(polar);
    var x = -cos(polar);
    if dimpled() {
        x *= 1.0 - 0.32 * exp(-r * r * 9.0);
        // Apples are widest above their middle, near the stalk.
        x -= 0.06 * r;
    }
    let around = vec3f(0.0, sin(angle), cos(angle));
    let place = organ_length() * (vec3f(0.54 + 0.42 * x, 0, 0) + around * 0.386 * r);
    let normal = unit(around * r + vec3f(-cos(polar), 0, 0));

    // Painted fruit is dented at its stalk and base, so stay clear of both. Gooseberries
    // are painted small.
    let fit = select(0.75, 0.44, paint.cutout == 1u);
    let cell = cell_at(tile, above_petiole(0.54 - 0.457 * fit * cos(polar)), fit * r * cos(angle));
    return Point(place, normal, vec3f(1), cell, 2u);
}

// A round fruit on a short stalk, with the withered remains of its flower at the end.
fn grow_fruit(tile: u32) {
    let sides = array<u32, 3>(10u, 7u, 5u)[p.organ_detail];
    let rows = array<u32, 3>(8u, 5u, 3u)[p.organ_detail];
    for (var row = 0u; row < rows; row++) {
        let low = PI * f32(row) / f32(rows);
        let high = PI * f32(row + 1u) / f32(rows);
        for (var side = 0u; side < sides; side++) {
            let near =2.0 * PI * f32(side) / f32(sides);
            let far =2.0 * PI * f32(side + 1u) / f32(sides);
            let a = fruit_point(tile, low, near);
            let b = fruit_point(tile, low, far);
            let c = fruit_point(tile, high, far);
            let d = fruit_point(tile, high, near);
            triangle(a, b, c, FRUIT, 0u);
            triangle(a, c, d, FRUIT, 0u);
        }
    }
    if p.organ_detail == 2u {
        return;
    }
    let brown = vec3f(0.35, 0.3, 0.22);
    let foot = select(0.13, 0.27, dimpled());
    grow_stalk(tile, foot, 0.013, brown);

    // Five small points around the end.
    let end = organ_length() * select(0.955, 0.83, dimpled());
    for (var i = 0u; i < 5u; i++) {
        let angle = 2.0 * PI * f32(i) / 5.0;
        let out = vec3f(0.0, sin(angle), cos(angle));
        let side = vec3f(0.0, out.z, -out.y);
        let reach = organ_length() * 0.075;
        let cell = cell_at(tile, above_petiole(0.54), 0.0);
        let normal = unit(vec3f(1, 0, 0) - 0.5 * out);
        triangle(
            Point(vec3f(end, 0, 0) - side * reach * 0.3, normal, brown, cell, 2u),
            Point(vec3f(end, 0, 0) + side * reach * 0.3, normal, brown, cell, 2u),
            Point(vec3f(end + 0.5 * reach, 0, 0) + out * reach, normal, brown, cell, 2u),
            FRUIT, 0u,
        );
    }
}

// Adds a thin stalk from the origin up to height `top`, both as fractions of the length.
fn grow_stalk(tile: u32, top: f32, radius: f32, colour: vec3f) {
    let size = organ_length();
    // The middle of the picture, where every flower and fruit is painted.
    let cell = cell_at(tile, above_petiole(0.45), 0.0);
    for (var side = 0u; side < 3u; side++) {
        var corners: array<Point, 4>;
        for (var i = 0u; i < 4u; i++) {
            let angle = 2.0 * PI * f32(side + i / 2u) / 3.0;
            let out = vec3f(0.0, sin(angle), cos(angle));
            corners[i] = Point(size * (vec3f(top * f32(i % 2u), 0, 0) + radius * out), out, colour, cell, 2u);
        }
        triangle(corners[0], corners[2], corners[3], FLOWER_STALK, 0u);
        triangle(corners[0], corners[3], corners[1], FLOWER_STALK, 0u);
    }
}

// Radius of a cone at fraction `f` of its length, as the painter draws it.
fn cone_radius(f: f32) -> f32 {
    return 0.73 * pow(max(0.0, sin(PI * f)), 0.53) * (1.26 - 0.74 * f);
}

fn cone_point(tile: u32, f: f32, angle: f32, lift: f32) -> Point {
    let radius = cone_radius(f);
    let around = vec3f(0.0, sin(angle), cos(angle));
    let place = organ_length() * (vec3f(f, 0, 0) + around * (0.42 * radius + lift));
    let cell = cell_at(tile, above_petiole(f), 0.8 * radius * cos(angle));
    return Point(place, unit(around + vec3f(0.35 * (2.0 * f - 1.0), 0, 0)), vec3f(1), cell, 2u);
}

// A cone: overlapping scales in a spiral around a core.
fn grow_cone(tile: u32) {
    let sides = array<u32, 3>(7u, 6u, 5u)[p.organ_detail];
    let rows = array<u32, 3>(5u, 4u, 3u)[p.organ_detail];
    for (var row = 0u; row < rows; row++) {
        let low = 0.01 + 0.98 * f32(row) / f32(rows);
        let high = 0.01 + 0.98 * f32(row + 1u) / f32(rows);
        for (var side = 0u; side < sides; side++) {
            let near =2.0 * PI * f32(side) / f32(sides);
            let far =2.0 * PI * f32(side + 1u) / f32(sides);
            let a = cone_point(tile, low, near, -0.03);
            let b = cone_point(tile, low, far, -0.03);
            let c = cone_point(tile, high, far, -0.03);
            let d = cone_point(tile, high, near, -0.03);
            triangle(a, b, c, CONE, 0u);
            triangle(a, c, d, CONE, 0u);
        }
    }

    let scales = array<u32, 3>(55u, 24u, 0u)[p.organ_detail];
    let spread = select(0.42, 0.62, p.organ_detail == 1u);
    for (var i = 0u; i < scales; i++) {
        let f = 0.04 + 0.84 * f32(i) / f32(scales);
        let angle = 2.39996 * f32(i);
        // Each scale starts on the core and lifts away from it towards its tip.
        let reach = 0.15;
        let foot = cone_point(tile, f, angle, -0.035);
        let left = cone_point(tile, f + 0.6 * reach, angle - spread, 0.012);
        let right = cone_point(tile, f + 0.6 * reach, angle + spread, 0.012);
        var tip = cone_point(tile, min(0.98, f + reach), angle, 0.05);
        tip.colour = vec3f(1.22);
        var dark = foot;
        dark.colour = vec3f(0.5);
        triangle(dark, left, tip, CONE, 0u);
        triangle(dark, tip, right, CONE, 0u);
    }
}
