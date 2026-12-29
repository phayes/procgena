// Toothed and lobed leaves for small plants, such as raspberries, strawberries, currants
// and vines. Side veins fold the surface: each is the bottom of a groove, and the leaf
// swells between it and the next.
import package::flora_common::{p, reserve, unit, PI, UP};
import package::flora_lobes::{lobed_angle, lobed_rim, Lobes};
import package::flora_plants_surfaces::{jitter, part, sample_at, store_vertex, tube, Sample, vary};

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

// Whether edges have teeth. Plants seen from further away go without.
fn has_teeth() -> bool { return p.lod == 0u; }

// Points of the half leaf being built: along the vein in its middle, and on its edge.
// Each has its position along and across the sheet, and its height above it.
const MAX_ROWS = 12u;
const MAX_EDGE = 64u;
var<private> rib: array<vec3f, MAX_ROWS + 1u>;
var<private> edge: array<vec3f, MAX_EDGE + 1u>;

// Lays a sheet at `at` that points along `dir`, with its face as close to `up` as it can.
fn lay_sheet(at: vec3f, dir: vec3f, up: vec3f, size: f32, colour: vec3f) {
    let along = unit(dir);
    let side = unit(cross(along, up));
    sheet = Sheet(at, along, side, cross(side, along), size, 0.25, 0.0, 0.0, colour);
}

// A point of the sheet, whose surface climbs by `slope` along and across it.
fn on_sheet(q: vec3f, slope: vec2f, shade: f32) -> Sample {
    let lift = q.z + sheet.fold * abs(q.y) + sheet.cup * dot(q.xy, q.xy) - sheet.droop * q.x * abs(q.x);
    let pos = sheet.at + sheet.size * (sheet.dir * q.x + sheet.side * q.y + sheet.up * lift);
    let climb = slope + vec2f(
        2.0 * sheet.cup * q.x - 2.0 * sheet.droop * abs(q.x),
        2.0 * sheet.cup * q.y + sheet.fold * sign(q.y),
    );
    let normal = unit(sheet.up - sheet.dir * climb.x - sheet.side * climb.y);
    // This part of the atlas has no veins of its own for these plants.
    let uv = saturate(vec2f(0.5) + 0.45 * q.yx * vec2f(1.0, 0.98));
    return sample_at(pos, normal, sheet.colour * shade, 1u, uv.x, uv.y);
}

struct Corner { q: vec3f, slope: vec2f, shade: f32 }

fn facet(first: u32, a: Corner, b: Corner, c: Corner) {
    // Turn every triangle the same way up.
    let u = b.q.xy - a.q.xy;
    let v = c.q.xy - a.q.xy;
    let flip = select(1u, 0u, u.y * v.x > u.x * v.y);
    store_vertex(first, on_sheet(a.q, a.slope, a.shade));
    store_vertex(first + 1u + flip, on_sheet(b.q, b.slope, b.shade));
    store_vertex(first + 2u - flip, on_sheet(c.q, c.slope, c.shade));
}

// Fills the half leaf between `rib` and `edge`, with a groove at each of its `rows` + 1
// side veins. Every row has `each` points of the edge.
fn fill_half(rows: u32, each: u32, crease: f32) {
    var first = reserve(rows * (each + 3u) * 3u);
    part(7u);
    for (var i = 0u; i < rows; i++) {
        let low = rib[i];
        let high = rib[i + 1u];
        let way = (high.xy - low.xy) / max(length(high.xy - low.xy), 0.001);
        let tilt = 0.85 * crease * way;
        let dark = 1.0 - 0.24 * crease;

        // The middle of the swelling between two veins.
        let near = edge[i * each];
        let far = edge[(i + 1u) * each];
        var top = 0.25 * (low + high + near + far);
        top.z += 0.16 * crease * length(high.xy - low.xy);
        let centre = Corner(top, vec2f(0.0), 1.06);

        // Go round it: up the middle, then back along the edge.
        let foot = Corner(low, tilt, dark);
        let head = Corner(high, -tilt, dark);
        facet(first, centre, head, foot);
        var last = foot;
        for (var k = 0u; k <= each; k++) {
            let share = f32(k) / f32(each);
            let next = Corner(edge[i * each + k], tilt * (1.0 - 2.0 * share), mix(0.98, 1.05, sin(PI * share)));
            first += 3u;
            facet(first, centre, last, next);
            last = next;
        }
        first += 3u;
        facet(first, centre, last, head);
        first += 3u;
    }
}

// A toothed leaflet from `at`, pointing along `dir`. `half` is half its width as a share of
// its length. `outer` is 0 for the leaflet at the end of a leaf, and for the others 1 or -1,
// whichever way along `cross(dir, up)` faces the foot of the leaf.
fn toothed(at: vec3f, dir: vec3f, up: vec3f, size: f32, half: f32, outer: f32, s: Serrate, colour: vec3f) {
    lay_sheet(at, dir, up, size, colour * vary(0.2));
    sheet.fold = 0.2 + 0.1 * jitter();
    sheet.droop = 0.2 + 0.16 * jitter();
    // A rounded tooth has one more point, halfway along its outer edge.
    let ends = select(2u, 3u, s.belly > 0.0);
    let each = select(1u, ends * s.teeth, has_teeth());
    let widest = s.foot / (s.foot + s.tip);
    let most = pow(widest, s.foot) * pow(1.0 - widest, s.tip);
    for (var h = 0u; h < 2u; h++) {
        let way = f32(h) * 2.0 - 1.0;
        let broad = half * (1.0 + s.skew * outer * way);
        for (var i = 0u; i <= s.veins; i++) {
            rib[i] = vec3f(f32(i) / f32(s.veins), 0.0, 0.0);
        }
        for (var j = 0u; j <= s.veins * each; j++) {
            // The two ends of each tooth, on either side of the step to the next.
            var row = f32(j) / f32(each);
            var gap = vec2f(0.5);
            if has_teeth() {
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
            let wide = broad * pow(t, s.foot) * pow(1.0 - t, s.tip) / most;
            // The gaps between teeth that point forward are set back towards the foot. Those
            // teeth keep their size where the leaflet narrows to its tip.
            let blunt = min(cut * max(wide, 0.6 * broad), max(cut, 0.4) * wide);
            let deep = mix(cut * wide, blunt, saturate(s.point));
            let tooth = vec2f(t - s.point * deep, max(0.0, wide - deep));
            edge[j] = vec3f(select(tooth, vec2f(1.0, 0.0), j == s.veins * each), 0.0) * vec3f(1.0, way, 1.0);
        }
        // The vein of a tooth that leans starts no closer to the tip than its lean allows.
        for (var i = 1u; i < s.veins && s.point > 0.0 && has_teeth(); i++) {
            let point = edge[i * each - 1u];
            rib[i].x = max(rib[i - 1u].x, min(rib[i].x, point.x - s.point * abs(point.y)));
        }
        fill_half(s.veins, each, s.crease);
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

// A leaf whose lobes spread from `at`, the longest along `dir`. `rows` is how many side
// veins each lobe has on each side, and `pleat` how far the gaps between lobes stand above
// their veins. `lobes.teeth * lobes.finer` must be a multiple of `rows`.
fn lobed(at: vec3f, dir: vec3f, up: vec3f, size: f32, lobes: Lobes, rows: u32, crease: f32, pleat: f32, colour: vec3f) {
    lay_sheet(at, dir, up, size, colour * vary(0.2));
    sheet.cup = 0.1 + 0.1 * jitter();
    sheet.droop = 0.18 + 0.12 * jitter();
    let points = 2u * u32(lobes.teeth * max(1.0, lobes.finer));
    let each = points / rows;
    let seed = 3.0 * jitter();
    for (var h = 0u; h < 2u * u32(lobes.count); h++) {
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
        fill_half(rows, each, crease);
    }
}
