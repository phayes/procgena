// The shoots of a vine: strands that fall, slide over edges and gather into tongues, and creeping
// shoots that keep to the surface. After ProcThreeTree 2.31.0, hanging/grow.js. See
// flora/LICENSE-TreeGen.
//
// Every starting point has three slots, for a creeping shoot and two strands. The slots after
// those are for the branches of strands.

import package::vine_common::{
    turn, setup, arena, tallies, points, shoots, region, count, set_count, load_spot, load, store,
    Spot, SPOT_WORDS, Shoot, Plant, plant, cast_ray, nearest, unit, flat_on, child, random, jitter,
    make_point, place_of, unpack_way, pack_way, first_shoot_point, MARKS, SITES, OWNERS, COVER_KEYS, COVER_LIST,
    COVER_STARTS, SITE_COUNT, POINT_COUNT, BRANCH_COUNT, COVER, KEEP, SPARSE, SPACING, SITE_STATE,
    STAYS, CREEPS, BRANCHES, HANGS, CLIMBS, USED, LEAFY, UP, PI,
};
import package::vine_grid::{Grid, NOTHING, walk_around, next_near};

// As in src/vine.rs.
const MOST_SITES: u32 = 32768u;
const SITE_SHOOTS: u32 = 98304u;
const MOST_BRANCHES: u32 = 32768u;
const MOST_POINTS: u32 = 262144u;

// Whether leaves should cover the surface at `p`.
fn covered(p: vec3f) -> bool {
    let grid = Grid(region(COVER_KEYS), region(COVER_LIST), region(COVER_STARTS), count(SITE_COUNT),
        load(region(0u) + COVER));
    var walk = walk_around(grid, p);
    loop {
        let other = next_near(grid, &walk);
        if other == NOTHING { break; }
        if distance(load_spot(region(SITES) + SPOT_WORDS * other).p, p) < grid.width { return true; }
    }
    return false;
}

// The way from `p` to the nearest edge within `reach` where the surface drops away, or zero.
fn over_edge(p: vec3f, reach: f32, turned: f32) -> vec3f {
    let distances = array<f32, 7>(0.05, 0.1, 0.18, 0.3, 0.5, 0.8, 1.2);
    var best = vec3f(0.0);
    var near = max(0.15, reach);
    for (var k = 0u; k < 12u; k++) {
        let a = turned * PI + f32(k) * PI / 6.0;
        let way = vec3f(cos(a), 0.0, sin(a));
        // How far the way is clear, then whether there is anything below it.
        var clear = 0.0;
        for (var j = 0u; j < 8u; j++) {
            let d = distances[max(j, 1u) - 1u];
            if j > 0u && (d >= near || d > clear) { break; }
            let level = j == 0u;
            let start = p + UP * 0.05 + way * select(d, 0.0, level);
            let hit = cast_ray(start,select(-UP, way, level), select(0.3, min(near, 1.2) + 0.01, level));
            if level {
                clear = hit.distance;
                continue;
            }
            if hit.found || setup.ground > p.y - 0.25 { continue; }
            near = d;
            best = way;
            break;
        }
    }
    return best;
}

// The plant's row for a starting point. Plants gather in drifts, and a shoot may still belong to
// its neighbour's kind.
fn pick_plant(tongue: u32, key: u32) -> u32 {
    let stray = select(0.0, 0.16, setup.plants > 1u) * jitter(key, 3u).x;
    var t = clamp(random(tongue, 1u).z + stray, 0.0, 0.9999) * setup.shares;
    for (var row = 0u; row < setup.plants; row++) {
        t -= plant(row).share;
        if t < 0.0 { return row; }
    }
    return setup.plants - 1u;
}

fn new_shoot(kind: Plant, site: u32, key: u32, limit: f32, flags: u32) -> Shoot {
    let step = clamp(kind.gap * 0.75, 0.016, 0.05);
    let creeps = (flags & CREEPS) != 0u;
    let thin = select(1.0, 0.7, (flags & BRANCHES) != 0u);
    var shoot: Shoot;
    shoot.key = key;
    shoot.site = site;
    shoot.flags = flags;
    shoot.limit = limit;
    shoot.step = step;
    shoot.steps = u32(ceil(limit / step));
    shoot.phase = random(key, 5u).z;
    shoot.radius = kind.stem * select(1.15, 1.5, creeps) * thin;
    return shoot;
}

// How far a shoot keeps from the surface.
fn clearance(kind: Plant, key: u32, creeps: bool) -> f32 {
    return 0.006 + kind.stem * 2.0 + select(0.02 * random(key, 5u).x, 0.0, creeps);
}

// Whether a strand that starts on a surface facing `n` leaves it like a wall. Others start on
// something level.
fn is_steep(n: vec3f) -> bool { return n.y < 0.6; }

// The way in which a strand sets out from a surface facing `n`. `edge` is the way to the nearest
// edge of a level surface, or zero.
fn strand_way(kind: Plant, key: u32, n: vec3f, edge: vec3f) -> vec3f {
    let s = random(key, 7u);
    let j = jitter(key, 8u);
    if is_steep(n) {
        return unit(n + UP * (0.5 * s.y * (1.2 - kind.droop)) + vec3f(j.x, 0.0, j.z) * 0.35, n);
    }
    // On a ledge or a planter, head for the nearest edge and spill over it.
    let loose = unit(vec3f(j.y, 0.0, s.z - 0.5), vec3f(1.0, 0.0, 0.0));
    let ahead = select(loose, edge, dot(edge, edge) > 0.0);
    return unit(ahead + UP * (0.25 + 0.4 * s.y) + vec3f(j.x, 0.0, j.z) * 0.25, ahead);
}

// Decides which shoots grow from each starting point.
@compute @workgroup_size(64)
fn plan(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= count(SITE_COUNT) { return; }
    let site = load_spot(region(SITES) + SPOT_WORDS * id.x);
    let middle = load_spot(region(SITES) + SPOT_WORDS * site.other);
    let row = pick_plant(middle.key, site.key);
    let kind = plant(row);
    let r = random(site.key, 1u);
    let slot = 3u * id.x;
    let rank = (site.key >> 20u) << 4u;

    // A creeping shoot.
    if kind.habit != HANGS {
        let key = child(site.key, 1u);
        var shoot = new_shoot(kind, id.x, key, 0.35 + 0.5 * r.x, row | CREEPS);
        let j = jitter(key, 6u);
        shoot.start = site.p + site.n * clearance(kind, key, true);
        shoot.out = pack_way(site.n);
        shoot.way = pack_way(unit(flat_on(vec3f(j.x, 0.55 + 0.75 * j.y, j.z), site.n),
            unit(cross(site.n, vec3f(1.0, 0.0, 0.0)), vec3f(0.0, 0.0, 1.0))));
        shoot.rank = rank;
        shoots[slot] = shoot;
    }
    if kind.habit == CLIMBS { return; }

    // Climbers hang where they run out of wall. The rest fall from everywhere.
    let ledge = site.n.y > 0.6 || !covered(site.p - UP * (3.0 * setup.spacing));
    if kind.habit != HANGS && r.y > select(0.3, 0.95, ledge) { return; }
    let strands = select(1u, 2u, (ledge || kind.habit == HANGS) && r.z < 0.7);
    let tongue = mix(1.0, 0.3 + 0.8 * pow(random(middle.key, 1u).x, 0.7), setup.uneven);
    let off = min(1.0, distance(site.p, middle.p) / setup.tongue);
    var edge = vec3f(0.0);
    if !is_steep(site.n) {
        edge = over_edge(site.p + site.n * 0.01, setup.length * tongue * 0.8, random(site.key, 2u).x);
    }
    for (var i = 0u; i < strands; i++) {
        // Most shoots stay short, so the curtain is dense above and ends in single strands.
        let key = child(site.key, 2u + i);
        let s = random(key, 7u);
        let limit = max(0.08, setup.length * tongue * (0.35 + 0.65 * pow(s.x, 0.8))
            * (1.0 - 0.3 * off * setup.uneven));
        var shoot = new_shoot(kind, id.x, key, limit, row);
        shoot.start = site.p + site.n * clearance(kind, key, false);
        shoot.out = pack_way(site.n);
        shoot.way = pack_way(strand_way(kind, key, site.n, edge));
        shoot.rank = rank + 4u * (i + 1u);
        shoots[slot + 1u + i] = shoot;
    }
}

// The points to set aside for a shoot. The room for leaves is as large as that for points, so a
// shoot with more leaves than points sets aside more.
fn room_for(shoot: Shoot) -> u32 {
    let kind = plant(shoot.flags & 15u);
    let leaves = select(0.5, 1.0, shoot.step >= kind.gap) * select(1.0, 2.0, kind.pair);
    return u32(ceil(f32(shoot.steps + 1u) * max(1.0, leaves)));
}
fn grows(shoot: Shoot) -> bool {
    return shoot.steps > 0u && atomicLoad(&tallies[SITE_STATE + shoot.site]) == STAYS;
}

// Marks the room that each of the `turn.b` shoots from slot `turn.a` on takes. With `turn.c`,
// counts what its branches will need too.
@compute @workgroup_size(64)
fn mark_room(@builtin(global_invocation_id) id: vec3u) {
    if id.x > turn.b { return; }
    var room = 0u;
    if id.x < turn.b {
        let shoot = shoots[turn.a + id.x];
        if grows(shoot) {
            room = room_for(shoot);
            if turn.c != 0u && (shoot.flags & CREEPS) == 0u {
                room = u32(f32(room) * (1.0 + 0.31 * shoot.limit));
            }
        }
    }
    arena[region(MARKS) + id.x] = room;
}

// Sets how far apart starting points must be for a vine whose cost is the total of the `turn.a`
// marks. Its cost may be `setup.budget` triangles, or `setup.point_budget` points with `turn.b`.
@compute @workgroup_size(1)
fn space_out() {
    let total = f32(arena[region(MARKS) + turn.a]);
    let most = f32(select(setup.budget, setup.point_budget, turn.b != 0u));
    let counts = region(0u);
    if total <= most {
        // Closer than any two of them are, so that all of them stay.
        if load(counts + KEEP) == 1.0 { store(counts + SPARSE, setup.spacing * 0.5); }
        return;
    }
    let keep = load(counts + KEEP) * sqrt(total / most);
    store(counts + KEEP, keep);
    store(counts + SPARSE, setup.spacing * keep);
}

// Gives each of the `turn.b` shoots from slot `turn.a` on its points. The first shoots have those
// up to `POINT_COUNT`; with `turn.c`, their branches follow.
@compute @workgroup_size(64)
fn place_shoots(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= turn.b { return; }
    let slot = turn.a + id.x;
    let marks = region(MARKS);
    var first = arena[marks + id.x];
    let room = arena[marks + id.x + 1u] - first;
    if turn.c != 0u { first += count(POINT_COUNT); }
    shoots[slot].first = first_shoot_point() + first;
    if room == 0u || first + room > MOST_POINTS { shoots[slot].steps = 0u; }
}
@compute @workgroup_size(1)
fn count_points() { set_count(POINT_COUNT, arena[region(MARKS) + turn.a]); }

// Grows the `turn.b` shoots from slot `turn.a` on.
@compute @workgroup_size(64)
fn grow(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= turn.b { return; }
    let slot = turn.a + id.x;
    let shoot = shoots[slot];
    if shoot.steps == 0u { return; }
    let kind = plant(shoot.flags & 15u);
    let creeps = (shoot.flags & CREEPS) != 0u;
    let site = load_spot(region(SITES) + SPOT_WORDS * shoot.site);
    let middle = load_spot(region(SITES) + SPOT_WORDS * site.other);
    let pull = 0.5 + random(middle.key, 1u).y;
    let clear = clearance(kind, shoot.key, creeps);
    let h = shoot.step;
    let start = random(shoot.key, 9u);
    let rise = 0.02 + (1.0 - kind.droop) * 0.22 * start.x;
    var p = shoot.start;
    let faces = unpack_way(shoot.out);
    var out = faces;
    var way = unpack_way(shoot.way);
    var wander = start.y * 9.0;
    var since = start.z * kind.gap;
    var travelled = 0.0;
    var idle = 0u;
    var hand = select(0u, 0x80000000u, (shoot.key & 1u) != 0u);
    var live = 0u;
    loop {
        // Leaves grow at regular distances.
        var flags = USED;
        if live > 0u && since >= kind.gap {
            since = 0.0;
            flags |= LEAFY;
            hand ^= 0x80000000u;
        }
        points[shoot.first + live] = make_point(p, out, flags);
        arena[region(OWNERS) + shoot.first - first_shoot_point() + live] = (slot + 1u) | hand;
        let i = live;
        live += 1u;
        if i == shoot.steps { break; }

        // Creeping shoots wind upwards. Strands bend down and lean together lower down, so that a
        // curtain breaks into tongues.
        wander += 0.17;
        if creeps {
            let across = unit(cross(UP, out), vec3f(1.0, 0.0, 0.0));
            way = unit(flat_on(way + across * (0.22 * sin(wander + shoot.phase * 30.0)) + UP * 0.05, out), way);
        } else {
            if travelled >= rise { way.y -= kind.droop * h * 13.0; }
            way += vec3f(sin(wander * 1.7 + shoot.phase * 9.0), 0.0, cos(wander * 1.3 + shoot.phase * 17.0)) * 0.05;
            let lean = vec3f(middle.p.x - p.x, 0.0, middle.p.z - p.z);
            way = unit(way + flat_on(lean, out) * (3.2 * h * pull * min(1.0, travelled * 1.4)), -UP);
        }

        // Slide over what is in the way.
        var next = p + way * h;
        let hit = cast_ray(p, way, h + clear);
        if hit.found {
            next = hit.p + hit.n * clear;
            way = unit(flat_on(way, hit.n), unit(cross(hit.n, vec3f(1.0, 0.0, 0.0)), -UP));
            if !creeps && hit.n.y > 0.6 {
                // Trail for a while where a strand lands on something level.
                idle += 1u;
                if f32(idle) > 10.0 + 14.0 * random(shoot.key, 16u + i).x { break; }
            }
        }

        // Keep off the surface, and turn the leaves away from it.
        let near = nearest(next, select(0.22, 0.12, creeps));
        if near.found {
            if near.distance < clear || creeps { next = near.p + near.n * clear; }
            // The underside of a ledge must not turn the leaves of a curtain face down.
            if creeps {
                out = unit(out + near.n * 0.6, near.n);
            } else {
                if near.n.y > -0.3 { out = unit(out + near.n * 0.35, near.n); }
                let into = dot(way, near.n);
                if into < 0.0 && near.distance < clear * 2.0 { way = unit(way - near.n * into, way); }
            }
        } else if creeps {
            break;
        } else {
            // Away from any wall, leaves turn to the outside of their own tongue.
            let away = vec3f(next.x - middle.p.x, 0.0, next.z - middle.p.z);
            let level = unit(vec3f(faces.x, 0.0, faces.z), vec3f(0.0));
            out = unit(out + unit(level + away * 5.0, out) * 0.12, out);
        }
        if next.y < setup.ground + clear { break; }
        if creeps && !covered(next) {
            idle += 1u;
            if idle > 2u { break; }
            way = unit(flat_on(site.p - next, out), way);
        }
        let moved = distance(next, p);
        if moved < h * 0.05 { break; }
        travelled += moved;
        since += moved;
        p = next;
    }
    shoots[slot].live = select(0u, live, live >= 3u);
}

// Whether a strand branches at its point `i`.
fn branches_at(shoot: Shoot, i: u32) -> bool {
    let t = f32(i) / f32(max(1u, shoot.steps));
    return t > 0.08 && t < 0.7 && random(shoot.key, 0x10000u + i).x < shoot.step * 1.5;
}

// Marks the branches of each strand.
@compute @workgroup_size(64)
fn mark_branches(@builtin(global_invocation_id) id: vec3u) {
    if id.x > SITE_SHOOTS { return; }
    var n = 0u;
    if id.x < SITE_SHOOTS {
        let shoot = shoots[id.x];
        if (shoot.flags & CREEPS) == 0u {
            for (var i = 1u; i < shoot.live; i++) { n += select(0u, 1u, branches_at(shoot, i)); }
        }
    }
    arena[region(MARKS) + id.x] = n;
}

@compute @workgroup_size(64)
fn branch(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= SITE_SHOOTS { return; }
    let marks = region(MARKS);
    let end = arena[marks + id.x + 1u];
    var at = arena[marks + id.x];
    if at == end { return; }
    let strand = shoots[id.x];
    let kind = plant(strand.flags & 15u);
    for (var i = 1u; i < strand.live && at < min(end, MOST_BRANCHES); i++) {
        if !branches_at(strand, i) { continue; }
        let key = child(strand.key, 100u + i);
        let r = random(key, 7u);
        let t = f32(i) / f32(max(1u, strand.steps));
        let limit = max(0.08, strand.limit * (1.0 - t) * (0.35 + 0.4 * r.x));
        var shoot = new_shoot(kind, strand.site, key, limit, strand.flags | BRANCHES);
        let point = points[strand.first + i];
        let out = unpack_way(point.w);
        shoot.start = place_of(point);
        shoot.out = pack_way(out);
        var edge = vec3f(0.0);
        if !is_steep(out) { edge = over_edge(shoot.start, limit * 0.8, random(key, 2u).x); }
        shoot.way = pack_way(strand_way(kind, key, out, edge));
        shoot.rank = strand.rank - 1u - (i & 1u);
        shoots[SITE_SHOOTS + at] = shoot;
        at += 1u;
    }
}
