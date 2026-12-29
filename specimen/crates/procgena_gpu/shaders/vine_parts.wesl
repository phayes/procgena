// How many triangles each part of a vine has at a level of detail: 0 is full, 1 the game's and 2
// that of mobile devices.

import package::vine_common::{Plant, has_stalk};

// The sides of a stem, and of the thinner shoots and stalks.
fn stem_sides(detail: u32) -> u32 { return select(3u, 5u, detail == 0u); }
const SHOOT_SIDES: u32 = 3u;
// The points of a path that one piece of a tube spans.
fn stride(detail: u32) -> u32 { return 2u << detail; }

// The pieces of a tube along `live` points.
fn pieces(live: u32, detail: u32) -> u32 {
    return (max(live, 1u) - 1u + stride(detail) - 1u) / stride(detail);
}
fn stem_triangles(live: u32, detail: u32) -> u32 { return pieces(live, detail) * stem_sides(detail) * 2u; }
fn shoot_triangles(live: u32, detail: u32) -> u32 { return pieces(live, detail) * SHOOT_SIDES * 2u; }
// The triangles of the stalk of a leaf.
fn stalk_triangles(p: Plant, size: f32, detail: u32) -> u32 {
    return select(0u, 2u * SHOOT_SIDES, detail == 0u && has_stalk(p, size));
}
fn blade_triangles(p: Plant, detail: u32) -> u32 {
    return select(p.blade_triangles, p.full_triangles, detail == 0u);
}
fn leaf_triangles(p: Plant, size: f32, detail: u32) -> u32 {
    return p.fingers * blade_triangles(p, detail) + stalk_triangles(p, size, detail);
}
