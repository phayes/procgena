// Leaves cut from triangles along the edge that the leaf's picture is painted with.

import package::flora_paint_common::p as paint;
import package::flora_common::{p, PI, unit, LEAF_SPRIGS};
import package::flora_blade::{dip_count, dip_phase, dip_width, maple, outline_width, scallop_phase, scallop_width, scallops};
import package::flora_broadleaf::{Point as Spot, cleft_edges, heart_notch, heart_rim, midrib_shift, oak_lobes, oak_phase, oak_width, setting, tailed_width, tip_split, trimmed, CLEFT_LOBE};
import package::flora_lobes::{lobed_angle, lobed_points, lobed_rim, nearest_lobe, BLUNT_LOBES, LOBE_TOP};
import package::flora_sprig_leaflets::{unfold_fingers, unfold_leaflets};
import package::flora_spray::{Blade, position};
import package::flora_sprig_mesh::{add_triangle, LEAF};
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

// Triangles around a maple or heart-shaped leaf. Keep in step with `src/flora/sprigs.rs`.
const PALM_STEPS = 60u;
// The same for a leaf whose species has coarse teeth, of which `maple` cuts 45.
const RAGGED_STEPS = 135u;
// The size of the smallest teeth that count as coarse.
const RAGGED_TOOTH = 0.0395;

// Points along the edge of a notch. Keep in step with `src/flora/sprigs.rs`.
const NOTCH_STEPS = 4u;

// Strips across each lobe of a leaf with two round lobes. Keep in step with
// `src/flora/sprigs.rs`.
const CLEFT_STEPS = 12u;

// Values of `paint.shape`.
const OAK = 1u;
const MAPLE = 2u;
const STAR = 3u;
const COMPOUND = 4u;
const PALMATE = 5u;
const BLOOM = 12u;

// Values of `paint.form`.
const CORDATE = 14u;
const LOBED = 17u;
const NOTCHED = 21u;

// Values of `paint.organ`: flowers that decide which leaf is painted beside them.
const FLAME = 5u;
const REDBUD = 7u;
const SILK = 13u;
const FLOSS = 15u;

// Part class of the current leaf.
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

// Adds one leaf to the current model. `blade.tile` picks the picture it copies.
fn unfold_leaf(blade: Blade, leaf: u32) {
    let up = 0.5 * (surface_normal(blade, vec2f(-0.4, 0.5)) + surface_normal(blade, vec2f(0.4, 0.5)));
    front = select(-1.0, 1.0, dot(up, blade.normal) >= 0.0);
    part = LEAF;
    if has_leaflets() {
        unfold_leaflets(blade, leaf);
    } else if has_fingers() {
        unfold_fingers(blade, leaf);
    } else if (paint.traits & BLUNT_LOBES) != 0u {
        unfold_blunt_lobes(blade, leaf);
    } else if paint.cleft > 0.0 {
        unfold_cleft(blade, leaf);
    } else if (paint.form == CORDATE && paint.apex <= 0.0) || paint.organ == REDBUD {
        unfold_heart(blade, leaf);
    } else if paint.shape == MAPLE || paint.shape == STAR || (paint.shape == BLOOM && paint.leaf_lobes > 0.0) {
        unfold_palmate(blade, leaf);
    } else if paint.oak != 0u || paint.shape == OAK || (paint.form == LOBED && !has_teeth()) {
        unfold_lobed(blade, leaf);
    } else {
        unfold_simple(blade, leaf);
    }
}

// Adds one small leaf with few triangles, two for each of its `rows` of points. Not for
// leaves with leaflets or fingers.
fn unfold_plainly(blade: Blade, leaf: u32, rows: u32) {
    let up = 0.5 * (surface_normal(blade, vec2f(-0.4, 0.5)) + surface_normal(blade, vec2f(0.4, 0.5)));
    front = select(-1.0, 1.0, dot(up, blade.normal) >= 0.0);
    part = LEAF;

    let foot = leaf_point(blade, STALK_FOOT, 0.0);
    let tip = leaf_point(blade, above_petiole(0.985), 0.0);
    let variant = f32(blade.tile);
    if paint.shape == MAPLE || paint.shape == STAR {
        // One point at the end of each lobe and one in each gap.
        let base = select(0.386, 0.309, paint.palm == 1u || paint.palm == 2u);
        let lobes = max(1.0, select(5.0, paint.leaf_lobes, paint.leaf_lobes >= 0.0));
        var last = foot;
        for (var i = 1.0 - lobes; i < lobes; i += 1.0) {
            let next = palmate_point(blade, PI * i / lobes);
            leaf_triangle(leaf_point(blade, above_petiole(base), 0.0), last, next, leaf);
            last = next;
        }
        leaf_triangle(leaf_point(blade, above_petiole(base), 0.0), last, foot, leaf);
        return;
    }

    // Choose the distance of the end rows from the ends of the leaf that covers the most.
    var inset = 0.5;
    var most = 0.0;
    for (var i = 1u; i <= 8u && rows > 1u; i++) {
        let tried = f32(i) / (8.0 * f32(rows));
        let gap = (1.0 - 2.0 * tried) / f32(rows - 1u);
        var area = 0.0;
        for (var j = 0u; j < rows; j++) {
            // Half of the length on either side of the row takes its width.
            let share = select(gap, 0.5 * (tried + gap), j == 0u || j == rows - 1u);
            area += share * plain_width(variant, 1.0, tried + f32(j) * gap);
        }
        if area > most {
            most = area;
            inset = tried;
        }
    }

    var last = array<Point, 2>(foot, foot);
    for (var i = 0u; i < rows; i++) {
        let f = inset + (1.0 - 2.0 * inset) * f32(i) / f32(max(1u, rows - 1u));
        var next: array<Point, 2>;
        for (var s = 0u; s < 2u; s++) {
            let side = f32(s) * 2.0 - 1.0;
            next[s] = leaf_point(blade, above_petiole(f), side * plain_width(variant, side, f));
        }
        if i > 0u {
            leaf_triangle(last[0], last[1], next[0], leaf);
        }
        leaf_triangle(last[1], next[1], next[0], leaf);
        last = next;
    }
    leaf_triangle(last[0], last[1], tip, leaf);
}

// Distance from the central vein to the edge of a leaf with few triangles. Between the
// tips of the lobes and the gaps on a lobed leaf.
fn plain_width(variant: f32, side: f32, f: f32) -> f32 {
    if paint.oak != 0u || paint.shape == OAK || paint.form == LOBED {
        return 0.85 * lobed_width(variant, side, f);
    }
    return simple_width(variant, side, f);
}

// Point on the rim of a maple leaf at `angle` from its middle lobe.
fn palmate_point(blade: Blade, angle: f32) -> Point {
    let sugar = paint.palm == 1u || paint.palm == 2u;
    let base = select(0.386, 0.309, sugar);
    let tall = select(1.63, 1.47, sugar);
    let probe = 0.3 * vec2f(sin(angle), cos(angle));
    let rim = 0.3 + maple(probe.x, base + probe.y / tall, f32(blade.tile), 0.5, 0.5).x;
    let height = clamp(base + rim * cos(angle) / tall, 0.002, 0.998);
    return leaf_point(blade, above_petiole(height), rim * sin(angle));
}

// Texture coordinates of a point on the leaf in picture `tile`: its height from the foot
// of the stalk (0) to the tip (1), and its distance from the central vein.
fn leaf_texel(tile: u32, v: f32, across: f32) -> vec2f {
    return cell_at(tile, v, across);
}

// Whether the leaf is made of leaflets along a stalk. Like the choices in `unfold_leaf`,
// this matches `paint_leaves`.
fn has_leaflets() -> bool {
    return paint.shape == COMPOUND || paint.organ == FLAME || paint.organ == SILK
        || paint.pinnae > 0.0 || (paint.traits & 2048u) != 0u;
}

// Whether the leaf is made of fingers that spread from the top of its stalk.
fn has_fingers() -> bool {
    return paint.shape == PALMATE || paint.organ == FLOSS
        || ((paint.traits & 16777216u) != 0u && (paint.shape == BLOOM || paint.petiolule > 0.0));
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

// A maple leaf, whose lobes spread from the point where the stalk meets them.
fn unfold_palmate(blade: Blade, leaf: u32) {
    let variant = f32(blade.tile);
    // `maple` measures angles from this point, with heights stretched by `tall`.
    let sugar = paint.palm == 1u || paint.palm == 2u;
    let base = select(0.386, 0.309, sugar);
    let tall = select(1.63, 1.47, sugar);
    petiole(blade, above_petiole(base), leaf);
    var last: vec2f;
    // Leaves with more than five lobes, or with many teeth, need more points.
    var steps = PALM_STEPS / 5u * max(5u, u32(ceil(max(0.0, paint.leaf_lobes))));
    if paint.margin != 0u {
        steps = max(steps, u32(4.0 * max(0.0, paint.leaf_teeth)));
    } else if paint.tooth > RAGGED_TOOTH {
        steps = RAGGED_STEPS;
    }
    for (var i = 0u; i <= steps; i++) {
        // Start and end in the gap at the stalk.
        let angle = PI * (1.998 * f32(i) / f32(steps) - 0.999);
        let probe = 0.3 * vec2f(sin(angle), cos(angle));
        let rim = 0.3 + maple(probe.x, base + probe.y / tall, variant, 0.5, 0.5).x;
        let next = vec2f(rim * sin(angle), clamp(base + rim * cos(angle) / tall, 0.002, 0.998));
        if i > 0u {
            fan(blade, vec2f(0, base), last, next, leaf);
        }
        last = next;
    }
}

// A leaf like a currant's, whose lobes spread from the top of the stalk. It folds down at
// the main vein of each lobe and up at the gaps between them.
fn unfold_blunt_lobes(blade: Blade, leaf: u32) {
    let base = paint.lobe_base;
    petiole(blade, base, leaf);
    let centre = leaf_point(blade, base, 0.0);
    var last: Point;
    for (var i = 0u; i < lobed_points(paint.lobes); i++) {
        let angle = lobed_angle(paint.lobes, i);
        let dir = vec2f(sin(angle), cos(angle));
        let rim = (LOBE_TOP - base) * lobed_rim(paint.lobes, angle, f32(blade.tile));

        // Slope up from the vein of this lobe.
        let lobe = nearest_lobe(paint.lobes, angle);
        let rise = 4.0 * paint.lobe_pleat * sign(angle - lobe.angle);
        let lift = rim * paint.lobe_pleat * lobe.off * lobe.off;
        let slope = rise * lobe.off * vec2f(dir.y, -dir.x);
        let next = raised_point(blade, base + rim * dir.y, rim * dir.x / paint.lobe_aspect, lift, slope);
        if i > 0u {
            leaf_triangle(centre, last, next, leaf);
        }
        last = next;
    }
}

// A heart-shaped leaf, with its lobes on either side of the stalk.
fn unfold_heart(blade: Blade, leaf: u32) {
    // The painter measures angles from this height, with heights stretched by `tall`.
    let base = 0.24;
    let pointed = (paint.traits & 8u) != 0u;
    let tall = select(1.27, 1.46, pointed);
    petiole(blade, above_petiole(base), leaf);
    var last: vec2f;
    for (var i = 0u; i <= PALM_STEPS; i++) {
        let angle = PI * (1.998 * f32(i) / f32(PALM_STEPS) - 0.999);
        // The rim depends a little on the distance from the central vein, so close in on it.
        var rim = 0.7;
        for (var j = 0u; j < 6u; j++) {
            rim = mix(rim, heart_rim(angle, min(0.98, rim * abs(sin(angle))), pointed), 0.7);
        }
        let next = vec2f(
            clamp(rim * sin(angle), -0.985, 0.985),
            clamp(base + rim * cos(angle) / tall, 0.002, 0.998),
        );
        if i > 0u {
            fan(blade, vec2f(0, base), last, next, leaf);
        }
        last = next;
    }
}

// A leaf with two round lobes that are parted from the tip, like a butterfly's wings.
fn unfold_cleft(blade: Blade, leaf: u32) {
    petiole(blade, above_petiole(cleft_edges(0.0).x + 0.02), leaf);

    // Place the points evenly around the lobe, from the central vein to its far side.
    let start = asin(-CLEFT_LOBE.x / CLEFT_LOBE.y);
    for (var s = 0u; s < 2u; s++) {
        let side = f32(s) * 2.0 - 1.0;
        var last: array<Point, 2>;
        for (var i = 0u; i <= CLEFT_STEPS; i++) {
            let turn = mix(start, 0.5 * PI, f32(i) / f32(CLEFT_STEPS));
            let x = CLEFT_LOBE.x + CLEFT_LOBE.y * sin(turn);
            let edges = cleft_edges(x);
            let low = leaf_point(blade, above_petiole(edges.x), side * x);
            let high = leaf_point(blade, above_petiole(edges.y), side * x);
            if i > 0u {
                leaf_triangle(last[0], last[1], low, leaf);
                // The strip ends in a point.
                if i < CLEFT_STEPS {
                    leaf_triangle(last[1], high, low, leaf);
                }
            }
            last = array<Point, 2>(low, high);
        }
    }
}

// Locate a point from the base of the leaf stalk (`v = 0`) to the tip (`v = 1`).
// Measure `across` from the central vein in units of half the image width.
fn leaf_point(blade: Blade, v: f32, across: f32) -> Point {
    return raised_point(blade, v, across, 0.0, vec2f(0.0));
}

// As `leaf_point`, but lifted off the leaf's surface by `lift` leaf lengths. `slope` is
// how steeply the lift grows across the leaf, then along it, and tilts the normal.
fn raised_point(blade: Blade, v: f32, across: f32, lift: f32, slope: vec2f) -> Point {
    let uv = cell_at(blade.tile, v, across);
    let cell = fract(2.0 * uv);
    let card = (cell - vec2f(0.5, 0.005)) / vec2f(0.495, 0.99);

    // Blend the surface normal with the leaf's overall direction to soften the shading.
    // Leaves placed one by one soften more, as nothing else rounds off their crown.
    let soft = select(0.45, 0.75, p.sprigs == LEAF_SPRIGS);
    let tilted = surface_normal(blade, card) * front - blade.side * slope.x - blade.dir * slope.y;
    let normal = unit(unit(tilted) * (1.0 - soft) + blade.normal * soft);

    let at = position(blade, card.x, card.y) + blade.normal * (blade.size * lift);
    return Point(at, normal, blade.colour, uv, 2u);
}

// Texture coordinates of a point on the leaf in picture `tile`, given as in `leaf_point`.
fn cell_at(tile: u32, v: f32, across: f32) -> vec2f {
    let column = tile % 2u;
    let cell = vec2f(
        0.5 + 0.5 * (across - midrib_shift(v, f32(tile), column)),
        0.021 + 0.958 * v,
    );
    return (vec2f(f32(column), f32(tile / 2u)) + clamp(cell, vec2f(0.0), vec2f(0.9999))) * 0.5;
}

// Convert a fraction along the broad part of the leaf to a height that includes the stalk.
fn above_petiole(f: f32) -> f32 {
    return paint.petiole + f * (0.999 - paint.petiole);
}

// Height where a leaf's stalk meets the twig. It is a little below the picture's stalk,
// which starts at 0.
const STALK_FOOT = -0.0167;

// Join the twig to the broad part of the leaf with a narrow stalk that ends at height `join`.
fn petiole(blade: Blade, join: f32, leaf: u32) {
    let width = 0.022;
    let stalk = array<Point, 4>(
        leaf_point(blade, STALK_FOOT, -width), leaf_point(blade, STALK_FOOT, width),
        leaf_point(blade, join, width), leaf_point(blade, join, -width),
    );
    leaf_triangle(stalk[0], stalk[1], stalk[2], leaf);
    leaf_triangle(stalk[0], stalk[2], stalk[3], leaf);
}

// Whether the recipe or the species gives the leaf's edge teeth of a chosen shape.
fn has_teeth() -> bool {
    return paint.leaf_teeth >= 1.0 && paint.margin >= 2u;
}

// Distance from the central vein to the painted edge of a leaf that `unfold_simple` traces.
fn simple_width(variant: f32, side: f32, f: f32) -> f32 {
    if paint.form == CORDATE {
        return max(0.0, tailed_width(f));
    }
    if paint.form == LOBED {
        return max(0.0, lobed_width(variant, side, f));
    }
    let bend = setting(paint.leaf_bend, 0.0);
    let width = outline_width(f, above_petiole(f), 0.4, side, variant, bend, 0.5).x;
    return max(0.0, trimmed(width, f, side));
}

// Lowest point of the leaf at distance `x` from the central vein. It is above zero
// where a notch parts the base.
fn base_notch(x: f32) -> f32 {
    if paint.form == CORDATE {
        return heart_notch(x);
    }
    return paint.basal_notch * exp(-x * 5.0);
}

// Highest point of the leaf at distance `x` from the central vein. It is below one
// where a notch parts the tip.
fn tip_notch(x: f32) -> f32 {
    let top = 1.0 - tip_split() * exp(-x * 5.0);
    return select(top, min(top, 0.965 - 0.093 * exp(-x * 11.0)), paint.form == NOTCHED);
}

// Trace a leaf without lobes, or a lobed one whose edge has teeth. Edge points fall on the tip and foot of every tooth,
// or are spread evenly where the edge is smooth.
fn unfold_simple(blade: Blade, leaf: u32) {
    let variant = f32(blade.tile);
    let toothed = paint.leaf_teeth >= 1.0 && (paint.margin >= 2u || paint.form != 0u);
    let teeth = select(1.0, paint.leaf_teeth, toothed);
    let per_tooth = max(2u, u32(ceil(f32(SMOOTH_ROWS) / teeth)));
    let rows = u32(ceil(teeth) + 1.0) * per_tooth;
    let saw = toothed && (paint.margin == 2u || paint.margin == 3u);

    let foot = max(0.03, base_notch(0.0));
    let join = above_petiole(foot);
    petiole(blade, join, leaf);
    let tip = leaf_point(blade, above_petiole(tip_notch(0.0)), 0.0);
    let parted = tip_notch(0.0) < 1.0;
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
        var width = 0.0;
        var added = 0u;
        if base_notch(0.0) > 0.0 {
            // Follow the notch from the stalk out to where it meets the edge.
            for (var i = 0u; i < 12u; i++) {
                last = base_notch(simple_width(variant, side, last));
            }
            width = simple_width(variant, side, last);
            edge = rib;
            for (var i = 1u; i <= NOTCH_STEPS; i++) {
                let x = width * f32(i) / f32(NOTCH_STEPS);
                let next = leaf_point(blade, above_petiole(max(0.004, base_notch(x))), side * x);
                leaf_triangle(rib, edge, next, leaf);
                edge = next;
            }
        }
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
            let next_width = simple_width(variant, side, f);
            if parted && f > tip_notch(next_width) {
                break;
            }
            last = f;
            width = next_width;

            let next = leaf_point(blade, above_petiole(f), side * width);
            leaf_triangle(rib, edge, next, leaf);
            edge = next;
            added++;
            if added % ROWS_PER_RIB == 0u {
                let next_rib = leaf_point(blade, above_petiole(clamp(f, foot, tip_notch(0.0))), 0.0);
                leaf_triangle(rib, edge, next_rib, leaf);
                rib = next_rib;
            }
        }
        leaf_triangle(rib, edge, tip, leaf);
        if parted {
            // Follow the notch from the edge back to the central vein.
            for (var i = 0u; i < NOTCH_STEPS; i++) {
                let x = width * (1.0 - f32(i) / f32(NOTCH_STEPS));
                let next = leaf_point(blade, above_petiole(tip_notch(x)), side * x);
                leaf_triangle(tip, edge, next, leaf);
                edge = next;
            }
        }
    }
}

// Number of lobes on each side of a lobed leaf.
fn lobe_count(variant: f32) -> f32 {
    if paint.form == LOBED {
        return dip_count();
    }
    if paint.oak == 0u {
        return scallops(variant);
    }
    return oak_lobes().x;
}

// Position in the lobe pattern: whole numbers are lobe centres.
fn lobe_phase(at: Spot) -> f32 {
    if paint.form == LOBED {
        return dip_phase(at.f, at.x, at.side, at.variant) - 0.5;
    }
    if paint.oak == 0u {
        return scallop_phase(at.f, at.x, at.side, at.variant);
    }
    return oak_phase(at, oak_lobes().x);
}

// Distance from the central vein to the painted edge for a position in the pattern.
fn lobe_width(at: Spot, phase: f32) -> f32 {
    if paint.form == LOBED {
        return trimmed(dip_width(at.f, phase + 0.5), at.f, at.side);
    }
    if paint.oak == 0u {
        return trimmed(scallop_width(at.f, phase), at.f, at.side);
    }
    return trimmed(oak_width(at, phase, oak_lobes().y), at.f, at.side);
}

// Distance from the central vein to the painted edge on `side` at fraction `f`.
fn lobed_width(variant: f32, side: f32, f: f32) -> f32 {
    var x = 0.4;
    for (var i = 0u; i < 4u; i++) {
        let at = Spot(variant, f, side * x, x, side);
        x = lobe_width(at, lobe_phase(at));
    }
    return x;
}

// Find the edge point at `goal` in the lobe pattern. Return its fractional distance
// along the leaf blade and its distance from the central vein.
fn lobe_at(variant: f32, side: f32, goal: f32) -> vec2f {
    let lobes = lobe_count(variant);
    var f = saturate(goal / lobes);
    var x = 0.4;
    for (var i = 0u; i < 10u; i++) {
        let at = Spot(variant, f, side * x, x, side);
        f = saturate(f + 0.8 * (goal - lobe_phase(at)) / lobes);
        x = lobe_width(Spot(variant, f, side * x, x, side), goal);
    }
    return vec2f(f, max(0.0, x));
}

// Trace the painted edge of an oak leaf with five points per lobe. Start in the gap
// before the lobe and place two points on either side of its centre.
fn unfold_lobed(blade: Blade, leaf: u32) {
    let variant = f32(blade.tile);
    // Reserve an extra row group for partial lobes at the base or tip.
    let lobes = 1u + min(MAX_LOBES, u32(ceil(lobe_count(variant))));
    let rows = BASE_ROWS + LOBE_ROWS * lobes;
    let steps = array<f32, LOBE_ROWS>(-0.5, -0.38, -0.14, 0.14, 0.38);

    // Store the distance along the blade and the half-width for each edge point.
    var edges: array<array<vec2f, 2>, MAX_ROWS>;
    let start = 1.0 + floor(lobe_phase(Spot(variant, 0.12, 0.0, 0.4, 0.0)));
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
