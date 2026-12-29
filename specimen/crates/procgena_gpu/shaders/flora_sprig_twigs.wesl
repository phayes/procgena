// A forked twig with opposite leaves. It takes the place of a card that shows a
// picture of a whole branch.
//
// The twig starts at the origin and points along +X, with +Y up.

import package::flora_common::{p, PI, UP, unit, rng, signed};
import package::flora_spray::{Blade, card_length, roll_about};
import package::flora_sprig_leaves::unfold_leaf;
import package::flora_sprig_mesh::{piece, triangle, SHOOT};
import package::surface::Point;

// Side twigs, in opposite pairs, and pairs of leaves on every twig. Each twig ends in
// one more leaf. Keep in step with `src/flora/sprigs.rs`.
const SIDE_TWIGS = 6u;
const LEAF_PAIRS = 4u;
const LEAVES_PER_TWIG = 2u * LEAF_PAIRS + 1u;
// Leaves on the whole spray, numbered from zero.
const SPRAY_LEAVES = (1u + SIDE_TWIGS) * LEAVES_PER_TWIG;
// Pieces of each twig: its stem, then its leaves.
const PIECES_PER_TWIG = 1u + LEAVES_PER_TWIG;
// Sections of the main stem and of the other twigs.
const STEM_ROWS = 4u;
const TWIG_ROWS = 2u;
const SIDES = 3u;

// Length of a leaf with its stalk, as a fraction of the whole spray.
const LEAF_LENGTH = 0.19;

// A curved stem: from `a` to `b`, arching upwards by `rise` in the middle.
struct Stem {
    a: vec3f,
    b: vec3f,
    rise: f32,
    radius: f32,
}

fn on_stem(s: Stem, t: f32) -> vec3f {
    return mix(s.a, s.b, t) + UP * (s.rise * sin(PI * t));
}

fn stem_point(s: Stem, t: f32, side: u32) -> Point {
    let f = f32(side) / f32(SIDES);
    let dir = unit(on_stem(s, t + 0.02) - on_stem(s, t - 0.02));
    let across = unit(cross(dir, select(UP, vec3f(0, 0, 1), abs(dir.y) > 0.9)));
    let normal = across * cos(2.0 * PI * f) + cross(across, dir) * sin(2.0 * PI * f);
    let colour = 1.0 + (p.young - 1.0) * p.twig_smooth * 0.38;
    let along = t * distance(s.a, s.b) / min(1.14 * p.bark_scale, 0.15);
    return Point(on_stem(s, t) + normal * s.radius * (1.0 - 0.6 * t), normal, colour, vec2f(f, along), 1u);
}

fn grow_stem(s: Stem, rows: u32) {
    for (var row = 0u; row < rows; row++) {
        let low = f32(row) / f32(rows);
        let high = f32(row + 1u) / f32(rows);
        for (var side = 0u; side < SIDES; side++) {
            let a = stem_point(s, low, side);
            let b = stem_point(s, low, side + 1u);
            let c = stem_point(s, high, side + 1u);
            let d = stem_point(s, high, side);
            triangle(a, b, c, SHOOT, 0u);
            triangle(a, c, d, SHOOT, 0u);
        }
    }
}

// Lays out pairs of leaves on both sides of the stem from height `start` up, and one at its tip.
// `number` counts the twigs of the spray. Sets `found` if the current piece is one of the leaves.
fn place_leaves(s: Stem, start: f32, number: u32, state: ptr<function, u32>, found: ptr<function, Blade>) {
    let dir = unit(s.b - s.a);
    let flank = unit(cross(dir, UP));
    for (var i = 0u; i <= 2u * LEAF_PAIRS; i++) {
        let last = i == 2u * LEAF_PAIRS;
        let t = select(start + (1.0 - start) * (f32(i / 2u) + 0.3 * rng(state)) / f32(LEAF_PAIRS), 1.0, last);
        let hand = f32(i % 2u) * 2.0 - 1.0;

        // Every other pair is turned towards the light above the stem.
        let climb = select(-0.1, 0.3, i / 2u % 2u == 1u) + 0.3 * signed(state);
        var aim = flank * hand + dir * (0.55 + 0.3 * signed(state)) + UP * climb;
        if last {
            aim = dir + flank * 0.25 * signed(state);
        }
        aim = unit(aim - UP * p.droop);
        let side = roll_about(unit(cross(aim, UP)), aim, 0.6 * signed(state));

        let shade = 0.945 + 0.22 * signed(state);
        let size = LEAF_LENGTH * card_length() * (1.0 + 0.28 * signed(state)) * select(1.0, 1.15, last);
        let curl = 0.12 * signed(state) + 0.085;
        let normal = unit(UP * 0.8 + aim * 0.3);
        let leaf = number * LEAVES_PER_TWIG + i;
        if piece == number * PIECES_PER_TWIG + 1u + i {
            *found = Blade(
                on_stem(s, t), aim, side, size, p.leaf_width, normal, curl, leaf % 4u, vec3f(shade), false, false,
            );
        }
    }
}

// Adds the current piece of version `id` of the spray. Every piece draws the same random
// numbers in the same order.
fn grow_spray(id: u32) {
    var state = 0x2f6e2b1u * (id + 1u);
    let length = card_length();
    let main = Stem(vec3f(0), length * vec3f(0.72, 0, 0.07 * signed(&state)), 0.02 * length, 0.008 * length);
    // The stem or leaf that this piece is.
    let own = piece / PIECES_PER_TWIG;
    var stem = main;
    var blade: Blade;

    place_leaves(main, 0.42, 0u, &state, &blade);
    for (var i = 0u; i < SIDE_TWIGS; i++) {
        // The lowest twigs are the longest, which makes the spray widest below its middle.
        let pair = f32(i / 2u);
        let hand = f32(i % 2u) * 2.0 - 1.0;
        let t = 0.3 + 0.24 * pair + 0.08 * signed(&state);
        let angle = 0.85 + 0.2 * signed(&state);
        let reach = length * (0.5 - 0.09 * pair) * (1.0 + 0.15 * signed(&state));
        let way = unit(vec3f(cos(angle), 0.16 * signed(&state), hand * sin(angle)));
        let base = on_stem(main, t);
        let twig = Stem(base, base + reach * way, 0.03 * reach,0.0045 * length);
        if own == i + 1u {
            stem = twig;
        }
        place_leaves(twig, 0.28, i + 1u, &state, &blade);
    }

    // Build it after the loops, not in them. The invocations of a workgroup run in step, so
    // they would build their pieces one after another in there.
    if own > SIDE_TWIGS {
        return;
    }
    let part = piece % PIECES_PER_TWIG;
    if part == 0u {
        grow_stem(stem, select(TWIG_ROWS, STEM_ROWS, own == 0u));
    } else {
        unfold_leaf(blade, own * LEAVES_PER_TWIG + part - 1u);
    }
}
