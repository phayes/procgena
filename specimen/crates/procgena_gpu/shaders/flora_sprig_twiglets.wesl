// Twiglets: small twigs with leaves of their own, which grow along the shoots of trees
// with many small leaves. `src/flora/twiglets.rs` picks their style and counts them.
//
// A twiglet is laid out flat, as ProcThreeTree draws it on a card, and then given depth.
// In the flat layout a point has its distance from the main stem, from -0.42 to 0.42, and
// its height from 0 at the foot to 1 at the tip. Lengths are fractions of the twiglet's.

import package::flora_common::{p, PI, UP, unit, rng};
import package::flora_spray::{Blade, roll_about};
import package::flora_sprig_leaflets::plain_rows;
import package::flora_sprig_leaves::{has_fingers, has_leaflets, leaf_texel, unfold_leaf, unfold_plainly};
import package::flora_sprig_mesh::triangle;
import package::flora_sprig_seeds::{stream_seed, TWIGLETS};
import package::surface::Point;

// Values of `Style` in `src/flora/twiglets.rs`.
const HANGING = 1u;
const ALTERNATE = 2u;
const BRUSH = 3u;
const RANKS = 4u;
const WHORLS = 5u;
const NEEDLES = 6u;
const PLUME = 7u;

const HALF_WIDTH = 0.42;

// Value of `twig_detail` for leaves as fine as all others. Otherwise it is their number of
// rows. Keep in step with `src/flora/sprigs.rs`.
const FULL_LEAF = 0u;

// Part class of leaves and of the green stems that carry them.
const LEAF = 7u;

// The twiglet being built, the direction its upper side faces and the number of its leaf
// in the model. `seed` drives all its random choices.
var<private> twig: Blade;
var<private> upper: vec3f;
var<private> number: u32;
var<private> seed: u32;
// Leaves and stems added so far.
var<private> leaves: u32;
var<private> stems: u32;

fn chance() -> f32 {
    var state = seed;
    let value = rng(&state);
    seed = state;
    return value;
}
fn jitter() -> f32 {
    return chance() * 2.0 - 1.0;
}

// Adds a twiglet that starts at `blade.base`, points along `blade.dir` and is
// `blade.size` long. `leaf` numbers it within the model.
fn grow_twiglet(blade: Blade, leaf: u32) {
    twig = blade;
    upper = unit(cross(blade.side, blade.dir));
    if upper.y < 0.0 {
        upper = -upper;
    }
    number = leaf;
    seed = stream_seed(TWIGLETS, leaf) + blade.tile;
    leaves = 0u;
    stems = 0u;
    switch p.s.twig_style {
        case HANGING: { hanging(); }
        case BRUSH: { brush(); }
        case RANKS: { ranks(); }
        case WHORLS: { whorls(); }
        case NEEDLES: { needles(); }
        case PLUME: { plume(); }
        default: { alternate(); }
    }
    for (var i = 0u; i < stems; i++) {
        build_stem(plan_stems[i]);
    }
    for (var i = 0u; i < leaves; i++) {
        build_leaf(plan_leaves[i], i);
    }
}

// A stem or leaf of the flat layout: where it starts, how far it reaches, and how thick
// the stem is or how far the leaf may turn out of the plane of the twiglet.
struct Part {
    at: vec2f,
    reach: vec2f,
    extra: f32,
}

// The layout of the current twiglet. The styles only plan it. A single place then builds
// every leaf, which keeps the shader small. Keep the sizes in step with
// `src/flora/twiglets.rs`.
const MOST_LEAVES = 420u;
const MOST_STEMS = 40u;
var<workgroup> plan_leaves: array<Part, MOST_LEAVES>;
var<workgroup> plan_stems: array<Part, MOST_STEMS>;

// Where a point of the flat layout lies. The twiglet arches, and its sides bend down.
fn on_twig(at: vec2f) -> vec3f {
    let lift = 0.07 * sin(PI * at.y) - 0.35 * at.x * at.x;
    return twig.base + twig.size * (twig.dir * at.y + twig.side * at.x + upper * lift);
}

// Plans a straight stem from `at`, `reach` long. `thick` is its width compared with that
// of an ordinary side stem.
fn stem(at: vec2f, reach: vec2f, thick: f32) {
    if stems < min(p.s.twig_stems, MOST_STEMS) {
        plan_stems[stems] = Part(at, reach, thick);
        stems++;
    }
}

// Plans a leaf that starts at `at` and spans `reach`. `loose` is how far it may turn out
// of the plane of the twiglet.
fn leaf(at: vec2f, reach: vec2f, loose: f32) {
    if leaves < min(p.s.twig_leaves, MOST_LEAVES) && length(reach) > 0.001 {
        plan_leaves[leaves] = Part(at, reach, loose);
        leaves++;
    }
}

// Adds a stem that thins towards its end.
fn build_stem(plan: Part) {
    let foot = on_twig(plan.at);
    let head = on_twig(plan.at + plan.reach);
    if distance(foot, head) < 1e-5 {
        return;
    }
    let dir = unit(head - foot);
    let across = unit(cross(dir, select(UP, vec3f(0, 0, 1), abs(dir.y) > 0.9)));
    let other = cross(across, dir);
    let radius = max(0.018 * p.s.twig_leaf * plan.extra * twig.size, 0.0005);

    // Colour the stem like the central vein of a leaf, in shade.
    let uv = leaf_texel(twig.tile, 0.5, 0.0);
    let colour = twig.colour * 0.68;
    var rings: array<array<Point, 4>, 2>;
    for (var end = 0u; end < 2u; end++) {
        for (var i = 0u; i < 4u; i++) {
            let angle = 2.0 * PI * f32(i % 3u) / 3.0;
            let normal = across * cos(angle) + other * sin(angle);
            let place = select(foot, head, end == 1u) + normal * radius * (1.0 - 0.46 * f32(end));
            rings[end][i] = Point(place, normal, colour, uv, 2u);
        }
    }
    for (var i = 0u; i < 3u; i++) {
        triangle(rings[0][i], rings[0][i + 1u], rings[1][i + 1u], LEAF, number);
        triangle(rings[0][i], rings[1][i + 1u], rings[1][i], LEAF, number);
    }
}

// Adds the `i`th leaf.
fn build_leaf(plan: Part, i: u32) {
    let loose = plan.extra;
    let flat = unit(twig.dir * plan.reach.y + twig.side * plan.reach.x);
    let dir = unit(flat + upper * loose * (0.12 + 0.6 * jitter()));
    let side = roll_about(unit(cross(dir, upper)), dir, 1.3 * loose * jitter());

    // Use every picture that shows a leaf. Two of them show flowers on some plants.
    let pictures = select(4u, 2u, p.s.organ != 0u || p.organ_none != 0u);
    let colour = twig.colour * (0.84 + 0.36 * chance());
    let normal = unit(twig.normal + 0.35 * dir);
    let curl = 0.06 + 0.1 * jitter();
    let size = length(plan.reach) * twig.size;
    let blade = Blade(
        on_twig(plan.at), dir, side, size, p.s.twig_width, normal, curl, i % pictures, colour, false, false,
    );
    if p.s.twig_detail == FULL_LEAF || has_leaflets() || has_fingers() {
        plain_rows = p.s.twig_detail;
        unfold_leaf(blade, number);
    } else {
        unfold_plainly(blade, number, p.s.twig_detail);
    }
}

fn heading(angle: f32) -> vec2f {
    return vec2f(sin(angle), cos(angle));
}
// Angle of `reach` from the main stem.
fn angle_of(reach: vec2f) -> f32 {
    return atan2(reach.x, reach.y);
}

// Short side stems, left and right in turn. Each has a leaf at its tip and one or more
// pairs below it.
fn alternate() {
    let size = p.s.twig_leaf;
    let tip = 1.0 - size;
    let lean = 0.06 * jitter();
    stem(vec2f(0), vec2f(lean, tip), 1.0);
    leaf(vec2f(lean, tip), vec2f(-lean, size), 0.3);

    let slim = min(1.0, 0.3 / max(0.05, p.leaf_width));
    for (var j = 0u; j < p.s.twig_forks; j++) {
        let t = (f32(j) + 0.25 + 0.5 * chance()) / f32(p.s.twig_forks);
        let hand = select(-1.0, 1.0, j % 2u == 1u);
        let at = vec2f(lean, tip) * t;
        let room = (HALF_WIDTH - 0.86 * size) * (1.0 - 0.72 * t) * (0.72 + 0.28 * chance());
        let across = max(0.35 * size, room);
        let reach = vec2f(hand * across, min(tip - at.y, across * (0.55 + 0.5 * chance())));
        stem(at, reach, 1.0);

        let sites = max(1u, u32(round(length(reach) * (1.5 + 0.8 * slim) / size)));
        for (var k = 0u; k <= sites; k++) {
            let along = (f32(k) + 0.35) / (f32(sites) + 0.35);
            var turn = angle_of(reach);
            if k < sites {
                turn += select(-1.0, 1.0, k % 2u == 1u) * (0.75 + 0.35 * chance());
            }
            leaf(at + reach * along, size * (0.74 + 0.24 * chance()) * heading(turn), 0.55);
        }
    }
}

// Narrow leaves that stand clear of a main stem and three long side stems.
fn brush() {
    let size = p.s.twig_leaf;
    let tip = 1.0 - 0.9 * size;
    let lean = 0.06 * jitter();
    let first = select(-1.0, 1.0, chance() < 0.5);
    for (var i = 0u; i < 4u; i++) {
        var at = vec2f(0);
        var reach = vec2f(lean, tip);
        if i > 0u {
            let t = 0.06 + 0.2 * (f32(i - 1u) + 0.5 * chance());
            at = vec2f(lean, tip) * t;
            let hand = select(first, -first, i % 2u == 1u);
            reach.x = hand * (HALF_WIDTH - 0.62 * size) * (0.72 + 0.28 * chance());
            reach.y = min(tip - at.y, abs(reach.x) * (1.25 + 0.5 * chance()));
        }
        stem(at, reach, 1.1);

        let count = max(1u, u32(round(length(reach) / (0.21 * size))));
        for (var k = select(1u, 2u, i > 0u); k <= count; k++) {
            let t = f32(k) / f32(count);
            let hand = select(select(-1.0, 1.0, k % 2u == 1u), 0.0, k == count);
            let turn = angle_of(reach) + hand * (0.86 - 0.34 * t + 0.17 * jitter());
            leaf(at + reach * t, size * (0.74 + 0.26 * chance()) * heading(turn), 0.9);
        }
    }
}

// Two rows of leaves along a stem from `at` to `at + reach`, and one at its tip.
fn row(at: vec2f, reach: vec2f, start: f32) {
    let size = p.s.twig_leaf;
    let paired = p.s.twig_paired != 0u;
    let step = size * p.s.twig_gap * select(1.0, 1.7, paired);
    let sites = max(1u, u32(round(length(reach) * (1.0 - start) / step)));
    let way = angle_of(reach);
    for (var k = 0u; k < sites; k++) {
        let t = start + (1.0 - start) * (f32(k) + 0.35) / f32(sites);
        for (var i = 0u; i < select(1u, 2u, paired); i++) {
            let hand = select(-1.0, 1.0, (k + i) % 2u == 0u);
            let turn = way + hand * (p.s.twig_turn + 0.2 * jitter()) * (1.0 - 0.25 * t);
            let long = size * (0.78 + 0.22 * chance()) * (1.0 - 0.14 * t);
            leaf(at + reach * t, long * heading(turn), 0.25);
        }
    }
    leaf(at + reach, size * (0.82 + 0.16 * chance()) * heading(way + 0.12 * jitter()), 0.25);
}

// A flat spray: side stems with a row of leaves on either side.
fn ranks() {
    let size = p.s.twig_leaf;
    let tip = 1.0 - 0.9 * size;
    let lean = 0.05 * jitter();
    stem(vec2f(0), vec2f(lean, tip), 1.5);
    for (var i = 0u; i < p.s.twig_forks; i++) {
        let t = 0.03 + 0.86 * (f32(i) + 0.3 * chance()) / f32(p.s.twig_forks);
        let hand = select(1.0, -1.0, i % 2u == 1u);
        let at = vec2f(lean, tip) * t;
        let bend = p.s.twig_angle * (1.0 - 0.28 * t) + 0.09 * jitter();
        let wide = (HALF_WIDTH - 0.5 * size) * min(1.0, 0.72 + 1.6 * t) * pow(1.0 - pow(t, 1.7), 0.8);
        let long = max(0.5 * size, wide * (0.84 + 0.18 * chance()));
        let up = min(max(0.0, tip - at.y), long * (cos(bend) + 0.12));
        for (var k = 0u; k < 1u + p.s.twig_paired; k++) {
            let reach = vec2f(select(hand, -hand, k == 1u) * long * sin(bend) * 1.16, up);
            stem(at, reach, 1.0);
            row(at, reach, 0.12);
        }
    }
    row(vec2f(0), vec2f(lean, tip), 0.3);
}

// `count` leaves that fan out from one point around the direction `way`.
fn whorl(at: vec2f, way: f32, count: u32, size: f32) {
    for (var k = 0u; k < count; k++) {
        let t = 2.0 * f32(k) / f32(max(1u, count - 1u)) - 1.0;
        let long = size * (1.0 - 0.2 * abs(t)) * (0.88 + 0.2 * chance());
        leaf(at, long * heading(way + 1.25 * t + 0.16 * jitter()), 0.8);
    }
}
fn whorls() {
    let size = p.s.twig_leaf;
    let tip = 1.0 - 0.75 * size;
    let lean = 0.05 * jitter();
    stem(vec2f(0), vec2f(lean, tip), 1.5);
    for (var i = 0u; i < p.s.twig_forks; i++) {
        let t = 0.1 + 0.72 * (f32(i) + 0.4 * chance()) / f32(p.s.twig_forks);
        let hand = select(-1.0, 1.0, i % 2u == 1u);
        let at = vec2f(lean, tip) * t;
        let long = (HALF_WIDTH - 0.72 * size) * (1.0 - 0.45 * t) * (0.8 + 0.2 * chance());
        let reach = vec2f(hand * long, min(tip - at.y, long * (0.75 + 0.35 * chance())));
        stem(at, reach, 1.0);
        whorl(at + reach, 0.62 * hand, 5u, size);
        whorl(at + 0.5 * reach, 0.5 * hand, 2u, 0.82 * size);
    }
    whorl(vec2f(lean, tip), 0.0, 6u, size);
}

// Threes of needles or scales up a stem, longest halfway, and a tuft at its tip. The third
// of each stands on the upper side of the stem.
fn needles() {
    let top = p.s.twig_gap;
    let pairs = p.s.twig_forks;
    stem(vec2f(0), vec2f(0, top), 1.0);
    for (var i = 0u; i < pairs; i++) {
        let t = (f32(i) + 0.5) / f32(pairs);
        for (var k = 0u; k < 3u; k++) {
            let at = vec2f(0, mix(0.03, top, (f32(i) + 0.3 * f32(k) + 0.2 * chance()) / f32(pairs)));
            let long = p.s.twig_leaf * (0.66 + 0.34 * sin(PI * t)) * (1.0 + 0.2 * jitter());
            let hand = array<f32, 3>(-1.0, 1.0, 0.0)[k];
            leaf(at, long * heading(hand * (p.s.twig_turn + 0.12 * jitter())), select(0.35, 1.2, k == 2u));
        }
    }
    let rest = max(1.0 - top, 0.5 * p.s.twig_leaf);
    for (var k = 0u; k < 5u; k++) {
        leaf(vec2f(0, top), rest * (0.8 + 0.18 * chance()) * heading(0.3 * (f32(k) - 2.0)), 0.5);
    }
}

// Side stems all the way up, which leave the main one at an angle and sweep up towards the
// light, with a row of needles on either side of each.
fn plume() {
    plume_row(vec2f(0), vec2f(0, 0.5), vec2f(0, 1.0 - p.s.twig_leaf));
    for (var i = 1u; i <= p.s.twig_forks; i++) {
        let foot = vec2f(0, 0.02 + 0.93 / f32(p.s.twig_forks + 2u) * f32(i) + 0.02 * chance());
        let hand = select(-1.0, 1.0, i % 2u == 1u);
        let long = (0.4 - 0.021 * f32(i)) * (0.86 + 0.24 * chance());
        // Every stem ends below the tip of the plume.
        let up = min(long, 1.0 - p.s.twig_leaf - foot.y);
        let knee = vec2f(hand * 0.215 * long, 0.5 * up);
        plume_row(foot, foot + knee, foot + vec2f(hand * 0.12 * long + knee.x * 0.2, up));
    }
}

// A stem from `foot` to `end`, bent at `knee`, with its needles.
fn plume_row(foot: vec2f, knee: vec2f, end: vec2f) {
    stem(foot, knee - foot, 1.4);
    stem(knee, end - knee, 1.0);
    let size = p.s.twig_leaf;
    let lower = distance(foot, knee);
    let total = lower + distance(knee, end);
    let sites = u32(floor(total / (p.s.twig_gap * size)));
    for (var k = 0u; k < sites; k++) {
        let along = total * (f32(k) + 0.5) / f32(sites);
        let low = along < lower;
        let reach = select(end - knee, knee - foot, low);
        let at = select(knee, foot, low) + unit_flat(reach) * (along - select(lower, 0.0, low));
        for (var s = 0u; s < 2u; s++) {
            let hand = 2.0 * f32(s) - 1.0;
            let turn = angle_of(reach) + hand * (p.s.twig_turn + 0.15 * jitter());
            leaf(at, size * (0.7 + 0.3 * chance()) * heading(turn), 1.0);
        }
    }
    leaf(end, size * heading(angle_of(end - knee)), 0.3);
}
fn unit_flat(v: vec2f) -> vec2f {
    return v / max(length(v), 1e-6);
}

// Points along the leaves hung so far, four for each. They keep new ones clear of them.
const MOST_HUNG = 96u;
var<workgroup> hung: array<array<vec2f, 4>, MOST_HUNG>;

// A stem with a slight bend in the middle.
struct Bent {
    foot: vec2f,
    reach: vec2f,
    kink: f32,
}
fn on_bent(b: Bent, t: f32) -> vec2f {
    let knee = vec2f(b.reach.x * 0.52 + b.kink, 0.5 * b.reach.y);
    let rest = b.reach - knee;
    return b.foot + select(knee + rest * (2.0 * t - 1.0), knee * 2.0 * t, t < 0.5);
}
fn bent_stem(foot: vec2f, reach: vec2f) -> Bent {
    let line = Bent(foot, reach, 0.08 * jitter() * length(reach));
    let knee = on_bent(line, 0.5);
    stem(foot, knee - foot, 1.0);
    stem(knee, foot + reach - knee, 0.7);
    return line;
}

// Adult gum leaves that hang almost side by side, with sky between them. Each one takes
// the clearest of several directions.
fn hanging() {
    let size = p.s.twig_leaf;
    let top = 1.0 - 0.92 * size;
    let forks = min(p.s.twig_forks, 7u);
    var lines: array<Bent, 8>;
    lines[0] = bent_stem(vec2f(0), vec2f(0.08 * jitter(), top));
    var span = top;
    let first = select(-1.0, 1.0, chance() < 0.5);
    for (var i = 0u; i < forks; i++) {
        let t = 0.04 + 0.62 * (f32(i) + 0.7 * chance()) / f32(forks);
        let at = on_bent(lines[0], t);
        let hand = select(first, -first, i % 2u == 1u);
        let across = p.s.twig_angle * (HALF_WIDTH - 0.2 * size) * (0.62 + 0.32 * chance()) * (1.0 - 0.3 * t);
        let reach = vec2f(hand * across, min(top - at.y, across * (0.3 + 0.62 * chance())));
        lines[i + 1u] = bent_stem(at, reach);
        span += length(reach);
    }

    // Share the leaves out by the lengths of the stems, from the tip of each one down.
    let total = f32(p.s.twig_leaves - 2u * (p.s.twig_forks + 1u));
    for (var k = 0u; k <= forks; k++) {
        let line = lines[k];
        let count = max(2u, u32(round(total * length(line.reach) / span)));
        for (var i = 0u; i < count; i++) {
            var t = 1.0;
            var hand = 0.0;
            if i > 0u {
                t = 1.0 - 0.9 * (f32(i) - 0.25 + 0.5 * chance()) / f32(count);
                hand = select(-1.0, 1.0, i % 2u == 1u);
            }
            hang(on_bent(line, t), hand, select(0.0, 0.1 * sign(line.reach.x), k > 0u));
        }
    }
}

// Hangs one leaf from `at`, to the left or right of its stem as `hand` says.
fn hang(at: vec2f, hand: f32, drift: f32) {
    if leaves >= MOST_HUNG {
        return;
    }
    let half = 1.9 * max(0.1, p.leaf_width);
    var best = vec2f(0);
    var least = 3.4;
    for (var i = 0u; i < 9u; i++) {
        var angle = drift + 0.15 * jitter();
        if hand != 0.0 {
            angle = drift + hand * (0.62 * chance() - 0.06);
        }
        let long = p.s.twig_leaf * (0.74 + 0.27 * chance());
        let reach = long * heading(angle);
        if abs(at.x + reach.x) + 0.32 * long * half > HALF_WIDTH || at.y + reach.y > 0.995 {
            continue;
        }

        // Add up how closely it would crowd every leaf that already hangs there.
        var crowding = 0.0;
        for (var j = 0u; j < leaves; j++) {
            for (var a = 0u; a < 4u; a++) {
                let own = at + reach * (0.24 + 0.213 * f32(a));
                for (var b = 0u; b < 4u; b++) {
                    let near = max(0.0, 1.0 - distance(own, hung[j][b]) / (long * half));
                    crowding += near * near;
                }
            }
        }
        if crowding < least {
            least = crowding;
            best = reach;
        }
    }
    if all(best == vec2f(0)) {
        return;
    }
    for (var a = 0u; a < 4u; a++) {
        hung[leaves][a] = at + best * (0.24 + 0.213 * f32(a));
    }
    leaf(at, best, 0.6);
}
