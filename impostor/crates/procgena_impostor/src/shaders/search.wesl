// Finds, for every texel of the drawn first level, a covered texel of its
// own view that is nearest by Chebyshev distance (diagonal steps count as
// one).

import package::atlas::Atlas;
import package::drawn::covered;
import constants::{LINE, NONE};

@group(0) @binding(0) var<uniform> atlas: Atlas;
// For each texel, the nearest covered texel of its view, as `y << 16 | x`
// within the view, or NONE. The row pass finds the nearest in the texel's
// own row; the column pass makes it the nearest in the view.
@group(0) @binding(4) var<storage, read_write> sources: array<u32>;

// One invocation per row of each view: sweeps the row from both ends.
@compute @workgroup_size(LINE)
fn rows_pass(@builtin(global_invocation_id) id: vec3u) {
    let y = id.x / atlas.views;
    let column = id.x % atlas.views;
    if y >= atlas.size {return;}
    let line = y * atlas.size + column * atlas.view;

    // Left to right: the last covered column so far.
    var last = NONE;
    for (var x = 0u; x < atlas.view; x++) {
        if covered(vec2i(vec2u(column * atlas.view + x, y))) {last = x;}
        sources[line + x] = last;
    }
    if last == NONE {return;}

    // Right to left: the next covered column, and the nearer of the two.
    // Ties go to the left.
    let row = (y % atlas.view) << 16u;
    var next = NONE;
    for (var x = atlas.view; x > 0u; x--) {
        let here = x - 1u;
        let before = sources[line + here];
        if before == here {next = here;}
        var nearest = before;
        if before == NONE || (next != NONE && next - here < here - before) {
            nearest = next;
        }
        sources[line + here] = row | nearest;
    }
}

// The Chebyshev distance from texel `p` to `source`, both within a view.
fn distance_to(p: vec2u, source: u32) -> u32 {
    let s = vec2u(source & 0xffffu, source >> 16u);
    let d = max(p, s) - min(p, s);
    return max(d.x, d.y);
}

// Texel `p`'s source, swapped for the source of whichever of the three
// texels of row `beside` next to it is nearer. `origin` is the view's
// first texel.
fn nearer(p: vec2u, beside: u32, origin: vec2u) -> u32 {
    let index = (origin.y + p.y) * atlas.size + origin.x + p.x;
    var best = sources[index];
    var best_distance = select(distance_to(p, best), NONE, best == NONE);
    let left = max(p.x, 1u) - 1u;
    let right = min(p.x + 1u, atlas.view - 1u);
    for (var x = left; x <= right; x++) {
        let candidate = sources[(origin.y + beside) * atlas.size + origin.x + x];
        if candidate == NONE {continue;}
        let d = distance_to(p, candidate);
        if d < best_distance {
            best = candidate;
            best_distance = d;
        }
    }
    return best;
}

// One workgroup per view: carries each row's sources down the view, then
// up, one row at a time.
@compute @workgroup_size(LINE)
fn columns_pass(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) lane: u32) {
    let origin = group.xy * atlas.view;
    for (var y = 1u; y < atlas.view; y++) {
        for (var x = lane; x < atlas.view; x += LINE) {
            let p = vec2u(x, y);
            sources[(origin.y + y) * atlas.size + origin.x + x] = nearer(p, y - 1u, origin);
        }
        storageBarrier();
    }
    for (var y = atlas.view - 1u; y > 0u; y--) {
        for (var x = lane; x < atlas.view; x += LINE) {
            let p = vec2u(x, y - 1u);
            sources[(origin.y + y - 1u) * atlas.size + origin.x + x] = nearer(p, y, origin);
        }
        storageBarrier();
    }
}
