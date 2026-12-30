// Shelf fungi: half-round caps that grow out of the wood in tiers.
//
// A cluster starts at the origin. Its caps stick out along +Y, and their upper sides face
// +Z. It is about 1 unit wide.

import nibe_gpu::hash::float::hash_to_unit_f32;
import package::noise::derive;
import package::surface::{PI, TAU};

struct BracketPoint {
    position: vec3f,
    normal: vec3f,
    // Which of the two colours of the cap's rings shows here, from 0 to 1.
    band: f32,
    // How far the pale colour of the edge and the underside hides them, from 0 to 1.
    pale: f32,
}

struct BracketTriangles {
    count: u32,
    first: u32,
    corners: array<vec3u, 2>,
}

// Rings of each side of a cap, from the wood to the edge, and segments around it.
const RINGS = 7u;
const SEGMENTS = 14u;
const SHEET_POINTS = (RINGS + 1u) * (SEGMENTS + 1u);
const SHEET_TRIANGLES = 2u * RINGS * SEGMENTS;

// Points and triangles of one cap, for its upper side and its underside. Keep in step with
// `BRACKET` in `src/shoots.rs`.
const BRACKET_POINTS = 2u * SHEET_POINTS;
const BRACKET_TRIANGLES = 2u * SHEET_TRIANGLES;

fn chance(seed: u32, n: u32) -> f32 {
    return hash_to_unit_f32(derive(seed, n));
}

// A point on one side of a cap, `r` of the way to its edge and `f` of the way around it.
fn on_cap(seed: u32, cap: u32, under: bool, r: f32, f: f32) -> vec3f {
    let own = derive(seed, 1u + cap);
    let size = 0.42 * (1.0 - 0.35 * chance(own, 0u)) * pow(0.88, f32(cap));
    // The caps stand in uneven tiers, below and beside each other.
    let hand = f32(cap % 2u) * 2.0 - 1.0;
    let foot = vec3f(
        select(0.3 * hand * (0.6 + 0.6 * chance(own, 1u)), 0.0, cap == 0u),
        0.0,
        -0.17 * f32(cap) + 0.05 * chance(own, 2u),
    );

    // The edge is wavy, and the cap thins towards it.
    let angle = mix(-0.54, 0.54, f) * PI;
    let wave = 1.0 + 0.07 * sin(3.0 * angle + TAU * chance(own, 3u))
        + 0.035 * sin(7.0 * angle + TAU * chance(own, 4u));
    let out = size * r * wave;
    let ripple = 0.03 * size * r * r * sin(5.0 * angle + TAU * chance(own, 5u));
    let droop = -0.16 * size * r * r + ripple;
    let thick = size * (1.0 - r * r) * select(0.16, -0.14, under);
    // Fine ridges follow the rings of the upper side.
    let ridge = select(0.012 * size * cos(TAU * 3.5 * r) * r * (1.0 - r), 0.0, under);
    return foot + vec3f(sin(angle) * out, 0.86 * cos(angle) * out - 0.05 * size, droop + thick + ridge);
}

// Point `local` of the cluster grown from `seed`.
fn bracket_point(seed: u32, local: u32) -> BracketPoint {
    let cap = local / BRACKET_POINTS;
    let k = local % BRACKET_POINTS;
    let under = k >= SHEET_POINTS;
    let at = k % SHEET_POINTS;
    let ring = at / (SEGMENTS + 1u);
    let r = f32(ring) / f32(RINGS);
    let f = f32(at % (SEGMENTS + 1u)) / f32(SEGMENTS);
    let place = on_cap(seed, cap, under, r, f);

    // The slope of the surface around the point, away from the middle where all angles meet.
    let q = clamp(r, 0.08, 0.96);
    let outward = on_cap(seed, cap, under, q + 0.03, f) - on_cap(seed, cap, under, q - 0.03, f);
    let around = on_cap(seed, cap, under, q, f + 0.02) - on_cap(seed, cap, under, q, f - 0.02);
    var normal = normalize(cross(around, outward));
    if (normal.z < 0.0) != under { normal = -normal; }

    let own = derive(seed, 1u + cap);
    let band = saturate(0.5 + 0.5 * select(1.0, -1.0, ring % 2u == 0u) * (0.6 + 0.4 * chance(own, 6u)));
    let edge = select(0.0, 0.9, ring == RINGS);
    return BracketPoint(place, normal, band, select(edge, 0.85, under));
}

// Triangles that point `local` starts. Together, those of all points cover the cluster once.
fn bracket_triangles(local: u32) -> BracketTriangles {
    let k = local % BRACKET_POINTS;
    let at = k % SHEET_POINTS;
    let ring = at / (SEGMENTS + 1u);
    let segment = at % (SEGMENTS + 1u);
    if ring == RINGS || segment == SEGMENTS {
        var none: BracketTriangles;
        return none;
    }
    let first = local / BRACKET_POINTS * BRACKET_TRIANGLES + k / SHEET_POINTS * SHEET_TRIANGLES
        + 2u * (ring * SEGMENTS + segment);
    let above = local + SEGMENTS + 1u;
    return BracketTriangles(2u, first, array(
        vec3u(local, local + 1u, above + 1u), vec3u(local, above + 1u, above),
    ));
}
