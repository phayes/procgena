// A sprig is a twig with leaves shaped from triangles. Build each shape once,
// then choose a shape for each shoot and shade it according to the foliage above it.
//
// The twig starts at the origin and points along +X before tilting up or down.
// With +Y as up, turning the sprig to follow a shoot keeps its leaves facing skyward.

import package::flora_paint_common::p as paint;
import package::flora_common::{p, axes, bounds, density, Vertex, UP, PI, unit, rng, signed, voxel, deposit_leaf};
import package::flora_broadleaf::{Point as Spot, midrib_shift, oak_lobes, oak_outline, oak_phase, oak_width, trimmed};
import package::flora_buds::group_size;
import package::flora_limb::axis_at;
import package::flora_spray::{Blade, position, roll_about, autumn_tint};
import package::streams::{qmul, axis_angle};
import package::surface::{Point, rotate};
import nibe_gpu::bits::float::ordered::encode_ordered_vec3f;

// Each combination of slope, length and fullness gives one sprig model.
// Keep their product in step with `Sprigs::KINDS` in Rust.
const SLOPES = 4u;
const LENGTHS = 3u;
const VERSIONS = 2u;
const KINDS = SLOPES * LENGTHS * VERSIONS;

// Lowest twig angle and spacing between angles, in radians from horizontal.
const LOWEST = -0.61;
const SLOPE_STEP = 0.47;

// Number of sections along a twig and sides around it.
const TWIG_ROWS = 4u;
const TWIG_SIDES = 3u;

// Maximum number of rounded lobes on each leaf edge. Keep in step with
// `LOBES` in `src/flora/sprigs.rs`.
const MAX_LOBES = 12u;
// Edge points at the leaf base and per lobe. Keep `BASE_ROWS` and `LOBE_ROWS`
// in step with `src/flora/sprigs.rs`.
const BASE_ROWS = 5u;
const LOBE_ROWS = 5u;
const MAX_ROWS = BASE_ROWS + LOBE_ROWS * (MAX_LOBES + 1u);

// Part classes named in `flora_rig.rs`. A sprig's twig counts as a shoot.
const SHOOT = 6u;
const LEAF = 7u;

// One indirect draw command covers all placements of a single sprig model.
struct SprigDraw {
    vertices: u32,
    instances: u32,
    first: u32,
    base: u32,
}

struct Placement {
    position: vec3f,
    scale: f32,
    rotation: vec4f,
    // Red, green and blue factors applied to leaf colours.
    tint: vec3f,
    // Brightness factor applied to the twig.
    shade: f32,
    // Starting index for numbering the leaves on this shoot.
    source: u32,
    joint: u32,
    // Index of the shoot, which identifies the twig.
    shoot: u32,
    padding: u32,
}

@group(0) @binding(8) var<storage, read_write> sprig_vertices: array<Vertex>;
@group(0) @binding(9) var<storage, read_write> placements: array<Placement>;
@group(0) @binding(10) var<storage, read_write> sprig_draws: array<SprigDraw>;

// Starting vertex index and number of vertices generated for the current model.
var<private> first: u32;
var<private> emitted: u32;

// Each model has its own space for vertices and for placements.
fn vertex_capacity() -> u32 {
    return arrayLength(&sprig_vertices) / KINDS;
}
fn placement_capacity() -> u32 {
    return arrayLength(&placements) / KINDS;
}

// Angle in radians for a slope index. Negative angles point downwards.
fn slope_of(slope: u32) -> f32 {
    return LOWEST + SLOPE_STEP * f32(slope);
}

// Twig lengths in metres at the two ends of the model range.
fn length_range() -> vec2f {
    let lateral = p.height * p.lateral;
    return 1.1 * vec2f(0.042 * lateral, 0.029 * lateral + 0.084 * p.height * p.spread);
}
fn length_of(length: u32) -> f32 {
    let range = length_range();
    return range.x * pow(range.y / range.x, f32(length) / f32(LENGTHS - 1u));
}

struct Twig {
    chord: vec3f,
    length: f32,
    phase: f32,
    radius: f32,
}

// Point along the curved twig, from the base at `t = 0` to the tip at `t = 1`.
fn along(twig: Twig, t: f32) -> vec3f {
    let wander = p.twist * 0.049 * (sin(5.0 * t + twig.phase) - sin(twig.phase));
    return twig.length * (twig.chord * t + UP * (0.16 * sin(PI * t)) + vec3f(0, 0, wander));
}

// Number of leaves on a sprig. Version 0 has 12.5% fewer than the recipe asks
// for, and version 1 has 12.5% more, before rounding.
fn leaves_in(version: u32) -> u32 {
    let fullness = 0.875 + 0.25 * f32(version);
    return u32(round(p.density_hi * p.s.spray * fullness));
}

fn grow_sprig(id: u32) {
    if id >= KINDS {
        return;
    }
    first = id * vertex_capacity();
    emitted = 0u;

    // Seed each sprig model by its index so changing the tree seed preserves its shape.
    var state = 0x51ed270bu * (id + 1u);
    let version = id % VERSIONS;
    let slope = slope_of(id / (LENGTHS * VERSIONS));
    let twig = Twig(
        vec3f(cos(slope), sin(slope), 0),
        length_of(id / VERSIONS % LENGTHS),
        signed(&state) * PI,
        max(0.0011 * p.height / 10.0, 0.017 * p.radius),
    );
    grow_twig(twig);

    let count = leaves_in(version);
    let turn = signed(&state) * PI;
    for (var i = 0u; i < count; i++) {
        grow_leaf(twig, i, count, turn, &state);
    }

    let fits = emitted <= vertex_capacity();
    sprig_draws[id] = SprigDraw(select(0u, emitted, fits), 0u, first, 0u);
}

// Order the corners so the front face agrees with the surface normals.
// Skip triangles with almost no area where edge points meet.
fn triangle(a: Point, b: Point, c: Point, part: u32, leaf: u32) {
    let face = cross(b.p - a.p, c.p - a.p);
    if dot(face, face) < 1e-14 {
        return;
    }
    var corners = array<Point, 3>(a, b, c);
    if dot(face, a.n + b.n + c.n) < 0.0 {
        corners = array<Point, 3>(a, c, b);
    }
    let kind = select(SHOOT, LEAF, part == 2u);
    for (var i = 0u; i < 3u; i++) {
        if emitted < vertex_capacity() {
            let pt = corners[i];
            sprig_vertices[first + emitted] = Vertex(
                pt.p, part, pt.n, leaf, pt.colour, pt.material, pt.uv,
                vec2u(leaf, (kind << 24u) | (255u << 16u)),
            );
        }
        emitted++;
    }
}

fn twig_point(twig: Twig, row: u32, column: u32) -> Point {
    let t = f32(row) / f32(TWIG_ROWS);
    let f = f32(column) / f32(TWIG_SIDES);

    // Project Z onto the twig's cross section. The twig never runs parallel to Z.
    let dir = unit(along(twig, t + 0.02) - along(twig, t - 0.02));
    let across = unit(vec3f(0, 0, 1) - dir * dir.z);
    let normal = across * cos(2.0 * PI * f) + cross(dir, across) * sin(2.0 * PI * f);
    let tip = clamp(p.tip_radius, 0.01, 0.5);
    let radius = twig.radius * (tip + (1.0 - tip) * pow(max(0.0, 1.0 - t), 0.86));

    // Match the bark texture size and young wood colour used for ordinary shoots.
    let around = 2.0 * PI * twig.radius;
    let tile = min(1.14 * p.bark_scale, max(around * 1.6, 0.15));
    let age = min(1.0, (3.0 + t) * 0.44) * p.twig_smooth;
    let colour = (1.0 + (p.young - 1.0) * age * 0.38) * (0.6 + 0.4 * min(t * 7.0, 1.0));
    return Point(along(twig, t) + normal * radius, normal, colour, vec2f(f, t * twig.length / tile), 1u);
}

fn grow_twig(twig: Twig) {
    for (var row = 0u; row < TWIG_ROWS; row++) {
        for (var side = 0u; side < TWIG_SIDES; side++) {
            let a = twig_point(twig, row, side);
            let b = twig_point(twig, row, side + 1u);
            let c = twig_point(twig, row + 1u, side + 1u);
            let d = twig_point(twig, row + 1u, side);
            triangle(a, b, c, 1u, 0u);
            triangle(a, c, d, 1u, 0u);
        }
    }
}

// Place leaf `i` on the twig. As with leaf cards, measure its angle around
// the vertical axis even when the shoot slopes.
fn grow_leaf(twig: Twig, i: u32, count: u32, turn: f32, state: ptr<function, u32>) {
    let group = group_size();
    var rank = f32(i) + rng(state);
    var angle = f32(i) * select(2.39996, PI, p.arrangement == 1u) + turn
        + signed(state) * select(0.072, 0.45, p.arrangement == 0u);
    if group > 1u {
        rank = (f32(i / group) + 0.5) * f32(count) / f32((count + group - 1u) / group);
        angle = turn + f32(i / group) * PI * 0.5 + f32(i % group) * 2.0 * PI / f32(group);
    }
    let base = along(twig, 0.045 + 0.955 * rank / f32(count));
    let dir = unit(vec3f(cos(angle), signed(state) * 0.74 + 0.39 - p.droop, sin(angle)) + twig.chord * 0.47);
    let side = roll_about(vec3f(-sin(angle), 0, cos(angle)), dir, signed(state) * 0.97);
    let size = p.s.blade_length * (1.0 + signed(state) * 0.31);
    let normal = unit(twig.chord * 0.7 + UP * 0.65 + dir * 0.32);

    // Vary brightness and the mix of leaf and tip colours from leaf to leaf.
    // In autumn, each placement supplies the colour for the whole sprig.
    let shade = 0.945 + signed(state) * 0.22;
    let ratio = (0.06 + rng(state) * 0.63) * p.variation;
    let mean = max(vec3f(0.012), mix(p.leaf_colour, p.tip_colour, 0.3));
    var colour = min(vec3f(4.2), mix(p.leaf_colour, p.tip_colour, ratio) / mean) * shade;
    if paint.autumn > 0.0 {
        colour = vec3f(shade);
    }
    let curl = (rng(state) * 2.0 - 1.0) * 0.12 + 0.085;
    unfold_leaf(Blade(base, dir, side, size, p.leaf_width, normal, curl, i % 4u, colour, false, false), i);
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
    let wide = position(blade, card.x + 0.02, card.y) - position(blade, card.x - 0.02, card.y);
    let long = position(blade, card.x, card.y + 0.02) - position(blade, card.x, card.y - 0.02);
    var normal = unit(cross(long, wide));
    normal *= select(-1.0, 1.0, dot(normal, blade.normal) >= 0.0);
    normal = unit(normal * 0.55 + blade.normal * 0.45);

    let quadrant = vec2f(f32(column), f32(blade.tile / 2u));
    return Point(position(blade, card.x, card.y), normal, blade.colour, (quadrant + cell) * 0.5, 2u);
}

// Convert a fraction along the broad part of the leaf to a height that includes the stalk.
fn above_petiole(f: f32) -> f32 {
    return paint.petiole + f * (0.999 - paint.petiole);
}

// Distance from the central vein to the painted edge on `side` at fraction `f`.
fn half_width(variant: f32, side: f32, f: f32) -> f32 {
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

// Trace the painted edge with five points per lobe. Start in the gap before
// the lobe and place two points on either side of its centre.
fn unfold_leaf(blade: Blade, leaf: u32) {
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
            edges[i][s] = vec2f(base[i], half_width(variant, side, base[i]));
        }

        for (var i = BASE_ROWS; i < rows; i++) {
            let row = i - BASE_ROWS;
            let goal = start + f32(row / LOBE_ROWS) + steps[row % LOBE_ROWS];
            var edge = lobe_at(variant, side, goal);

            // Keep moving towards the tip even if a lobe curves back over the preceding gap.
            let last = edges[i - 1u][s].x;
            if edge.x < last + 0.004 {
                edge = vec2f(last + 0.004, half_width(variant, side, last + 0.004));
            }

            // Bring the last edge points together at the tip.
            if edge.x > 0.97 {
                edge = vec2f(1.0, 0.0);
                if last < 0.97 {
                    edge = vec2f(0.99, half_width(variant, side, 0.99));
                }
            }
            edges[i][s] = edge;
        }
    }

    // Join the twig to the broad part of the leaf with a narrow stalk.
    let width = 0.022;
    let join = above_petiole(0.042);
    let stalk = array<Point, 4>(
        leaf_point(blade, 0.0, -width), leaf_point(blade, 0.0, width),
        leaf_point(blade, join, width), leaf_point(blade, join, -width),
    );
    triangle(stalk[0], stalk[1], stalk[2], 2u, leaf);
    triangle(stalk[0], stalk[2], stalk[3], 2u, leaf);

    // Build each half of the leaf from the central vein to the edge. The vein
    // starts just above the lowest lobes, where the stalk meets the blade.
    let tip = leaf_point(blade, above_petiole(1.0), 0.0);
    for (var s = 0u; s < 2u; s++) {
        let side = f32(s) * 2.0 - 1.0;
        var rib = leaf_point(blade, join, 0.0);
        var edge = leaf_point(blade, above_petiole(edges[0][s].x), side * edges[0][s].y);
        for (var i = 1u; i < rows; i++) {
            let next_edge = leaf_point(blade, above_petiole(edges[i][s].x), side * edges[i][s].y);
            triangle(rib, edge, next_edge, 2u, leaf);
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
                triangle(rib, edge, next_rib, 2u, leaf);
                rib = next_rib;
            }
        }
        triangle(rib, edge, tip, 2u, leaf);
    }
}

// Assign a sprig to each leafy shoot once the crown, leaf counts and shared
// sprig models are ready.
fn place_sprigs() {
    var counts: array<u32, KINDS>;
    // Leaves placed so far, so that each one gets a number of its own.
    var leaves = 0u;
    let range = length_range();
    for (var id = 0u; id < p.axis_count; id++) {
        if axes[id].spray <= 0.0 || axes[id].segments == 0u {
            continue;
        }
        let origin = axes[id].points[0].xyz;
        let chord = axes[id].points[axes[id].segments].xyz - origin;
        let span = max(1e-4, length(chord));
        var state = axes[id].leaf_seed;

        // Match the shoot's slope and length, then choose the fullness at random.
        let slope = asin(clamp(chord.y / span, -1.0, 1.0));
        let slope_id = u32(clamp(round((slope - LOWEST) / SLOPE_STEP), 0.0, f32(SLOPES - 1u)));
        let steps = f32(LENGTHS - 1u) * log(span / range.x) / log(range.y / range.x);
        let length_id = u32(clamp(round(steps), 0.0, f32(LENGTHS - 1u)));
        let version = min(VERSIONS - 1u, u32(rng(&state) * f32(VERSIONS)));
        let kind = (slope_id * LENGTHS + length_id) * VERSIONS + version;

        // Align the sprig with the shoot. Limit scaling so unusually short or long
        // shoots still have leaves close to their usual size.
        let heading = axis_angle(UP, atan2(-chord.z, chord.x));
        let pitch = axis_angle(vec3f(0, 0, 1), slope - slope_of(slope_id));
        let scale = clamp(span / length_of(length_id), 0.75, 1.35);

        let light = axes[id].light * (1.0 + signed(&state) * 0.21);
        var tint = vec3f(light);
        if paint.autumn > 0.0 {
            tint = autumn_tint(origin, rng(&state), tint, light, false);
        }

        // Any one model can cover all the shoots, so each has room for that many placements.
        let slot = kind * placement_capacity() + counts[kind];
        placements[slot] = Placement(
            origin, scale, qmul(heading, pitch), tint, 1.0,
            leaves, 1u + axes[id].parent, id, 0u,
        );
        counts[kind]++;
        leaves += leaves_in(version);
        // Save the placement index for `settle_sprig` now that the seed is no longer needed.
        axes[id].leaf_seed = slot;

        // Record how much light the foliage blocks below this shoot.
        for (var i = 0u; i < axes[id].leaf_count; i++) {
            deposit_leaf(axis_at(id, (f32(i) + 0.5) / f32(axes[id].leaf_count)));
        }
    }
    for (var kind = 0u; kind < KINDS; kind++) {
        sprig_draws[kind].instances = counts[kind];
    }
}

// Once the shade from overhead leaves is known, darken the sprig on shoot `id`
// and expand the specimen's bounds to include its twig and leaves.
fn settle_sprig(id: u32) {
    if id >= p.axis_count || axes[id].spray <= 0.0 || axes[id].segments == 0u {
        return;
    }
    let slot = axes[id].leaf_seed;
    var shade = 0.0;
    for (var i = 0u; i < 3u; i++) {
        let cell = voxel(axis_at(id, 0.2 + 0.4 * f32(i)));
        let depth = bitcast<f32>(atomicLoad(&density[cell]));
        shade += (0.18 + 0.82 * exp(-1.28 * depth)) / 3.0;
    }
    placements[slot].tint *= shade;
    placements[slot].shade = shade;

    let place = placements[slot];
    let draw = sprig_draws[slot / placement_capacity()];
    var low = vec3f(3.4e38);
    var high = vec3f(-3.4e38);
    for (var i = 0u; i < draw.vertices; i++) {
        let local = sprig_vertices[draw.first + i].position;
        let at = place.position + place.scale * rotate(place.rotation, local);
        low = min(low, at);
        high = max(high, at);
    }
    if draw.vertices == 0u {
        return;
    }
    let lows = encode_ordered_vec3f(-low);
    let highs = encode_ordered_vec3f(high);
    for (var d = 0u; d < 3u; d++) {
        atomicMax(&bounds.extrema[d], lows[d]);
        atomicMax(&bounds.extrema[d + 3u], highs[d]);
    }
}
