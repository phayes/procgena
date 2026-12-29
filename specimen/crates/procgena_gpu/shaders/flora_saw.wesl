// Saws the stems of a tree or shrub through at one height. ProcThreeTree 2.31.0 src/saw.js.
//
// The whole plant grows first, so that the part below the cut looks the same as on a whole
// plant. A limb is a grid of rings, which can end at any of them. The rings below the cut stay
// where they are, and the last few slide along the limb until they lie on the cut.
import package::flora_basal::{leader, leader_count};
import package::flora_common::{p, axes, ring_sides, rng, settle, store, trunk_samples, unit, Point, Saw, FALLING, PI, UP};
import package::flora_limb::FIRST_MAIN;
import package::flora_socket::{collar, junction, Joint, COLLAR};
import package::flora_trim::{is_cut, prune_normal, GONE, SAWN, WHOLE};
import package::flora_wood::{bark_tile, limb_cols, limb_rows, sample_ring, transport, Ring};

// Part of the rig that the wood of a cut end belongs to. Keep in step with `class_name` in
// `src/flora_rig.rs`.
const CUT_END = 18u;
// The material of cut ends, next to 1 for bark and 2 for leaves.
const CUT_WOOD = 3u;

// Slanted cuts face about this way.
const FACING = vec3f(0.28734788, 0.0, 0.95782629);

// The grid of rings that limb `id` is drawn with at full detail: `rows` rings above the first
// one with `cols` sides, after `extra` rings of its collar.
struct Grid {
    id: u32,
    rows: u32,
    cols: u32,
    extra: u32,
    joint: Joint,
}

// The rings of one limb without its collar. Every limb but the trunk has fewer than this.
const MOST_RINGS = 100u;
var<workgroup> rings: array<Ring, MOST_RINGS>;

fn grid_of(id: u32) -> Grid {
    let rows = limb_rows(id);
    let joint = junction(id, rows);
    return Grid(id, rows, limb_cols(id), select(0u, COLLAR, joint.k != 0u), joint);
}

// Prepares `grid_at` for a limb. All invocations of a workgroup share the result.
fn read_rings(g: Grid) {
    if g.id == 0u {
        return;
    }
    var ring: Ring;
    for (var row = 0u; row <= min(g.rows, MOST_RINGS - 1u); row++) {
        ring = transport(g.id, row, g.rows, ring);
        rings[row] = ring;
    }
}

// The point of a limb's grid on ring `index` and side `col`. Call `read_rings` first.
fn grid_at(g: Grid, index: u32, col: u32) -> Point {
    var i = index;
    var side = col;
    if axes[g.id].saw.turned != 0u {
        i = g.rows + g.extra - index;
        side = g.cols - col;
    }
    if g.id == 0u {
        return trunk_samples[i * (g.cols + 1u) + side];
    }
    let ring = rings[min(max(i, g.extra + g.joint.k) - g.extra, MOST_RINGS - 1u)];
    let at = sample_ring(g.id, ring, f32(side) / f32(g.cols));
    let end = g.extra + g.joint.k;
    if i >= end {
        return at;
    }
    return collar(g.joint, at, ring.center, bark_tile(g.id), f32(i) / f32(end));
}

fn ring_centre(g: Grid, index: u32) -> vec3f {
    var sum = vec3f(0.0);
    for (var col = 0u; col < g.cols; col++) {
        sum += grid_at(g, index, col).p;
    }
    return sum / f32(g.cols);
}

fn ring_radius(g: Grid, index: u32, centre: vec3f) -> f32 {
    var sum = 0.0;
    for (var col = 0u; col < g.cols; col++) {
        sum += distance(grid_at(g, index, col).p, centre);
    }
    return sum / f32(g.cols);
}

fn above(saw: Saw, at: vec3f) -> f32 {
    return dot(at - saw.centre, saw.normal);
}

// Where one side of a limb meets its cut, counted in rings from its foot. `y` is 1 if they do
// meet, and 0 if the whole side lies above or below the cut.
fn column_end(g: Grid, col: u32) -> vec2f {
    let saw = axes[g.id].saw;
    let last = g.rows + g.extra;
    var before = above(saw, grid_at(g, 0u, col).p);
    if before > 0.0 {
        return vec2f(0.0);
    }
    for (var i = 1u; i <= last; i++) {
        let here = above(saw, grid_at(g, i, col).p);
        if here > 0.0 {
            return vec2f(f32(i - 1u) + before / (before - here), 1.0);
        }
        before = here;
    }
    return vec2f(f32(last), 0.0);
}

// The point of a cut limb on ring `index` and side `col`. `end` is from `column_end` for that
// side. `charted` takes the bark coordinates of the foot of a trunk with planks, see
// `chart_foot` in `flora_wood.wesl`. Call `read_rings` first.
fn sawn_point(g: Grid, index: u32, col: u32, end: f32, charted: bool) -> Point {
    let saw = axes[g.id].saw;
    var at = f32(index);
    if index > saw.base {
        at = f32(saw.base) + f32(index - saw.base) * (end - f32(saw.base)) / f32(saw.top - saw.base);
    }
    let low = min(u32(max(at, 0.0)), g.rows + g.extra - 1u);
    let share = at - f32(low);
    var a = grid_at(g, low, col);
    var b = grid_at(g, low + 1u, col);
    if charted {
        let foot = (g.rows + 1u + low) * (g.cols + 1u) + col;
        a.uv = trunk_samples[foot].uv;
        b.uv = trunk_samples[foot + g.cols + 1u].uv;
    }

    var out = Point(
        mix(a.p, b.p, share), unit(mix(a.n, b.n, share)), mix(a.colour, b.colour, share),
        mix(a.uv, b.uv, share), a.material,
    );
    // One side of a limb that grows right at the cut may start above it.
    let over = above(saw, out.p);
    if index == saw.top || over > 0.0 {
        out.p -= saw.normal * over;
    }
    return out;
}

// How high above the ground the ridge of a root may rise at `at`, so that it stays below the cut
// through the trunk.
fn crest_limit(at: vec3f) -> f32 {
    let saw = axes[0].saw;
    if saw.state != SAWN {
        return 3.4e38;
    }
    let from_ = at.xz - saw.centre.xz;
    let tilt = dot(saw.normal.xz, from_) / saw.normal.y;
    let plane = max(0.35 * p.cut.height, saw.centre.y - tilt);
    return max(0.0, plane - 0.004 + max(0.0, length(from_) - 1.2 * saw.radius));
}

// Draws one slice of the wood that a cut lays open, as a triangle at `first` from the middle of
// the cut to the points `left` and `right` of the bark's edge. Set the vertex tag first.
fn close_cut(id: u32, first: u32, instance: u32, left: Point, right: Point) {
    let saw = axes[id].saw;
    let u = unit(vec3f(1, 0, 0) - saw.normal * saw.normal.x);
    let v = cross(saw.normal, u);
    var corners = array<Point, 3>(Point(saw.centre, saw.normal, vec3f(1), vec2f(0), 1u), left, right);
    for (var i = 0u; i < 3u; i++) {
        // The edge moves along with the bark that it touches.
        var at = settle(corners[i], 1u);
        at.n = prune_normal(corners[i].p, saw.normal);
        at.uv = saw.face.xy;
        if i > 0u {
            // The middle has no angle.
            let offset = corners[i].p - saw.centre;
            let angle = atan2(dot(offset, v), dot(offset, u)) + saw.face.w;
            at.uv += saw.face.z * vec2f(cos(angle), sin(angle));
        }
        at.colour = vec3f(1.0);
        at.material = CUT_WOOD;
        store(first + i, 1u, instance, at);
    }
}

// The random numbers that pick a picture for each cut end, and the picture that comes next.
var<private> pictures: u32;
var<private> next_picture: u32;

fn draw() -> f32 {
    var state = pictures;
    let value = rng(&state);
    pictures = state;
    return value;
}

// Where the next cut end shows its wood. The trunk has the largest picture of the atlas, and
// other stems share the seven small ones around it. Every other one of those lies under snow in
// winter, as a level cut would.
fn next_face(trunk: bool, level: bool) -> vec4f {
    var corner = vec2f(0.0);
    var size = 0.75;
    if !trunk {
        let k = next_picture;
        next_picture++;
        var tile = k % 7u;
        if p.s.habit == 7u {
            tile = select(2u * (k % 4u), 2u * (k % 3u) + 1u, level);
        }
        size = 0.25;
        corner = select(vec2f(f32(6u - tile), 3.0), vec2f(3.0, f32(tile)), tile < 4u) * size;
    }
    let turn = 2.0 * PI * draw();
    return vec4f(corner + 0.5 * size, 0.47 * size, turn);
}

// Decides where every limb ends. Run it once the trunk's surface is known, before anything is
// drawn.
fn saw_stems() {
    if !is_cut() {
        return;
    }
    pictures = p.seed + 5501u;
    next_picture = u32(draw() * 7.0);
    let clear = p.cut.clear != 0u;
    for (var id = 0u; id < p.cut.first_shoot; id++) {
        if axes[id].segments == 0u {
            continue;
        }
        let host = axes[id].parent;
        let landing = axes[id].landing;
        if landing != 0u || (id > 0u && id < FIRST_MAIN) {
            // Roots stay. Stilts end at the cut, like the stem that they carry, and those that
            // reached above it stand free.
            if landing == FALLING {
                axes[id].saw.turned = u32(axes[id].points[0].y > p.cut.height);
                section(id);
            }
            continue;
        }
        if id != 0u && emerges(id, host) {
            axes[id].saw.state = GONE;
            continue;
        }
        let stem = id == 0u || is_leader(id) || (host == 0u && axes[id].level == 1u && leads(id));
        if clear && !stem {
            axes[id].saw.state = GONE;
            continue;
        }
        if stem || p.bush != 0u {
            section(id);
        }
    }
}

// Whether limb `id` is one of the stems that share the main limbs between them.
fn is_leader(id: u32) -> bool {
    if axes[id].level == 0u {
        return true;
    }
    let count = select(leader_count(), 4u, p.s.doum != 0u);
    for (var i = 0u; i < count; i++) {
        if leader(i) == id {
            return true;
        }
    }
    return false;
}

// Whether a limb on the trunk counts as a stem: a sucker from its foot, or a steep and stout
// fork.
fn leads(id: u32) -> bool {
    let g = grid_of(id);
    read_rings(g);
    let foot = ring_centre(g, g.extra);
    let tip = ring_centre(g, g.rows + g.extra);
    if foot.y < 0.05 * p.height {
        return true;
    }
    if tip.y - foot.y <= 0.72 * distance(tip, foot) {
        return false;
    }
    let third = g.extra + u32(ceil(0.3 * f32(g.rows)));
    let trunk = Grid(0u, limb_rows(0u), limb_cols(0u), 0u, Joint());
    let row = min(trunk.rows, u32(axes[id].t / axes[0].reach * f32(trunk.rows) + 0.5));
    let girth = ring_radius(trunk, row, ring_centre(trunk, row));
    return ring_radius(g, third, ring_centre(g, third)) > 0.4 * girth;
}

// Whether a limb goes with the wood above the cut, because it grows there, on a limb that is
// gone, or comes out of its stem through the cut.
fn emerges(id: u32, host: u32) -> bool {
    let saw = axes[host].saw;
    if saw.state == GONE {
        return true;
    }
    if saw.state == WHOLE {
        return false;
    }
    let g = grid_of(host);
    var ring = f32(g.extra) + axes[id].t / axes[host].reach * f32(g.rows);
    if saw.turned != 0u {
        ring = f32(g.rows + g.extra) - ring;
    }
    if ring > saw.high {
        return true;
    }

    // Follow it to the surface of the stem.
    let own = grid_of(id);
    read_rings(own);
    for (var row = 0u; row <= own.rows + own.extra; row++) {
        let centre = ring_centre(own, row);
        let radius = ring_radius(own, row, centre);
        if above(saw, centre) + radius > 0.0 {
            return true;
        }
        let offset = centre - saw.centre;
        if length(offset - saw.axis * dot(offset, saw.axis)) > 1.05 * saw.radius + radius {
            break;
        }
    }
    return false;
}

// Height at which limb `id` is cut. Neighbouring stems are not cut at exactly the same level.
fn level_of(id: u32) -> f32 {
    let height = p.cut.height;
    return height + select(min(0.02, 0.04 * height) * (fract(f32(id) * 0.618034) - 0.5), 0.0, id == 0u);
}

// Ends limb `id` at the cut if it reaches that high.
fn section(id: u32) {
    let level = level_of(id);
    var highest = 0.0;
    for (var i = 0u; i <= axes[id].segments; i++) {
        highest = max(highest, axes[id].points[i].y);
    }
    if highest + 2.0 * axes[id].radius <= level {
        return;
    }

    // Find the first ring above the cut, and where the middle of the limb passes through it.
    let g = grid_of(id);
    read_rings(g);
    let last = g.rows + g.extra;
    var row = 1u;
    var low = ring_centre(g, 0u);
    var high = ring_centre(g, 1u);
    while high.y <= level {
        row++;
        if row > last {
            return;
        }
        low = high;
        high = ring_centre(g, row);
    }
    let axis = unit(high - low);
    var saw = axes[id].saw;
    saw.axis = axis;
    saw.centre = mix(low, high, max(0.0, level - low.y) / (high.y - low.y));
    saw.radius = ring_radius(g, row, high);

    let sway = select(fract(f32(id) * 0.381966) - 0.5, 0.0, id == 0u);
    let towards = vec3f(
        FACING.x * cos(sway) + FACING.z * sin(sway), 0.0, FACING.z * cos(sway) - FACING.x * sin(sway),
    );
    var slope = p.cut.slope;
    var span = vec2f(0.0);
    var mean = 0.0;
    for (var tries = 0u; tries < 32u; tries++) {
        var normal = unit(towards * slope + UP);
        // Saw a sprawling stem across rather than lengthwise.
        for (var i = 0u; i < 16u && dot(normal, axis) < 0.55; i++) {
            normal = unit(normal + 0.2 * axis);
        }
        saw.normal = normal;
        axes[id].saw = saw;

        var met = true;
        span = vec2f(f32(last), 0.0);
        mean = 0.0;
        for (var col = 0u; col < g.cols; col++) {
            let end = column_end(g, col);
            met = met && end.y > 0.0;
            span = vec2f(min(span.x, end.x), max(span.y, end.x));
            mean += end.x / f32(g.cols);
        }
        if met || slope == 0.0 {
            break;
        }
        // A slant that runs into the ground or past the end of a stem is eased.
        slope = select(0.0, 0.75 * slope, slope > 0.02);
    }

    // Spread the rings next to the cut over the length that is left.
    let slide = ceil(0.5 * (span.y - span.x));
    saw.base = u32(clamp(floor(span.x) - slide, 0.0, f32(last - 1u)));
    saw.top = max(saw.base + 1u, u32(ceil(span.y)));
    saw.high = span.y;
    saw.end = clamp((mean - f32(g.extra)) / f32(g.rows), 0.001, 1.0) * axes[id].reach;
    saw.state = SAWN;
    axes[id].saw = saw;

    var middle = vec3f(0.0);
    for (var col = 0u; col < g.cols; col++) {
        middle += sawn_point(g, saw.top, col, column_end(g, col).x, false).p / f32(g.cols);
    }
    axes[id].saw.centre = middle;
    axes[id].saw.face = next_face(id == 0u, saw.normal.y > 0.35);
}
