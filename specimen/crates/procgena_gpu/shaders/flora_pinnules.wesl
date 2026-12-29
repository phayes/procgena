// The leaflets of tree ferns, which are cut into two rows of narrow segments called pinnules.
// `src/flora_maps/pinnules.rs` gives the numbers of each species.
import package::flora_compound::{Sample, GROOVE};
import package::flora_paint_common::{p, PI};

// Half the width of the leaflet's midrib.
const MIDRIB: f32 = 0.037;

// Pinnules have small lobes along their edges. The outline follows the middle of the lobes, and
// dark grooves in the picture part them.
const LOBE_MEAN: f32 = 0.375;

// Which pinnule covers height `f` at distance `x` from the midrib. Whole numbers mark the
// middles of the pinnules, and those of 1 and above exist.
fn pinnule_row(x: f32, f: f32, side: f32, variant: f32) -> f32 {
    return (f - x * p.pinnules.lean) * p.pairs + 0.22 * side + 0.064 * sin(10.0 * x + variant);
}

// Height at which the middle of pinnule `k` crosses distance `x`: the inverse of `pinnule_row`.
fn pinnule_height(k: f32, x: f32, side: f32, variant: f32) -> f32 {
    return (k - 0.22 * side - 0.064 * sin(10.0 * x + variant)) / p.pairs + x * p.pinnules.lean;
}

// Distance from the midrib to the tips of the pinnules at height `f`.
fn pinnule_reach(f: f32) -> f32 {
    return pow(max(0.0, sin(PI * saturate(f))), p.pinnules.round) * (1.2 - 0.73 * f);
}

// Half the width of a pinnule at fraction `t` of its length, in distances between pinnules.
fn pinnule_half(t: f32) -> f32 {
    return max(0.0, p.pinnules.half * (1.0 - pow(t, p.pinnules.tip)) - LOBE_MEAN * p.pinnules.depth);
}

// Fraction of its length at which a pinnule ends in a point.
fn pinnule_end() -> f32 {
    let cut = LOBE_MEAN * p.pinnules.depth / p.pinnules.half;
    return pow(1.0 - cut, 1.0 / p.pinnules.tip);
}

// What the picture shows at distance `x` from the midrib and height `f` of the blade, or `v` of
// the whole leaflet with its stalk.
fn pinnules(x: f32, f: f32, v: f32, side: f32, variant: f32) -> Sample {
    let row = pinnule_row(x, f, side, variant);
    let off = abs(row - round(row));
    let reach = pinnule_reach(f);
    let half = pinnule_half(min(1.0, x / max(0.001, reach)));
    let inside = v > 0.0 && v < 1.0 && (x < MIDRIB || (row > 0.5 && x < reach && off < half));

    let lobe = pow(0.5 + 0.5 * cos((x - 0.09 * off) * p.pinnules.lobes + row), 2.0);
    let vein = 0.91 * exp(-66.0 * x) + 0.68 * exp(-16.0 * off);
    let groove = lobe * smoothstep(0.45, 0.95, off / max(0.001, half)) * smoothstep(0.0, 0.05, x - MIDRIB);
    return Sample(inside, mix(vein, GROOVE, groove));
}
