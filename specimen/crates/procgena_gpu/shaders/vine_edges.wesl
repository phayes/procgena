// Finds the edges of level surfaces, over which strands fall. The way over the nearest edge follows
// ProcThreeTree 2.31.0, hanging/grow.js. See flora/LICENSE-TreeGen.

import package::vine_common::{
    setup, arena, region, count, set_count, load_spot, store_spot, Spot, SPOT_WORDS, cast_ray, child,
    random, MARKS, DISCS, CANDIDATES, STEM_DISC_COUNT, DISC_COUNT, UP, PI,
};

// The way from `p` to the nearest edge within `reach` where the surface drops away, or zero.
// `turned`, from 0 to 1, decides between edges that are as near.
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

// Rows and columns of the points that `seek_edges` looks at.
const SIDE: u32 = 64u;
// As in src/vine.rs.
const EDGE_DISCS: u32 = 4096u;

// Looks down on the host from above, and marks the points that lie on something level beside an
// edge. Keeps them in the list of candidates.
@compute @workgroup_size(64)
fn seek_edges(@builtin(global_invocation_id) id: vec3u) {
    if id.x > EDGE_DISCS { return; }
    var marked = false;
    if id.x < EDGE_DISCS {
        let key = child(setup.seed, 0x1000u + id.x);
        let r = random(key, 0u);
        let cell = (setup.high.xz - setup.low.xz) / f32(SIDE);
        let at = setup.low.xz + cell * (vec2f(f32(id.x % SIDE), f32(id.x / SIDE)) + r.xy);
        let hit = cast_ray(vec3f(at.x, setup.high.y + 0.05, at.y), -UP, setup.high.y - setup.low.y + 0.1);
        let wide = max(cell.x, cell.y);
        if hit.found && hit.n.y > 0.6 && hit.p.y > setup.ground + 0.15 {
            let edge = over_edge(hit.p + UP * 0.01, clamp(1.5 * wide, 0.31, 1.3), r.z);
            marked = dot(edge, edge) > 0.0;
        }
        // Discs of neighbouring points overlap.
        store_spot(region(CANDIDATES) + SPOT_WORDS * id.x,
            Spot(hit.p, hit.n, key, bitcast<u32>(clamp(0.75 * wide, 0.12, 5.0))));
    }
    arena[region(MARKS) + id.x] = select(0u, 1u, marked);
}

// Adds a disc for each marked point to those along the stems.
@compute @workgroup_size(64)
fn list_edges(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= EDGE_DISCS { return; }
    let marks = region(MARKS);
    let before = count(STEM_DISC_COUNT);
    if id.x == 0u { set_count(DISC_COUNT, before + arena[marks + EDGE_DISCS]); }
    let at = arena[marks + id.x];
    if at == arena[marks + id.x + 1u] { return; }
    store_spot(region(DISCS) + SPOT_WORDS * (before - setup.given_discs + at),
        load_spot(region(CANDIDATES) + SPOT_WORDS * id.x));
}
