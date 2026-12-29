// How a cut face of a fruit or vegetable rises and sinks: stones that stand out of the flesh,
// and the hollows of coconuts, peppers and squash. After ProcThreeTree 2.31.0,
// nature/produce-flesh.js. See fruit/LICENSE-TreeGen.
import package::produce_figure::{f, read, PI, WEDGE, SLICE, PEACH, MANGO, AVOCADO, LYCHEE, COCONUT,
    PUMPKIN, BUTTERNUT, PEPPER, CHILLI};

// A stone: half its width, half its height, its middle as a share of the height, and how far it
// stands out.
fn stone() -> vec4f {
    switch f.form {
        case PEACH: { return vec4f(1.15, 1.6, 0.5, 0.55); }
        case MANGO: { return vec4f(1.75, 4.0, 0.5, 0.35); }
        case AVOCADO: { return vec4f(1.65, 1.85, 0.37, 1.5); }
        case LYCHEE: { return vec4f(0.72, 1.05, 0.5, 0.5); }
        default: { return vec4f(0.0); }
    }
}
// The hollow of a squash: thickness of the flesh, depth on a half, middle as a share of the
// height and half its height.
fn squash() -> vec4f {
    if f.form == PUMPKIN { return vec4f(3.1, 2.6, 0.5, f.top * 0.34); }
    return vec4f(1.9, 1.0, 0.23, 3.4);
}
const COCONUT_FLESH=1.45;

fn squared(x: f32) -> f32 { return x * x; }

// The radius of an oval at the height `y` from its middle. A larger `power` makes it boxier,
// and `end` sharpens its two tips. A blunt tip would tear a coarse mesh into corners.
fn ellipse(wide: f32, tall: f32, y: f32, end: f32, power: f32) -> f32 {
    return wide * pow(max(0.0, 1.0 - pow(abs(y / tall), power)), end);
}

// Whether the inside has a stone's bed or a hollow, whose wall a wedge shows.
fn has_bed() -> bool { return has_hole() || stone().x > 0.0; }
fn has_hole() -> bool {
    return f.form == COCONUT || f.form == PUMPKIN || f.form == BUTTERNUT || f.form == PEPPER || f.form == CHILLI;
}
// The radius of the inner wall at the height `y`, where the skin has the radius `r`. `end` is
// the sharpness of its tips, or 0 for the usual one.
fn hole(y: f32, r: f32, end: f32) -> f32 {
    let tip = select(end, 0.5, end == 0.0);
    switch f.form {
        case COCONUT: {
            return ellipse(f.wide - COCONUT_FLESH, f.top / 2.0 - COCONUT_FLESH, y - f.top / 2.0, tip, 2.0);
        }
        case PUMPKIN, BUTTERNUT: {
            let s = squash();
            return min(r * (1.0 - 0.7 * s.x / f.wide), ellipse(f.wide - s.x, s.w, y - f.top * s.z, tip, 2.0));
        }
        case PEPPER: {
            return min(r - 0.72, ellipse(f.wide, f.top * 0.42, y - f.top * 0.48, select(end, 0.25, end == 0.0), 4.0));
        }
        case CHILLI: { return min(0.76 * r, ellipse(f.wide, f.top * 0.36, y - f.top * 0.58, tip, 2.0)); }
        default: { return 0.0; }
    }
}
// As `hole`, for the wall that a wedge shows: a hollow or the bed of a stone.
fn bed(y: f32, r: f32, end: f32) -> f32 {
    if has_hole() { return hole(y, r, end); }
    let s = stone();
    return ellipse(s.x, s.y, y - f.top * s.z, select(end, 0.5, end == 0.0), 2.0);
}

// How far the face of a cut from end to end rises out of its plane, at the distance `x` from the
// axis and the height `y`. `s` is 0 on the middle line and 1 at the skin.
fn relief(s: f32, x: f32, y: f32) -> f32 {
    let taper = min(1.0, (1.0 - s) * 5.0);
    switch f.form {
        case PEACH, MANGO, AVOCADO, LYCHEE: {
            let e = stone();
            let d = 1.0 - squared(x / e.x) - squared((y - f.top * e.z) / e.y);
            return e.w * sqrt(max(0.0, d));
        }
        case COCONUT: {
            let mid = f.top / 2.0;
            let wide = f.wide - COCONUT_FLESH;
            let d = 1.0 - squared(x / wide) - squared((y - mid) / (mid - COCONUT_FLESH));
            return -wide * sqrt(max(0.0, d)) * 0.92 * taper;
        }
        case PUMPKIN, BUTTERNUT: {
            let e = squash();
            let d = 1.0 - squared(x / (f.wide - e.x)) - squared((y - f.top * e.z) / e.w);
            return -e.y * sqrt(max(0.0, d)) * taper;
        }
        case PEPPER: {
            let room = 1.0 - squared(squared(x / (f.wide - 0.7)) + squared((y - f.top * 0.48) / (f.top * 0.42)));
            let heart = max(0.0, 1.0 - squared(x / 1.5) - squared((y - f.top * 0.82) / 2.1));
            return select(0.0, -(2.3 * sqrt(max(0.0, room)) * (1.0 - heart) + 0.1) * taper, room > 0.0);
        }
        case CHILLI: {
            let room = 1.0 - squared(x / (f.wide * 0.78)) - squared((y - f.top * 0.58) / (f.top * 0.36));
            return -0.42 * f.wide * sqrt(max(0.0, room)) * min(1.0, (1.0 - s) * 4.0) * (1.0 - 0.7 * exp(-squared(x / 0.15)));
        }
        default: { return 0.0; }
    }
}

// How far the face of a cut across at the place `t` rises, at the distance `x` from the axis.
fn dish(s: f32, x: f32, t: f32) -> f32 {
    let y = read(t).y;
    switch f.form {
        case PEACH, MANGO, AVOCADO, LYCHEE: {
            let e = stone();
            return e.w * sqrt(max(0.0, 1.0 - squared((y - f.top * e.z) / e.y) - squared(x / e.x)));
        }
        case COCONUT: {
            let mid = f.top / 2.0;
            let up = (y - mid) / (mid - COCONUT_FLESH);
            let d = 1.0 - up * up - squared(x / (f.wide - COCONUT_FLESH));
            return select(0.0, -(mid - COCONUT_FLESH) * (sqrt(max(0.0, d)) * 0.92 + max(0.0, up) * 0.9), d > 0.0);
        }
        case PUMPKIN, BUTTERNUT: {
            let e = squash();
            let d = 1.0 - squared(x / (f.wide - e.x)) - squared((y - f.top * e.z) / e.w);
            return -e.y * 1.3 * sqrt(max(0.0, d));
        }
        case PEPPER: {
            // The wall follows the furrows, and the hollow narrows with the fruit below.
            let radius = x / max(s, 1e-3);
            let room = 1.0 - squared(squared(s / (1.0 - 0.72 / select(radius, 1.0, radius == 0.0))));
            return -2.7 * sqrt(max(0.0, room)) * (1.0 - 0.5 * max(0.0, 1.0 - squared(x / 1.2)));
        }
        case CHILLI: {
            return -0.5 * f.wide * sqrt(max(0.0, 1.0 - squared(squared(x / (f.wide * 0.78)))));
        }
        default: { return 0.0; }
    }
}

// Whether both faces of a slice open into the hollow, which makes it a ring.
fn pierced() -> bool {
    if f.cut != SLICE || !has_hole() { return false; }
    let ends = vec2f(f.start, f.end);
    if any(ends <= vec2f(0.0)) || any(ends >= vec2f(1.0)) { return false; }
    let low = read(ends.x);
    let high = read(ends.y);
    return min(hole(low.y, low.x, 0.0), hole(high.y, high.x, 0.0)) > 0.15 * f.wide;
}

// The lowest and highest point of the wall that a wedge shows. Every row of its two faces meets
// on that wall.
fn wall_ends() -> vec2f {
    var ends = vec2f(f.top, 0.0);
    for (var i = 0u; i <= 200u; i++) {
        let y = f.top * f32(i) / 200.0;
        if bed(y, f.wide, 0.0) <= 0.01 { continue; }
        ends = vec2f(min(ends.x, y), max(ends.y, y));
    }
    return ends;
}
