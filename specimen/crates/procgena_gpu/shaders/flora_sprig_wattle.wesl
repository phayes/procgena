// Models of the fluffy flowers of wattles and their relatives: sprays of round heads along
// a drooping stem, with closed buds towards its tip; heads on long stalks of their own;
// and long spikes.
//
// Like the other models of flowers, each starts at the origin and points along +X, with
// +Y up. Lengths are fractions of `organ_length`.

import package::flora_common::{p, PI, unit};
import package::flora_sprig_flowers::{round_about, vary, GOLDEN, STALK};
import package::flora_sprig_mesh::{triangle, FLOWER_STALK, PETAL};
import package::flora_sprig_organs::organ_length;
import package::surface::Point;

// Pictures in `flora_heads.wesl`.
const OPEN = 2u;
const BUD = 3u;

// Sides of the stem.
const STEM_SIDES = 3u;

struct Spray {
    // Number of heads, and how many of them are open and half open. The rest are buds.
    heads: u32,
    open: u32,
    half: u32,
    length: f32,
}

// Full bloom, a mixture, mostly buds, and a short spray with few heads. Keep the counts
// in step with `organ_triangles` in `src/flora/sprigs.rs`.
fn spray(version: u32) -> Spray {
    let sprays = array<array<Spray, 4>, 3>(
        array<Spray, 4>(Spray(9, 8, 1, 0.86), Spray(12, 6, 3, 0.95), Spray(14, 3, 4, 1.0), Spray(6, 5, 1, 0.62)),
        array<Spray, 4>(Spray(6, 5, 1, 0.86), Spray(7, 3, 2, 0.95), Spray(8, 1, 4, 1.0), Spray(4, 3, 1, 0.62)),
        array<Spray, 4>(Spray(4, 3, 1, 0.86), Spray(5, 2, 1, 0.95), Spray(6, 1, 2, 1.0), Spray(3, 2, 1, 0.62)),
    );
    return sprays[p.organ_detail][version];
}

// A point on the stem, which rises at first and then arches over.
fn stem_at(version: u32, t: f32) -> vec3f {
    let rise = 0.4;
    let arch = 1.25 + 0.7 * vary(version + 3u);
    let end = rise - arch * t;
    let bow = vec2f(sin(rise) - sin(end), cos(end) - cos(rise)) / arch;
    let sway = 0.025 * sin(8.0 * t + f32(version)) * t;
    return vec3f(spray(version).length * bow, sway);
}

// Grows spray `version`, from 0 to 3.
fn grow_wattle_spray(version: u32) {
    grow_stem(version);
    let shape = spray(version);
    for (var i = 0u; i < shape.heads; i++) {
        let roll = 40u * version + i;
        // Heads crowd together unevenly, all around the stem.
        let t = mix(0.24, 1.0, (f32(i) + 0.55 * vary(roll)) / (f32(shape.heads) - 0.45));
        let base = stem_at(version, t);
        let along = unit(stem_at(version, t + 0.03) - base);
        let turn = GOLDEN * f32(i) + f32(version);
        let level = unit(cross(along, vec3f(0, 0, 1)));
        let out = unit(level * cos(turn) + cross(along, level) * sin(turn) + 0.45 * along);

        let radius = head_size(shape, i) * (0.92 + 0.16 * vary(roll + 9u));
        let centre = base + out * (radius + 0.035 + 0.03 * vary(roll + 17u));
        grow_pedicel(base, centre);
        grow_puff(centre, out, radius, shape, i, roll);
    }
}

// Radius of head `i` of a spray, before it varies.
fn head_size(shape: Spray, i: u32) -> f32 {
    return select(select(0.035, 0.054, i < shape.open + shape.half), 0.076, i < shape.open);
}

// Grows head `i` of a spray, which points along `out`: a fluffy ball or a closed bud.
fn grow_puff(centre: vec3f, out: vec3f, radius: f32, shape: Spray, i: u32, roll: u32) {
    if i >= shape.open + shape.half {
        grow_core(centre, out, radius, BUD, roll);
        return;
    }
    let threads = select(
        array<u32, 3>(24u, 8u, 4u)[p.organ_detail], array<u32, 3>(60u, 14u, 8u)[p.organ_detail], i < shape.open,
    );
    grow_core(centre, out, 0.91 * radius, OPEN, roll);
    grow_fuzz(centre, radius, threads, roll);
}

// Grows cluster `version`, 0 or 1: two or three heads, each on a long stalk that starts at
// the origin. Keep the counts in step with `organ_triangles`.
fn grow_wattle_heads(version: u32) {
    var shape = Spray(2, 2, 0, 1);
    if version == 1u {
        shape = Spray(3, 1, 1, 1);
        if p.organ_detail == 2u {
            shape = Spray(2, 1, 0, 1);
        }
    }
    for (var i = 0u; i < shape.heads; i++) {
        let roll = 40u * version + i;
        let turn = 2.0 * PI * f32(i) / 3.0 + 6.0 * vary(roll);
        let lean = 0.26 + 0.3 * vary(roll + 5u);
        let out = vec3f(cos(lean), 0, 0) + sin(lean) * round_about(turn);
        let radius = 1.5 * head_size(shape, i) * (0.92 + 0.16 * vary(roll + 9u));
        let centre = out * (0.5 + 0.34 * vary(roll + 17u));
        grow_pedicel(vec3f(0), centre);
        grow_puff(centre, out, radius, shape, i, roll);
    }
}

// Grows spike `version`, from 0 to 3: three fluffy ones of different lengths, and a thin
// one that is still in bud. Keep the counts in step with `organ_triangles`.
fn grow_wattle_spike(version: u32) {
    let open = version < 3u;
    let length = array<f32, 4>(0.96, 0.8, 0.64, 0.6)[version];
    let radius = select(0.045, 0.082, open);
    let start = 0.07;
    grow_pedicel(vec3f(0), vec3f(start + 0.5 * radius, 0, 0));
    grow_rod(start, length, select(1.0, 0.9, open) * radius, select(BUD, OPEN, open), version);
    if !open {
        return;
    }

    // Equal steps along the axis spread the threads evenly over the sides and both ends.
    let count = array<u32, 3>(180u, 90u, 36u)[p.organ_detail];
    for (var i = 0u; i < count; i++) {
        let x = mix(start, length, (f32(i) + 0.5) / f32(count));
        let middle = clamp(x, start + radius, length - radius);
        let lean = (x - middle) / radius;
        let out = vec3f(lean, 0, 0) + sqrt(max(0.0, 1.0 - lean * lean)) * round_about(GOLDEN * f32(i));
        grow_thread(spike_axis(middle, version), out, radius * spike_taper(middle), i, version);
    }
}

// The point at height `x` of a spike's axis, which curves gently upwards.
fn spike_axis(x: f32, version: u32) -> vec3f {
    return vec3f(x, (0.1 + 0.16 * vary(version + 2u)) * x * x, 0);
}

// Width of a spike at height `x`, as a fraction of its full width.
fn spike_taper(x: f32) -> f32 {
    return 1.0 - 0.38 * x * x;
}

// The solid part of a spike between heights `low` and `high` of its axis: a rod with
// pointed ends. `roll` is the number of the spike.
fn grow_rod(low: f32, high: f32, radius: f32, picture: u32, roll: u32) {
    let sides = array<u32, 3>(6u, 5u, 4u)[p.organ_detail];
    let bands = array<u32, 3>(3u, 2u, 1u)[p.organ_detail];
    let shoulder = 0.7 * radius;
    for (var row = 0u; row < bands + 2u; row++) {
        for (var side = 0u; side < sides; side++) {
            // Each face shows its own part of the picture, at one scale.
            let own = 50u * roll + 8u * row + side;
            let corner = vec2f(0.1 + 0.3 * vary(own), 0.1 + 0.1 * vary(own + 400u));
            var corners: array<Point, 4>;
            for (var i = 0u; i < 4u; i++) {
                let ring = row + i / 2u;
                let end = ring == 0u || ring == bands + 2u;
                let inner = mix(low + shoulder, high - shoulder, (f32(ring) - 1.0) / f32(bands));
                let x = select(inner, select(high, low, ring == 0u), end);
                let around = round_about(2.0 * PI * f32(side + i % 2u) / f32(sides));
                let place = spike_axis(x, roll) + select(radius * spike_taper(x), 0.0, end) * around;
                let normal = select(around, vec3f(select(1.0, -1.0, ring == 0u), 0, 0), end);
                let spot = corner + vec2f(0.34 * f32(i % 2u), 0.7 * f32(i / 2u));
                corners[i] = Point(organ_length() * place, normal, vec3f(1), cell(picture, spot), 2u);
            }
            if row > 0u {
                triangle(corners[0], corners[1], corners[3], PETAL, 0u);
            }
            if row <= bands {
                triangle(corners[0], corners[3], corners[2], PETAL, 0u);
            }
        }
    }
}

// The spot of the bud picture that colours stems.
fn stem_cell() -> vec2f {
    return cell(BUD, vec2f(0.5));
}

// Position in the leaf pictures of point `at` of `picture`, from 0 to 1 across it.
fn cell(picture: u32, at: vec2f) -> vec2f {
    return 0.5 * (vec2f(f32(picture % 2u), f32(picture / 2u)) + at);
}

fn grow_stem(version: u32) {
    let rows = select(4u, 2u, p.organ_detail == 2u);
    for (var row = 0u; row < rows; row++) {
        for (var side = 0u; side < STEM_SIDES; side++) {
            var corners: array<Point, 4>;
            for (var i = 0u; i < 4u; i++) {
                let t = f32(row + i / 2u) / f32(rows);
                let out = round_about(2.0 * PI * f32(side + i % 2u) / f32(STEM_SIDES));
                let place = stem_at(version, t) + mix(0.011, 0.005, t) * out;
                corners[i] = Point(organ_length() * place, out, STALK, stem_cell(), 2u);
            }
            triangle(corners[0], corners[1], corners[3], FLOWER_STALK, 0u);
            triangle(corners[0], corners[3], corners[2], FLOWER_STALK, 0u);
        }
    }
}

// The short stalk of one head, a flat strip.
fn grow_pedicel(foot: vec3f, tip: vec3f) {
    let along = unit(tip - foot);
    let side = 0.005 * unit(cross(along, vec3f(0.3, 0.2, 1)));
    let normal = unit(cross(side, along));
    let size = organ_length();
    let a = Point(size * (foot - side), normal, STALK, stem_cell(), 2u);
    let b = Point(size * (foot + side), normal, STALK, stem_cell(), 2u);
    let c = Point(size * (tip + side), normal, STALK, stem_cell(), 2u);
    let d = Point(size * (tip - side), normal, STALK, stem_cell(), 2u);
    triangle(a, b, c, FLOWER_STALK, 0u);
    triangle(a, c, d, FLOWER_STALK, 0u);
}

// The solid part of a head: a ball of 20 triangles, turned so that `axis` is one of its
// corners. `roll` varies which parts of the picture it shows.
fn grow_core(centre: vec3f, axis: vec3f, radius: f32, picture: u32, roll: u32) {
    let u = unit(cross(axis, select(vec3f(0, 1, 0), vec3f(0, 0, 1), abs(axis.y) > 0.7)));
    let v = cross(axis, u);
    for (var i = 0u; i < 5u; i++) {
        var upper: array<vec3f, 2>;
        var lower: array<vec3f, 2>;
        for (var j = 0u; j < 2u; j++) {
            let a = 0.4 * PI * f32(i + j);
            let b = a + 0.2 * PI;
            upper[j] = 0.4472 * axis + 0.8944 * (u * cos(a) + v * sin(a));
            lower[j] = -0.4472 * axis + 0.8944 * (u * cos(b) + v * sin(b));
        }
        let first = 20u * roll + 4u * i;
        core_face(centre, radius, axis, upper[0], upper[1], picture, first);
        core_face(centre, radius, upper[0], lower[0], upper[1], picture, first + 1u);
        core_face(centre, radius, upper[1], lower[0], lower[1], picture, first + 2u);
        core_face(centre, radius, -axis, lower[1], lower[0], picture, first + 3u);
    }
}

// One face of a head, between the points of a unit ball at `corners`. It shows its own
// part of the picture, laid flat, so that no part of the head looks stretched.
fn core_face(centre: vec3f, radius: f32, a: vec3f, b: vec3f, c: vec3f, picture: u32, roll: u32) {
    let corners = array<vec3f, 3>(a, b, c);
    let front = unit(a + b + c);
    let across = unit(b - a);
    let up = cross(front, across);
    let middle = vec2f(0.5) + 0.24 * (vec2f(vary(roll), vary(roll + 1000u)) - 0.5);
    var points: array<Point, 3>;
    for (var i = 0u; i < 3u; i++) {
        let out = corners[i];
        let spot = middle + 0.5 * vec2f(dot(out, across), dot(out, up));
        points[i] = Point(organ_length() * (centre + radius * out), out, vec3f(1), cell(picture, spot), 2u);
    }
    triangle(points[0], points[1], points[2], PETAL, 0u);
}

// Fine threads all over a head, which soften its outline.
fn grow_fuzz(centre: vec3f, radius: f32, count: u32, roll: u32) {
    for (var i = 0u; i < count; i++) {
        let height = 1.0 - 2.0 * (f32(i) + 0.5) / f32(count);
        let turn = GOLDEN * f32(i) + f32(roll);
        let out = vec3f(height, 0, 0) + sqrt(1.0 - height * height) * round_about(turn);
        grow_thread(centre, out, radius, i, roll);
    }
}

// Thread `i` of a head or spike: it points along `out` and ends about `radius` from
// `middle`.
fn grow_thread(middle: vec3f, out: vec3f, radius: f32, i: u32, roll: u32) {
    let size = organ_length();
    let level = unit(cross(out, select(vec3f(0, 1, 0), vec3f(0, 0, 1), abs(out.y) > 0.7)));
    let angle = PI * vary(i + roll);
    let side = 0.11 * radius * (level * cos(angle) + cross(out, level) * sin(angle));

    let spot = cell(OPEN, vec2f(0.2) + 0.6 * vec2f(vary(i + 7u), vary(i + 71u)));
    let foot = middle + 0.76 * radius * out;
    let tip = middle + (0.99 + 0.06 * vary(i + 31u)) * radius * out;
    triangle(
        Point(size * (foot - side), out, vec3f(0.95), spot, 2u),
        Point(size * (foot + side), out, vec3f(0.95), spot, 2u),
        Point(size * tip, out, vec3f(1.15), spot, 2u),
        PETAL, 0u,
    );
}
