// The outline of leaves whose lobes and main veins spread from the top of the stalk, as on
// currants, viburnums and vines. Lengths are fractions of the longest lobe, and angles are
// in radians from it.

const HALF_TURN: f32 = 3.141592653589793;

// The bit of `traits` in a plant's paint settings for these leaves.
const BLUNT_LOBES: u32 = 67108864u;
// Height of the tip of the middle lobe in a leaf's picture.
const LOBE_TOP: f32 = 0.965;

struct Lobes {
    // How many lobes there are, an odd number, and the angle of the outermost two.
    count: f32,
    spread: f32,
    // Depth of the gaps between lobes, and how blunt the lobes are: 1 is pointed and 2 is
    // round.
    depth: f32,
    blunt: f32,
    // Length of the outermost lobes, and how far the edge draws in beside the stalk.
    outer: f32,
    heel: f32,
    // Teeth on each side of a lobe, and smaller teeth on each of those.
    teeth: f32,
    finer: f32,
    // Depth of both kinds. `round` is 1 for sharp teeth and 2 for scallops.
    tooth: f32,
    small: f32,
    round: f32,
}

// A lobe, seen from one direction.
struct Lobe {
    // Its number from the middle one, negative on the left, and the angle of its vein.
    id: f32,
    angle: f32,
    // Its length.
    length: f32,
    // How far the direction is from its vein: 0 on it, and 1 at the gap beside it.
    off: f32,
    // Whether the direction is beyond the outermost vein, on the side of the stalk.
    back: bool,
}

fn lobe_step(l: Lobes) -> f32 {
    return 2.0 * l.spread / max(1.0, l.count - 1.0);
}

// The lobe nearest to `angle`, which runs from -PI to PI.
fn nearest_lobe(l: Lobes, angle: f32) -> Lobe {
    let half = 0.5 * (l.count - 1.0);
    let id = clamp(round(angle / lobe_step(l)), -half, half);
    let middle = id * lobe_step(l);
    let length = mix(1.0, l.outer, pow(abs(id) / max(1.0, half), 1.4));
    let back = abs(angle) > l.spread;
    let room = select(0.5 * lobe_step(l), HALF_TURN - l.spread, back);
    return Lobe(id, middle, length, min(1.0, abs(angle - middle) / room), back);
}

// How far the edge drops below the points of its teeth, from 0 to 1. Whole numbers of
// `phase` are the points, which lean towards the tip of their lobe.
fn tooth_gap(phase: f32, round: f32) -> f32 {
    let x = fract(phase);
    return pow(select(x / 0.72, (1.0 - x) / 0.28, x > 0.72), round);
}

// Distance from the top of the stalk to the edge in direction `angle`. `vary` changes the
// outline a little.
fn lobed_rim(l: Lobes, angle: f32, vary: f32) -> f32 {
    let lobe = nearest_lobe(l, angle);
    var depth = l.depth;
    var off = pow(lobe.off, l.blunt);
    if lobe.back {
        depth = l.heel;
        off = pow(lobe.off, 1.6);
    }
    // Both lobes beside a gap must reach the same point there.
    let half = 0.5 * (l.count - 1.0);
    let next = min(half, abs(lobe.id) + select(-1.0, 1.0, abs(angle) > abs(lobe.angle)));
    let other = mix(1.0, l.outer, pow(abs(next) / max(1.0, half), 1.4));
    let gap = select(0.5 * (lobe.length + other), lobe.length, lobe.back) * (1.0 - depth);
    let rim = mix(lobe.length, gap, off) * (1.0 + 0.03 * sin(3.0 * angle + 2.0 * vary));

    // Teeth, deeper on some lobes than on others.
    let phase = l.teeth * lobe.off;
    let large = l.tooth * tooth_gap(phase, l.round) * (1.0 + 0.25 * sin(4.0 * floor(phase) + 2.3 * lobe.id + vary));
    let small = l.small * tooth_gap(phase * l.finer, l.round);
    return rim * (1.0 - large - small);
}

// Number of edge points that trace such a leaf, and the direction of point `i` from
// -PI to PI. They fall on every point and gap of its teeth.
fn lobed_points(l: Lobes) -> u32 {
    return u32(2.0 * l.teeth * max(1.0, l.finer) * 2.0 * l.count) + 1u;
}
fn lobed_angle(l: Lobes, i: u32) -> f32 {
    // Each side of a lobe has the same number of points.
    let each = 2u * u32(l.teeth * max(1.0, l.finer));
    let side = min(i / each, 2u * u32(l.count) - 1u);
    let within = i - side * each;
    // Count from the gap at the start of the side.
    let point = select(each - within, within, side % 2u == 1u);
    let off = (f32(point / 2u) + select(0.0, 0.72, point % 2u == 1u)) / f32(each / 2u);

    let id = f32(side / 2u) - 0.5 * (l.count - 1.0);
    let way = select(-1.0, 1.0, side % 2u == 1u);
    let outermost = side == 0u || side == 2u * u32(l.count) - 1u;
    let room = select(0.5 * lobe_step(l), HALF_TURN - l.spread, outermost);
    return id * lobe_step(l) + way * off * room;
}

// One spot on the leaf's surface.
struct LobedSpot {
    // From 0 between the veins to 1 on one.
    vein: f32,
    // From 0 beside a vein to 1 halfway to the next one.
    swell: f32,
}

// The veins at a distance `radius` from the top of the stalk in direction `angle`. `fine`
// is how many side veins fit on the longest lobe.
fn lobed_veins(l: Lobes, angle: f32, radius: f32, fine: f32) -> LobedSpot {
    let lobe = nearest_lobe(l, angle);
    let turn = angle - lobe.angle;
    let aside = radius * abs(sin(turn));
    let along = radius * cos(turn);
    // Side veins climb towards the tip of their lobe.
    let row = fine * (along - (0.6 + 0.5 * aside) * aside) + 0.3 * sign(turn) + 0.17 * lobe.id;
    let off = abs(row - round(row));
    let main = exp(-aside * 60.0);
    // Side veins fade towards the edge.
    let far = saturate(2.4 * aside);
    let side = exp(-off * 18.0) * (1.0 - 0.6 * far);
    let swell = mix(pow(abs(sin(HALF_TURN * row)), 0.6), 0.8, 0.5 * far) * (1.0 - exp(-aside * 26.0));
    return LobedSpot(max(main, 0.6 * side), swell);
}
