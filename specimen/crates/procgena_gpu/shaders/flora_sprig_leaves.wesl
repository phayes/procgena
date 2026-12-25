// Leaves cut from triangles along the edge that the leaf's picture is painted with.

import package::flora_paint_common::p as paint;
import package::flora_common::{p, PI, unit};
import package::flora_blade::{maple, outline_width};
import package::flora_broadleaf::{Point as Spot, midrib_shift, oak_lobes, oak_outline, oak_phase, oak_width, setting, trimmed};
import package::flora_compound::arc;
import package::flora_organ::{petal_rim, petal_wave};
import package::flora_spray::{Blade, position};
import package::flora_sprig_mesh::{add_triangle, LEAF, PETAL};
import package::surface::Point;

// Maximum number of rounded lobes on each edge of an oak leaf. Keep in step with
// `LOBES` in `src/flora/sprigs.rs`.
const MAX_LOBES = 12u;
// Edge points at the leaf base and per lobe. Keep `BASE_ROWS` and `LOBE_ROWS`
// in step with `src/flora/sprigs.rs`.
const BASE_ROWS = 5u;
const LOBE_ROWS = 5u;
const MAX_ROWS = BASE_ROWS + LOBE_ROWS * (MAX_LOBES + 1u);

// Fewest edge points on each side of a leaf without lobes, and how many of them
// share one point on the central vein. Keep in step with `src/flora/sprigs.rs`.
const SMOOTH_ROWS = 14u;
const ROWS_PER_RIB = 4u;

// Triangles around an open flower and a maple leaf, and rows of points along a
// leaflet. Keep in step with `src/flora/sprigs.rs`.
const PETAL_STEPS = 32u;
const PALM_STEPS = 60u;
const LEAFLET_STEPS = 7u;

// Values of `paint.shape`.
const MAPLE = 2u;
const COMPOUND = 4u;

// Part class of the current leaf or flower.
var<private> part: u32;

// 1 if the front of the current leaf is the side where its picture appears
// mirrored, or -1. The whole leaf shares one front, even where it curls edge-on.
var<private> front: f32;

// Normal of the leaf's mirrored side at a point on its picture, whose `x` runs from
// -1 to 1 and `y` from 0 to 1.
fn surface_normal(blade: Blade, at: vec2f) -> vec3f {
    let wide = position(blade, at.x + 0.02, at.y) - position(blade, at.x - 0.02, at.y);
    let long = position(blade, at.x, at.y + 0.02) - position(blade, at.x, at.y - 0.02);
    return unit(cross(long, wide));
}

// Adds a triangle of the current leaf, facing the same way as the rest of it.
fn leaf_triangle(a: Point, b: Point, c: Point, leaf: u32) {
    let u = b.uv - a.uv;
    let v = c.uv - a.uv;
    let anticlockwise = u.x * v.y > u.y * v.x;
    add_triangle(a, b, c, anticlockwise == (front > 0.0), part, leaf);
}

// Adds one leaf or open flower to the current model. `blade.tile` picks the picture
// it copies: on plants with flowers, 2 and 3 are flowers.
fn unfold_leaf(blade: Blade, leaf: u32) {
    let up = 0.5 * (surface_normal(blade, vec2f(-0.4, 0.5)) + surface_normal(blade, vec2f(0.4, 0.5)));
    front = select(-1.0, 1.0, dot(up, blade.normal) >= 0.0);
    part = LEAF;
    if paint.blooms != 0u && blade.tile >= 2u {
        part = PETAL;
        unfold_petals(blade, leaf);
    } else if paint.oak != 0u {
        unfold_lobed(blade, leaf);
    } else if paint.shape == MAPLE {
        unfold_palmate(blade, leaf);
    } else if paint.shape == COMPOUND {
        unfold_leaflets(blade, leaf);
    } else {
        unfold_simple(blade, leaf);
    }
}

// Adds the triangles between a leaf's centre and its rim. Give the corners in order
// around the rim.
fn fan(blade: Blade, centre: vec2f, a: vec2f, b: vec2f, leaf: u32) {
    leaf_triangle(
        leaf_point(blade, above_petiole(centre.y), centre.x),
        leaf_point(blade, above_petiole(a.y), a.x),
        leaf_point(blade, above_petiole(b.y), b.x), leaf,
    );
}

// An open flower: petals or bracts around a centre, on a short stalk.
fn unfold_petals(blade: Blade, leaf: u32) {
    let variant = f32(blade.tile);
    petiole(blade, above_petiole(0.5), leaf);
    var last: vec2f;
    for (var i = 0u; i <= PETAL_STEPS; i++) {
        let angle = 2.0 * PI * f32(i) / f32(PETAL_STEPS);
        let rim = petal_rim(petal_wave(select(angle, angle - 2.0 * PI, angle > PI), variant));
        let next = vec2f(rim * sin(angle), clamp(0.5 + rim * cos(angle) / 1.74, 0.002, 0.998));
        if i > 0u {
            fan(blade, vec2f(0, 0.5), last, next, leaf);
        }
        last = next;
    }
}

// A maple leaf, whose lobes spread from the point where the stalk meets them.
fn unfold_palmate(blade: Blade, leaf: u32) {
    let variant = f32(blade.tile);
    // `maple` measures angles from this point, with heights stretched by `tall`.
    let sugar = paint.palm == 1u || paint.palm == 2u;
    let base = select(0.386, 0.309, sugar);
    let tall = select(1.63, 1.47, sugar);
    petiole(blade, above_petiole(base), leaf);
    var last: vec2f;
    for (var i = 0u; i <= PALM_STEPS; i++) {
        // Start and end in the gap at the stalk.
        let angle = PI * (1.998 * f32(i) / f32(PALM_STEPS) - 0.999);
        let probe = 0.3 * vec2f(sin(angle), cos(angle));
        let rim = 0.3 + maple(probe.x, base + probe.y / tall, variant, 0.5, 0.5).x;
        let next = vec2f(rim * sin(angle), clamp(base + rim * cos(angle) / tall, 0.002, 0.998));
        if i > 0u {
            fan(blade, vec2f(0, base), last, next, leaf);
        }
        last = next;
    }
}

// A leaf made of pairs of leaflets along a stalk, with one more at its end.
fn unfold_leaflets(blade: Blade, leaf: u32) {
    let variant = f32(blade.tile);
    let pairs = u32(max(1.0, paint.pairs));
    let single = pairs == 1u;
    let start = select(paint.first_pair, 0.334, single);
    let end = select(paint.last_pair, start, single);
    let pitch = select((end - start) / max(1.0, f32(pairs) - 1.0), 0.45, single);
    let terminal = paint.terminal != 0u;
    let worn = 1.0 - 0.5 * paint.tooth;

    // The stalk that carries them all.
    let stem = 0.022;
    let top = end + select(pitch * paint.stagger * 0.5, 0.03, terminal);
    let foot = array<Point, 2>(leaf_point(blade, 0.004, -stem), leaf_point(blade, 0.004, stem));
    let head = array<Point, 2>(leaf_point(blade, top, -stem), leaf_point(blade, top, stem));
    leaf_triangle(foot[0], foot[1], head[1], leaf);
    leaf_triangle(foot[0], head[1], head[0], leaf);

    let steps = array<f32, LEAFLET_STEPS>(0.0, 0.1, 0.28, 0.5, 0.72, 0.9, 1.0);
    for (var i = 0u; i < 2u * pairs; i++) {
        let pair = f32(i / 2u);
        let side = f32(i % 2u) * 2.0 - 1.0;
        let age = pair / max(1.0, f32(pairs) - 1.0);
        let reach = select(0.936 - 0.257 * age * age, 0.61 + 0.3 * age, (paint.traits & 262144u) != 0u)
            * (0.976 + 0.024 * sin(4.8 * pair + variant + side));
        let along = start + pitch * (pair + 0.5 * paint.stagger * side);
        var edge: array<Point, 2>;
        for (var j = 0u; j <= LEAFLET_STEPS; j++) {
            // The first row is where the leaflet's own short stalk begins.
            var t = 0.0;
            var width = 0.026;
            if j > 0u {
                let f = steps[j - 1u];
                t = paint.petiolule + f * (1.0 - paint.petiolule);
                width = max(select(0.0, 0.02, j == 1u), worn * paint.slender * arc(f, select(0.68, 0.37, (paint.traits & 4194304u) != 0u)));
            }
            let x = t * reach;
            var next: array<Point, 2>;
            for (var k = 0u; k < 2u; k++) {
                let row = paint.curve * t * (1.0 - t) + (f32(k) * 2.0 - 1.0) * width;
                var v = along + pitch * row + paint.rise * x + 0.023 * x * x;
                v += 0.011 * x * sin(12.0 * v + variant + 2.4 * side);
                next[k] = leaf_point(blade, v, side * x);
            }
            if j > 0u {
                leaf_triangle(edge[0], edge[1], next[1], leaf);
                leaf_triangle(edge[0], next[1], next[0], leaf);
            }
            edge = next;
        }
    }
    if !terminal {
        return;
    }
    let tip = end + select(0.014, paint.petiolule, paint.petiolule > 0.0);
    var edge: array<Point, 2>;
    for (var j = 0u; j < LEAFLET_STEPS; j++) {
        let f = steps[j];
        let width = max(select(0.0, stem, j == 0u), worn * paint.terminal_width * arc(f, 0.64) * (0.87 + 0.24 * f));
        let v = mix(tip, 0.975, f);
        let next = array<Point, 2>(leaf_point(blade, v, -width), leaf_point(blade, v, width));
        if j > 0u {
            leaf_triangle(edge[0], edge[1], next[1], leaf);
            leaf_triangle(edge[0], next[1], next[0], leaf);
        }
        edge = next;
    }
}

// Locate a point from the base of the leaf stalk (`v = 0`) to the tip (`v = 1`).
// Measure `across` from the central vein in units of half the image width.
fn leaf_point(blade: Blade, v: f32, across: f32) -> Point {
    let column = blade.tile % 2u;
    let cell = vec2f(
        0.5 + 0.5 * (across - midrib_shift(v, f32(blade.tile), column)),
        0.021 + 0.958 * v,
    );
    let card = (cell - vec2f(0.5, 0.005)) / vec2f(0.495, 0.99);

    // Blend the surface normal with the leaf's overall direction to soften the shading.
    let normal = unit(surface_normal(blade, card) * front * 0.55 + blade.normal * 0.45);

    let quadrant = vec2f(f32(column), f32(blade.tile / 2u));
    return Point(position(blade, card.x, card.y), normal, blade.colour, (quadrant + cell) * 0.5, 2u);
}

// Convert a fraction along the broad part of the leaf to a height that includes the stalk.
fn above_petiole(f: f32) -> f32 {
    return paint.petiole + f * (0.999 - paint.petiole);
}

// Join the twig to the broad part of the leaf with a narrow stalk that ends at height `join`.
fn petiole(blade: Blade, join: f32, leaf: u32) {
    let width = 0.022;
    let stalk = array<Point, 4>(
        leaf_point(blade, 0.0, -width), leaf_point(blade, 0.0, width),
        leaf_point(blade, join, width), leaf_point(blade, join, -width),
    );
    leaf_triangle(stalk[0], stalk[1], stalk[2], leaf);
    leaf_triangle(stalk[0], stalk[2], stalk[3], leaf);
}

// Distance from the central vein to the painted edge of a leaf without lobes.
fn simple_width(variant: f32, side: f32, f: f32) -> f32 {
    let bend = setting(paint.leaf_bend, 0.0);
    let width = outline_width(f, above_petiole(f), 0.4, side, variant, bend, 0.5).x;
    return max(0.0, trimmed(width, f, side));
}

// Trace a leaf without lobes. Edge points fall on the tip and foot of every tooth,
// or are spread evenly where the edge is smooth.
fn unfold_simple(blade: Blade, leaf: u32) {
    let variant = f32(blade.tile);
    let toothed = paint.leaf_teeth >= 1.0 && (paint.margin >= 2u || paint.form != 0u);
    let teeth = select(1.0, paint.leaf_teeth, toothed);
    let per_tooth = max(2u, u32(ceil(f32(SMOOTH_ROWS) / teeth)));
    let rows = u32(ceil(teeth) + 1.0) * per_tooth;
    let saw = toothed && (paint.margin == 2u || paint.margin == 3u);

    let join = above_petiole(0.03);
    petiole(blade, join, leaf);
    let tip = leaf_point(blade, above_petiole(1.0), 0.0);
    for (var s = 0u; s < 2u; s++) {
        let side = f32(s) * 2.0 - 1.0;
        // The teeth of the two edges don't line up. This is where the first one starts.
        var offset = 0.19 * side;
        if paint.margin < 2u {
            offset = (0.44 * side + variant) / (2.0 * PI);
        }
        offset = select(0.0, offset, toothed);

        var rib = leaf_point(blade, join, 0.0);
        var edge = leaf_point(blade, above_petiole(0.004), side * simple_width(variant, side, 0.004));
        var last = 0.004;
        var added = 0u;
        for (var i = 0u; i < rows; i++) {
            // Points on a saw edge sit on both sides of the step between two teeth.
            var within = f32(i % per_tooth) / f32(per_tooth);
            if saw {
                within = 0.02 + 0.96 * f32(i % per_tooth) / f32(per_tooth - 1u);
            }
            within += select(0.0, 0.25, toothed && paint.margin == 6u);
            let f = (f32(i / per_tooth) + within - offset) / teeth;
            if f < last + 0.002 || f > 0.996 {
                continue;
            }
            last = f;

            let next = leaf_point(blade, above_petiole(f), side * simple_width(variant, side, f));
            leaf_triangle(rib, edge, next, leaf);
            edge = next;
            added++;
            if added % ROWS_PER_RIB == 0u {
                let next_rib = leaf_point(blade, above_petiole(max(f, 0.03)), 0.0);
                leaf_triangle(rib, edge, next_rib, leaf);
                rib = next_rib;
            }
        }
        leaf_triangle(rib, edge, tip, leaf);
    }
}

// Distance from the central vein to the painted edge on `side` at fraction `f`.
fn lobed_width(variant: f32, side: f32, f: f32) -> f32 {
    let lobes = oak_lobes();
    var x = 0.4;
    for (var i = 0u; i < 4u; i++) {
        x = trimmed(oak_outline(Spot(variant, f, side * x, x, side), lobes.x, lobes.y), f, side);
    }
    return x;
}

// Find the edge point at `goal` in the lobe pattern. Return its fractional distance
// along the leaf blade and its distance from the central vein.
fn lobe_at(variant: f32, side: f32, goal: f32) -> vec2f {
    let lobes = oak_lobes();
    var f = saturate(goal / lobes.x);
    var x = 0.4;
    for (var i = 0u; i < 10u; i++) {
        let at = Spot(variant, f, side * x, x, side);
        f = saturate(f + 0.8 * (goal - oak_phase(at, lobes.x)) / lobes.x);
        x = trimmed(oak_width(Spot(variant, f, side * x, x, side), goal, lobes.y), f, side);
    }
    return vec2f(f, max(0.0, x));
}

// Trace the painted edge of an oak leaf with five points per lobe. Start in the gap
// before the lobe and place two points on either side of its centre.
fn unfold_lobed(blade: Blade, leaf: u32) {
    let variant = f32(blade.tile);
    // Reserve an extra row group for partial lobes at the base or tip.
    let lobes = 1u + min(MAX_LOBES, u32(ceil(oak_lobes().x)));
    let rows = BASE_ROWS + LOBE_ROWS * lobes;
    let steps = array<f32, LOBE_ROWS>(-0.5, -0.38, -0.14, 0.14, 0.38);

    // Store the distance along the blade and the half-width for each edge point.
    var edges: array<array<vec2f, 2>, MAX_ROWS>;
    let start = 1.0 + floor(oak_phase(Spot(variant, 0.12, 0.0, 0.4, 0.0), oak_lobes().x));
    for (var s = 0u; s < 2u; s++) {
        let side = f32(s) * 2.0 - 1.0;

        // Curve the base of the leaf up to the gap before the first lobe.
        let gap = max(0.0, lobe_at(variant, side, start - 0.5).x - 0.06);
        let base = array<f32, BASE_ROWS>(0.004, 0.03, 0.06, 0.06 + 0.35 * gap, 0.06 + 0.75 * gap);
        for (var i = 0u; i < BASE_ROWS; i++) {
            edges[i][s] = vec2f(base[i], lobed_width(variant, side, base[i]));
        }

        for (var i = BASE_ROWS; i < rows; i++) {
            let row = i - BASE_ROWS;
            let goal = start + f32(row / LOBE_ROWS) + steps[row % LOBE_ROWS];
            var edge = lobe_at(variant, side, goal);

            // Keep moving towards the tip even if a lobe curves back over the preceding gap.
            let last = edges[i - 1u][s].x;
            if edge.x < last + 0.004 {
                edge = vec2f(last + 0.004, lobed_width(variant, side, last + 0.004));
            }

            // Bring the last edge points together at the tip.
            if edge.x > 0.97 {
                edge = vec2f(1.0, 0.0);
                if last < 0.97 {
                    edge = vec2f(0.99, lobed_width(variant, side, 0.99));
                }
            }
            edges[i][s] = edge;
        }
    }

    // Build each half of the leaf from the central vein to the edge. The vein
    // starts just above the lowest lobes, where the stalk meets the blade.
    let join = above_petiole(0.042);
    petiole(blade, join, leaf);
    let tip = leaf_point(blade, above_petiole(1.0), 0.0);
    for (var s = 0u; s < 2u; s++) {
        let side = f32(s) * 2.0 - 1.0;
        var rib = leaf_point(blade, join, 0.0);
        var edge = leaf_point(blade, above_petiole(edges[0][s].x), side * edges[0][s].y);
        for (var i = 1u; i < rows; i++) {
            let next_edge = leaf_point(blade, above_petiole(edges[i][s].x), side * edges[i][s].y);
            leaf_triangle(rib, edge, next_edge, leaf);
            edge = next_edge;

            // After the lobe centre, connect the edge to the next point on the vein,
            // roughly level with the gap between lobes.
            let row = i - BASE_ROWS;
            if i >= BASE_ROWS && row % LOBE_ROWS == LOBE_ROWS - 2u {
                var next_rib = tip;
                let sinus = i + 2u;
                if sinus < rows {
                    let middle = 0.5 * (edges[sinus][0].x + edges[sinus][1].x);
                    next_rib = leaf_point(blade, above_petiole(middle), 0.0);
                }
                leaf_triangle(rib, edge, next_rib, leaf);
                rib = next_rib;
            }
        }
        leaf_triangle(rib, edge, tip, leaf);
    }
}
