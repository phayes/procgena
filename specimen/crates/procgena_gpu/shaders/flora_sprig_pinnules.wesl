// Models of the leaflets that `flora_pinnules.wesl` describes.
import package::flora_common::p;
import package::flora_paint_common::p as paint;
import package::flora_pinnules::{pinnule_end, pinnule_half, pinnule_height, pinnule_reach, MIDRIB};
import package::flora_spray::Blade;
import package::flora_sprig_leaves::{above_petiole, leaf_point, leaf_triangle, STALK_FOOT};
import package::surface::Point;

// Sections along the midrib. Keep in step with `src/flora/sprigs.rs`.
const MIDRIB_STEPS: u32 = 4u;

// Adds one leaflet: a strip for its midrib and one for each pinnule, which ends in a point.
fn unfold_pinnules(blade: Blade, leaf: u32) {
    // Large crowns have one row of points fewer along each pinnule.
    let rows = select(2u, 3u, p.pinnule_rows >= 3u);
    let strips = 1u + 2u * u32(ceil(paint.pairs));
    for (var i = 0u; i < strips; i++) {
        // Some GPU compilers run out of stack space where these functions are called from
        // more than one place.
        let steps = select(rows, MIDRIB_STEPS, i == 0u);
        var last: array<Point, 2>;
        for (var j = 0u; j <= steps; j++) {
            let row = strip_row(i, j, steps, f32(blade.tile));
            var next: array<Point, 2>;
            for (var side = 0u; side < 2u; side++) {
                next[side] = leaf_point(blade, row[side].y, row[side].x);
            }
            let pointed = i > 0u && j == steps;
            for (var half = u32(pointed); half < 2u && j > 0u; half++) {
                var corner = last[1];
                if half == 0u {
                    corner = next[0];
                }
                leaf_triangle(last[0], corner, next[1], leaf);
            }
            last = next;
        }
    }
}

// The two edges of strip `i` at row `j` of `steps`: the distance from the midrib, then the
// height from the foot of the stalk (0) to the tip (1).
fn strip_row(i: u32, j: u32, steps: u32, variant: f32) -> array<vec2f, 2> {
    if i == 0u {
        let v = mix(STALK_FOOT, 0.995, f32(j) / f32(steps));
        return array<vec2f, 2>(vec2f(-MIDRIB, v), vec2f(MIDRIB, v));
    }
    let side = f32((i + 1u) % 2u) * 2.0 - 1.0;
    let pinnule = f32((i + 1u) / 2u);
    let along = select(array<f32, 4>(0.0, 0.5, 0.8, 1.0)[j], array<f32, 3>(0.0, 0.7, 1.0)[min(j, 2u)], steps == 2u);
    let t = along * pinnule_end();
    let half = select(pinnule_half(t), 0.0, j == steps);

    var row: array<vec2f, 2>;
    for (var edge = 0u; edge < 2u; edge++) {
        let k = pinnule + (2.0 * f32(edge) - 1.0) * half;
        // The edge climbs the further out it is, and pinnules are longest halfway up.
        var x = 0.0;
        for (var n = 0u; n < 6u; n++) {
            x = mix(x, t * pinnule_reach(pinnule_height(k, x, side, variant)), 0.7);
        }
        let height = saturate(pinnule_height(k, x, side, variant));
        row[edge] = vec2f(side * x, above_petiole(height));
    }
    return row;
}
