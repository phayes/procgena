// The pleated leaf of a fan palm. Its pleats join near the stalk and part into pointed
// fingers further out.
//
// The leaf lies level with its stalk at the origin and points along +X.

import package::flora_common::{p, UP, unit};
import package::flora_sprig_leaves::{above_petiole, cell_at};
import package::flora_sprig_mesh::{triangle, FROND};
import package::flora_sprig_organs::organ_length;
import package::surface::Point;

// The leaf spreads over this angle, in radians.
const SPREAD = 3.04;
// Rows of points where the fingers are joined and where they are free. Keep the total
// number of sections in step with `FAN_ROWS` in `src/flora/sprigs.rs`.
const JOINED = 2u;
const FREE = 2u;

// Picture of the withered leaves that hang below the crown.
const DRY = 3u;

// Whether the plant has fan leaves. `palm` in `flora_fronds.wesl` makes the same choice.
fn has_fans() -> bool {
    return p.s.pleated != 0u && p.s.organ != 10u;
}

// Number of fingers of the leaf in picture `tile`.
fn finger_count(tile: u32) -> f32 {
    return max(3.0, round(SPREAD * (p.s.fingers + f32(tile)) / 3.14159265));
}

// A point `t` of the way out along angle `a`. `ridge` is 1 on the fold of a pleat and 0
// between two pleats, and `lean` turns the surface to either side of the fold.
fn fan_point(tile: u32, t: f32, a: f32, ridge: f32, lean: f32) -> Point {
    let x = sin(a);
    let y = cos(a);
    let split = max(0.001, p.s.split);
    let free = max(0.0, (t - 1.0 + split) / split);
    let hang = select(select(0.073, 0.045, p.s.windmill != 0u), 0.167, p.s.washingtonia != 0u);

    let size = organ_length();
    let rise = t * (0.043 * ridge + 0.18 * x * x);
    let fall = t * t * (0.16 + p.droop * 0.28) + free * free * hang * (1.0 + sin(19.0 * a + f32(tile)));
    let place = size * vec3f(
        t * (0.11 + 0.76 * y),
        rise - fall,
        t * x * select(0.76, 0.49, tile == DRY),
    );
    let normal = unit(UP * (1.0 + 0.46 * t) + vec3f(0, 0, 0.33 * x + 0.36 * lean));

    // Stay on the painted leaf, whose veins then run outwards.
    let cell = cell_at(tile, above_petiole(0.4 + 0.48 * t * y), 0.7 * t * x);
    return Point(place, normal, vec3f(0.67 + 0.46 * t), cell, 2u);
}

// Adds the fan leaf in picture `tile`.
fn grow_fan(tile: u32) {
    let count = finger_count(tile);
    let half = 0.5 * SPREAD / count;
    let joined = 1.0 - max(0.001, p.s.split);
    for (var i = 0u; i < 2u * u32(count); i++) {
        // Each finger has a half on either side of its fold.
        let middle = (f32(i / 2u) + 0.5) * 2.0 * half - 0.5 * SPREAD;
        let way = f32(i % 2u) * 2.0 - 1.0;
        var fold: Point;
        var edge: Point;
        for (var j = 0u; j <= JOINED + FREE; j++) {
            var t = mix(0.002, joined, f32(j) / f32(JOINED));
            var width = 1.0;
            if j > JOINED {
                let free = f32(j - JOINED) / f32(FREE);
                t = mix(joined, 1.0, free);
                width = 1.0 - free * free;
            }
            let next_fold = fan_point(tile, t, middle, 1.0, way);
            let next_edge = fan_point(tile, t, middle + way * half * width, 1.0 - width, way);
            if j > 0u {
                triangle(fold, edge, next_edge, FROND, 0u);
                triangle(fold, next_edge, next_fold, FROND, 0u);
            }
            fold = next_fold;
            edge = next_edge;
        }
    }
}
