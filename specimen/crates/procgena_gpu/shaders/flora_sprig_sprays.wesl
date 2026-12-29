// Leaf sprays cut from triangles: every leaf that `flora_leaf_spray.wesl` arranges, along the
// twig or stalk that carries them.
import package::flora_common::{p, unit, PI, LEAF_SPRIGS};
import package::flora_leaf_spray::{spray_bow, spray_leaf, spray_width, SprayLeaf, SINGLE_LEAF};
import package::flora_paint_common::p as paint;
import package::flora_spray::Blade;
import package::flora_sprig_mesh::{triangle, LEAF};
import package::surface::Point;

// Steps between rows of points along each leaf. Keep in step with `leaf_triangles` in
// `src/flora/sprigs.rs`.
fn spray_rows() -> u32 {
    if paint.spray.form == SINGLE_LEAF {
        return 20u;
    }
    return clamp(2u * p.pinnule_rows, 5u, 10u);
}

// Adds a whole spray to the current model. `leaf` numbers all of it as one leaf.
fn unfold_spray(blade: Blade, leaf: u32) {
    // The side of the spray that faces up, out of the plane that its twig and leaves are in.
    let flat = unit(cross(blade.side, blade.dir));
    let hand = select(-1.0, 1.0, dot(flat, blade.normal) >= 0.0);

    // The twig follows the leaves, as a tube with three sides.
    let parts = paint.spray.count + select(1u, 0u, paint.spray.form == SINGLE_LEAF);
    for (var i = 0u; i < parts; i++) {
        let twig = i == paint.spray.count;
        let rows = select(spray_rows(), 1u, twig);
        let sides = select(2u, 3u, twig);
        let shape = spray_leaf(i, blade.tile);

        // Two rows of up to four points.
        var points: array<Point, 8>;
        for (var j = 0u; j <= rows; j++) {
            let t = f32(j) / f32(rows);
            for (var k = 0u; k <= sides; k++) {
                points[k] = points[4u + k];
                if twig {
                    points[4u + k] = twig_point(blade, hand * flat, t, k);
                } else {
                    points[4u + k] = spray_point(blade, shape, i, t, f32(k) - 1.0, flat, hand);
                }
            }
            for (var c = 0u; j > 0u && c < 2u * sides; c++) {
                // Two triangles for each side.
                let k = c / 2u;
                let next = select(vec2u(5u, 4u), vec2u(1u, 5u), c % 2u == 0u);
                triangle(points[k], points[k + next.x], points[k + next.y], LEAF, leaf);
            }
        }
    }
}

// The point at a share `along` the rows of leaf `i`, on its middle or on the edge at `x` (-1
// or 1). `flat` is square to the spray, and points up if `hand` is 1 or down if it is -1.
fn spray_point(
    blade: Blade, shape: SprayLeaf, i: u32, along: f32, x: f32, flat: vec3f, hand: f32,
) -> Point {
    let up = flat * hand;
    let out = blade.side * cos(shape.roll) + up * sin(shape.roll);
    let ray = unit(blade.dir * cos(shape.angle) + out * sin(shape.angle));
    var normal = mix(up, blade.dir, paint.spray.whorl);
    normal = unit(normal - ray * dot(normal, ray));
    let across = cross(ray, normal) * hand;

    // Rows are closer together near the tip, to round it off. Run along the middle of the
    // teeth, and stay just inside the painted edge.
    let t = 0.35 * along + 0.65 * sin(0.5 * PI * along);
    let trim = select(0.97, 1.0 - 0.5 * paint.spray.tooth, paint.spray.teeth > 0.0);
    let edge = max(shape.half * spray_width(t) * trim, select(0.0008, 0.0045, t < 0.5));
    let side = x * edge + spray_bow(shape, i, t);

    let arch = shape.length * (paint.spray.arch * sin(PI * t) - paint.spray.curl * t * t);
    let ripple = 0.5 * paint.spray.wave * abs(x) * sin(2.0 * PI * paint.spray.waves * t + 1.3 * x + f32(i));
    let lift = arch + edge * (paint.spray.fold * abs(x) + ripple);
    let place = blade.dir * shape.foot + ray * (shape.length * t) + across * side + normal * lift;

    // Where the picture shows this point.
    let dir = vec2f(sin(shape.angle), cos(shape.angle));
    let reach = clamp(t, 0.004, 0.985) * shape.length;
    let spot = vec2f(0.0, shape.foot) + reach * dir + side * vec2f(dir.y, -dir.x);

    let soft = select(0.45, 0.75, p.sprigs == LEAF_SPRIGS);
    let tilted = unit(normal - across * (x * paint.spray.fold));
    let shading = unit(mix(tilted, blade.normal, soft));
    return Point(blade.base + blade.size * place, shading, blade.colour, spray_texel(blade.tile, spot), 2u);
}

// Point `k` of three around the twig or stalk that carries the leaves, at its foot (`t = 0`) or
// its end (`t = 1`).
fn twig_point(blade: Blade, up: vec3f, t: f32, k: u32) -> Point {
    let angle = 2.0 * PI * f32(k) / 3.0;
    let out = blade.side * cos(angle) + up * sin(angle);
    let radius = paint.spray.twig_width * (1.0 - 0.45 * t);
    let height = paint.spray.twig_end * t;
    let at = blade.base + blade.size * (blade.dir * height + out * radius);
    let spot = vec2f(0.5 * paint.spray.twig_width * cos(angle), max(0.01, 0.98 * height));
    return Point(at, out, blade.colour, spray_texel(blade.tile, spot), 2u);
}

// Texture coordinates of the spot `at` on picture `tile`, in lengths of the spray from the
// foot of its twig.
fn spray_texel(tile: u32, at: vec2f) -> vec2f {
    let cell = vec2f(0.5 + 0.495 * clamp(at.x / paint.spray.width, -1.0, 1.0), 0.005 + 0.99 * saturate(at.y));
    return (vec2f(f32(tile % 2u), f32(tile / 2u)) + cell) * 0.5;
}
