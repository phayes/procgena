// Leaves like a bramble's: a large leaflet at the end of the stalk and one on each side.
// Side veins sit in grooves and end in large teeth, with smaller teeth between them. The
// surface swells between the veins and is finely wrinkled.
import package::flora_paint_common::{noise, PI};

// The bit of `p.traits` for these leaves.
const BRAMBLE: u32 = 33554432u;
// Side veins on each half of a leaflet, and teeth for each of them. Keep in step with
// `src/flora/sprigs.rs`.
const BRAMBLE_VEINS: u32 = 8u;
const BRAMBLE_TEETH: u32 = 3u;
// Half the width of the leaf's picture, in leaf lengths.
const BRAMBLE_ASPECT: f32 = 0.5;

// How far a side vein climbs towards the tip on its way to the edge, in veins.
const CLIMB: f32 = 3.0;

// Where a leaflet joins the stalk, its angle from the stalk in radians, its length and the
// most that each half reaches from its middle. Lengths are in leaf lengths.
struct Toothed { foot: f32, angle: f32, length: f32, width: f32 }

// The leaflet at the end if `k` is 0, or one at the side.
fn bramble_leaflet(k: u32) -> Toothed {
    if k == 0u { return Toothed(0.46, 0.0, 0.53, 0.205); }
    return Toothed(0.27, 1.22, 0.45, 0.155);
}

// Distance from a leaflet's middle to the points of its teeth at fraction `t` of its
// length. The lower half of a side leaflet is broader.
fn reach(l: Toothed, t: f32, lower: bool) -> f32 {
    let s = saturate(t);
    return l.width * select(1.0, 1.2, lower) * 2.24 * pow(s, 0.42) * pow(1.0 - s, 0.85);
}

// Distance from a leaflet's middle to its edge at fraction `t` of its length.
fn bramble_width(l: Toothed, t: f32, lower: bool) -> f32 {
    let row = f32(BRAMBLE_VEINS) * saturate(t);
    let tooth = f32(BRAMBLE_TEETH) * row;
    // Teeth are small near the foot, and no two are quite alike.
    let large = 0.17 * smoothstep(0.0, 1.6, row) * (1.0 + 0.3 * sin(5.1 * floor(row) + 9.0 * l.foot));
    let small = 0.075 * (1.0 + 0.35 * sin(3.7 * floor(tooth) + 1.0));
    return reach(l, t, lower) * (1.0 - large * (1.0 - fract(row)) - small * (1.0 - fract(tooth)));
}

// One spot on the leaf's surface.
struct BrambleSpot {
    inside: bool,
    // From 0 between the veins to 1 on one.
    vein: f32,
    // Height of the surface.
    height: f32,
    // From 0 on the swellings to 1 at the bottom of the grooves.
    groove: f32,
}

// The spot at distance `x` from the stalk, in half widths of the picture, and height `v`.
// `atlas` is its position in the whole picture.
fn bramble_spot(x: f32, v: f32, atlas: vec2f) -> BrambleSpot {
    let stem = x < 0.024 && v > 0.0 && v < bramble_leaflet(0u).foot + 0.02;
    for (var k = 0u; k < 2u; k++) {
        // Measure along the leaflet, and sideways from its middle.
        let l = bramble_leaflet(k);
        let at = vec2f(x * BRAMBLE_ASPECT, v - l.foot);
        let t = dot(at, vec2f(sin(l.angle), cos(l.angle))) / l.length;
        let aside = dot(at, vec2f(-cos(l.angle), sin(l.angle)));
        let d = abs(aside);
        let lower = k == 1u && aside < 0.0;
        if t <= 0.0 || t >= 1.0 || d >= bramble_width(l, t, lower) { continue; }

        // Whole numbers of `row` are the side veins. They reach the edge at its large teeth.
        let wobble = noise(atlas, 61u, 61u) - 0.5;
        let share = d / max(reach(l, t, lower), 0.001);
        let row = f32(BRAMBLE_VEINS) * t - CLIMB * share * (0.85 + 0.15 * share) + 0.12 * wobble;
        let off = abs(row - round(row));
        // Rows crowd together towards the tip, so vein widths follow the space they have.
        let side_vein = exp(-off * 16.0) * (1.0 - 0.5 * share);
        let midrib = exp(-d * 150.0);

        // The surface swells between veins, less so near the edge.
        let swell = pow(sin(PI * fract(row)), 0.6) * (1.0 - exp(-d * 45.0));

        // Fine veins cross from one side vein to the next, and wrinkle the surface.
        let along = 0.67 * t * l.length + 0.74 * d;
        let cross = 58.0 * along + 0.37 * sin(5.0 * floor(row)) + 1.7 * wobble;
        let wrinkle = 1.0 - exp(-4.0 * abs(sin(PI * cross)));
        let pebbles = noise(atlas, 173u, 173u) - 0.5;

        let height = 0.15 * swell + swell * (0.026 * wrinkle + 0.022 * pebbles);
        let groove = saturate(1.0 - 0.8 * swell - 0.2 * wrinkle);
        return BrambleSpot(true, max(midrib, 0.75 * side_vein), height, groove);
    }
    return BrambleSpot(stem, exp(-x * 50.0), 0.05, 0.0);
}
