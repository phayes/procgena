// Leafy shoots, tufts of fronds and bare twigs, modelled from triangles.
//
// A shoot starts at the origin and grows along +Y. It is about 1 unit tall. Its settings
// say how its twigs fork, and what its leaves look like and where they grow. They come from
// `src/shoots.rs`, and start at row `FORM` of the controls.

import nibe_gpu::hash::float::hash_to_unit_f32;
import package::noise::derive;
import package::planning::controls;
import package::surface::{UP, PI, TAU};
import package::body::axis::{X, Z, perpendicular, safe};
import package::body::bracket::{bracket_point, bracket_triangles, BRACKET_POINTS, BRACKET_TRIANGLES};

struct SproutPoint {
    position: vec3f,
    normal: vec3f,
    tangent: vec4f,
    colour: vec3f,
}

// Triangles that point `local` starts, up to two of them.
struct SproutTriangles {
    count: u32,
    // Index of the first one in the shoot.
    first: u32,
    // Corners, counted from the shoot's first point.
    corners: array<vec3u, 2>,
}

// Rows of the controls that describe the shoot. Keep in step with `Form::words` in
// `src/shoots.rs`.
const FORM = 29u;
const TWIGS_ROW = FORM;
const FORKS_ROW = FORM + 1u;
const PLACES_ROW = FORM + 2u;
const LEAF_ROW = FORM + 3u;
const BLADE_ROW = FORM + 4u;
const DARK_ROW = FORM + 5u;
const PALE_ROW = FORM + 6u;
const BARK_ROW = FORM + 7u;
const FRUIT_ROW = FORM + 8u;
const OUTLINE_ROW = FORM + 9u;

// How the twigs grow, in `habit()`.
const TUFT = 1u;
const BRACKET = 2u;

// Rings of points along each twig, and sides around it.
const RINGS = 4u;
const SIDES = 3u;
const STEM_POINTS = RINGS * (SIDES + 1u);
const STEM_TRIANGLES = 2u * (RINGS - 1u) * SIDES;

fn twigs() -> u32 { return u32(controls[TWIGS_ROW].x); }
fn leaves() -> u32 { return u32(controls[TWIGS_ROW].y); }
// Points along one half of a leaf's edge.
fn half_rim() -> u32 { return u32(controls[TWIGS_ROW].z); }
fn habit() -> u32 { return u32(controls[TWIGS_ROW].w); }

// Whether leaves have a stalk: a flat strip of four points and two triangles.
fn stalked() -> u32 { return u32(controls[LEAF_ROW].z > 0.0); }

fn rim() -> u32 { return 2u * half_rim() - 1u; }
fn leaf_points() -> u32 { return 1u + rim() + 4u * stalked(); }
fn leaf_triangles() -> u32 { return rim() - 1u + 2u * stalked(); }
fn twig_points() -> u32 { return STEM_POINTS + leaves() * leaf_points(); }
fn twig_triangles() -> u32 { return STEM_TRIANGLES + leaves() * leaf_triangles(); }

// Points and triangles of the whole shoot.
fn sprout_size() -> vec2u {
    if habit() == BRACKET {
        return twigs() * vec2u(BRACKET_POINTS, BRACKET_TRIANGLES);
    }
    return twigs() * vec2u(twig_points(), twig_triangles());
}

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

fn way(twig: Twig, t: f32) -> vec3f {
    return normalize(along(twig, t + 0.02) - along(twig, t - 0.02));
}

// The twig that forks from `parent` as number `order` of `count`.
fn fork(parent: Twig, seed: u32, order: u32, count: u32, first_turn: f32) -> Twig {
    let f = controls[FORKS_ROW];
    // Opposite twigs share a height, and each pair is turned from the last.
    let pair = f32(order / 2u) / max(1.0, ceil(0.5 * f32(count)) - 1.0);
    let turn = first_turn + PI * f32(order % 2u) + controls[PLACES_ROW].w * f32(order / 2u)
        + 0.35 * vary(seed, 0u);
    let angle = f.x * (1.0 + 0.2 * vary(seed, 1u));
    let t = mix(f.w, 0.88, pair) + 0.04 * vary(seed, 3u);
    let dir = way(parent, t);
    let across = normalize(cross(dir, select(X, Z, abs(dir.x) > 0.7)));
    let out = across * cos(turn) + cross(dir, across) * sin(turn);
    let reach = distance(parent.base, parent.tip) * f.y * (1.0 - 0.45 * pair)
        * (1.0 + 0.18 * vary(seed, 2u));
    let base = along(parent, t);
    let tip = base + reach * normalize(dir * cos(angle) + out * sin(angle));
    return Twig(base, tip, 0.06 * reach * UP, 0.62 * parent.radius);
}

// A stem of a tuft. Those in the middle stand up, and the others lean out and arch over.
fn frond(seed: u32, i: u32) -> Twig {
    let f = controls[FORKS_ROW];
    let share = sqrt((f32(i) + 0.5) / f32(twigs()));
    let turn = 2.39996 * f32(i) + 0.4 * vary(seed, 0u);
    let lean = f.x * share * (1.0 + 0.2 * vary(seed, 1u));
    let reach = f.z * (1.0 + 0.16 * vary(seed, 2u)) * (1.0 - 0.15 * share);
    let out = vec3f(cos(turn), 0, sin(turn));
    let tip = reach * (out * sin(lean) + UP * cos(lean));
    return Twig(vec3f(0), tip, f.w * reach * (UP * sin(lean) - out * cos(lean)),
        controls[LEAF_ROW].w);
}

fn twig_of(seed: u32, i: u32) -> Twig {
    let f = controls[FORKS_ROW];
    if habit() == TUFT {
        return frond(derive(seed, 16u + i), i);
    }
    let lean = 0.07 * vec3f(vary(seed, 0u), 0.0, vary(seed, 1u));
    let bow = 0.04 * vec3f(vary(seed, 2u), 0.0, vary(seed, 3u));
    let main = Twig(vec3f(0), f.z * UP + lean, bow, controls[LEAF_ROW].w);
    if i == 0u {
        return main;
    }

    // The first twigs fork from the main one, and the others from those.
    let turn = TAU * hash_to_unit_f32(derive(seed, 4u));
    let first = u32(controls[PLACES_ROW].z);
    let order = (i - 1u) % first;
    let side = fork(main, derive(seed, 16u + order), order, first, turn);
    let round = (i - 1u) / first;
    if round == 0u {
        return side;
    }
    let rounds = max(1u, (twigs() - 1u - first + first - 1u) / first);
    return fork(side, derive(seed, 16u + i), round - 1u, rounds, 0.5 * PI);
}

// Point `side` around ring `ring` of a twig.
fn stem_point(twig: Twig, ring: u32, side: u32) -> SproutPoint {
    let t = f32(ring) / f32(RINGS - 1u);
    let f = f32(side) / f32(SIDES);
    let dir = way(twig, t);
    let across = normalize(cross(dir, select(Z, X, abs(dir.x) < 0.9)));
    let normal = across * cos(TAU * f) + cross(dir, across) * sin(TAU * f);
    let place = along(twig, t) + normal * twig.radius * (1.0 - 0.7 * t);
    return SproutPoint(place, normal, vec4f(cross(dir, normal), 1.0), controls[BARK_ROW].xyz);
}

// Point `i` along the right half of a leaf's edge, from beside the stalk to the tip.
fn outline(i: u32) -> vec2f {
    let row = controls[OUTLINE_ROW + i / 2u];
    return select(row.xy, row.zw, i % 2u == 1u);
}

// Point `i` of leaf `leaf` on a twig: its foot, its rim, then its stalk.
fn leaf_point(seed: u32, twig: Twig, leaf: u32, i: u32) -> SproutPoint {
    let places = controls[PLACES_ROW];
    let blade = controls[BLADE_ROW];
    // An odd number of leaves puts the last one at the tip.
    let count = leaves();
    let last = count % 2u == 1u && leaf + 1u == count;
    let pairs = max(1.0, f32(count / 2u));
    let pair = f32(leaf / 2u);
    let hand = f32(leaf % 2u) * 2.0 - 1.0;
    let stagger = 0.25 * hand * places.y;
    let up = saturate((pair + 0.5 + stagger + 0.2 * places.y * vary(seed, 0u)) / pairs);
    let t = select(mix(places.x, 1.0, up), 1.0, last);
    let base = along(twig, t);
    let dir = way(twig, min(t, 0.98));

    // Leaves grow to both sides of the twig, and each pair is turned from the last.
    var flank = safe(cross(dir, UP + 0.01 * X), X);
    flank = normalize(flank + 1e-3 * X);
    let turn = blade.w * pair;
    flank = flank * cos(turn) + cross(dir, flank) * sin(turn);
    let forward = blade.x * (1.0 + 0.35 * places.y * vary(seed, 2u));
    let sideways = select(hand, 0.25 * places.y * vary(seed, 1u), last);
    let aim = normalize(flank * sideways + dir * select(forward, 1.0, last) - UP * 0.12 * places.y);

    // The upper side faces the light.
    let level = perpendicular(UP, aim);
    let roll = 0.45 * places.y * vary(seed, 3u);
    let face = level * cos(roll) + cross(aim, level) * sin(roll);
    let side = cross(aim, face);

    // Leaves of a frond are longest below its middle.
    let slender = 1.0 - blade.z * pow(abs(2.0 * up - 0.7) / 1.3, 1.6);
    let shape = controls[LEAF_ROW];
    let fruit = hash_to_unit_f32(derive(seed, 6u)) < controls[FRUIT_ROW].w && !last;
    var size = shape.x * (1.0 + 0.28 * places.y * vary(seed, 4u)) * select(slender, 1.0 - blade.z, last);
    if fruit { size *= 0.6; }
    let join = base + aim * shape.z * (1.0 + 0.4 * places.y * vary(seed, 5u));
    let tangent = vec4f(side, 1.0);

    // Every leaf mixes the two colours in its own way, and is paler along its middle.
    let hue = 0.5 + 0.75 * vary(seed, 7u);
    var colour = max(mix(controls[DARK_ROW].xyz, controls[PALE_ROW].xyz, hue), 0.5 * controls[DARK_ROW].xyz);
    if fruit { colour = controls[FRUIT_ROW].xyz * (1.0 + 0.2 * vary(seed, 7u)); }
    let vein = mix(colour, controls[PALE_ROW].xyz, 0.35);

    // The stalk is a thin strip.
    if i > rim() {
        let corner = i - rim() - 1u;
        let end = select(base, join, corner > 1u);
        let width = 0.3 * twig.radius * (f32(corner % 2u) * 2.0 - 1.0);
        return SproutPoint(end + side * width, face, tangent, mix(controls[BARK_ROW].xyz, colour, 0.5));
    }

    // The rim runs from the right of the stalk over the tip to its left. The halves fold up
    // along the middle, and the whole leaf droops.
    var edge = vec2f(0);
    if i > 0u {
        let k = i - 1u;
        let h = half_rim();
        edge = outline(min(k, rim() - 1u - k));
        edge.x *= select(1.0, -1.0, k >= h);
        if fruit { edge = 0.5 * vec2f(sin(PI * f32(k) / f32(rim() - 1u)) * select(1.0, -1.0, k >= h), 1.0 - cos(PI * f32(min(k, rim() - 1u - k)) / f32(h - 1u))); }
    }
    let wide = edge.x * select(shape.y, 1.0, fruit);
    let droop = select(blade.y, 0.9, fruit);
    let fold = select(0.28, 0.0, fruit);
    let lift = fold * abs(wide) - droop * edge.y * edge.y;
    let place = join + size * (side * wide + aim * edge.y + face * lift);
    let bent = normalize(face + 2.0 * droop * edge.y * aim - sign(wide) * fold * side);
    let normal = normalize(mix(bent, UP, 0.35));
    let middle = i == 0u || i == half_rim();
    return SproutPoint(place, normal, tangent, select(colour, vein, middle));
}

// Point `local` of the shoot grown from `seed`.
fn sprout_point(seed: u32, local: u32) -> SproutPoint {
    if habit() == BRACKET {
        let b = bracket_point(seed, local);
        // The rings alternate between the two colours, inside a pale edge.
        var colour = mix(controls[DARK_ROW].xyz, controls[PALE_ROW].xyz, b.band);
        colour = mix(colour, controls[BARK_ROW].xyz, b.pale);
        return SproutPoint(b.position, b.normal, vec4f(safe(cross(b.normal, Z), X), 1.0), colour);
    }
    let i = local / twig_points();
    let twig = twig_of(seed, i);
    let k = local % twig_points();
    if k < STEM_POINTS {
        return stem_point(twig, k / (SIDES + 1u), k % (SIDES + 1u));
    }
    let at = k - STEM_POINTS;
    let leaf = at / leaf_points();
    return leaf_point(derive(seed, 64u + i * leaves() + leaf), twig, leaf, at % leaf_points());
}

// Together, the triangles of all points cover the shoot once.
fn sprout_triangles(local: u32) -> SproutTriangles {
    var none: SproutTriangles;
    if habit() == BRACKET {
        let b = bracket_triangles(local);
        return SproutTriangles(b.count, b.first, b.corners);
    }
    let twig = local / twig_points();
    let k = local % twig_points();
    let first = twig * twig_triangles();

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

    // The rim is a fan around the foot of the leaf, and the stalk is two triangles.
    let at = k - STEM_POINTS;
    let i = at % leaf_points();
    let start = first + STEM_TRIANGLES + at / leaf_points() * leaf_triangles();
    if i > 0u && i < rim() {
        return SproutTriangles(1u, start + i - 1u, array(vec3u(local - i, local, local + 1u), vec3u(0)));
    }
    if i == rim() + 1u {
        return SproutTriangles(2u, start + rim() - 1u, array(
            vec3u(local, local + 1u, local + 3u), vec3u(local, local + 3u, local + 2u),
        ));
    }
    return none;
}
