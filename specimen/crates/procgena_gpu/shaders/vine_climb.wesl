// Woody stems that climb the host. They follow walls, corners and trunks, step over ledges and
// stop where the surface ends. After ProcThreeTree 2.31.0, hanging/climb.js. See
// flora/LICENSE-TreeGen.
//
// Stems grow one generation at a time: `climb`, `claim`, then `bud` for the next one. A stem sees
// only those of earlier generations, so the order in which the GPU runs them doesn't matter.

import package::vine_common::{
    turn, setup, tables, arena, tallies, points, region, count, set_count, load_spot, store_spot,
    Spot, SPOT_WORDS, Contact, cast_ray, nearest, unit, flat_on, child, random, jitter, cell_key,
    shuffle, Stem, load_stem, store_stem, stem_at, make_point, place_of, store, STEM_WORDS,
    BUD_WORDS, STEM_BUDS, STEM_LIVE, STEM_BUD_COUNT, STEM_RADIUS, STEM_GROWS, STEMS, BUDS, FEET,
    ROOTS, TAKEN, TAKEN_MASK, USED, UP, TAU, PI,
};

const STEP: f32 = 0.05;
const SURVEYED: u32 = 256u;
const MOST_ROOTS: u32 = 24u;
// Width of the cells that stems claim.
const CLAIM: f32 = 0.08;

// Finds a place on the host for each given root, or places all around the host's foot.
@compute @workgroup_size(64)
fn survey(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    let given = setup.from_foot == 0u;
    if i >= select(SURVEYED, setup.given_roots, given) { return; }
    let at = region(FEET) + SPOT_WORDS * i;
    let key = child(setup.seed, i) | 1u;

    // One ray inwards from the box around the host, or a ring of rays around a given point.
    var origin: vec3f;
    var way: vec3f;
    var far: f32;
    var tries = 1u;
    if given {
        let row = 8u * setup.plants + 2u * i;
        let p = tables[row].xyz;
        let n = unit(tables[row + 1u].xyz, UP);
        if n.y < 0.75 {
            let near = nearest(p + n * 0.02, 0.3);
            if near.found { store_spot(at, Spot(near.p, n, key, 0u)); }
            return;
        }
        // A point on the ground means the wall, trunk or rock beside it.
        origin = p + UP * 0.08;
        far = 0.8;
        tries = 24u;
    } else {
        let size = setup.high - setup.low;
        var along = (f32(i) + 0.5) / f32(SURVEYED) * 2.0 * (size.x + size.z);
        let y = max(setup.low.y, setup.ground) + STEP;
        if along < size.x {
            origin = vec3f(setup.low.x + along, y, setup.low.z - 0.05);
            way = vec3f(0.0, 0.0, 1.0);
        } else if along < size.x + size.z {
            along -= size.x;
            origin = vec3f(setup.high.x + 0.05, y, setup.low.z + along);
            way = vec3f(-1.0, 0.0, 0.0);
        } else if along < 2.0 * size.x + size.z {
            along -= size.x + size.z;
            origin = vec3f(setup.high.x - along, y, setup.high.z + 0.05);
            way = vec3f(0.0, 0.0, -1.0);
        } else {
            along -= 2.0 * size.x + size.z;
            origin = vec3f(setup.low.x - 0.05, y, setup.high.z - along);
            way = vec3f(1.0, 0.0, 0.0);
        }
        far = max(size.x, size.z) + 0.1;
    }

    // The nearest steep surface.
    var best = Contact(false, origin, UP, far);
    for (var k = 0u; k < tries; k++) {
        if tries > 1u {
            let a = f32(k) * TAU / f32(tries);
            way = vec3f(sin(a), 0.0, cos(a));
        }
        let hit = cast_ray(origin, way, best.distance);
        if hit.found && hit.n.y < 0.75 { best = hit; }
    }
    if best.found { store_spot(at, Spot(best.p, best.n, key, 0u)); }
}

// Picks the roots and starts their main stems, which fan out.
@compute @workgroup_size(1)
fn plant_roots() {
    let feet = region(FEET);
    let chosen = feet + SPOT_WORDS * SURVEYED;
    let start = u32(random(setup.seed, 71u).x * f32(SURVEYED));
    let given = setup.from_foot == 0u;
    var n = 0u;
    for (var k = 0u; k < SURVEYED && n < MOST_ROOTS; k++) {
        let i = select((k + start) % SURVEYED, k, given);
        let spot = load_spot(feet + SPOT_WORDS * i);
        if spot.key == 0u { continue; }
        var clear = true;
        for (var j = 0u; j < n && !given; j++) {
            let other = load_spot(chosen + SPOT_WORDS * j);
            clear &= distance(other.p, spot.p) > 1.6 * setup.climb_width;
        }
        if !clear { continue; }
        store_spot(chosen + SPOT_WORDS * n, spot);
        n += 1u;
    }
    set_count(ROOTS, n);

    let stems = select(2u, 3u, setup.climb_height > 1.5);
    let mains = f32(stems);
    for (var j = 0u; j < n; j++) {
        let root = load_spot(chosen + SPOT_WORDS * j);
        for (var i = 0u; i < stems; i++) {
            let key = child(root.key, i);
            let r = random(key, 0u);
            let lean = (f32(i) - (mains - 1.0) / 2.0) / mains * 1.6 + (r.x - 0.5) * 0.4;
            let tall = select(0.55 + 0.35 * r.y, 0.85 + 0.15 * r.y, i == 1u || stems < 3u);
            let way = unit(flat_on(UP, root.n), unit(cross(root.n, vec3f(1.0, 0.0, 0.0)), UP));
            let at = stem_at(3u * j + i);
            store_stem(at, Stem(root.p, root.n, way, lean, 0.0, setup.climb_height * tall,
                setup.climb_height * 1.8, root.p.y, key));
            arena[at + STEM_GROWS] = 1u;
        }
    }
}

// Whether a stem of an earlier generation passes through the cell of `p`.
fn met(p: vec3f) -> bool {
    let cell = cell_key(p, CLAIM);
    return atomicLoad(&tallies[TAKEN + (cell & TAKEN_MASK)]) == (cell | 1u);
}

// Grows the stems of generation `turn.a`.
@compute @workgroup_size(16)
fn climb(@builtin(global_invocation_id) id: vec3u) {
    let depth = turn.a;
    let generation = setup.generations[depth];
    if id.x >= generation.y { return; }
    let slot = generation.x + id.x;
    let at = stem_at(slot);
    if arena[at + STEM_GROWS] == 0u { return; }
    let stem = load_stem(at);
    let first = generation.w + id.x * generation.z;
    var p = stem.p;
    var n = stem.n;
    var way = stem.way;
    var side = stem.side;
    var level_for = 0.0;
    let start = random(stem.key, 1u);
    var next = 0.2 + 0.25 * start.x;
    var hand = select(-1.0, 1.0, start.y < 0.5);
    let phase = start.z * 9.0;
    var buds = 0u;
    var live = 1u;
    points[first] = make_point(p, n, USED);

    let limit = min(u32(ceil(stem.reach / STEP)), generation.z - 1u);
    for (var i = 1u; i <= limit; i++) {
        let height = p.y - stem.base;
        if height > stem.top { break; }
        let across = unit(cross(UP, n), way);
        let level = n.y > 0.75;
        if level {
            level_for += STEP;
            if level_for > 0.5 { break; }
        }

        // Light pulls a stem up, its lean keeps the fan open, and the edge of the fan turns it back.
        let away = side / setup.climb_width;
        let bend = stem.lean * (1.0 - saturate(away * sign(stem.lean))) - away * 0.6
            + 0.55 * sin(f32(i) * 0.21 + phase);
        let goal = select(UP + across * bend, way, level);
        way = unit(flat_on(way * 0.72 + goal * 0.28, n), way);
        let hit = cast_ray(p + n * 0.02, way, STEP + 0.03);
        let ahead = select(p + way * STEP, hit.p, hit.found);
        let near = nearest(ahead + n * 0.02, 0.14);
        if !near.found { break; }

        // Never turn onto the underside of a ledge or a branch. A boulder may lean out at its foot.
        if near.n.y < select(-0.55, -0.9, i < 12u && depth == 0u) { break; }
        let moved = distance(near.p, p);
        if moved < STEP * 0.15 { break; }
        side += dot(near.p - p, across);
        n = unit(n + near.n * 1.2, near.n);
        p = near.p;
        if p.y < setup.ground - 0.05 { break; }

        // A stem that meets another one usually ends there.
        let r = random(stem.key, 2u * i);
        if i > 5u && r.x < 0.35 && met(p) { break; }
        points[first + i] = make_point(p, n, USED);
        live = i + 1u;

        // Leave a bud for a side stem.
        next -= moved;
        if next < 0.0 && depth < 3u {
            let s = random(stem.key, 2u * i + 1u);
            next = (0.22 + 0.3 * r.y) * (1.0 + 0.5 * f32(depth));
            let angle = 0.55 + 0.5 * r.z;
            let beside = unit(cross(n, way), across);
            let turned = select(1.0, -1.0, dot(beside, across) < 0.0);
            if buds < STEM_BUDS {
                let bud = region(BUDS) + BUD_WORDS * (STEM_BUDS * slot + buds);
                store_stem(bud, Stem(p, n, unit(way + beside * (angle * 1.4 * hand), way),
                    stem.lean * 0.4 + hand * angle * turned, side,
                    height + (stem.top - height) * (0.6 + 0.4 * s.x),
                    max(0.25, stem.reach / select(1.0, 1.8, depth == 0u) * (0.3 + 0.3 * s.y)),
                    stem.base, child(stem.key, 1000u + buds)));
                buds += 1u;
            }
            hand = -hand;
        }
    }
    arena[at + STEM_LIVE] = select(0u, live, live >= 4u);
    arena[at + STEM_BUD_COUNT] = buds;
    let thin = pow(0.7, f32(depth));
    store(at + STEM_RADIUS, select(0.0022, 0.0045, depth == 0u) + 0.0032 * sqrt(f32(live) * STEP) * thin);
}

// Marks the cells that the stems of generation `turn.a` pass through.
@compute @workgroup_size(64)
fn claim(@builtin(global_invocation_id) id: vec3u) {
    let generation = setup.generations[turn.a];
    if id.x >= generation.y * generation.z { return; }
    let point = points[generation.w + id.x];
    if (point.w & USED) == 0u { return; }
    let cell = cell_key(place_of(point), CLAIM);
    atomicMax(&tallies[TAKEN + (cell & TAKEN_MASK)], cell | 1u);
}

// Turns the buds of generation `turn.a` into stems of the next one. When there are more buds than
// room, every stem gets its lowest ones first.
@compute @workgroup_size(1)
fn sprout() {
    let parents = setup.generations[turn.a];
    let to = setup.generations[turn.a + 1u];
    var n = 0u;
    for (var k = 0u; k < STEM_BUDS; k++) {
        var more = false;
        for (var i = 0u; i < parents.y && n < to.y; i++) {
            let slot = parents.x + i;
            if arena[stem_at(slot) + STEM_BUD_COUNT] <= k { continue; }
            more = true;
            let bud = region(BUDS) + BUD_WORDS * (STEM_BUDS * slot + k);
            let at = stem_at(to.x + n);
            for (var w = 0u; w < BUD_WORDS; w++) { arena[at + w] = arena[bud + w]; }
            arena[at + STEM_GROWS] = 1u;
            n += 1u;
        }
        if !more { break; }
    }
}
