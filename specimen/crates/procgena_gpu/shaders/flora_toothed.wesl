// Leaves made of toothed leaflets, as on roses, brambles, elders and rowans: one at the end
// of the stalk, and one or more pairs along it. Side veins end in large teeth, with smaller
// teeth between them. The surface can swell between the veins and wrinkle.
//
// `src/flora_maps/leaflets.rs` holds the measurements of each species.
import package::flora_lobes::{lobed_rim, lobed_veins, LOBE_TOP};
import package::flora_paint_common::{p, noise, PI};

// The bit of `p.traits` for these leaves.
const TOOTHED: u32 = 33554432u;

// Side veins on each half of a leaflet, and teeth for each of them.
fn vein_count() -> u32 { return p.leaflet_teeth & 255u; }
fn teeth_per_vein() -> u32 { return p.leaflet_teeth >> 8u; }

// Where a leaflet joins the stalk, its angle from the stalk in radians, its length and the
// most that each half reaches from its middle. Lengths are in leaf lengths.
struct Toothed { foot: f32, angle: f32, length: f32, width: f32 }

// The leaflet at the end of the stalk if `k` is 0, or one of the pair `k` counted from the
// foot. `side` is -1 for the left one or 1 for the right one. `variant` is the number of
// the picture, and no two pictures are quite alike.
fn toothed_leaflet(k: u32, side: f32, variant: f32) -> Toothed {
    if k == 0u {
        return Toothed(p.leaflet_top, 0.0, p.leaflet_end_length, p.leaflet_end_length * p.leaflet_end_width);
    }
    // The longest pairs are in the middle of the stalk.
    let pairs = max(1.0, p.pairs);
    let age = select((f32(k) - 1.0) / max(1.0, pairs - 1.0), 0.5, pairs < 2.0);
    let shorter = 1.0 - select(p.leaflet_high, p.leaflet_low, age < 0.5);
    let share = 1.0 - shorter * (2.0 * age - 1.0) * (2.0 * age - 1.0);

    // Leaflets of a pair differ a little.
    let odd = p.leaflet_vary * sin(4.8 * f32(k) + 1.7 * side + 2.1 * variant);
    let pitch = (p.leaflet_last - p.leaflet_first) / max(1.0, pairs - 1.0);
    let length = p.leaflet_length * share * (1.0 + 0.07 * odd);
    return Toothed(
        mix(p.leaflet_first, p.leaflet_last, age) + 0.12 * p.leaflet_vary * side * pitch,
        mix(p.leaflet_angle, p.leaflet_last_angle, age) + 0.08 * odd,
        length,
        length * p.leaflet_width,
    );
}

// Distance from a leaflet's middle to the points of its teeth at fraction `t` of its
// length. The lower half of a side leaflet may be broader.
fn reach(l: Toothed, t: f32, lower: bool) -> f32 {
    let s = saturate(t);
    // The broadest place, where the two powers balance.
    let foot = p.leaflet_foot;
    let tip = p.leaflet_tip;
    let widest = foot / (foot + tip);
    let most = pow(widest, foot) * pow(1.0 - widest, tip);
    return l.width * select(1.0, p.leaflet_lower, lower) * pow(s, foot) * pow(1.0 - s, tip) / most;
}

// How deep the large and the small teeth are at fraction `t` of a leaflet's length, as
// shares of its width there.
fn tooth_depths(l: Toothed, t: f32) -> vec2f {
    let row = f32(vein_count()) * saturate(t);
    let tooth = f32(teeth_per_vein()) * row;
    // Teeth start small above the foot, and no two are quite alike.
    let grown = smoothstep(0.0, p.leaflet_onset, t);
    // Some leaflets are cut into lobes below their middle.
    let cut = p.leaflet_cut * smoothstep(0.0, 0.12, t) * (1.0 - smoothstep(0.35, 0.65, t));
    let large = (p.leaflet_tooth * grown + cut) * (1.0 + 0.3 * sin(5.1 * floor(row) + 9.0 * l.foot));
    let small = p.leaflet_small * (1.0 + 0.35 * sin(3.7 * floor(tooth) + 1.0));
    return vec2f(large, small);
}

// Distance from a leaflet's middle to its edge at fraction `t` of its length, where a tooth
// that leans has its point. Between points the edge lies further back: see `tooth_shift`.
fn toothed_width(l: Toothed, t: f32, lower: bool) -> f32 {
    let row = f32(vein_count()) * saturate(t);
    let gap = 1.0 - fract(vec2f(row, f32(teeth_per_vein()) * row));
    let round = gap * (1.0 - p.leaflet_belly * (1.0 - gap));
    return reach(l, t, lower) * (1.0 - dot(tooth_depths(l, t), round));
}

// How far a tooth that leans sets a spot back towards the foot from `t`, for one at distance
// `d` from the leaflet's middle. It is a fraction of the leaflet's length.
fn tooth_shift(l: Toothed, t: f32, d: f32, lower: bool) -> f32 {
    return p.leaflet_point * max(0.0, reach(l, t, lower) - d) / l.length;
}

// Whether a spot at fraction `t` of a leaflet's length and distance `d` from its middle is
// on the leaflet.
fn on_toothed(l: Toothed, t: f32, d: f32, lower: bool) -> bool {
    if t <= 0.0 || t >= 1.0 { return false; }
    if p.leaflet_point <= 0.0 { return d < toothed_width(l, t, lower); }

    // Find where on an upright tooth this spot was before the tooth leaned. No tooth is
    // deeper than `most`, so spots that would come from further away are all inside.
    let deepest = 1.35 * (p.leaflet_tooth + p.leaflet_cut + p.leaflet_small);
    let most = deepest * l.width * max(1.0, p.leaflet_lower);
    var low = t;
    var high = t + p.leaflet_point * most / l.length;
    for (var i = 0; i < 7; i++) {
        let middle = 0.5 * (low + high);
        if middle - tooth_shift(l, middle, d, lower) < t { low = middle; } else { high = middle; }
    }
    return d < toothed_width(l, 0.5 * (low + high), lower);
}

// The same for an edge without teeth that runs through the middle of them.
fn worn_width(l: Toothed, t: f32, lower: bool) -> f32 {
    return reach(l, t, lower) * (1.0 - dot(tooth_depths(l, t), vec2f(0.5)));
}

// One spot on the leaf's surface.
struct ToothedSpot {
    inside: bool,
    // From 0 between the veins to 1 on one.
    vein: f32,
    // Height of the surface.
    height: f32,
    // From 0 on the swellings to 1 at the bottom of the grooves.
    groove: f32,
}

// The spot at distance `x` from the stalk, in half widths of the picture, and height `v`.
// `side` and `variant` are as for `toothed_leaflet`, and `atlas` is the spot's position in
// the whole picture.
fn toothed_spot(x: f32, v: f32, side: f32, variant: f32, atlas: vec2f) -> ToothedSpot {
    let terminal = p.terminal != 0u;
    let pairs = u32(max(1.0, p.pairs));
    let hand = select(-1.0, 1.0, side >= 0.0);
    for (var k = select(1u, 0u, terminal); k <= pairs; k++) {
        // Measure along the leaflet, and sideways from its middle.
        let l = toothed_leaflet(k, hand, variant);
        let at = vec2f(x * p.leaflet_aspect, v - l.foot);
        let t = dot(at, vec2f(sin(l.angle), cos(l.angle))) / l.length;
        let aside = dot(at, vec2f(-cos(l.angle), sin(l.angle)));
        let d = abs(aside);
        let lower = k > 0u && aside < 0.0;
        if !on_toothed(l, t, d, lower) { continue; }

        // Whole numbers of `row` are the side veins. They reach the edge at its large teeth.
        let wobble = noise(atlas, 61u, 61u) - 0.5;
        let veins = f32(vein_count());
        let share = d / max(reach(l, t, lower), 0.001);
        let row = veins * (t - p.leaflet_climb * share * (0.85 + 0.15 * share)) + 0.12 * wobble;
        let off = abs(row - round(row));
        // Rows crowd together towards the tip, so vein widths follow the space they have.
        let side_vein = exp(-off * 16.0) * (1.0 - 0.5 * share);
        let across = d / l.width;
        let midrib = exp(-across * 27.0);

        // The surface swells between veins, less so near the edge.
        let swell = pow(sin(PI * fract(row)), 0.6) * (1.0 - exp(-across * 8.0));

        // Fine veins cross from one side vein to the next.
        let along = 0.67 * t * l.length + 0.74 * d;
        let cross = 58.0 * along + 0.37 * sin(5.0 * floor(row)) + 1.7 * wobble;
        return wrinkled(max(midrib, 0.75 * side_vein), swell, cross, p.leaflet_crease, atlas);
    }
    let end = select(p.leaflet_last, p.leaflet_top, terminal) + 0.02;
    return stalk_spot(x, v, end);
}

// A spot on a leaf whose lobes spread from the top of the stalk. `across` is its distance
// from the middle, negative on the left, and the rest is as for `toothed_spot`.
fn lobed_spot(across: f32, v: f32, variant: f32, atlas: vec2f) -> ToothedSpot {
    let size = LOBE_TOP - p.lobe_base;
    let at = vec2f(across * p.lobe_aspect, v - p.lobe_base) / size;
    let angle = atan2(at.x, at.y);
    let radius = length(at);
    if radius >= lobed_rim(p.lobes, angle, variant) {
        return stalk_spot(abs(across), v, p.lobe_base);
    }
    let wobble = noise(atlas, 61u, 61u) - 0.5;
    let veins = lobed_veins(p.lobes, angle, radius + 0.015 * wobble, p.lobe_veins);
    let cross = 34.0 * (0.8 * abs(at.x) + 0.6 * at.y) + 1.7 * wobble;
    var spot = wrinkled(veins.vein, veins.swell, cross, p.lobe_crease, atlas);
    // The veins stand out pale against the shade beside them.
    spot.groove *= 1.0 - veins.vein;
    return spot;
}

fn stalk_spot(x: f32, v: f32, end: f32) -> ToothedSpot {
    return ToothedSpot(x < 0.024 && v > 0.0 && v < end, exp(-x * 50.0), 0.05, 0.0);
}

// The surface of a leaf that swells between its veins. The finest veins wrinkle it, where
// `cross` is a whole number.
fn wrinkled(vein: f32, swell: f32, cross: f32, crease: f32, atlas: vec2f) -> ToothedSpot {
    let wrinkle = 1.0 - exp(-4.0 * abs(sin(PI * cross)));
    let pebbles = noise(atlas, 173u, 173u) - 0.5;
    let height = crease * swell * (0.15 + 0.026 * wrinkle + 0.022 * pebbles);
    let groove = crease * saturate(1.0 - 0.8 * swell - 0.2 * wrinkle);
    return ToothedSpot(true, vein, height, groove);
}
