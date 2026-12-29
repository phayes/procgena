// The shape of toothed and lobed leaves for small plants, such as raspberries, strawberries,
// currants and vines. Side veins fold the surface: each is the bottom of a groove, and the leaf
// swells between it and the next.
//
// A leaf is drawn one half at a time: a leaflet has two halves, and so has every lobe. Call
// `lay_sheet`, then `toothed_half` or `lobed_half`, and then take the corners of the triangles
// of that half from `half_corner`.
import package::surface::{PI, unit};
import package::flora_lobes::{lobed_angle, lobed_rim, Lobes};

// The edge of a toothed leaflet. Depths are shares of the leaflet's width.
struct Serrate {
    // Side veins on each half, and teeth for each of them.
    veins: u32,
    teeth: u32,
    // Depth of the tooth at the end of a vein, and of those between.
    large: f32,
    small: f32,
    // Fraction of the length below which the edge is smooth.
    bare: f32,
    // How gradually the leaflet widens above its foot and narrows to its tip. 0.4 is
    // round and 1 is pointed.
    foot: f32,
    tip: f32,
    // Depth of the grooves, up to about 1.
    crease: f32,
    // How far side veins climb towards the tip on their way to the edge. Up to about 0.4.
    climb: f32,
    // How far teeth lean towards the tip: 0 is straight out from the middle, and 1 is
    // halfway between that and straight ahead.
    point: f32,
    // How rounded the outer edge of a tooth is, from 0 for straight to 1.
    belly: f32,
    // How much broader the outer half of a side leaflet is than its middle width. The inner
    // half is narrower by as much.
    skew: f32,
}

// A leaf lies on a sheet that bends. `dir`, `side` and `up` are at right angles, and
// lengths on it are fractions of `size`.
struct Sheet {
    at: vec3f,
    dir: vec3f,
    side: vec3f,
    up: vec3f,
    size: f32,
    // How far it bends over towards its tip, folds up along its middle and rises towards
    // its rim.
    droop: f32,
    fold: f32,
    cup: f32,
    colour: vec3f,
}

var<private> sheet: Sheet;

// Points of the half leaf being built: along the vein in its middle, and on its edge.
// Each has its position along and across the sheet, and its height above it.
const MAX_ROWS = 12u;
const MAX_EDGE = 64u;
var<private> rib: array<vec3f, MAX_ROWS + 1u>;
var<private> edge: array<vec3f, MAX_EDGE + 1u>;

// The size of a half: its rows, and how many points of the edge each has.
struct Half {
    rows: u32,
    each: u32,
}
fn row_corners(half: Half) -> u32 {
    return 3u * (half.each + 3u);
}

// A corner of a triangle. `uv` is its place in the picture of a leaf.
struct LeafPoint {
    pos: vec3f,
    normal: vec3f,
    uv: vec2f,
    colour: vec3f,
}

// Lays a sheet at `at` that points along `dir`, with its face as close to `up` as it can.
fn lay_sheet(at: vec3f, dir: vec3f, up: vec3f, size: f32, colour: vec3f) {
    let along = unit(dir);
    let side = unit(cross(along, up));
    sheet = Sheet(at, along, side, cross(side, along), size, 0.25, 0.0, 0.0, colour);
}

// A point of the sheet, whose surface climbs by `slope` along and across it.
fn on_sheet(q: vec3f, slope: vec2f, shade: f32) -> LeafPoint {
    let lift = q.z + sheet.fold * abs(q.y) + sheet.cup * dot(q.xy, q.xy) - sheet.droop * q.x * abs(q.x);
    let pos = sheet.at + sheet.size * (sheet.dir * q.x + sheet.side * q.y + sheet.up * lift);
    let climb = slope + vec2f(
        2.0 * sheet.cup * q.x - 2.0 * sheet.droop * abs(q.x),
        2.0 * sheet.cup * q.y + sheet.fold * sign(q.y),
    );
    let normal = unit(sheet.up - sheet.dir * climb.x - sheet.side * climb.y);
    // `on_leaflet` in `flora_crop_surface.wesl` paints the strawberry's veins to match this layout.
    let uv = saturate(vec2f(0.5) + 0.45 * q.yx * vec2f(1.0, 0.98));
    return LeafPoint(pos, normal, uv, sheet.colour * shade);
}

struct Corner { q: vec3f, slope: vec2f, shade: f32 }

// Corner `m` of row `i` of the half leaf between `rib` and `edge`, with a groove at each side
// vein. The triangles of a row go round the middle of the swelling between two veins.
fn half_corner(half: Half, crease: f32, i: u32, m: u32) -> LeafPoint {
    let low = rib[i];
    let high = rib[i + 1u];
    let way = (high.xy - low.xy) / max(length(high.xy - low.xy), 0.001);
    let tilt = 0.85 * crease * way;
    let dark = 1.0 - 0.24 * crease;
    var top = 0.25 * (low + high + edge[i * half.each] + edge[(i + 1u) * half.each]);
    top.z += 0.16 * crease * length(high.xy - low.xy);
    let centre = Corner(top, vec2f(0.0), 1.06);

    // The points around it: up the middle, back along the edge from the foot, and up again.
    // Turn every triangle the same way up.
    let triangle = m / 3u;
    let a = around_swelling(half, tilt, dark, i, triangle);
    let b = around_swelling(half, tilt, dark, i, triangle + 1u);
    let u = a.q.xy - top.xy;
    let v = b.q.xy - top.xy;
    let flip = u.y * v.x <= u.x * v.y;
    var corner = centre;
    if m % 3u > 0u {
        if (m % 3u == 1u) == flip { corner = b; } else { corner = a; }
    }
    return on_sheet(corner.q, corner.slope, corner.shade);
}

// Point `k` around the swelling of a row: the vein at its top, the one at its foot, the points
// of its edge, and the top again.
fn around_swelling(half: Half, tilt: vec2f, dark: f32, i: u32, k: u32) -> Corner {
    if k == 1u {
        return Corner(rib[i], tilt, dark);
    }
    if k == 0u || k > half.each + 2u {
        return Corner(rib[i + 1u], -tilt, dark);
    }
    let share = f32(k - 2u) / f32(half.each);
    return Corner(edge[i * half.each + k - 2u], tilt * (1.0 - 2.0 * share), mix(0.98, 1.05, sin(PI * share)));
}

// The size of each half of such a leaflet. `teeth` is whether its edge has any.
fn toothed_size(s: Serrate, teeth: bool) -> Half {
    // A rounded tooth has one more point, halfway along its outer edge.
    let ends = select(2u, 3u, s.belly > 0.0);
    return Half(s.veins, select(1u, ends * s.teeth, teeth));
}

// Builds half `h`, 0 or 1, of a toothed leaflet. `wide` is half its width as a share of its
// length. `outer` is 0 for the leaflet at the end of a leaf, and for the others 1 or -1,
// whichever way along `cross(dir, up)` faces the foot of the leaf.
fn toothed_half(h: u32, wide: f32, outer: f32, s: Serrate, teeth: bool) {
    let ends = select(2u, 3u, s.belly > 0.0);
    let each = toothed_size(s, teeth).each;
    let widest = s.foot / (s.foot + s.tip);
    let most = pow(widest, s.foot) * pow(1.0 - widest, s.tip);
    let way = f32(h) * 2.0 - 1.0;
    let broad = wide * (1.0 + s.skew * outer * way);
    for (var i = 0u; i <= s.veins; i++) {
        rib[i] = vec3f(f32(i) / f32(s.veins), 0.0, 0.0);
    }
    for (var j = 0u; j <= s.veins * each; j++) {
        // The two ends of each tooth, on either side of the step to the next.
        var row = f32(j) / f32(each);
        var gap = vec2f(0.5);
        if teeth {
            let within = mix(0.02, 0.98, f32(j % ends) / f32(ends - 1u));
            let tooth = f32(j / ends) + within;
            row = min(tooth / f32(s.teeth), f32(s.veins));
            gap = vec2f(1.0 - fract(row), 1.0 - within);
            gap *= 1.0 - s.belly * (1.0 - gap);
        }
        // Side veins climb towards the tip on their way to the edge.
        let v = saturate(row / f32(s.veins));
        let t = select(v + s.climb * sin(PI * v) * (1.0 - 0.4 * v), 1.0, j == s.veins * each);
        let cut = smoothstep(0.6 * s.bare, s.bare + 0.15, t) * dot(vec2f(s.large, s.small), gap);
        let half_width = broad * pow(t, s.foot) * pow(1.0 - t, s.tip) / most;
        // The gaps between teeth that point forward are set back towards the foot. Those
        // teeth keep their size where the leaflet narrows to its tip.
        let blunt = min(cut * max(half_width, 0.6 * broad), max(cut, 0.4) * half_width);
        let deep = mix(cut * half_width, blunt, saturate(s.point));
        let tooth = vec2f(t - s.point * deep, max(0.0, half_width - deep));
        edge[j] = vec3f(select(tooth, vec2f(1.0, 0.0), j == s.veins * each), 0.0) * vec3f(1.0, way, 1.0);
    }
    // The vein of a tooth that leans starts no closer to the tip than its lean allows.
    for (var i = 1u; i < s.veins && s.point > 0.0 && teeth; i++) {
        let point = edge[i * each - 1u];
        rib[i].x = max(rib[i - 1u].x, min(rib[i].x, point.x - s.point * abs(point.y)));
    }
}

fn lobed_halves(lobes: Lobes) -> u32 { return 2u * u32(lobes.count); }

// The size of each half of a lobe. `rows` is how many side veins each lobe has on each side.
// `lobes.teeth * lobes.finer` must be a multiple of it.
fn lobed_size(lobes: Lobes, rows: u32) -> Half {
    return Half(rows, 2u * u32(lobes.teeth * max(1.0, lobes.finer)) / rows);
}

// Builds half `h` of a leaf whose lobes spread from the start of the sheet, the longest
// along it. `pleat` is how far the gaps between lobes stand above their veins, and `seed`
// varies the outline.
fn lobed_half(h: u32, lobes: Lobes, rows: u32, pleat: f32, seed: f32) {
    let points = rows * lobed_size(lobes, rows).each;
    // Work from the gap beside the lobe to its tip.
    let left = h % 2u == 0u;
    let tip = h * points + select(0u, points, left);
    let angle = lobed_angle(lobes, tip);
    let reach = lobed_rim(lobes, angle, seed);
    for (var i = 0u; i <= rows; i++) {
        let r = reach * f32(i) / f32(rows);
        rib[i] = vec3f(r * cos(angle), r * sin(angle), 0.0);
    }
    for (var j = 0u; j <= points; j++) {
        let turn = lobed_angle(lobes, h * points + select(points - j, j, left));
        let rim = lobed_rim(lobes, turn, seed);
        let off = 1.0 - f32(j) / f32(points);
        edge[j] = vec3f(rim * cos(turn), rim * sin(turn), pleat * rim * off * off);
    }
}
