// A grid of points on the surface, to find the points near a place.
//
// The grid is a list of points sorted by the lowest bits of their cell's key, and the place in it
// where each key starts. Cells must be at least as wide as the distance to search.

import package::vine_common::{arena, cell_hash};

const KEYS_IN_GRID: u32 = 65536u;

// Where a grid is in `arena`, and the points that it holds.
struct Grid {
    keys: u32,
    list: u32,
    starts: u32,
    count: u32,
    width: f32,
}

// Walks over the points in the 27 cells around a place. Points of other cells may be among them,
// so check the distance.
struct Walk {
    middle: vec3i,
    cell: u32,
    at: u32,
    key: u32,
}
fn walk_around(grid: Grid, p: vec3f) -> Walk {
    return Walk(vec3i(floor(p / grid.width)), 0u, 0u, 0u);
}
// Moves on to the next point and returns its number, or `NOTHING` after the last one.
const NOTHING: u32 = 0xffffffffu;
fn next_near(grid: Grid, walk: ptr<function, Walk>) -> u32 {
    loop {
        // The next point of this cell.
        if (*walk).at > 0u && (*walk).at <= grid.count {
            let item = arena[grid.list + (*walk).at - 1u];
            if arena[grid.keys + item] == (*walk).key {
                (*walk).at += 1u;
                return item;
            }
        }

        // The next cell.
        let c = (*walk).cell;
        if c >= 27u { break; }
        let step = vec3i(vec3u(c % 3u, c / 3u % 3u, c / 9u)) - 1;
        (*walk).key = cell_hash((*walk).middle + step) & (KEYS_IN_GRID - 1u);
        (*walk).at = arena[grid.starts + (*walk).key];
        (*walk).cell = c + 1u;
    }
    return NOTHING;
}
