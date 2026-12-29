// The leaves of a vine: where they grow, how they turn, how many share a spot, and how much light
// they get. Also counts the triangles of the vine. After ProcThreeTree 2.31.0, hanging/grow.js.
// See flora/LICENSE-TreeGen.

import package::vine_common::{
    turn, setup, arena, tallies, points, shoots, leaves, region, count, set_count, load, store,
    Leaf, Plant, plant, unit, flat_on, child, random, jitter, cell_key, unpack_way, pack_way, place_of,
    first_shoot_point, stem_at, has_stalk, STEM_LIVE, MARKS, KEYS, RANKS, LIST, OWNERS, POINT_COUNT,
    LEAF_COUNT, TRIANGLE_COUNT, KEEP, SITE_STATE, STAYS, SHADE, SHADE_MASK, LEAFY, UP, ROW, FLOWERS,
    ITEM_COUNT,
};
import package::vine_flowers::flower_parts;
import package::vine_light::light_at;
import package::vine_parts::{stem_triangles, shoot_triangles, leaf_triangles};

// As in src/vine.rs.
const MOST_POINTS: u32 = 262144u;
const MOST_LEAVES: u32 = 131072u;
const MOST_SHOOTS: u32 = 131072u;
const MOST_STEMS: u32 = 768u;

// The passes below treat the parts of flowers as leaves, and say where they differ.
//
// Marks the leaves at each point of the shoots.
@compute @workgroup_size(64)
fn mark_leaves(@builtin(global_invocation_id) id: vec3u) {
    if id.x > MOST_POINTS { return; }
    var n = 0u;
    if id.x < MOST_POINTS && (points[first_shoot_point() + id.x].w & LEAFY) != 0u {
        let shoot = shoots[(arena[region(OWNERS) + id.x] & 0x7fffffffu) - 1u];
        if shoot.live > 0u && atomicLoad(&tallies[SITE_STATE + shoot.site]) == STAYS {
            let kind = plant(shoot.flags & 15u);
            n = select(1u, 2u, kind.pair) + flower_parts(shoot, kind, first_shoot_point() + id.x - shoot.first);
        }
    }
    arena[region(MARKS) + id.x] = n;
}

@compute @workgroup_size(64)
fn unfold(@builtin(global_invocation_id) id: vec3u) {
    let marks = region(MARKS);
    if id.x == 0u {
        set_count(ITEM_COUNT, arena[marks + MOST_POINTS]);
        set_count(LEAF_COUNT, min(arena[marks + MOST_POINTS], MOST_LEAVES));
    }
    if id.x >= MOST_POINTS { return; }
    let first = arena[marks + id.x];
    let end = arena[marks + id.x + 1u];
    if first == end || first >= MOST_LEAVES { return; }
    if end > MOST_LEAVES {
        // The list is full. What is left of it stays empty.
        for (var i = first; i < MOST_LEAVES; i++) { leaves[i].kept = 0u; }
        return;
    }

    let owner = arena[region(OWNERS) + id.x];
    let slot = (owner & 0x7fffffffu) - 1u;
    let shoot = shoots[slot];
    let kind = plant(shoot.flags & 15u);
    let n = select(1u, 2u, kind.pair);
    let at = first_shoot_point() + id.x;
    let p = place_of(points[at]);
    let out = unpack_way(points[at].w);
    let along = unit(p - place_of(points[at - 1u]), UP);
    let beside = unit(cross(along, out), vec3f(1.0, 0.0, 0.0));
    let i = at - shoot.first;
    let t = f32(i) / f32(max(1u, shoot.steps));
    let young = pow(saturate((t - 0.72) / 0.28), 1.5);
    var hand = select(-1.0, 1.0, (owner & 0x80000000u) != 0u);
    for (var k = 0u; k < n; k++) {
        if n > 1u { hand = 1.0 - 2.0 * f32(k); }
        let key = child(shoot.key, 0x20000u + 2u * i + k);
        let r = random(key, 0u);
        let turned = jitter(key, 1u);
        let loose = jitter(key, 2u);
        let size = kind.size * (0.72 + 0.5 * r.x) * mix(1.0, 0.42, young);
        let side = beside * hand;

        // The blade shows its face to the light and lets the tip hang.
        let reach = unit(out + side * 0.75 - along * 0.1 + UP * 0.12, out);
        let stalk = kind.petiole * size * (0.7 + 0.6 * r.y);
        let face = unit(out + UP * (0.42 + 0.25 * loose.x) + side * 0.28 + turned * 0.27, out);
        let fall = vec3f(0.0, -0.82, 0.0) + side * (0.62 + 0.35 * loose.y) + out * 0.18 + along * 0.15;
        let tip = unit(flat_on(fall, face), unit(flat_on(along, face), side));
        leaves[first + k] = Leaf(p + reach * stalk, pack_way(face), p, pack_way(tip), pack_way(out),
            size, slot, shoot.flags & 15u, young, 0.88 + 0.24 * r.z, 1.0, 1u);
    }
}

// Lists the leaves by their cell and rank, for `thin_out`.
@compute @workgroup_size(64)
fn crowd_keys(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= count(LEAF_COUNT) { return; }
    let leaf = leaves[id.x];
    arena[region(LIST) + id.x] = id.x;

    // Flowers don't take the place of leaves. They all go in a cell of their own.
    let is_leaf = leaf.kept != 0u && (leaf.row & FLOWERS) == 0u;
    arena[region(KEYS) + id.x] = NO_CELL;
    arena[region(RANKS) + id.x] = 0u;
    if is_leaf {
        arena[region(KEYS) + id.x] = min(cell_key(leaf.foot, setup.crowd_cell) & 0xffffffu, NO_CELL - 1u);
        arena[region(RANKS) + id.x] = shoots[leaf.shoot].rank;
    }
}
const NO_CELL: u32 = 0xffffffu;

// Takes away the leaves that have too many others before them in their cell.
@compute @workgroup_size(64)
fn thin_out(@builtin(global_invocation_id) id: vec3u) {
    if id.x < setup.crowd_quota || id.x >= count(LEAF_COUNT) { return; }
    let leaf = arena[region(LIST) + id.x];
    let before = arena[region(LIST) + id.x - setup.crowd_quota];
    let cell = arena[region(KEYS) + leaf];
    if cell != NO_CELL && cell == arena[region(KEYS) + before] { leaves[leaf].kept = 0u; }
}

@compute @workgroup_size(64)
fn clear_shade(@builtin(global_invocation_id) id: vec3u) {
    if id.x <= SHADE_MASK { atomicStore(&tallies[SHADE + id.x], 0u); }
}

// Counts the leaves in each cell.
@compute @workgroup_size(64)
fn cast_shade(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= count(LEAF_COUNT) || leaves[id.x].kept == 0u { return; }
    // Thin petals cast no shade.
    if (leaves[id.x].row & FLOWERS) != 0u { return; }
    let cell = cell_key(leaves[id.x].at, setup.light_cell) & SHADE_MASK;
    atomicAdd(&tallies[SHADE + cell], plant(leaves[id.x].row).fingers);
}

@compute @workgroup_size(64)
fn light(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= count(LEAF_COUNT) || leaves[id.x].kept == 0u { return; }
    let leaf = leaves[id.x];
    let out = unpack_way(leaf.out);
    let is_flower = (leaf.row & FLOWERS) != 0u;
    var p = leaf.at;
    if is_flower { p = place_of(points[leaf.shoot]) + out * 0.03; }
    let light = light_at(p, out);
    leaves[id.x].light = light;
    // Shoots flower where the sun reaches them.
    if is_flower && light < 0.62 && leaf.young < 0.75 { leaves[id.x].kept = 0u; }
}

// Marks the triangles of each stem, then of each shoot, then of each leaf, at full detail with
// `turn.a` or else at the detail that is drawn.
@compute @workgroup_size(64)
fn mark_triangles(@builtin(global_invocation_id) id: vec3u) {
    if id.x > MOST_STEMS + MOST_SHOOTS + MOST_LEAVES { return; }
    let detail = select(setup.detail, 0u, turn.a != 0u);
    var n = 0u;
    if id.x < MOST_STEMS {
        n = stem_triangles(arena[stem_at(id.x) + STEM_LIVE], detail);
    } else if id.x < MOST_STEMS + MOST_SHOOTS {
        let shoot = shoots[id.x - MOST_STEMS];
        if shoot.live > 0u && atomicLoad(&tallies[SITE_STATE + shoot.site]) == STAYS {
            n = shoot_triangles(shoot.live, detail);
        }
    } else {
        let i = id.x - MOST_STEMS - MOST_SHOOTS;
        if i < count(LEAF_COUNT) && leaves[i].kept != 0u {
            n = leaf_triangles(plant(leaves[i].row & ROW), leaves[i].row, leaves[i].size, detail);
        }
    }
    arena[region(MARKS) + id.x] = n;
}

// Takes away random leaves where the vine still costs more than its budget.
@compute @workgroup_size(64)
fn trim(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= count(LEAF_COUNT) { return; }
    let bare = MOST_STEMS + MOST_SHOOTS;
    let wood = f32(arena[region(MARKS) + bare]);
    let green = f32(arena[region(MARKS) + bare + MOST_LEAVES]) - wood;
    let share = (f32(setup.budget) - wood) / max(1.0, green);
    // A flower goes with all its parts.
    let leaf = leaves[id.x];
    let own = select(id.x, MOST_LEAVES, (leaf.row & FLOWERS) != 0u);
    if share < 1.0 && random(child(leaf.shoot, own), 3u).x > 0.99 * share { leaves[id.x].kept = 0u; }
}

// Notes how many triangles the vine has.
@compute @workgroup_size(1)
fn finish() {
    set_count(TRIANGLE_COUNT, arena[region(MARKS) + MOST_STEMS + MOST_SHOOTS + MOST_LEAVES]);
}
