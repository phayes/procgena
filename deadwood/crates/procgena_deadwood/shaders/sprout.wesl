// A young maple shoot: a forked twig with lobed leaves, modelled from triangles.
//
// The shoot starts at the origin and grows along +Y. It is about 1 unit tall and 0.8
// across. Its colours come from the maple leaf picture: each leaf shows one of the
// leaves painted there, and the twigs show its bark.

import nibe_gpu::hash::float::hash_to_unit_f32;
import package::noise::derive;
import package::surface::{UP, PI, TAU};
import package::body::axis::{X, Z};

struct SproutPoint {
    position: vec3f,
    normal: vec3f,
    tangent: vec4f,
    uv: vec2f,
}

// The main twig and the ones that fork from it.
const TWIGS = 5u;
// Rings of points along each twig, and sides around it.
const RINGS = 3u;
const SIDES = 3u;
const STEM_POINTS = RINGS * (SIDES + 1u);
const STEM_TRIANGLES = 2u * (RINGS - 1u) * SIDES;

// Two pairs of leaves on each twig, and one at its tip.
const LEAVES = 5u;
// A leaf has a centre, a rim around it and a flat stalk.
const RIM = 15u;
const LEAF_POINTS = 1u + RIM + 4u;
const LEAF_TRIANGLES = RIM - 1u + 2u;

const TWIG_POINTS = STEM_POINTS + LEAVES * LEAF_POINTS;
const TWIG_TRIANGLES = STEM_TRIANGLES + LEAVES * LEAF_TRIANGLES;

// Points and triangles of the whole shoot. Keep in step with `src/gpu/request.rs`.
const SPROUT_POINTS = TWIGS * TWIG_POINTS;
const SPROUT_TRIANGLES = TWIGS * TWIG_TRIANGLES;

// Length of a leaf from the top of its stalk to its tip.
const LEAF_LENGTH = 0.2;
const STALK_LENGTH = 0.07;

// The right half of a leaf's rim, from beside the stalk to the tip. The stalk joins at
// the origin and the tip is at (0, 1).
const RIM_HALF = array<vec2f, 8>(
    vec2f(0.08, -0.12), vec2f(0.46, -0.07), vec2f(0.34, 0.12), vec2f(0.70, 0.42),
    vec2f(0.44, 0.48), vec2f(0.20, 0.42), vec2f(0.21, 0.70), vec2f(0.0, 1.0),
);

// Leaves in the picture: where the stalk joins each, and the way to its tip, in
// fractions of the picture from the foot of the painted branch. The modelled leaves stay
// inside them.
const PAINTED = array<vec4f, 3>(
    vec4f(0.4121, 0.5674, 0.0049, 0.0342),
    vec4f(0.3633, 0.3213, -0.0171, 0.0244),
    vec4f(0.4199, 0.2949, 0.0068, 0.0322),
);
// A strip of bark in the picture: its middle at both ends, and half its width.
const BARK = vec4f(0.4648, 0.1357, 0.4624, 0.1113);
const BARK_WIDTH = 0.0029;

// Random number from -1 to 1. Each `n` gives another one.
fn vary(seed: u32, n: u32) -> f32 {
    return 2.0 * hash_to_unit_f32(derive(seed, n)) - 1.0;
}

struct Twig {
    base: vec3f,
    tip: vec3f,
    // How far the middle bends sideways.
    bow: vec3f,
    radius: f32,
}

fn along(twig: Twig, t: f32) -> vec3f {
    return mix(twig.base, twig.tip, t) + twig.bow * sin(PI * t);
}

fn twig_of(seed: u32, i: u32) -> Twig {
    let lean = 0.07 * vec3f(vary(seed, 0u), 0.0, vary(seed, 1u));
    let bow = 0.03 * vec3f(vary(seed, 2u), 0.0, vary(seed, 3u));
    let main = Twig(vec3f(0), vec3f(0, 0.78, 0) + lean, bow, 0.011);
    if i == 0u {
        return main;
    }

    // Side twigs fork in opposite pairs, each pair at right angles to the last.
    let own = derive(seed, 16u + i);
    let pair = f32((i - 1u) / 2u);
    let turn = TAU * hash_to_unit_f32(derive(seed, 4u))
        + 0.5 * PI * pair + PI * f32(i % 2u) + 0.35 * vary(own, 0u);
    let angle = 0.8 + 0.18 * vary(own, 1u);
    let way = vec3f(sin(angle) * cos(turn), cos(angle), sin(angle) * sin(turn));
    let reach = (0.46 - 0.12 * pair) * (1.0 + 0.18 * vary(own, 2u));
    let base = along(main, 0.3 + 0.27 * pair + 0.05 * vary(own, 3u));
    return Twig(base, base + reach * way, 0.05 * reach * UP, 0.006);
}

// Point `side` around ring `ring` of a twig.
fn stem_point(twig: Twig, ring: u32, side: u32) -> SproutPoint {
    let t = f32(ring) / f32(RINGS - 1u);
    let f = f32(side) / f32(SIDES);
    let dir = normalize(along(twig, t + 0.02) - along(twig, t - 0.02));
    let across = normalize(cross(dir, select(Z, X, abs(dir.x) < 0.9)));
    let normal = across * cos(TAU * f) + cross(dir, across) * sin(TAU * f);
    let place = along(twig, t) + normal * twig.radius * (1.0 - 0.7 * t);

    // The bark strip runs up the twig, and half of it wraps around each way.
    let uv = mix(BARK.zw, BARK.xy, t) + vec2f(BARK_WIDTH * (1.0 - 4.0 * abs(f - 0.5)), 0.0);
    return SproutPoint(place, normal, vec4f(cross(dir, normal), 1.0), uv);
}

// Point `i` of leaf `leaf` on a twig: its centre, its rim, then its stalk.
fn leaf_point(seed: u32, twig: Twig, leaf: u32, i: u32) -> SproutPoint {
    let last = leaf == LEAVES - 1u;
    let t = select(0.52 + 0.28 * f32(leaf / 2u) + 0.05 * vary(seed, 0u), 1.0, last);
    let base = along(twig, t);
    let dir = normalize(twig.tip - twig.base);

    // Pairs of leaves grow to both sides of the twig, and every other pair is turned
    // by a right angle.
    var flank = normalize(cross(dir, select(X, Z, abs(dir.x) > 0.7)));
    if leaf / 2u == 1u {
        flank = cross(dir, flank);
    }
    let hand = f32(leaf % 2u) * 2.0 - 1.0;
    let sideways = select(hand, 0.8 * sign(vary(seed, 1u)), last);
    let aim = normalize(flank * sideways + dir * (0.6 + 0.25 * vary(seed, 2u)) - UP * 0.15);

    // The upper side faces the light.
    let level = normalize(UP - aim * dot(UP, aim) + 1e-4 * flank);
    let roll = 0.45 * vary(seed, 3u);
    let face = level * cos(roll) + cross(aim, level) * sin(roll);
    let side = cross(aim, face);

    let size = LEAF_LENGTH * (1.0 + 0.28 * vary(seed, 4u));
    let join = base + aim * STALK_LENGTH * (1.0 + 0.4 * vary(seed, 5u));
    let paint = PAINTED[derive(seed, 6u) % 3u];
    let right = vec2f(paint.w, -paint.z);
    let tangent = vec4f(normalize(aim * paint.z + side * paint.w), 1.0);

    // The stalk is a thin strip.
    if i > RIM {
        let corner = i - RIM - 1u;
        let end = select(base, join, corner > 1u);
        let width = 0.004 * (f32(corner % 2u) * 2.0 - 1.0);
        return SproutPoint(end + side * width, face, tangent, paint.xy + 0.1 * paint.zw);
    }

    // The rim runs from the right of the stalk over the tip to its left, and droops.
    var rim = vec2f(0);
    if i > 0u {
        let k = i - 1u;
        rim = RIM_HALF[min(k, RIM - 1u - k)];
        rim.x *= select(1.0, -1.0, k > 7u);
    }
    let droop = 0.24;
    let place = join + size * (side * rim.x + aim * rim.y - face * droop * dot(rim, rim));
    let bent = normalize(face + 2.0 * droop * (side * rim.x + aim * rim.y));
    let normal = normalize(mix(bent, UP, 0.35));
    return SproutPoint(place, normal, tangent, paint.xy + rim.x * right + rim.y * paint.zw);
}

// Point `local` of the shoot grown from `seed`.
fn sprout_point(seed: u32, local: u32) -> SproutPoint {
    let i = local / TWIG_POINTS;
    let twig = twig_of(seed, i);
    let k = local % TWIG_POINTS;
    if k < STEM_POINTS {
        return stem_point(twig, k / (SIDES + 1u), k % (SIDES + 1u));
    }
    let at = k - STEM_POINTS;
    let leaf = at / LEAF_POINTS;
    return leaf_point(derive(seed, 32u + i * LEAVES + leaf), twig, leaf, at % LEAF_POINTS);
}

// Triangles that point `local` starts, up to two of them.
struct SproutTriangles {
    count: u32,
    // Index of the first one in the shoot.
    first: u32,
    // Corners, counted from the shoot's first point.
    corners: array<vec3u, 2>,
}

// Together, the triangles of all points cover the shoot once.
fn sprout_triangles(local: u32) -> SproutTriangles {
    let twig = local / TWIG_POINTS;
    let k = local % TWIG_POINTS;
    let first = twig * TWIG_TRIANGLES;
    var none: SproutTriangles;

    // Two triangles join each side of a ring to the next ring.
    if k < STEM_POINTS {
        let ring = k / (SIDES + 1u);
        let side = k % (SIDES + 1u);
        if ring == RINGS - 1u || side == SIDES {
            return none;
        }
        let above = local + SIDES + 1u;
        return SproutTriangles(2u, first + 2u * (ring * SIDES + side), array(
            vec3u(local, local + 1u, above + 1u), vec3u(local, above + 1u, above),
        ));
    }

    // The rim is a fan around the leaf's centre, and the stalk is two triangles.
    let at = k - STEM_POINTS;
    let i = at % LEAF_POINTS;
    let start = first + STEM_TRIANGLES + at / LEAF_POINTS * LEAF_TRIANGLES;
    if i > 0u && i < RIM {
        return SproutTriangles(1u, start + i - 1u, array(vec3u(local - i, local, local + 1u), vec3u(0)));
    }
    if i == RIM + 1u {
        return SproutTriangles(2u, start + RIM - 1u, array(
            vec3u(local, local + 1u, local + 3u), vec3u(local, local + 3u, local + 2u),
        ));
    }
    return none;
}
