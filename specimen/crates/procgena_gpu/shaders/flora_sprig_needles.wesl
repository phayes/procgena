// A conifer sprig: one small branch with its needles, built from the same 3D
// strokes as the branch's picture.
//
// The branch starts at the origin and points along +X, with +Y up.

import package::flora_paint_common::p as paint;
import package::flora_common::{p, PI, UP, unit};
import package::flora_branchlet::{FAN, THREE};
import package::flora_shoot::{Stroke, CAPACITY, STEM_LIGHT};
import package::flora_spray::organ_tile;
import package::flora_sprig_mesh::{begin_model, finish_model, kinds, triangle, vertex_capacity, NEEDLES, SHOOT};
import package::surface::Point;

@group(0) @binding(11) var<storage, read> strokes: array<Stroke>;
// The first number for each branch is six times how many strokes it has.
@group(0) @binding(12) var<storage, read> stroke_counts: array<vec4u>;
// How far the picture was shrunk to fit the branch, across and along it.
@group(0) @binding(13) var<storage, read> stroke_fit: array<vec2f>;

const STEM_SIDES = 3u;
const STEM_TRIANGLES = 2u * STEM_SIDES;

// Width of a needle's foot compared with its painted stroke. A triangle covers half
// as much as a stroke of the same width.
const NEEDLE_FOOT = 1.8;

// How many times their own width the needles of a branch can have, where they stand in for
// those left out.
const WIDEST = 2.2;

var<private> shrink: vec2f;
var<private> tile: u32;

// Position of a stroke's point in its picture. `x` runs from -1 to 1 across it
// and `y` from 0 to 1 along it.
fn in_picture(q: vec3f) -> vec2f {
    return vec2f(q.x / paint.span * shrink.x, max(q.y, 0.0) / paint.shoot_length * shrink.y);
}

// Bend a stroke's point the way the flat card would be bent, and turn it to
// this model's axes.
fn on_branch(q: vec3f) -> vec3f {
    let at = in_picture(q);
    let width = p.leaf_width * p.s.aspect;
    let flanks = width * abs(at.x) * at.y * (0.32 + p.leaf_fold + p.leaf_cup * at.y)
        + width * abs(at.x) * (0.21 + 0.1 * at.y);
    let bend = 0.106 * sin(PI * at.y) - (0.085 + p.leaf_curl) * at.y * at.y;
    let twist = width * p.leaf_twist * at.x * at.y;
    let rise = q.z / paint.shoot_length + flanks + bend + twist;
    return paint.shoot_length * vec3f(at.y, rise, width * at.x);
}

fn texel(q: vec3f) -> vec2f {
    let at = in_picture(q);
    let quadrant = vec2f(f32(tile % 2u), f32(tile / 2u));
    return (quadrant + vec2f(0.5 + 0.495 * at.x, 0.005 + 0.99 * at.y)) * 0.5;
}

fn is_stem(s: Stroke) -> bool {
    return s.radius < 0.0 || s.light == STEM_LIGHT;
}

// Whether the green stems lie in flat fans, wrapped in scales, as a cedar's do.
fn fans() -> bool {
    // The last two are the whipcords and sprays of `flora_cords.wesl`.
    return (paint.shoot_type >= FAN && paint.shoot_type <= THREE) || paint.shoot_type >= 18u;
}

// Triangles that stroke `i` asks for, before thinning. In a fan the stems stand for
// their scales too.
fn cost_of(i: u32, end: u32) -> u32 {
    if !fans() {
        return 1u;
    }
    if strokes[i].light != STEM_LIGHT {
        return 0u;
    }
    return select(1u, 2u, runs_on(i, end));
}

// Whether the stem at `i` leads into another one, instead of ending in a tip.
fn runs_on(i: u32, end: u32) -> bool {
    for (var j = i + 1u; j < end; j++) {
        if strokes[j].light == STEM_LIGHT {
            return all(strokes[j].origin == strokes[i].tip);
        }
    }
    return false;
}

// A green stem and the scales along both sides of it, as a flat ribbon that comes to
// a point where the stem ends.
fn grow_ribbon(s: Stroke, wide: f32, pointed: bool) {
    let a = on_branch(s.origin);
    let b = on_branch(s.tip);
    let dir = unit(b - a);
    let across = unit(cross(dir, select(UP, vec3f(0, 0, 1), abs(dir.y) > 0.9)));
    let normal = unit(cross(across, dir) * select(-1.0, 1.0, cross(across, dir).y >= 0.0) + 0.3 * dir);
    let low = texel(mix(s.origin, s.tip, 0.45));
    let high = texel(mix(s.origin, s.tip, 0.55));

    // Reach a little past both ends, as the scales do.
    let foot = a - dir * 0.4 * wide;
    let head = b + dir * select(0.4, 1.2, pointed) * wide;
    let left = Point(foot - across * wide, normal, vec3f(0.92), low, 2u);
    let right = Point(foot + across * wide, normal, vec3f(0.92), low, 2u);
    if pointed {
        triangle(left, right, Point(head, normal, vec3f(1.1), high, 2u), NEEDLES, 0u);
        return;
    }
    let far = Point(head + across * wide * 0.9, normal, vec3f(1), high, 2u);
    triangle(left, right, far, NEEDLES, 0u);
    triangle(left, far, Point(head - across * wide * 0.9, normal, vec3f(1), high, 2u), NEEDLES, 0u);
}

// Bark for woody stems, and the needles' own colour for green ones. With `flat` set,
// a stem is a ribbon of two triangles instead of a tube of six.
fn grow_stem(s: Stroke, flat: bool) {
    let a = on_branch(s.origin);
    let b = on_branch(s.tip);
    let dir = unit(b - a);
    let across = unit(cross(dir, select(UP, vec3f(0, 0, 1), abs(dir.y) > 0.9)));
    let other = cross(across, dir);
    let wood = s.radius < 0.0;
    let radius = max(abs(s.radius), 0.0008);
    var rings: array<array<Point, 4>, 2>;
    for (var end = 0u; end < 2u; end++) {
        for (var side = 0u; side <= STEM_SIDES; side++) {
            let angle = 2.0 * PI * f32(side) / f32(STEM_SIDES);
            let normal = across * cos(angle) + other * sin(angle);
            let place = select(a, b, end == 1u) + normal * radius * (1.0 - 0.3 * f32(end));
            var uv = vec2f(f32(side) / f32(STEM_SIDES), 6.0 * place.x);
            if !wood {
                uv = texel(mix(s.origin, s.tip, 0.45 + 0.1 * f32(end)));
            }
            rings[end][side] = Point(place, normal, vec3f(1), uv, select(2u, 1u, wood));
        }
    }
    let part = select(NEEDLES, SHOOT, wood);
    let sides = select(STEM_SIDES, 1u, flat);
    for (var side = 0u; side < sides; side++) {
        triangle(rings[0][side], rings[0][side + 1u], rings[1][side + 1u], part, 0u);
        triangle(rings[0][side], rings[1][side + 1u], rings[1][side], part, 0u);
    }
}

// One long triangle from the needle's foot to its tip. `turn` rolls it about its
// length, so that some needles always face the viewer.
fn grow_needle(s: Stroke, tip: vec3f, half_width: f32, turn: f32) {
    let a = on_branch(s.origin);
    let b = on_branch(tip);
    let dir = unit(b - a);
    let across = unit(cross(dir, select(UP, vec3f(0, 0, 1), abs(dir.y) > 0.9)));
    let wide = across * cos(turn) + cross(across, dir) * sin(turn);
    let normal = unit(vec3f(0.2, 0.9, 0) + 0.5 * dir);

    // Take the colour from the middle of this needle's own stroke in the picture,
    // where the picture can't be transparent.
    let low = texel(mix(s.origin, s.tip, 0.4));
    let high = texel(mix(s.origin, s.tip, 0.6));
    let foot = vec3f(0.9);
    triangle(
        Point(a - wide * half_width, normal, foot, low, 2u),
        Point(a + wide * half_width, normal, foot, low, 2u),
        Point(b, normal, vec3f(1.12), high, 2u),
        NEEDLES, 0u,
    );
}

// How the triangles of a branch are shared between its stems and its needles.
struct Budget {
    // Whether the stems are flat ribbons, and the share of them that is drawn.
    flat: bool,
    stem_keep: f32,
    // Triangles left for the needles.
    room: u32,
}

// Flattens the stems if they need more than a quarter of the triangles, and leaves some
// out if they still need more than `share`.
fn share_out(triangles: u32, stems: u32, share: u32) -> Budget {
    let flat = stems * STEM_TRIANGLES > triangles / 4u;
    let stem_cost = select(STEM_TRIANGLES, 2u, flat);
    let stem_keep = min(1.0, f32(share) / f32(max(stems * stem_cost, 1u)));
    return Budget(flat, stem_keep, triangles - min(share, stems * stem_cost));
}

fn grow_needles(kind: u32) {
    if kind >= kinds() || organ_tile(kind) {
        return;
    }
    tile = kind;
    shrink = stroke_fit[kind];
    let start = kind * CAPACITY;
    let end = start + stroke_counts[kind].x / 6u;
    begin_model(kind);

    // A bent needle is two strokes, and the second starts where the first ends.
    var stems = 0u;
    var wanted = 0u;
    for (var i = start; i < end; i++) {
        if is_tube(strokes[i]) {
            stems++;
        } else {
            wanted += cost_of(i, end);
            i += u32(continues(i, end));
        }
    }

    // Give the stems up to half of the triangles. On a pruned plant, they get no larger share
    // than on the same branch before pruning.
    let triangles = vertex_capacity() / 3u;
    let whole = max(triangles, p.cut.unpruned_branch);
    let before = share_out(whole, stems, whole / 2u);
    var budget = before;
    if whole > triangles {
        budget = share_out(triangles, stems, (whole - before.room) * triangles / whole);
    }
    let flat = budget.flat;
    let stem_keep = budget.stem_keep;
    let room = budget.room;

    // Thin the needles evenly to fit, and widen those that stay. On a pruned plant, they cover
    // as much as on the same branch before pruning.
    let keep = min(1.0, f32(room) / f32(max(wanted, 1u)));
    var widen = min(1.0 / keep, WIDEST);
    if whole > triangles {
        widen = min(1.0, WIDEST * f32(before.room) / f32(max(wanted, 1u))) / keep;
    }
    let painted = 0.0025 * paint.shoot_length;

    // With triangles to spare, cross two of them at every needle.
    let doubled = 2u * wanted <= room;
    var stem = 0u;
    var asked = 0u;
    var used = 0u;
    var seen = 0u;
    for (var i = start; i < end; i++) {
        let s = strokes[i];
        if is_tube(s) {
            if floor(f32(stem + 1u) * stem_keep) > floor(f32(stem) * stem_keep) {
                grow_stem(s, flat);
            }
            stem++;
            continue;
        }
        let cost = cost_of(i, end);
        var tip = s.tip;
        if continues(i, end) {
            i++;
            tip = strokes[i].tip;
        }
        asked += cost;
        if cost > 0u && used + cost <= u32(f32(asked) * keep + 0.001) {
            used += cost;
            if fans() {
                let scales = 0.62 * paint.blade_length + paint.radius;
                grow_ribbon(s, scales * widen, cost == 1u);
            } else {
                let half_width = max(s.radius, painted) * NEEDLE_FOOT * widen;
                grow_needle(s, tip, half_width, 2.39996 * f32(seen));
                if doubled {
                    grow_needle(s, tip, half_width, 2.39996 * f32(seen) + 0.5 * PI);
                }
            }
        }
        seen++;
    }
    finish_model(kind);
}

// Whether a stroke is modelled as a stem of its own: any that is woody, and a green
// one that needles stand out from.
fn is_tube(s: Stroke) -> bool {
    return s.radius < 0.0 || (s.light == STEM_LIGHT && !fans());
}

// Whether stroke `i` is the first half of a bent needle.
fn continues(i: u32, end: u32) -> bool {
    return i + 1u < end && !is_stem(strokes[i + 1u]) && all(strokes[i].tip == strokes[i + 1u].origin);
}
