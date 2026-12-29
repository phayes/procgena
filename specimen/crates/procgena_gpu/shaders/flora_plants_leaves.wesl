// Draws the toothed and lobed leaves of `flora_leaf_halves` for the plants of `flora_plants`.
import package::flora_common::{p, reserve, unit, UP};
import package::flora_leaf_halves::{half_corner, lay_sheet, lobed_half, lobed_halves, lobed_size, row_corners, sheet, toothed_half, toothed_size, Half, Serrate};
import package::flora_lobes::Lobes;
import package::flora_plants_surfaces::{jitter, part, sample_at, store_vertex, tube, vary};

// Whether edges have teeth. Plants seen from further away go without.
fn has_teeth() -> bool { return p.lod == 0u; }

// Draws the half leaf that was built last.
fn fill_half(half: Half, crease: f32) {
    let corners = row_corners(half);
    let first = reserve(half.rows * corners);
    part(7u);
    for (var i = 0u; i < half.rows; i++) {
        for (var m = 0u; m < corners; m++) {
            let v = half_corner(half, crease, i, m);
            store_vertex(first + i * corners + m, sample_at(v.pos, v.normal, v.colour, 1u, v.uv.x, v.uv.y));
        }
    }
}

// A toothed leaflet from `at`, pointing along `dir`. For `half` and `outer`, see `toothed_half`.
fn toothed(at: vec3f, dir: vec3f, up: vec3f, size: f32, half: f32, outer: f32, s: Serrate, colour: vec3f) {
    lay_sheet(at, dir, up, size, colour * vary(0.2));
    sheet.fold = 0.2 + 0.1 * jitter();
    sheet.droop = 0.2 + 0.16 * jitter();
    for (var h = 0u; h < 2u; h++) {
        toothed_half(h, half, outer, s, has_teeth());
        fill_half(toothed_size(s, has_teeth()), s.crease);
    }
}

// Three or five toothed leaflets that spread from `at`. The largest, `size` long, points
// along `dir` on a stalk of its own that is `gap` times as long.
fn spray(at: vec3f, dir: vec3f, size: f32, half: f32, count: u32, gap: f32, s: Serrate, colour: vec3f) {
    let along = unit(dir);
    let side = unit(cross(along, UP));
    let up = cross(side, along);
    let foot = at + along * gap * size;
    if gap > 0.0 {
        tube(at, foot, 0.018 * size, 0.014 * size, colour, 4u);
    }
    toothed(foot, along, up, size, half, 0.0, s, colour);
    for (var k = 0u; k < count - 1u; k++) {
        let way = f32(k % 2u) * 2.0 - 1.0;
        let turn = select(1.2, 0.95 + 0.95 * f32(k / 2u), count > 3u) + 0.1 * jitter();
        let share = 0.88 - 0.22 * f32(k / 2u);
        toothed(at, along * cos(turn) + side * way * sin(turn) - up * 0.08, up, size * share, half, way, s, colour);
    }
}

// A leaf whose lobes spread from `at`, the longest along `dir`. For `rows` and `pleat`, see
// `lobed_half`.
fn lobed(at: vec3f, dir: vec3f, up: vec3f, size: f32, lobes: Lobes, rows: u32, crease: f32, pleat: f32, colour: vec3f) {
    lay_sheet(at, dir, up, size, colour * vary(0.2));
    sheet.cup = 0.1 + 0.1 * jitter();
    sheet.droop = 0.18 + 0.12 * jitter();
    let seed = 3.0 * jitter();
    for (var h = 0u; h < lobed_halves(lobes); h++) {
        lobed_half(h, lobes, rows, pleat, seed);
        fill_half(lobed_size(lobes, rows), crease);
    }
}
