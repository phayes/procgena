// What every kind of bark starts from: noise at four scales, fibres that bend around healed
// branch sockets, and long splits.
//
// Bark is a height field that repeats over the unit square, `uv.x` around the trunk and
// `uv.y` along it. Counts of features are whole numbers, which keeps it seamless.
import package::flora_paint_common::{p, noise, sample_noise, PI};

const TAU: f32 = 2.0 * PI;

// Bits of `p.bark_form.traits`, in the order of `Trait` in `flora_maps/barks.rs`.
// Branch sockets have closed into slits with tapered ends, two across instead of four.
const EYES: u32 = 1u;
// New skin has grown over the branch sockets.
const HEALED: u32 = 2u;

// Cells around and along the trunk that may each hold one branch socket.
const SOCKET_COLUMNS: u32 = 4u;
const SOCKET_ROWS: u32 = 3u;

// Divisor for the grain lean: a full turn in radians, rounded as in ProcThreeTree.
const LEAN_DIVISOR: f32 = 6.283185;

// A healed branch socket, positioned within its own cell.
struct Socket {
    centre: vec2f,
    // Zero where the cell has no socket.
    size: f32,
    slant: f32,
    stretch: f32,
}

// The bark at one point of the trunk.
struct BarkSample {
    // Height of the surface, including any branch socket.
    relief: f32,
    // Trunk coordinates after bending the fibres.
    position: vec2f,
    // Noise from the broadest to the finest scale, centred on zero.
    drift: f32,
    grain: f32,
    chip: f32,
    grit: f32,
    // Noise along the fibres, from 0 to 1.
    face: f32,
    // Parts of a branch socket, all zero elsewhere.
    wound: f32,
    core: f32,
    rings: f32,
    collar: f32,
    // Height contributed by the socket alone.
    scar: f32,
    // Depth of the cracks, from 0 to 1.
    groove: f32,
    // Distance from the middle of the nearest crack.
    edge: f32,
    // Brightness offset.
    stain: f32,
    // Amount of exposed inner bark.
    fleck: f32,
    // Multiplies the bark's colour.
    tint: vec3f,
    // Added to the roughness.
    rough: f32,
    // Share of the point that a moth larva's tunnel covers.
    ink: f32,
}

// Smoothstep over the unit interval.
fn smooth_unit(value: f32) -> f32 {
    let x = saturate(value);
    return x * x * (3.0 - 2.0 * x);
}

// Distance to the nearest whole number, scaled to the unit interval.
fn ridge(t: f32) -> f32 {
    return abs(t - round(t)) * 2.0;
}

// A soft notch that is 1 at `d == 0` and fades out at `width`.
fn cut(d: f32, width: f32) -> f32 {
    return smooth_unit(1.0 - abs(d) / width);
}

// A soft notch at every whole number.
fn band(t: f32, width: f32) -> f32 {
    return cut(t - round(t), width);
}

// The remainder of a division by a whole number, never negative.
fn wrap(cell: f32, count: f32) -> f32 {
    return cell - count * floor(cell / count);
}

// Scales a feature count by the groove size, keeping it a whole period.
// Halves round up, as in ProcThreeTree. WGSL's `round` would take them to the even number.
fn period(count: f32) -> u32 {
    return u32(max(floor(count / p.groove_scale + 0.5), 2.0));
}

// A period of the bark structure, which is capped at 255.
fn structure_period(count: f32) -> u32 {
    return min(period(count), 255u);
}

// `noise` with periods that follow the groove size.
fn field_noise(pos: vec2f, w: f32, h: f32) -> f32 {
    return noise(pos, structure_period(w), structure_period(h));
}

// Random value `k` of a socket cell.
fn socket_rand(cell: vec2u, k: u32) -> f32 {
    let site = (cell + k * vec2u(5u, 7u)) % vec2u(89u, 67u);
    return sample_noise(site.x, site.y);
}

// The sparse socket of one cell. It fits inside the cell, so the bent fibres
// and the raised rim both tile without seams.
fn socket_at(cell: vec2u) -> Socket {
    return Socket(
        vec2f(0.36 + socket_rand(cell, 2u) * 0.28, 0.38 + socket_rand(cell, 3u) * 0.24),
        (0.38 + 0.62 * socket_rand(cell, 4u))
            * smooth_unit((p.scars - socket_rand(cell, 1u)) * 6.0),
        (socket_rand(cell, 5u) - 0.5) * 0.7,
        0.81 + socket_rand(cell, 6u) * 0.34,
    );
}

// Evaluates the noise and the branch sockets at `uv`. Both coordinates wrap at whole
// numbers.
fn bark_fields(uv: vec2f) -> BarkSample {
    let drift = noise(uv, 5u, 3u) - 0.5;
    let grain = noise(uv, 15u, 8u) - 0.5;
    let chip = noise(uv, 47u, 31u) - 0.5;
    let grit = noise(uv, 133u, 119u) - 0.5;
    var x = uv.x + 0.061 * drift + 0.024 * grain + 0.009 * chip + 0.003 * grit;
    x += (p.grain_lean * sin(TAU * uv.y)) / LEAN_DIVISOR;
    var y = uv.y + 0.058 * grain + 0.016 * chip + 0.005 * grit;

    var wound = 0.0;
    var core = 0.0;
    var rings = 0.0;
    var collar = 0.0;
    let eyes = (p.bark_form.traits & EYES) != 0u;
    let healed = (p.bark_form.traits & HEALED) != 0u;
    let grid = fract(uv) * vec2f(select(f32(SOCKET_COLUMNS), 2.0, eyes), f32(SOCKET_ROWS));
    // A tiny negative coordinate can round up to the far edge of the last cell.
    let cell = min(vec2u(grid), vec2u(SOCKET_COLUMNS - 1u, SOCKET_ROWS - 1u));
    let site = socket_at(cell);
    if site.size > 0.0 && p.bark_form.sockets != 0u {
        let offset = (grid - vec2f(cell) - site.centre) / site.size;
        let dy = offset.y;
        let dx = offset.x + dy * site.slant;
        var d2 = 1.44 * dx * dx + site.stretch * dy * dy;
        if eyes {
            let reach = 0.94 * abs(dx) + 1.24 * abs(dy + 0.57 * dx * dx);
            d2 = reach * reach;
        }
        if d2 < 0.105 {
            // Bend the fibres outwards around the socket.
            let bend = 1.0 - smooth_unit(d2 / 0.105);
            x -= dx * bend * site.size * 0.188;
            y += dy * bend * site.size * 0.054;
            let d = max(sqrt(d2) * 7.6 + chip * select(0.29, 0.76, healed) + grit * 0.17, 0.0);
            core = 1.0 - smooth_unit((d - 0.27) * 2.6);
            wound = 1.0 - smooth_unit(abs(d - 0.53) * 6.0);
            collar = (1.0 - smooth_unit(abs(d - 0.86) * 2.75)) * (0.91 + grain);
            rings = sin(d * 30.0 + 1.9 * grit) * (1.0 - smooth_unit(d * 0.74));
            if healed {
                let left = bend * (0.32 + grain * 0.32 + chip * 0.25);
                core *= left;
                wound *= left;
                collar *= left * 0.52;
                rings *= left * 0.16;
            }
        }
    }

    var s: BarkSample;
    s.position = vec2f(x, y);
    s.drift = drift;
    s.grain = grain;
    s.chip = chip;
    s.grit = grit;
    s.face = noise(s.position, period(p.bark_form.face.x), period(p.bark_form.face.y));
    s.wound = wound;
    s.core = core;
    s.rings = rings;
    s.collar = collar;
    s.scar = 0.41 * collar - 0.39 * wound - 0.32 * core;
    s.relief = s.scar;
    s.edge = 1.0;
    s.tint = vec3f(1.0);
    return s;
}

// How the bark splits as the trunk grows.
struct Fractures {
    // Long splits around the trunk, how often they wander along it, and the narrower forks
    // between them.
    across: f32,
    along: f32,
    forks: f32,
    // Width of a split as a fraction of the distance between two.
    width: f32,
    // Strength of the cracks across the splits.
    checks: f32,
    // Raggedness of the edges.
    rough: f32,
    // Splits that the pattern moves sideways over one repeat, which makes a net of them.
    lean: f32,
    // The forks: their width, how often they are open and their depth.
    fork_width: f32,
    fork_open: f32,
    fork_depth: f32,
    // The cracks across: how many along the trunk, their width and how often they are open.
    check_rows: f32,
    check_width: f32,
    check_open: f32,
    // Depth of the finest splinters.
    splinters: f32,
    // How far the edges of a split lift.
    lip: f32,
}

// The splits at one point.
struct Cracks {
    // Depth of them all, from 0 to 1.
    channel: f32,
    // Height of the bark between them.
    lift: f32,
    // Distance from the middle of the nearest long split.
    gap: f32,
    // The parts: long splits, their edges, forks and cracks across.
    seam: f32,
    lip: f32,
    branch: f32,
    check: f32,
    // Noise that the splits follow.
    splinter: f32,
    bend: f32,
    crossing: f32,
}

// Opens long splits along the trunk. Their width and depth vary independently,
// so one split can taper out while its neighbour opens.
fn fracture(s: BarkSample, f: Fractures) -> Cracks {
    let columns = structure_period(f.across);
    let rows = structure_period(f.along);
    let forks = structure_period(f.forks);
    let pos = s.position;

    let splinter = noise(pos, 83u, 14u) - 0.5;
    let ragged = f.rough * (0.15 * s.chip + 0.078 * s.grit + 0.16 * splinter);
    let bend = noise(pos, columns, rows) - 0.5;
    let lean = f.lean * pos.y;
    let axis = pos.x * f32(columns) + 0.94 * bend + ragged + lean + 0.33 * s.grain;
    let gap = abs(axis - round(axis));
    let width = f.width * (1.13 + 0.78 * s.grain + 0.52 * s.chip + 0.6 * splinter);
    let open = saturate(0.78 + 1.55 * (s.face - 0.5) + 0.75 * s.chip);
    let seam = cut(gap, width) * open;
    let lip = cut(gap - width, width) * open;

    // Narrower forks join the main splits, and short cross-checks arrest them
    // at uneven heights.
    let fork = pos.x * f32(forks) - lean + 1.54 * s.grain - 0.83 * bend + ragged;
    let branch = cut(ridge(fork), f.fork_width)
        * saturate(f.fork_open - 1.23 * (s.face - 0.5) + 0.62 * s.chip);
    let crossing = noise(pos + vec2f(0.0, 0.016 * bend), columns, u32(f.check_rows))
        + 0.097 * s.grit
        + 0.09 * splinter;
    let check = cut(crossing - 0.48, f.check_width)
        * saturate(f.check_open + 1.08 * s.chip - 0.63 * s.grain);
    let split = max(max(seam, f.fork_depth * branch), f.checks * check);
    let splinters = cut(splinter + 0.19 * s.grit, 0.127) * saturate(0.5 + s.grain + s.chip);

    var c: Cracks;
    c.channel = saturate(split + f.splinters * splinters);
    c.lift = f.lip * lip + 0.23 * splinter + 0.19 * bend + 0.17 * f.rough * s.chip;
    c.gap = gap;
    c.seam = seam;
    c.lip = lip;
    c.branch = branch;
    c.check = check;
    c.splinter = splinter;
    c.bend = bend;
    c.crossing = crossing;
    return c;
}
