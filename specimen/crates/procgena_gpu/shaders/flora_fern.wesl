// Western Sword Fern geometry, matching the CPU reference in `fern.rs`.
//
// Each thread grows one frond of the close-up plant, or one crossed card.
// Fronds are grown in units of mature height and scaled before their normals
// are computed. Every thread skips ahead in the seeded random stream, so it
// reads the same draws as the sequential reference.

import package::flora_common::{tag,bone,p, rng, unit, emit, reserve, Point, PI, UP};

// Values of `p.variant`. Any other value is the standard plant.
const VARIANT_SPARSE = 1u;
const VARIANT_LUSH = 2u;
const VARIANT_DRY = 3u;
const VARIANT_UNFURLING = 4u;

const LOD_FULL = 0u;
const LOD_MOBILE = 2u;

// Part and material identifiers of foliage.
const FOLIAGE_PART = 2u;
const FOLIAGE_MATERIAL = 2u;

// The species profile. Lengths are fractions of the mature height.
const SPREAD = 1.12;
const FRONDS = 21.0;
// Bare fraction of the stem below the first pinna.
const STIPE = 0.18;
const PINNA_PAIRS = 33.0;
const PINNA_LENGTH = 0.098;
// A frond more tightly curled than this has no pinnae yet.
const PINNA_OPENING = 0.064;

// Linear value of #b98e4b, the colour that dry fronds fade towards.
const STRAW = vec3f(0.485150, 0.270498, 0.070360);
// Material tile shared by all the stems. Pinnae use the other three.
const STEM_TILE = 2u;

const GOLDEN_ANGLE = 2.39996322972865;
// The generator adds this to its state on every draw.
const RNG_STEP = 0x6d2b79f5u;

// Quads along and around each swept grid.
const STEM_GRID = vec2u(28u, 5u);
const CROZIER_GRID = vec2u(38u, 6u);
const PINNA_GRID = vec2u(10u, 2u);

// Vertices of the grid being built, row by row: the final position, then the
// shade that multiplies the grid's colour. Sized for the crozier, the largest.
var<private> grid: array<vec4f, 273>;

// The curve and local frame of one frond's central stem.
struct Frond {
    base: vec3f,
    outward: vec3f,
    side: vec3f,
    reach: f32,
    rise: f32,
    lift: f32,
    skew: f32,
}

// The curled tip of a frond that has not fully opened.
struct Crozier {
    normal: vec3f,
    axis: vec3f,
    radius: f32,
}

// One serrated leaflet, attached at `root` and growing along `axis`.
struct Pinna {
    root: vec3f,
    axis: vec3f,
    normal: vec3f,
    extent: f32,
    width: f32,
    roll: f32,
    // Both vary each pinna without drawing from the random stream.
    phase: f32,
    twist: f32,
}

// Attributes shared by all the vertices of one grid.
struct Skin {
    colour: vec3f,
    tile: u32,
    // Fraction of the tile's height that the grid covers.
    v_scale: f32,
}

// Grows the part of the fern that belongs to thread `id`. Threads beyond the
// last frond or card do nothing.
fn fern(id: u32) {
    if p.close != 0u && p.lod == LOD_FULL {
        grow_frond(id);
    } else {
        grow_card(id);
    }
}

// Whether a frond that is open by this much still has a curled tip.
fn is_curled(open: f32) -> bool {
    return open < 0.99;
}

// Number of vertices of a frond that is open by this much.
fn frond_vertices(open: f32) -> u32 {
    return grid_vertices(STEM_GRID)
        + select(0u, grid_vertices(CROZIER_GRID), is_curled(open))
        + 2u * pinna_pairs(open) * grid_vertices(PINNA_GRID);
}

fn grow_frond(id: u32) {
    let count = frond_count();
    if id >= count {
        return;
    }

    // The first draw turns the whole crown. Each frond then takes four draws,
    // and one more for each of its pinnae. Its vertices also come after those of
    // the fronds before it, so that the mesh has the same order every time.
    var crown_state = p.seed;
    let start = rng(&crown_state) * 2.0 * PI;
    var pinnae_before = 0u;
    var next = 0u;
    for (var i = 0u; i < id; i++) {
        let opening = frond_opening(i, count);
        pinnae_before += 2u * pinna_pairs(opening);
        next += frond_vertices(opening);
    }
    var state = p.seed + (1u + 4u * id + pinnae_before) * RNG_STEP;

    let dry = p.variant == VARIANT_DRY;
    let green = mix(p.leaf_colour, STRAW, select(0.0, 0.81, dry));
    let tip = mix(p.tip_colour, STRAW, select(0.0, 0.91, dry));

    // Fronds run from the youngest, upright ones to the oldest, outer ones.
    let age = frond_age(id, count);
    let open = frond_opening(id, count);
    let azimuth = start + f32(id) * GOLDEN_ANGLE + jitter(&state) * 0.25;
    let vigour = 1.0 + 0.115 * jitter(&state);
    let skew = 0.124 * jitter(&state);

    var frond: Frond;
    frond.outward = vec3f(sin(azimuth), 0.0, cos(azimuth));
    frond.side = vec3f(cos(azimuth), 0.0, -sin(azimuth));
    frond.base = frond.outward * (0.055 * sqrt(age));
    frond.reach = SPREAD * 0.86
        * (0.14 + 0.86 * pow(age, 0.68))
        * (0.25 + 0.75 * open)
        * vigour;
    frond.rise = (0.899 - 0.825 * age * min(p.frond_arch, 1.04) * open)
        * vigour
        * (0.69 + 0.31 * open);
    frond.lift = (0.084 + 0.166 * age) * p.frond_arch * open;
    frond.skew = skew;

    let freshness = 0.025 + 0.29 * pow(1.0 - age, 1.4);
    let hue = sin(azimuth * 3.1) * p.variation;
    let colour = mix(green, tip, freshness)
        * (1.06 - 0.21 * age + 0.32 * jitter(&state))
        * vec3f(0.89 + 0.24 * hue, 1.0, 1.13 - 0.27 * hue);

    let curled = is_curled(open);
    let pairs = pinna_pairs(open);
    reserve(frond_vertices(open));

    let a=scale_to_recipe(frond_point(frond,0.0));
    var last=a;
    var rest=0.0;
    for(var i=1u;i<=STEM_GRID.x;i++){
        let pos=scale_to_recipe(frond_point(frond,f32(i)/f32(STEM_GRID.x)));
        rest+=distance(pos,last);
        last=pos;
    }
    bone(id+1u,0u,11u,a,scale_to_recipe(frond_point(frond,0.01)),vec3f(0),rest,0.0);
    tag(11u,id,id+1u,1.0);
    build_stem(frond);
    emit_grid(next, STEM_GRID, Skin(mix(green, tip, 0.44), STEM_TILE, 1.0), id);
    next += grid_vertices(STEM_GRID);

    if curled {
        tag(12u,id,id+1u,1.0);
        build_crozier(frond, open);
        emit_grid(next, CROZIER_GRID, Skin(tip, STEM_TILE, 1.0), id);
        next += grid_vertices(CROZIER_GRID);
    }

    let scale = (0.25 + 0.75 * open) * p.frond_width * vigour;
    for (var k = 0u; k < pairs; k++) {
        let turn = f32(k) * GOLDEN_ANGLE;
        for (var flank = 0u; flank < 2u; flank++) {
            let sign = f32(flank) * 2.0 - 1.0;
            // Opposite pinnae are staggered, and crowd towards the tip.
            let stagger = 0.12 * sin(turn + sign + azimuth);
            let along = (f32(k) + 0.47 + 0.135 * sign + stagger) / f32(pairs);
            let v = 1.0 - pow(1.0 - along, 1.25);
            let u = STIPE + (1.0 - STIPE) * v;
            let tangent = frond_tangent(frond, u);
            let normal = normalize(cross(tangent, frond.side));
            let pitch = 0.41 + 0.7 * stagger;

            let shape = (0.55 + 0.48 * pow(max(sin(PI * v), 0.0), 0.67))
                * (1.0 - 0.86 * v * v * v * v);
            let extent = PINNA_LENGTH * scale * shape * (1.0 + 0.14 * jitter(&state));

            var pinna: Pinna;
            pinna.root = frond_point(frond, u);
            pinna.axis = normalize(
                frond.side * sign
                    + tangent * (pitch + 0.45 * v * v)
                    + normal * (0.16 * sin(azimuth + v * 6.0) + 0.55 * stagger)
            );
            pinna.normal = normal;
            pinna.extent = max(extent, 0.006);
            pinna.width = 0.013 * scale * (0.56 + 0.44 * shape);
            pinna.roll = 0.33 * sin(u * 7.0 + azimuth + 0.65 * sign);
            pinna.phase = dot(pinna.root, vec3f(31.0, 57.0, -23.0));
            pinna.twist = p.variation * sin(pinna.phase);
            build_pinna(pinna);

            let shade = (0.83 + 0.25 * v) * (1.0 + 0.076 * sin(turn + sign));
            let tint = vec3f(1.0 + 0.16 * pinna.twist, 1.0, 1.0 - 0.18 * pinna.twist);
            let skin = Skin(
                colour * shade * tint,
                blade_tile(pinnae_before + 2u * k + flank),
                0.93 + 0.07 * cos(pinna.phase),
            );
            tag(13u,(id<<8u)+2u*k+flank,id+1u,1.0);
            emit_grid(next, PINNA_GRID, skin, id);
            next += grid_vertices(PINNA_GRID);
        }
    }
}

// Number of fronds in the close-up plant.
fn frond_count() -> u32 {
    if p.density <= 0.0 {
        return 0u;
    }
    var abundance = 1.0;
    if p.variant == VARIANT_SPARSE {
        abundance = 0.55;
    } else if p.variant == VARIANT_LUSH {
        abundance = 1.32;
    }
    return u32(max(round_half_up(p.density * FRONDS * abundance), 1.0));
}

fn frond_age(i: u32, count: u32) -> f32 {
    return (f32(i) + 0.28) / f32(count);
}

// How far frond `i` has unrolled, from 0 to 1.
fn frond_opening(i: u32, count: u32) -> f32 {
    var openness = 1.0;
    // A full crown always keeps one young frond that is still curled.
    if count > 5u && i == count / 4u && p.variant != VARIANT_DRY {
        openness = 0.25;
    } else if p.variant == VARIANT_UNFURLING {
        openness = 0.35 + 0.59 * frond_age(i, count);
    }
    return clamp(p.unfurl * openness, 0.0, 1.0);
}

fn pinna_pairs(open: f32) -> u32 {
    if open <= PINNA_OPENING {
        return 0u;
    }
    return u32(max(round_half_up(PINNA_PAIRS * (0.69 + 0.31 * open)), 3.0));
}

// Rounds a positive number as Rust does. WGSL's `round` takes halves to even.
fn round_half_up(x: f32) -> f32 {
    return floor(x + 0.5);
}

// Draws a number between plus and minus the recipe's variation.
fn jitter(state: ptr<function, u32>) -> f32 {
    return (rng(state) - 0.5) * p.variation * 2.0;
}

// Picks one of the three blade tiles for a pinna, numbered across the plant.
//
// The reference computes `(n + floor(0.618 * n)) % 3` for `n = seed + pinna`
// in 64 bits. The result repeats every 1500, because 0.618 is 309 / 500 and
// 309 is a multiple of 3, so the reduced number gives the same tile.
fn blade_tile(pinna: u32) -> u32 {
    let n = p.seed % 1500u + pinna;
    let tile = (n + 309u * (n % 500u) / 500u) % 3u;
    return select(tile, 3u, tile == 2u);
}

fn frond_point(frond: Frond, t: f32) -> vec3f {
    let bow = sin(PI * t);
    return frond.base
        + frond.outward * (frond.reach * t * (0.64 + 0.36 * t))
        + UP * max(frond.rise * t + frond.lift * bow, 0.018 * t)
        + frond.side * (frond.skew * bow);
}

fn frond_tangent(frond: Frond, t: f32) -> vec3f {
    return normalize(
        frond_point(frond, min(t + 0.002, 1.0)) - frond_point(frond, max(t - 0.002, 0.0))
    );
}

// A point on the crozier's spiral, relative to the tip of the frond.
fn crozier_point(crozier: Crozier, t: f32) -> vec3f {
    let angle = t * PI * 3.39;
    let r = crozier.radius * (1.0 - 0.89 * t);
    return crozier.normal * (crozier.radius - r * cos(angle)) + crozier.axis * (r * sin(angle));
}

fn crozier_tangent(crozier: Crozier, t: f32) -> vec3f {
    return normalize(
        crozier_point(crozier, min(t + 0.002, 1.0)) - crozier_point(crozier, max(t - 0.002, 0.0))
    );
}

// Fills the grid with the frond's tapering central stem.
fn build_stem(frond: Frond) {
    for (var row = 0u; row <= STEM_GRID.x; row++) {
        let t = f32(row) / f32(STEM_GRID.x);
        let radius = 0.0048 * mix(1.0, 0.19, t);
        let tangent = frond_tangent(frond, t);
        build_ring(row, STEM_GRID, frond_point(frond, t), tangent, frond.side, radius);
    }
}

// Fills the grid with the curled tip of the frond.
fn build_crozier(frond: Frond, open: f32) {
    let top = frond_point(frond, 1.0);
    let axis = frond_tangent(frond, 1.0);
    let normal = normalize(cross(axis, frond.side));
    let crozier = Crozier(normal, axis, 0.012 + 0.048 * (1.0 - open));
    for (var row = 0u; row <= CROZIER_GRID.x; row++) {
        let t = f32(row) / f32(CROZIER_GRID.x);
        let centre = top + crozier_point(crozier, t);
        let radius = crozier.radius * mix(0.157, 0.094, t);
        let tangent = crozier_tangent(crozier, t);
        build_ring(row, CROZIER_GRID, centre, tangent, frond.side, radius);
    }
}

// Writes one ring of a tube. The first and last vertices share a position, so
// that the texture can wrap.
fn build_ring(
    row: u32,
    size: vec2u,
    centre: vec3f,
    tangent: vec3f,
    side: vec3f,
    radius: f32,
) {
    let t = f32(row) / f32(size.x);
    let normal = normalize(cross(tangent, side));
    let across = cross(normal, tangent);
    for (var col = 0u; col <= size.y; col++) {
        let angle = 2.0 * PI * f32(col) / f32(size.y);
        let pos = centre + across * (radius * cos(angle)) + normal * (radius * sin(angle));
        let shade = 0.69 + 0.32 * t + 0.12 * cos(angle);
        grid[row * (size.y + 1u) + col] = vec4f(scale_to_recipe(pos), shade);
    }
}

// Fills the grid with a narrow blade that has a toothed edge and a central
// crease.
fn build_pinna(pinna: Pinna) {
    let across = normalize(cross(pinna.axis, pinna.normal));
    let roll = pinna.roll;
    for (var row = 0u; row <= PINNA_GRID.x; row++) {
        let t = f32(row) / f32(PINNA_GRID.x);
        // Rounding can take the sine just below zero at the tip.
        let bow = sin(PI * t);
        let tooth = select(1.0, 0.81, row % 2u == 1u);
        let span = 0.025 + pow(max(bow, 0.0), 0.54) * (1.19 - 0.46 * t) * tooth;
        for (var col = 0u; col <= PINNA_GRID.y; col++) {
            // From -1 at one edge to 1 at the other.
            let x = f32(2u * col) / f32(PINNA_GRID.y) - 1.0;
            let edge = pinna.width * x * span * (1.0 + 0.078 * pinna.twist * sin(9.0 * t + x));
            let pos = pinna.root
                + pinna.axis * (pinna.extent * t + edge * (0.14 * x + 0.09 * roll))
                + across * (pinna.extent * 0.069 * bow * sin(roll * 8.0) + edge)
                + pinna.normal
                    * (pinna.extent * (0.061 * bow - 0.072 * t * t)
                        + edge * (roll + 0.15 * x + pinna.twist * (0.54 * t - 0.11)));
            let shade = (0.74 + 0.37 * t)
                * (0.96 - 0.084 * x * x + 0.04 * sin(13.0 * t + roll));
            grid[row * (PINNA_GRID.y + 1u) + col] = vec4f(scale_to_recipe(pos), shade);
        }
    }
}

// Applies the recipe's spread, lean and height to a point of the unit-height
// plant.
fn scale_to_recipe(q: vec3f) -> vec3f {
    let width = p.spread / SPREAD;
    return vec3f(q.x * width + q.y * p.lean, q.y, q.z * width) * p.height;
}

// Number of vertices in the triangle list of a grid with `size` quads.
fn grid_vertices(size: vec2u) -> u32 {
    return 6u * size.x * size.y;
}

// Writes the grid as triangles, starting at vertex `first`.
fn emit_grid(first: u32, size: vec2u, skin: Skin, instance: u32) {
    var index = first;
    for (var row = 0u; row < size.x; row++) {
        for (var col = 0u; col < size.y; col++) {
            let a = grid_point(row, col, size, skin);
            let b = grid_point(row, col + 1u, size, skin);
            let c = grid_point(row + 1u, col + 1u, size, skin);
            let d = grid_point(row + 1u, col, size, skin);
            emit_quad(index, instance, a, b, c, d);
            index += 6u;
        }
    }
}

fn emit_quad(first: u32, instance: u32, a: Point, b: Point, c: Point, d: Point) {
    emit(first, FOLIAGE_PART, instance, a);
    emit(first + 1u, FOLIAGE_PART, instance, b);
    emit(first + 2u, FOLIAGE_PART, instance, c);
    emit(first + 3u, FOLIAGE_PART, instance, a);
    emit(first + 4u, FOLIAGE_PART, instance, c);
    emit(first + 5u, FOLIAGE_PART, instance, d);
}

// Completes one grid vertex. The four material tiles fill the upper UV
// quadrant of the atlas, each with a 5% border.
fn grid_point(row: u32, col: u32, size: vec2u, skin: Skin) -> Point {
    let vertex = grid[row * (size.y + 1u) + col];
    let within = vec2f(f32(col) / f32(size.y), f32(row) / f32(size.x) * skin.v_scale);
    let tile = vec2f(f32(skin.tile % 2u), f32(skin.tile / 2u));
    return Point(
        vertex.xyz,
        grid_normal(row, col, size),
        skin.colour * vertex.w,
        0.5 + 0.25 * (tile + 0.05 + 0.9 * within),
        FOLIAGE_MATERIAL,
    );
}

// Area-weighted average of the faces that meet at a grid vertex.
fn grid_normal(row: u32, col: u32, size: vec2u) -> vec3f {
    var sum = vec3f(0.0);
    if row < size.x && col < size.y {
        sum += first_face(row, col, size.y) + second_face(row, col, size.y);
    }
    if row < size.x && col > 0u {
        sum += first_face(row, col - 1u, size.y);
    }
    if row > 0u && col > 0u {
        sum += first_face(row - 1u, col - 1u, size.y) + second_face(row - 1u, col - 1u, size.y);
    }
    if row > 0u && col < size.y {
        sum += second_face(row - 1u, col, size.y);
    }
    return unit(sum);
}

// Normal of triangle `abc` in a quad, with length twice the triangle's area.
fn first_face(row: u32, col: u32, cols: u32) -> vec3f {
    let corner = row * (cols + 1u) + col;
    let a = grid[corner].xyz;
    let b = grid[corner + 1u].xyz;
    let c = grid[corner + cols + 2u].xyz;
    return cross(c - b, a - b);
}

// Normal of triangle `acd` in a quad, with length twice the triangle's area.
fn second_face(row: u32, col: u32, cols: u32) -> vec3f {
    let corner = row * (cols + 1u) + col;
    let a = grid[corner].xyz;
    let c = grid[corner + cols + 2u].xyz;
    let d = grid[corner + cols + 1u].xyz;
    return cross(d - c, a - c);
}

// Grows one upright card. The cards cross at the root, and each shows one of
// the four views in the atlas.
fn grow_card(id: u32) {
    let count = select(p.planes, min(2u,p.planes), p.lod == LOD_MOBILE);
    if p.density <= 0.0 || id >= count {
        return;
    }

    // The first draw picks the atlas view of card 0. That card then takes four
    // draws for its corners, and the others one more for their height.
    var atlas_state = p.seed;
    let first_tile = min(u32(rng(&atlas_state) * 4.0), 3u);
    var state = p.seed + select(5u * id, 1u, id == 0u) * RNG_STEP;

    let angle = select(f32(id)*PI/f32(p.planes), f32(id%2u)*PI*0.5, p.planes==4u);
    let side = vec3f(cos(angle), 0.0, sin(angle));
    let normal = vec3f(-side.z, 0.0, side.x);
    // The short grass variant scales both axes of its projected cards.
    let height = p.height * select(1.0, 0.58, p.fern == 2u && p.plant[0].w == 5u);
    let width = height * p.spread;
    let tilt = select(select(-0.13, 0.13, id % 2u == 1u),0.0,p.planes==1u);
    let offset = select(0.0,select(-0.24,0.24,id>=2u),p.planes==4u);
    // Cell 3 in a close-up atlas holds pigments for the solid fronds.
    let tile = (first_tile + id) % select(4u, 3u, p.close != 0u);
    let inset = select(0.0, 0.035, p.close != 0u);
    var top = height;
    if id > 0u {
        top *= 1.0 + 0.14 * jitter(&state);
    }

    var corners: array<Point, 4>;
    for (var i = 0u; i < 4u; i++) {
        let x = f32(i % 2u) * 2.0 - 1.0;
        let y = f32(i / 2u);
        var pos = side * (width * x) + normal * (width * (offset + y * tilt));
        // The bottom edge sits just below the ground and is darker.
        pos.y = top * mix(-0.025, 1.0, y);
        pos.x += p.lean * top * y;
        let tint = mix(0.56, 1.14, y) * (1.0 + 0.165 * jitter(&state));
        corners[i] = Point(
            pos,
            normalize(UP + side * (x * 0.46) + normal * 0.13),
            vec3f(tint),
            0.5 * vec2f(f32(tile % 2u) + 0.5 + x * (0.5 - inset),
                        f32(tile / 2u) + inset + y * (1.0 - 2.0 * inset)),
            FOLIAGE_MATERIAL,
        );
    }
    tag(14u,id,0u,1.0);
    // Cards are in the mesh in the order of their numbers.
    reserve(6u);
    emit_quad(6u * id, id, corners[0], corners[1], corners[3], corners[2]);
}
