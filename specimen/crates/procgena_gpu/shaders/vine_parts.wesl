// How many triangles each part of a vine has at a level of detail: 0 is full, 1 the game's and 2
// that of mobile devices.

import package::vine_common::{Plant, has_stalk, FACE, BRACT, TUBE, FLOWERS, PETALS};

// The sides of a stem, and of the thinner shoots and stalks.
fn stem_sides(detail: u32) -> u32 { return select(3u, 5u, detail == 0u); }
const SHOOT_SIDES: u32 = 3u;
// The points of a path that one piece of a tube spans.
fn stride(detail: u32) -> u32 { return select(8u * detail, 2u, detail == 0u); }

// The pieces of a tube along `live` points.
fn pieces(live: u32, detail: u32) -> u32 {
    return (max(live, 1u) - 1u + stride(detail) - 1u) / stride(detail);
}
fn stem_triangles(live: u32, detail: u32) -> u32 { return pieces(live, detail) * stem_sides(detail) * 2u; }
fn shoot_triangles(live: u32, detail: u32) -> u32 { return pieces(live, detail) * SHOOT_SIDES * 2u; }

// The parts below are those of a `Leaf`, whose `row` says what it is.
//
// The triangles of its stalk. Lower levels keep only the stalks that carry a whole head of flowers.
fn stalk_triangles(p: Plant, row: u32, size: f32, detail: u32) -> u32 {
    var shows = detail == 0u;
    if (row & TUBE) != 0u {
        shows |= p.flower == PETALS;
    } else if (row & FLOWERS) == 0u {
        shows &= has_stalk(p, size);
    } else {
        shows &= (row & FACE) != 0u;
    }
    return select(0u, 2u * SHOOT_SIDES, shows);
}
// The triangles of one blade, flower or bract.
fn blade_triangles(p: Plant, row: u32, detail: u32) -> u32 {
    if (row & TUBE) != 0u { return 0u; }
    if (row & FLOWERS) != 0u { return select(p.face_triangles, p.full_face_triangles, detail == 0u); }
    return select(p.blade_triangles, p.full_triangles, detail == 0u);
}
fn leaf_triangles(p: Plant, row: u32, size: f32, detail: u32) -> u32 {
    let blades = select(p.fingers, 1u, (row & FLOWERS) != 0u);
    return blades * blade_triangles(p, row, detail) + stalk_triangles(p, row, size, detail);
}
