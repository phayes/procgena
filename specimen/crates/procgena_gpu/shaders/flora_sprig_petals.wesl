// Models of flowers with petals: open flowers, tubes, pea flowers, daisies and buds,
// alone or many together in a truss. `src/flora_maps/flowers.rs` sets their shape for each
// species, and `Flower::triangles` there counts their triangles.
//
// Lengths are fractions of the truss's length, unless a comment says otherwise.
//
// Shader compilers copy a function to every place that calls it, and run out of room if
// large ones are called from many. So each part is built in one place, for every kind of
// flower.

import package::flora_paint_common::p as paint;
import package::flora_common::{p, PI, UP, unit};
import package::flora_organ::calyx;
import package::flora_sprig_flowers::{grow_burst, vary, GOLDEN};
import package::flora_sprig_mesh::{triangle, FLOWER_STALK, PETAL};
import package::flora_sprig_organs::organ_length;
import package::surface::Point;

// Kinds of flower, the lowest four bits of `paint.flower`.
const TUBE = 2u;
const PEA = 3u;
const DAISY = 4u;
const BUD = 5u;
const SINGLE_PETAL = 6u;
const BURST = 7u;
const FUCHSIA = 8u;
const URN = 9u;

// Kinds of truss, the next four bits.
const SINGLE = 1u;
const UMBEL = 2u;
const SPRAY = 3u;
const HEAD = 4u;

fn form() -> u32 {
    return paint.flower & 15u;
}
fn truss_kind() -> u32 {
    return (paint.flower >> 4u) & 15u;
}
fn flower_count() -> u32 {
    return (paint.flower >> 8u) & 255u;
}
// Petals in one row, and rows of them, one inside another.
fn petal_total() -> u32 {
    return (paint.flower >> 16u) & 63u;
}
fn petal_rows() -> u32 {
    return 1u + ((paint.flower >> 22u) & 3u);
}
fn stamen_count() -> u32 {
    return (paint.flower >> 24u) & 127u;
}
fn long_stamens() -> bool {
    return (paint.flower >> 31u) != 0u;
}

// The truss being built: its length in metres, the brightness and hue of its petals, and
// the number of the leaf that it takes the place of.
var<private> size: f32;
var<private> tint: vec3f;
var<private> source: u32;

// The place and direction of one flower: where its stalk meets it, the way it faces, and
// the direction across it that points up.
struct Pose {
    base: vec3f,
    face: vec3f,
    up: vec3f,
}

fn posed(base: vec3f, face: vec3f) -> Pose {
    // A flower that faces straight up or down has no upper side of its own.
    let level = select(UP, vec3f(0.98, 0.0, 0.2), abs(face.y) > 0.95);
    return Pose(base, face, unit(level - face * dot(level, face)));
}

// The direction at `angle` around the way that the flower faces, from its upper side.
fn around(pose: Pose, angle: f32) -> vec3f {
    return pose.up * cos(angle) + cross(pose.face, pose.up) * sin(angle);
}

// Points in the close-up pictures that `paint_petal` in `flora_heads.wesl` paints: the
// petal, whose `r` runs from its base to its tip and `s` from -1 to 1 across it.
fn petal_cell(r: f32, s: f32) -> vec2f {
    return 0.5 * vec2f(0.5 + 0.44 * s, 1.04 + 0.92 * r);
}
// Stalks, which are green on most plants.
fn green_cell() -> vec2f {
    return vec2f(0.625, 0.625);
}
// Sepals and bracts, green on most plants too.
fn bract_cell() -> vec2f {
    return vec2f(0.625, 0.875);
}
// Stamens and the discs of daisies.
fn gold_cell() -> vec2f {
    return vec2f(0.875, 0.75);
}

fn point(place: vec3f, normal: vec3f, colour: vec3f, cell: vec2f) -> Point {
    return Point(size * place, normal, tint * colour, cell, 2u);
}
fn green(place: vec3f, normal: vec3f) -> Point {
    return point(place, normal, vec3f(1), green_cell());
}
fn leafy(place: vec3f, normal: vec3f) -> Point {
    return point(place, normal, vec3f(1), bract_cell());
}

// Whether picture `tile` stands for something other than a truss: a burst of stamens, or
// the stalks that some plants draw in the last picture.
fn trussless(tile: u32) -> bool {
    return calyx(f32(tile)) || form() == BURST;
}

// Adds the model of picture `tile`, 2 or 3, where `trussless` holds.
fn grow_trussless(tile: u32) {
    size = organ_length();
    tint = vec3f(1);
    source = 0u;
    if calyx(f32(tile)) {
        stem(vec3f(0), vec3f(1, 0, 0), 0.03);
    } else {
        // Take the colours of the petal, whichever picture the flower stands for.
        grow_burst(2u);
    }
}

// Adds a truss of flowers, `length` metres long, that grows from `base` along `dir`.
// `colour` tints its petals, and `leaf` is its number among the leaves of its shoot.
// Trusses with different `shape` differ.
fn grow_truss(base: vec3f, dir: vec3f, length: f32, colour: vec3f, leaf: u32, shape: u32) {
    size = length;
    tint = colour;
    source = leaf;
    let seed = 29u * shape + 5u;
    let origin = base / length;
    let kind = truss_kind();
    let count = flower_count();

    // The stem that carries the flowers. The stalks of a head or an umbel spread from its
    // end, the hub.
    let hub = origin + dir * select(select(0.12, 0.5, kind == HEAD), paint.stalk, capped());
    let steps = select(select(1u, 3u - p.organ_detail, kind == SPRAY), 0u, kind == SINGLE && !capped());
    for (var i = 0u; i < steps; i++) {
        var low = origin;
        var high = hub;
        var radius = select(0.013, 0.028, capped());
        if kind == SPRAY {
            low = bowed(origin, dir, 0.92 * f32(i) / f32(steps));
            high = bowed(origin, dir, 0.92 * f32(i + 1u) / f32(steps));
            radius *= 1.0 - 0.5 * f32(i) / f32(steps);
        }
        stem(low, high, radius);
    }

    let side = posed(origin, dir);
    let turn = 2.0 * PI * vary(seed + 3u);
    for (var i = 0u; i < count; i++) {
        let own = 61u * seed + 7u * i;
        let along = (f32(i) + 0.5) / f32(count);
        let out = around(side, GOLDEN * f32(i) + turn + 0.4 * (vary(own) - 0.5));
        var foot = hub;
        var way = out;
        var reach = paint.stalk * (0.88 + 0.24 * vary(own + 1u));
        switch kind {
            case SINGLE: {
                foot = origin;
                way = dir;
            }
            case UMBEL: {
                let lean = 1.12 * sqrt(along);
                way = unit(hung(dir * cos(lean) + out * sin(lean)));
            }
            case HEAD: {
                let height = 1.0 - 1.55 * along;
                way = unit(dir * height + out * sqrt(1.0 - height * height));
            }
            default: {
                // Stalks get shorter towards the tip of the stem.
                foot = bowed(origin, dir, 0.16 + 0.76 * along);
                way = unit(out + dir * (0.35 + 0.6 * along));
                reach *= 1.15 - 0.55 * along;
            }
        }
        if capped() {
            // The stem already leads to the cap.
            reach = paint.stalk;
        }
        var centre = foot + way * reach;
        if capped() {
            grow_cap(posed(centre, way));
        } else if kind == SINGLE && paint.droop > 0.0 {
            // A single flower that hangs bends the end of its stalk down.
            let bend = centre;
            centre += hung(way) * (0.35 * paint.droop * reach);
            bent_stalk(foot, bend, centre);
        } else {
            stalk(foot, centre);
        }

        // The youngest flowers, at the end, are still closed.
        var face = way;
        if kind != SINGLE {
            face = unit(way + 0.3 * (dir + out * (vary(own + 2u) - 0.5)));
        }
        let closed = count > 6u && i + count / 5u >= count;
        grow_flower(posed(centre + 0.8 * paint.cap * way, hung(face)), closed, own);
    }
}

// Whether the flower hangs from a rounded cap, as on salal and lingonberry. Only single
// flowers can.
fn capped() -> bool {
    return paint.cap > 0.0;
}

// The cap above a flower, `paint.cap` long, which widens to meet the petals. Two bracts
// grow where its stalk leaves the stem, `paint.stalk` before it.
fn grow_cap(pose: Pose) {
    let wide = 1.06 * tube_radius(0.05);
    let sides = 6u;
    for (var i = 0u; i < 2u * sides * (1u - p.organ_detail / 2u); i++) {
        // The first row closes the cap at the stalk.
        let row = i / sides;
        var corners: array<Point, 4>;
        for (var c = 0u; c < 4u; c++) {
            let out = around(pose, 2.0 * PI * f32(i + c % 2u) / f32(sides));
            let t = 0.5 * f32(row + c / 2u);
            let place = pose.base + pose.face * (paint.cap * t) + out * (wide * sqrt(t * (2.0 - t)));
            corners[c] = green(place, unit(out - pose.face * (1.0 - t)));
        }
        triangle(corners[0], corners[3], corners[2], FLOWER_STALK, source);
        if row > 0u {
            triangle(corners[0], corners[1], corners[3], FLOWER_STALK, source);
        }
    }

    let foot = pose.base - pose.face * paint.stalk;
    for (var i = 0u; i < 2u * (1u - p.organ_detail / 2u); i++) {
        let out = around(pose, PI * f32(i) + 0.6);
        let side = 0.055 * cross(pose.face, out);
        let normal = unit(out - pose.face);
        let middle = foot + 0.1 * out + 0.03 * pose.face;
        let tip = foot + 0.17 * out + 0.12 * pose.face;
        triangle(leafy(foot, normal), leafy(middle - side, normal), leafy(tip, normal), FLOWER_STALK, source);
        triangle(leafy(foot, normal), leafy(tip, normal), leafy(middle + side, normal), FLOWER_STALK, source);
    }
}

// The stem of a spray at fraction `t` of the truss, which bows down if its flowers hang.
fn bowed(origin: vec3f, dir: vec3f, t: f32) -> vec3f {
    return origin + dir * t - UP * (0.22 * paint.droop * t * t);
}

// Turns a direction towards the ground by as much as the flowers hang.
fn hung(dir: vec3f) -> vec3f {
    if paint.droop == 0.0 {
        return dir;
    }
    return unit(mix(dir, vec3f(0.02, -1.0, 0.03), 0.9 * paint.droop));
}

fn grow_flower(pose: Pose, closed: bool, seed: u32) {
    let kind = form();
    let radius = paint.flower_size * (0.92 + 0.16 * vary(seed + 5u));
    if closed || kind == BUD {
        grow_bud(pose, radius * select(0.55, 1.0, kind == BUD));
        return;
    }
    let tube = kind == TUBE || kind == FUCHSIA || kind == URN;
    if tube {
        grow_tube(pose);
    } else {
        for (var k = 0u; k < petal_parts(); k++) {
            grow_petal(petal_of(pose, radius, seed, k));
        }
    }
    if kind == SINGLE_PETAL || (p.organ_detail == 2u && kind != DAISY) {
        return;
    }

    // The middle: stamens around a low dome, or a daisy's bulging disc.
    if kind == DAISY {
        grow_disc(pose, radius);
    } else if kind != TUBE || stamen_count() > 0u {
        var axis = pose;
        if kind == PEA {
            axis.face = unit(pose.face + 0.25 * pose.up);
        } else if tube {
            axis.base = tube_axis(pose, 0.9);
        }
        if paint.barrel > 0.0 {
            grow_barrel(axis, radius, seed);
        } else {
            grow_stamens(axis, radius, seed);
        }
        if kind != PEA && !tube {
            dome(pose, 0.1 * radius, 0.09 * radius, 6u - 2u * p.organ_detail);
        }
    }
    if p.organ_detail == 0u {
        // Those of a capped bell show as a rim below its cap.
        let clasp = select(select(0.32, 0.2, tube || kind == PEA), 0.46, capped());
        sepals(pose, radius * select(clasp, paint.sepals, paint.sepals > 0.0));
    }
}

// Adds one flower of a truss on its own. It grows from `base`, in metres, and faces `face`,
// with its upper side towards `upper` unless that is the same way. `length` is the length of a
// whole truss, whose flowers are as large as this one. `closed` flowers are still buds.
fn grow_floret(base: vec3f, face: vec3f, upper: vec3f, length: f32, colour: vec3f, leaf: u32, closed: bool) {
    size = length;
    tint = colour;
    source = leaf;
    var pose = posed(base / length, face);
    if abs(dot(upper, face)) < 0.95 {
        pose.up = unit(upper - face * dot(upper, face));
    }
    grow_flower(pose, closed, leaf);
}

// One petal, which grows from `base` along `out` with its upper side towards `front`.
// `level` is its detail, from 0 for the finest to 2.
struct PetalShape {
    base: vec3f,
    out: vec3f,
    front: vec3f,
    length: f32,
    half_width: f32,
    level: u32,
    shade: f32,
}

// Petals in one flower. A pea has a banner, two wings and the two halves of its keel.
fn petal_parts() -> u32 {
    switch form() {
        case PEA: {
            return 5u;
        }
        case SINGLE_PETAL: {
            return 1u;
        }
        default: {
            return petal_total() * petal_rows();
        }
    }
}

// Petal `k` of a flower whose outer petals are `whole` long.
fn petal_of(pose: Pose, whole: f32, seed: u32, k: u32) -> PetalShape {
    let kind = form();
    let level = p.organ_detail;
    if kind == SINGLE_PETAL {
        return PetalShape(pose.base, pose.face, pose.up, whole, 0.5 * paint.breadth * whole, level, 1.0);
    }
    if kind == PEA {
        let radius = whole;
        let half = 0.5 * paint.breadth * radius;
        if k == 0u {
            // The banner stands up at the back.
            let rise = pose.up * cos(paint.lean_forward) + pose.face * sin(paint.lean_forward);
            let front = pose.face * cos(paint.lean_forward) - pose.up * sin(paint.lean_forward);
            return PetalShape(pose.base, rise, front, radius, half, level, 1.0);
        }
        // The keel is folded between the wings, a little below them.
        let keel = k > 2u;
        let way = cross(pose.face, pose.up) * (f32(k % 2u) * 2.0 - 1.0);
        let out = unit(pose.face + select(0.28, 0.05, keel) * way - select(0.06, 0.28, keel) * pose.up);
        return PetalShape(
            pose.base + select(0.03, 0.012, keel) * radius * way, out, unit(way - out * dot(way, out)),
            select(0.78, 0.72, keel) * radius, select(0.5, 0.42, keel) * half, level, select(0.94, 0.86, keel),
        );
    }

    // Petals or rays all around the middle. Neighbours overlap, so every second one stands
    // a little higher.
    let ray = kind == DAISY;
    let count = f32(petal_total());
    // Petals of inner rows are shorter, stand up more, and fill the gaps between outer ones.
    let row = f32(k / petal_total());
    let radius = whole * (1.0 - 0.2 * row);
    let out = around(pose, 2.0 * PI * (f32(k) + 0.5 * row) / count + 0.12 * (vary(seed + k) - 0.5));
    let lean = paint.lean_forward + 0.32 * row + 0.14 * (vary(seed + k + 9u) - 0.5) + 0.07 * f32(k % 2u);
    let foot = select(0.05, 0.16, ray) * radius;
    return PetalShape(
        pose.base + foot * out, out * cos(lean) + pose.face * sin(lean), pose.face * cos(lean) - out * sin(lean),
        radius * select(1.0, 0.84, ray), 0.8 * paint.breadth * radius * sin(PI / max(count, 3.0)),
        select(level, min(2u, level + 1u), ray), 0.94 + 0.12 * vary(seed + k + 17u),
    );
}

// Rows of points along petals of level 0, then of level 1 and of level 2: how far along
// each one is, and its half-width for a pointed and for a round petal.
const PETAL_ROWS = array<vec3f, 10>(
    vec3f(0.0, 0.16, 0.2), vec3f(0.4, 1.0, 0.76), vec3f(0.78, 0.6, 1.0), vec3f(1.0, 0.0, 0.52),
    vec3f(0.0, 0.18, 0.2), vec3f(0.62, 0.86, 1.0), vec3f(1.0, 0.0, 0.5),
    vec3f(0.0, 0.0, 0.0), vec3f(0.68, 0.8, 1.0), vec3f(1.0, 0.0, 0.0),
);

fn grow_petal(petal: PetalShape) {
    let rows = select(3u, 4u, petal.level == 0u);
    let start = array<u32, 3>(0u, 4u, 7u)[petal.level];
    // Halves of the simplest petals are flat across.
    let halves = select(2u, 1u, petal.level == 2u);
    for (var j = 1u; j < rows; j++) {
        for (var i = 0u; i < halves; i++) {
            var corners: array<Point, 4>;
            for (var c = 0u; c < 4u; c++) {
                let s = (f32(i + c % 2u) - 1.0) * select(1.0, 2.0, halves == 1u) + select(0.0, 1.0, halves == 1u);
                corners[c] = petal_point(petal, PETAL_ROWS[start + j - 1u + c / 2u], s, j + c / 2u == rows);
            }
            // Corners that meet leave an empty triangle, which `triangle` skips.
            triangle(corners[0], corners[1], corners[3], PETAL, source);
            triangle(corners[0], corners[3], corners[2], PETAL, source);
        }
    }
}

// The point of a petal in `row`, at `s` from -1 to 1 across it. `last` marks the row at its
// tip.
fn petal_point(petal: PetalShape, row: vec3f, s: f32, last: bool) -> Point {
    let across = s * mix(row.y, row.z, min(1.0, paint.tip));
    var r = row.x;
    if last && petal.level < 2u {
        // Round the corners off, or cut a notch between them.
        r -= select(0.07 * min(1.0, paint.tip), 0.14 * max(0.0, paint.tip - 1.0), s == 0.0);
    }

    // Petals are shallow gutters that curl along their length.
    let side = cross(petal.front, petal.out);
    let half = petal.half_width;
    let place = petal.base + petal.out * (petal.length * r) + side * (half * across)
        + petal.front * (paint.bend * petal.length * r * r + 0.24 * half * across * across);
    let normal = unit(petal.front - petal.out * (2.0 * paint.bend * r) - side * (0.48 * across));
    return point(place, normal, vec3f(petal.shade * (0.9 + 0.12 * r)), petal_cell(r, across));
}

// The bulging disc of a daisy.
fn grow_disc(pose: Pose, radius: f32) {
    let sides = array<u32, 3>(8u, 4u, 4u)[p.organ_detail];
    let low = p.organ_detail == 2u;
    if !low {
        for (var i = 0u; i < sides; i++) {
            let a = disc_point(pose, 0.3 * radius, 0.0, i, sides);
            let b = disc_point(pose, 0.3 * radius, 0.0, i + 1u, sides);
            let c = disc_point(pose, 0.23 * radius, 0.13 * radius, i + 1u, sides);
            let d = disc_point(pose, 0.23 * radius, 0.13 * radius, i, sides);
            triangle(a, b, c, PETAL, source);
            triangle(a, c, d, PETAL, source);
        }
    }
    var top = pose;
    top.base += pose.face * select(0.13 * radius, 0.0, low);
    dome(top, radius * select(0.23, 0.3, low), radius * select(0.07, 0.16, low), sides);
}

fn disc_point(pose: Pose, radius: f32, height: f32, i: u32, sides: u32) -> Point {
    let out = around(pose, 2.0 * PI * f32(i) / f32(sides));
    return point(pose.base + radius * out + height * pose.face, unit(pose.face * 0.6 + out), vec3f(0.9), gold_cell());
}

// A low cone in the middle of a flower.
fn dome(pose: Pose, radius: f32, height: f32, sides: u32) {
    let top = point(pose.base + height * pose.face, pose.face, vec3f(1.05), gold_cell());
    for (var i = 0u; i < sides; i++) {
        triangle(top, disc_point(pose, radius, 0.0, i, sides), disc_point(pose, radius, 0.0, i + 1u, sides), PETAL, source);
    }
}

// Threads that spread from the centre, each with an anther at its end on finer models.
fn grow_stamens(pose: Pose, radius: f32, seed: u32) {
    let count = stamen_count() >> p.organ_detail;
    let reach = radius * select(0.42, 0.95, long_stamens());
    // A single thread in a bell is its thicker, central style.
    let style = stamen_count() == 1u && form() == TUBE;
    let width = radius * select(select(0.016, 0.032, p.organ_detail == 1u), 0.035, style);
    for (var i = 0u; i < count; i++) {
        let out = around(pose, GOLDEN * f32(i) + 0.7);
        let lean = select(select(0.85, 0.5, long_stamens()), 0.05, style) * sqrt((f32(i) + 0.6) / f32(count));
        let way = pose.face * cos(lean) + out * sin(lean);
        let top = pose.base + way * (reach * (0.8 + 0.3 * vary(seed + i + 23u)));
        let side = unit(cross(way, out + 0.3 * pose.up));
        let normal = unit(pose.face + 0.5 * out);

        // The threads are paler than the anthers.
        let foot = pose.base + 0.04 * radius * out;
        let pale = petal_cell(0.0, 0.0);
        triangle(
            point(foot - side * width, normal, vec3f(1.1), pale), point(foot + side * width, normal, vec3f(1.1), pale),
            point(top, normal, vec3f(1.1), pale), PETAL, source,
        );
        if p.organ_detail == 0u {
            let grain = 0.035 * radius;
            let a = point(top - way * grain, normal, vec3f(0.95), gold_cell());
            let c = point(top + way * grain, normal, vec3f(0.95), gold_cell());
            triangle(a, point(top + side * grain, normal, vec3f(0.95), gold_cell()), c, PETAL, source);
            triangle(a, c, point(top - side * grain, normal, vec3f(0.95), gold_cell()), PETAL, source);
        }
    }
}

// Stamens that stand close together around the middle as a barrel, `paint.barrel` times
// the petals' length tall. It bulges halfway up and closes in again at the anthers.
fn grow_barrel(pose: Pose, radius: f32, seed: u32) {
    let count = stamen_count() >> p.organ_detail;
    let width = 0.6 * radius / f32(count);
    let pale = petal_cell(0.0, 0.0);
    for (var i = 0u; i < count; i++) {
        let out = around(pose, 2.0 * PI * f32(i) / f32(count));
        let side = cross(pose.face, out) * width;
        let height = paint.barrel * radius * (0.88 + 0.2 * vary(seed + i + 23u));
        let foot = pose.base + 0.13 * radius * out;
        let bulge = pose.base + 0.23 * radius * out + 0.5 * height * pose.face;
        let top = pose.base + 0.16 * radius * out + height * pose.face;
        let shade = vec3f(0.85 + 0.25 * vary(seed + i + 71u));
        let a = point(foot, out, 0.75 * shade, pale);
        let b = point(bulge - side, out, shade, pale);
        let c = point(bulge + side, out, shade, pale);
        triangle(a, b, c, PETAL, source);
        triangle(b, point(top + 0.5 * side, unit(out + pose.face), 1.1 * shade, pale), c, PETAL, source);
        triangle(b, point(top - 0.5 * side, unit(out + pose.face), 1.1 * shade, pale),
            point(top + 0.5 * side, unit(out + pose.face), 1.1 * shade, pale), PETAL, source);
        if p.organ_detail == 0u {
            // The anther leans inwards at the top.
            let grain = 0.03 * radius;
            let normal = unit(pose.face + 0.4 * out);
            let along = grain * unit(pose.face - 0.8 * out);
            let across = grain * cross(pose.face, out);
            let low = point(top - along, normal, vec3f(1), gold_cell());
            let high = point(top + along, normal, vec3f(1), gold_cell());
            triangle(low, point(top + across, normal, vec3f(1), gold_cell()), high, PETAL, source);
            triangle(low, high, point(top - across, normal, vec3f(1), gold_cell()), PETAL, source);
        }
    }
}

// Five green sepals behind the petals. They clasp the back of the flower, or spread to show
// between its petals if `paint.sepals` sets their length.
fn sepals(pose: Pose, length: f32) {
    let spread = paint.sepals > 0.0;
    // Spread ones follow the backs of the petals, just clear of them.
    let lean = paint.lean_forward - 0.15;
    let along = vec2f(cos(lean), sin(lean));
    let reach = select(vec2f(0.72, 0.45), along, spread);
    for (var k = 0u; k < 5u; k++) {
        let out = around(pose, 0.4 * PI * (f32(k) + 0.5));
        let side = cross(pose.face, out) * (0.32 * length);
        let base = pose.base - pose.face * (0.12 * length);
        let normal = unit(select(out - pose.face, pose.face + 0.2 * out, spread));
        triangle(
            leafy(base - side, normal), leafy(base + side, normal),
            leafy(base + length * (reach.x * out + reach.y * pose.face), normal), FLOWER_STALK, source,
        );
    }
}

// Petals joined into a tube, whose lip spreads in lobes. Its throat shows the colour in
// the middle of the flower.
fn grow_tube(pose: Pose) {
    let coarse = p.organ_detail == 2u;
    let round = capped() && p.organ_detail == 0u;
    let sides = petal_total() * select(select(2u, 4u, round), 1u, coarse);
    let rows = array<u32, 3>(4u, 2u, 1u)[p.organ_detail];
    for (var row = 0u; row <= rows; row++) {
        for (var i = 0u; i < sides; i++) {
            var corners: array<Point, 4>;
            for (var c = 0u; c < 4u; c++) {
                let angle = 2.0 * PI * f32(i + c % 2u) / f32(sides);
                corners[c] = tube_point(pose, f32(row + c / 2u) / f32(rows), row == rows, angle);
            }
            triangle(corners[0], corners[1], corners[3], PETAL, source);
            triangle(corners[0], corners[3], corners[2], PETAL, source);
        }
    }
    if coarse {
        return;
    }

    // Close the tube halfway down, where little light reaches. The inner petals of a
    // fuchsia fill its mouth instead, and hang out of it as a cup.
    let cup = form() == FUCHSIA;
    let rim = select(0.5, 1.45, cup);
    let foot = select(0.25, 0.95, cup);
    let wide = select(tube_radius(0.5), 1.35 * tube_radius(1.0), cup);
    let deep = petal_cell(0.0, 0.0);
    let middle = point(tube_axis(pose, foot), pose.face, vec3f(0.4), deep);
    for (var i = 0u; i < sides; i++) {
        var edge: array<Point, 2>;
        for (var c = 0u; c < 2u; c++) {
            let out = around(pose, 2.0 * PI * f32(i + c) / f32(sides));
            let place = tube_axis(pose, min(rim, 1.0)) + pose.face * (paint.flower_size * max(0.0, rim - 1.0));
            edge[c] = point(place + wide * out, select(pose.face, out, cup), vec3f(select(0.62, 1.0, cup)), deep);
        }
        triangle(edge[0], edge[1], middle, PETAL, source);
    }
}

// The middle of the tube at fraction `t` of its length. It arches upwards.
fn tube_axis(pose: Pose, t: f32) -> vec3f {
    let arch = 0.22 * paint.bend * sin(PI * t);
    return pose.base + paint.flower_size * (pose.face * t + pose.up * arch);
}

fn tube_radius(t: f32) -> f32 {
    if form() == URN {
        // Fullest near the stalk, and pinched in at the mouth.
        return paint.breadth * paint.flower_size * (0.22 + 0.78 * sin(0.93 * PI * pow(t, 0.62)));
    }
    return paint.breadth * paint.flower_size * (0.34 + 0.66 * pow(t, paint.lean_forward));
}

// A point of the tube at fraction `t` of its length, or of its `lip`, whose outer edge has
// `t` above 1.
fn tube_point(pose: Pose, t: f32, lip: bool, angle: f32) -> Point {
    let out = around(pose, angle);
    let lobes = f32(petal_total());
    if lip {
        let edge = select(0.0, 1.0, t > 1.0);
        // The lobes of a capped bell are round with deep cuts between them, and carry on
        // down as they curl out.
        let lobe = select(0.7 + 0.3 * cos(lobes * angle), 0.1 + 0.9 * abs(cos(0.5 * lobes * angle)), capped());
        let spread = edge * paint.tip * paint.flower_size * lobe;
        let ahead = select(0.22, 0.9, capped()) * spread;
        let place = tube_axis(pose, 1.0) + out * (tube_radius(1.0) + spread) + pose.face * ahead;
        return point(place, unit(pose.face - 0.3 * out), vec3f(1.04), petal_cell(0.3 + 0.62 * edge, 0.8 * sin(angle)));
    }

    // Folds run along the tube, so its brightness varies around it.
    let near = max(t, 0.05);
    let slope = (tube_radius(near + 0.02) - tube_radius(near - 0.02)) / (0.04 * paint.flower_size);
    let shade = 0.93 + 0.07 * cos(angle * lobes);
    // Capped bells blush in the throat's colour near the cap.
    let along = select(0.5 + 0.2 * t, 0.08 + 0.6 * t, capped());
    return point(
        tube_axis(pose, t) + tube_radius(t) * out, unit(out - pose.face * min(slope, 2.0)), vec3f(shade),
        petal_cell(along, 0.8 * sin(angle)),
    );
}

// A closed bud, longer than it is wide. Plants whose flowers are all buds have rounder
// ones, unless they have very many.
fn grow_bud(pose: Pose, length: f32) {
    let smooth_sides = form() == BUD && p.organ_detail < 2u;
    let sides = select(4u, 6u, smooth_sides);
    let rows = select(2u, 3u, smooth_sides);
    for (var row = 0u; row < rows; row++) {
        for (var i = 0u; i < sides; i++) {
            var corners: array<Point, 4>;
            for (var c = 0u; c < 4u; c++) {
                let out = around(pose, 2.0 * PI * f32(i + c % 2u) / f32(sides));
                corners[c] = bud_point(pose, length, f32(row + c / 2u) / f32(rows), out);
            }
            // The rows at both ends come to a point.
            if row + 1u < rows {
                triangle(corners[0], corners[3], corners[2], PETAL, source);
            }
            if row > 0u {
                triangle(corners[0], corners[1], corners[3], PETAL, source);
            }
        }
    }
}

// A point of the bud at fraction `t` of its length, on the side towards `out`.
fn bud_point(pose: Pose, length: f32, t: f32, out: vec3f) -> Point {
    let round = length * select(0.24, 0.42, form() == BUD);
    let angle = PI * t;
    let place = pose.base + pose.face * (length * (0.575 - 0.5 * cos(angle))) + out * (round * sin(angle));
    return point(place, unit(out * sin(angle) - pose.face * cos(angle)), vec3f(0.9 + 0.1 * t), petal_cell(0.6 + 0.2 * t, 0.0));
}

// A stem with three sides.
fn stem(foot: vec3f, tip: vec3f, radius: f32) {
    let pose = posed(foot, unit(tip - foot));
    for (var side = 0u; side < 3u; side++) {
        var corners: array<Point, 4>;
        for (var i = 0u; i < 4u; i++) {
            let out = around(pose, 2.0 * PI * f32(side + i % 2u) / 3.0);
            corners[i] = green(select(foot, tip, i >= 2u) + radius * out, out);
        }
        triangle(corners[0], corners[1], corners[3], FLOWER_STALK, source);
        triangle(corners[0], corners[3], corners[2], FLOWER_STALK, source);
    }
}

// A stalk that leaves `foot` towards `bend` and curves round to `tip`.
fn bent_stalk(foot: vec3f, bend: vec3f, tip: vec3f) {
    let steps = select(1u, 4u, p.organ_detail == 0u);
    var last = foot;
    for (var i = 1u; i <= steps; i++) {
        let t = f32(i) / f32(steps);
        let next = mix(mix(foot, bend, t), mix(bend, tip, t), t);
        stalk(last, next);
        last = next;
    }
}

// The thin stalk of one flower.
fn stalk(foot: vec3f, tip: vec3f) {
    if distance(foot, tip) < 1e-3 {
        return;
    }
    let along = unit(tip - foot);
    let side = 0.007 * unit(cross(along, vec3f(0.1, 0.3, 1)));
    let normal = unit(cross(side, along));
    triangle(green(foot - side, normal), green(foot + side, normal), green(tip + side, normal), FLOWER_STALK, source);
    triangle(green(foot - side, normal), green(tip + side, normal), green(tip - side, normal), FLOWER_STALK, source);
}
