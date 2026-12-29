// Chooses where the shoots of a vine start: evenly spaced points over the discs that its leaves
// cover. After ProcThreeTree 2.31.0, hanging/grow.js. See flora/LICENSE-TreeGen.
//
// Every point has a random rank. In each round, the points that have the highest rank among
// their undecided neighbours stay, and then their neighbours go. That chooses the same points as
// looking at them one by one, from the highest rank down.

import package::vine_common::{
    turn, setup, tables, arena, tallies, points, region, count, set_count, load_spot, store_spot,
    store, load, load3, Spot, SPOT_WORDS, cast_ray, nearest, unit, child, random, cell_key,
    unpack_way, stem_at, place_of, STEM_LIVE, USED, UP, TAU, PI, MARKS, DISCS, CANDIDATES,
    SITES, CANDIDATE_STATE, TONGUE_STATE, UNDECIDED, STAYS, GOES, STEM_DISC_COUNT, DISC_COUNT, CANDIDATE_COUNT,
    SITE_COUNT, SPACING, TONGUE, COVER, KEEP, SPARSE, first_shoot_point,
};
import package::vine_grid::{Grid, KEYS_IN_GRID, NOTHING, walk_around, next_near};

// As in src/vine.rs.
const STEM_DISCS: u32 = 6000u;
const EDGE_DISCS: u32 = 4096u;
const MOST_CANDIDATES: u32 = 131072u;
const MOST_SITES: u32 = 32768u;

@compute @workgroup_size(1)
fn begin() {
    let counts = region(0u);
    store(counts + SPACING, setup.spacing);
    store(counts + TONGUE, setup.tongue);
    store(counts + COVER, setup.spacing * 1.7);
    store(counts + KEEP, 1.0);
    store(counts + SPARSE, setup.spacing * 0.5);
}

// Marks the points of the stems of generation `turn.a` around which leaves grow. Leaves thin out
// at the old foot of the plant.
@compute @workgroup_size(64)
fn mark_discs(@builtin(global_invocation_id) id: vec3u) {
    let generation = setup.generations[turn.a];
    let points_here = generation.y * generation.z;
    if id.x > points_here { return; }
    let mark = region(MARKS) + generation.w + id.x;
    if id.x == points_here {
        // One more after the last, for the total.
        if turn.a == 3u { arena[mark] = 0u; }
        return;
    }
    let i = id.x % generation.z;
    let stem = stem_at(generation.x + id.x / generation.z);
    var covers = i % 2u == 0u && i >= select(2u, 4u, turn.a == 0u) && i < arena[stem + STEM_LIVE];
    if covers && turn.a == 0u && setup.climb_height > 1.0 {
        let height = place_of(points[generation.w + id.x]).y - load(stem + 9u);
        covers = height >= 0.12 + 0.1 * sin(f32(i));
    }
    arena[mark] = select(0u, 1u, covers);
}

// Lists a disc for each marked point, or for as many as fit, evenly spread.
@compute @workgroup_size(64)
fn list_discs(@builtin(global_invocation_id) id: vec3u) {
    let all = first_shoot_point();
    let marks = region(MARKS);
    let total = arena[marks + all];
    if id.x == 0u {
        let discs = setup.given_discs + min(total, STEM_DISCS);
        set_count(STEM_DISC_COUNT, discs);
        set_count(DISC_COUNT, discs);
    }
    if id.x >= all || arena[marks + id.x + 1u] == arena[marks + id.x] { return; }
    var at = arena[marks + id.x];
    if total > STEM_DISCS {
        let own = at * STEM_DISCS / total;
        if at > 0u && (at - 1u) * STEM_DISCS / total == own { return; }
        at = own;
    }

    var depth = 0u;
    while depth < 3u && id.x >= setup.generations[depth + 1u].w { depth += 1u; }
    let generation = setup.generations[depth];
    let own = id.x - generation.w;
    let live = arena[stem_at(generation.x + own / generation.z) + STEM_LIVE];
    let left = f32(live - own % generation.z);
    let wide = min(0.24, 0.055 + 0.045 * setup.climb_width);
    let radius = max(0.05, wide * (0.65 + 0.35 * min(1.0, left / 12.0)));
    let point = points[id.x];
    store_spot(region(DISCS) + SPOT_WORDS * at,
        Spot(place_of(point), unpack_way(point.w), child(id.x, 11u), bitcast<u32>(radius)));
}

// Disc number `i`: the given ones, then those along the stems, then those along edges.
fn disc(i: u32) -> Spot {
    if i < setup.given_discs {
        let row = tables[setup.discs_at + 2u * i];
        let n = unit(tables[setup.discs_at + 2u * i + 1u].xyz, UP);
        return Spot(row.xyz, n, child(i, 12u), bitcast<u32>(row.w));
    }
    return load_spot(region(DISCS) + SPOT_WORDS * (i - setup.given_discs));
}

// Counts the points to try on each disc.
@compute @workgroup_size(64)
fn measure(@builtin(global_invocation_id) id: vec3u) {
    let most = setup.given_discs + STEM_DISCS + EDGE_DISCS;
    if id.x > most { return; }
    var tries = 0u;
    if id.x < count(DISC_COUNT) {
        let r = bitcast<f32>(disc(id.x).other);
        tries = u32(ceil(9.0 * PI * r * r / (setup.spacing * setup.spacing)));
    }
    arena[region(MARKS) + id.x] = tries;
}

// Drops random points of the discs on the surface.
@compute @workgroup_size(64)
fn scatter(@builtin(global_invocation_id) id: vec3u) {
    let marks = region(MARKS);
    let discs = setup.given_discs + STEM_DISCS + EDGE_DISCS;
    let total = arena[marks + discs];
    let tries = min(total, MOST_CANDIDATES);
    if id.x == 0u { set_count(CANDIDATE_COUNT, tries); }
    if id.x >= tries { return; }
    let number = min(total - 1u, u32(f32(id.x) * max(1.0, f32(total) / f32(MOST_CANDIDATES))));

    // The last disc that starts at or before this number.
    var low = 0u;
    var high = discs;
    while high - low > 1u {
        let middle = (low + high) / 2u;
        if arena[marks + middle] <= number { low = middle; } else { high = middle; }
    }
    let around = disc(low);
    let radius = bitcast<f32>(around.other);
    let key = child(around.key, number - arena[marks + low]);

    // A point of the disc, dropped along its normal.
    let r = random(key, 0u);
    let side = unit(cross(around.n, select(UP, vec3f(1.0, 0.0, 0.0), abs(around.n.y) > 0.9)), UP);
    let other = cross(around.n, side);
    let q = TAU * r.x;
    let p = around.p + (side * cos(q) + other * sin(q)) * radius * sqrt(r.y);
    let above = p + around.n * (radius * 0.5 + 0.02);
    var hit = cast_ray(above, -around.n, radius + 0.04);
    if !hit.found { hit = nearest(above, radius * 0.5 + 0.04 + setup.spacing * 0.5); }
    let lands = hit.found && distance(hit.p, around.p) <= radius * 1.05 && hit.p.y > setup.ground - 0.02;
    store_spot(region(CANDIDATES) + SPOT_WORDS * id.x, Spot(hit.p, hit.n, key, 0u));
    atomicStore(&tallies[CANDIDATE_STATE + id.x], select(GOES, UNDECIDED, lands));
}

// The passes below work on any list of spots: `turn.a` is where the list starts and `turn.b` the
// count that holds its length. `turn.c` is the count that holds the width of the grid's cells,
// which is also the least distance between two points that stay. `turn.d`, `turn.e` and `turn.f`
// are the grid's keys, list and starts, and `turn.g` is where the states are in `tallies`.
fn turn_grid() -> Grid {
    return Grid(turn.d, turn.e, turn.f, count(turn.b), load(region(0u) + turn.c));
}

@compute @workgroup_size(64)
fn grid_keys(@builtin(global_invocation_id) id: vec3u) {
    if id.x < KEYS_IN_GRID { arena[turn.f + id.x] = 0u; }
    let grid = turn_grid();
    if id.x >= grid.count { return; }
    let p = load3(turn.a + SPOT_WORDS * id.x);
    arena[turn.d + id.x] = cell_key(p, grid.width) & (KEYS_IN_GRID - 1u);
    arena[turn.e + id.x] = id.x;
}

@compute @workgroup_size(64)
fn grid_starts(@builtin(global_invocation_id) id: vec3u) {
    let grid = turn_grid();
    if id.x >= grid.count { return; }
    let key = arena[turn.d + arena[turn.e + id.x]];
    if id.x == 0u || arena[turn.d + arena[turn.e + id.x - 1u]] != key {
        arena[turn.f + key] = id.x + 1u;
    }
}

// Whether `a` comes before `b`: it has the higher rank.
fn before(a: u32, b: u32) -> bool {
    let ranks = vec2u(arena[turn.a + SPOT_WORDS * a + 4u], arena[turn.a + SPOT_WORDS * b + 4u]);
    return ranks.x > ranks.y || (ranks.x == ranks.y && a < b);
}

// Gives every point the state `turn.h`.
@compute @workgroup_size(64)
fn set_states(@builtin(global_invocation_id) id: vec3u) {
    if id.x < count(turn.b) { atomicStore(&tallies[turn.g + id.x], turn.h); }
}

@compute @workgroup_size(64)
fn accept(@builtin(global_invocation_id) id: vec3u) {
    let grid = turn_grid();
    if id.x >= grid.count || atomicLoad(&tallies[turn.g + id.x]) != UNDECIDED { return; }
    let p = load3(turn.a + SPOT_WORDS * id.x);
    var walk = walk_around(grid, p);
    loop {
        let other = next_near(grid, &walk);
        if other == NOTHING { break; }
        if other == id.x || atomicLoad(&tallies[turn.g + other]) == GOES { continue; }
        if before(other, id.x) && distance(load3(turn.a + SPOT_WORDS * other), p) < grid.width { return; }
    }
    atomicStore(&tallies[turn.g + id.x], STAYS);
}

@compute @workgroup_size(64)
fn reject(@builtin(global_invocation_id) id: vec3u) {
    let grid = turn_grid();
    if id.x >= grid.count || atomicLoad(&tallies[turn.g + id.x]) != UNDECIDED { return; }
    let p = load3(turn.a + SPOT_WORDS * id.x);
    var walk = walk_around(grid, p);
    loop {
        let other = next_near(grid, &walk);
        if other == NOTHING { return; }
        if atomicLoad(&tallies[turn.g + other]) != STAYS { continue; }
        if distance(load3(turn.a + SPOT_WORDS * other), p) < grid.width { break; }
    }
    atomicStore(&tallies[turn.g + id.x], GOES);
}

// Marks the candidates that stay.
@compute @workgroup_size(64)
fn mark_sites(@builtin(global_invocation_id) id: vec3u) {
    if id.x > MOST_CANDIDATES { return; }
    var stays = false;
    if id.x < count(CANDIDATE_COUNT) {
        stays = atomicLoad(&tallies[CANDIDATE_STATE + id.x]) == STAYS;
    }
    arena[region(MARKS) + id.x] = select(0u, 1u, stays);
}

// Lists the starting points, or as many as fit, evenly spread.
@compute @workgroup_size(64)
fn list_sites(@builtin(global_invocation_id) id: vec3u) {
    let marks = region(MARKS);
    let total = arena[marks + MOST_CANDIDATES];
    if id.x == 0u { set_count(SITE_COUNT, min(total, MOST_SITES)); }
    if id.x >= MOST_CANDIDATES || arena[marks + id.x + 1u] == arena[marks + id.x] { return; }
    var at = arena[marks + id.x];
    if total > MOST_SITES {
        let own = u32(f32(at) * f32(MOST_SITES) / f32(total));
        if at > 0u && u32(f32(at - 1u) * f32(MOST_SITES) / f32(total)) == own { return; }
        at = own;
    }
    store_spot(region(SITES) + SPOT_WORDS * at, load_spot(region(CANDIDATES) + SPOT_WORDS * id.x));
}

// Gives each starting point the closest middle of a tongue. The grid must hold the starting
// points, in cells as wide as a tongue.
@compute @workgroup_size(64)
fn join_tongues(@builtin(global_invocation_id) id: vec3u) {
    let grid = turn_grid();
    if id.x >= grid.count { return; }
    let p = load3(turn.a + SPOT_WORDS * id.x);
    var best = id.x;
    var reach = 1e9;
    var walk = walk_around(grid, p);
    loop {
        let other = next_near(grid, &walk);
        if other == NOTHING { break; }
        if atomicLoad(&tallies[TONGUE_STATE + other]) != STAYS { continue; }
        let d = distance(load3(turn.a + SPOT_WORDS * other), p);
        if d < reach || (d == reach && other < best) {
            reach = d;
            best = other;
        }
    }
    arena[turn.a + SPOT_WORDS * id.x + 5u] = best;
}
