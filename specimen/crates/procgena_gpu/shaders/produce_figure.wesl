// The outline and the unevenness of one fruit or vegetable, shared by its mesh and its maps,
// so that grooves, eyes and scars of the relief land on those of the skin. Lengths are in
// centimetres. After ProcThreeTree 2.31.0, nature/produce-shape.js. See fruit/LICENSE-TreeGen.

// The numbers of `ProduceForm`.
const APPLE=0u; const PEAR=1u; const PEACH=2u; const ORANGE=3u; const LEMON=4u; const LIME=5u;
const BANANA_HAND=6u; const BANANA_FINGER=7u; const PINEAPPLE=8u; const MANGO=9u; const AVOCADO=10u;
const COCONUT=11u; const POMEGRANATE=12u; const STRAWBERRY=13u; const WATERMELON=14u;
const PUMPKIN=15u; const BUTTERNUT=16u; const TOMATO=17u; const AUBERGINE=18u; const PEPPER=19u;
const CUCUMBER=20u; const COURGETTE=21u; const MAIZE=22u; const POTATO=23u; const CARROT=24u;
const BEETROOT=25u; const ONION=26u; const GARLIC=27u; const CABBAGE=28u; const BROCCOLI=29u;
const KIWI=30u; const DRAGON_FRUIT=31u; const LYCHEE=32u; const FIG=33u; const GRAPES=34u;
const CHILLI=35u; const BEAN_POD=36u; const LEEK=37u; const MUSHROOM=38u;

// The cuts.
const WHOLE=0u; const HALF=1u; const ACROSS=2u; const WEDGE=3u; const SLICE=4u;

const PI=3.14159265358979;
const TAU=6.28318530717959;
// Steps of the outline's table.
const STEPS=256u;

// `Figure::words` in src/produce/figure.rs writes this.
struct Figure {
    form: u32,
    seed: u32,
    cut: u32,
    closeup: u32,
    // The part of a turn that a cut from end to end leaves, or 0.
    around: f32,
    // The stretch of the outline that a cut across leaves.
    start: f32,
    end: f32,
    ribs: f32,
    // Height of the stalk's end.
    top: f32,
    // Largest radius.
    wide: f32,
    phase: f32,
    // Length of the outline from end to end.
    arc: f32,
    bend: f32,
    side: f32,
    // From 0 (fresh) through 1 (old) to 2 (spoilt).
    old: f32,
    unripe: f32,
    vary: f32,
    bumps: f32,
    stem: f32,
    // How round the backs of the ribs are.
    round: f32,
    shift: vec3f,
    wobble: f32,
    edges: f32,
    edge_depth: f32,
    belly: f32,
    flat_: f32,
    crest: f32,
    keeps_top: f32,
    // 0 on its foot, 1 on its side, 2 on its side with its bend level.
    lie: f32,
    tip: f32,
    firm: f32,
    upright: f32,
    eye_count: f32,
    // Of the whole piece, in metres.
    height: f32,
    // Colours of the skin in linear light.
    base: vec4f,
    accent: vec4f,
    // The groove in front of each rib.
    depths: array<vec4f, 3>,
    // Radius, height, length along the outline and the area below, at even steps of its pace.
    outline: array<vec4f, 257>,
    // Fruitlets or knobs: place around, length along the outline and place on it.
    eyes: array<vec4f, 300>,
    noise: array<f32, 512>,
    order: array<u32, 512>,
}
@group(0) @binding(0) var<storage, read> f: Figure;

// Draw `index` of ProcThreeTree's random(seed), from 0 to 1.
fn rand(seed: u32, index: u32) -> f32 {
    let state = seed + (index + 1u) * 0x6d2b79f5u;
    var t = (state ^ (state >> 15u)) * (state | 1u);
    t ^= t + (t ^ (t >> 7u)) * (t | 61u);
    return f32(t ^ (t >> 14u)) / 4294967296.0;
}

// The closest whole number, upwards from a half.
fn nearest(x: f32) -> f32 { return floor(x + 0.5); }

// A smooth step from 0 at `a` to 1 at `b`, which may lie below `a`.
fn ramp(a: f32, b: f32, x: f32) -> f32 {
    let t = saturate((x - a) / (b - a));
    return t * t * (3.0 - 2.0 * t);
}

// Noise in space from 0 to 1. Read at a point of the surface, it has no seam and no pinch
// where the texture closes at the two ends.
fn solid(p: vec3f) -> f32 {
    let cell = vec3i(floor(p));
    var a = p - floor(p);
    a *= a * (3.0 - 2.0 * a);
    let low = vec3u(cell & vec3i(255));
    let high = vec3u((cell + 1) & vec3i(255));

    // The four edges of the cell along Z, then its eight corners.
    let rows = vec2u(f.order[low.x], f.order[high.x]);
    let near = vec2u(f.order[rows.x + low.y], f.order[rows.y + low.y]);
    let far = vec2u(f.order[rows.x + high.y], f.order[rows.y + high.y]);
    let front = vec4f(f.noise[near.x + low.z], f.noise[near.y + low.z],
        f.noise[far.x + low.z], f.noise[far.y + low.z]);
    let back = vec4f(f.noise[near.x + high.z], f.noise[near.y + high.z],
        f.noise[far.x + high.z], f.noise[far.y + high.z]);
    let face = mix(front, back, a.z);
    let line = mix(face.xz, face.yw, a.x);
    return mix(line.x, line.y, a.y);
}

// The outline at the place `t`, from 0 at the foot to 1 at the stalk: radius, height, length
// from the foot and the area below.
fn read(t: f32) -> vec4f {
    let x = clamp(t * f32(STEPS), 0.0, f32(STEPS) - 1e-4);
    let i = u32(x);
    return mix(f.outline[i], f.outline[i + 1u], x - f32(i));
}

// The height on the axis from which the flesh is drawn. Its ends stay clear of the dimples.
fn core(t: f32) -> f32 {
    let low = f.outline[0].y;
    let high = f.outline[STEPS].y;
    let inset = min(0.5 * (high - low), 0.9 * f.wide);
    return min(high - inset, max(low + inset, read(t).y));
}

// 0 in the groove between two ribs, 1 on their backs.
fn rib(u: f32) -> f32 {
    if f.ribs == 0.0 { return 1.0; }
    return pow(max(0.0, sin(PI * fract(fract(u) * f.ribs))), f.round);
}
fn groove(u: f32) -> f32 {
    if f.ribs == 0.0 { return 0.0; }
    let i = u32(nearest(fract(u) * f.ribs)) % u32(f.ribs);
    return f.depths[i / 4u][i % 4u] * (1.0 - rib(u));
}

// The seam down one side of a peach.
fn suture(u: f32) -> f32 { return exp(-abs(sin((u - 0.79) * PI)) / 0.1); }

// Peel gathers in short folds where a citrus fruit hung, and a few finer ones at its foot.
fn crease(u: f32, t: f32) -> f32 {
    var look: vec3f;
    switch f.form {
        case ORANGE: { look = vec3f(11.0, 0.05, 0.86); }
        case LEMON: { look = vec3f(8.0, 0.07, 0.84); }
        case LIME: { look = vec3f(8.0, 0.05, 0.86); }
        default: { return 0.0; }
    }
    if t < look.z { return 0.0; }
    let reach = (t - look.z) / (1.0 - look.z);
    let way = u * look.x + 0.6 * sin(u * TAU * 3.0 + f.phase);
    let own = 0.35 + 0.65 * abs(sin(floor(way + 0.5) * 2.4 + f.phase));
    let d = abs(way - nearest(way)) / 0.17;
    let near = saturate((reach - (1.0 - own) * 0.6) * 3.0);
    return look.y * own * near * near * (3.0 - 2.0 * near) * exp(-d * d);
}

struct Eye {
    id: u32,
    // Place in the cell of the closest eye, in centimetres around and along the skin.
    at: vec2f,
    // How much further the second closest eye is.
    edge: f32,
    // 0 in the seam between two eyes, 1 on their backs.
    dome: f32,
}
// The fruitlet of a pineapple or the knob of a lychee at a point of the skin.
fn eye(u: f32, t: f32) -> Eye {
    let count = i32(f.eye_count);
    let small = count > 200;
    let reach = select(22, 40, small);
    let here = read(t);
    let round = here.x * TAU;
    let middle = i32(nearest(here.w / f.outline[STEPS].w * f.eye_count - 0.5));
    var first = 1e9;
    var second = 1e9;
    var found = Eye(0u, vec2f(0.0), 0.0, 0.0);
    for (var i = max(0, middle - reach); i < min(count, middle + reach + 1); i++) {
        let y = here.z - f.eyes[i].y;
        if y * y > second { continue; }
        var x = u - f.eyes[i].x;
        x = (x - nearest(x)) * round;
        let d = x * x + y * y;
        if d < first {
            second = first;
            first = d;
            found.id = u32(i);
            found.at = vec2f(x, y);
        } else if d < second {
            second = d;
        }
    }
    found.edge = sqrt(second) - sqrt(first);
    found.dome = min(1.0, found.edge / select(1.3, 0.3, small));
    return found;
}

// Kernels of maize stand in rows that wander a little. Each has its own size, height and
// roundness.
const KERNEL_ROWS=16u;
const KERNEL_LENGTH=0.47;
struct Kernel {
    // The first of its own four draws, for `kernel_own`.
    id: u32,
    // Place on the kernel, from -1 to 1 between its edges.
    at: vec2f,
}
fn kernel_id(row: u32, j: i32) -> u32 { return u32((i32(row) * 131 + j * 17) & 1023) * 4u; }
fn kernel_own(id: u32) -> f32 { return rand(f.seed + 733u, 2u * KERNEL_ROWS + id); }
fn kernel_shift(row: u32) -> f32 { return rand(f.seed + 733u, row); }
fn kernel_pace(row: u32) -> f32 { return 0.93 + 0.14 * rand(f.seed + 733u, KERNEL_ROWS + row); }
fn kernel_sway(t: f32) -> f32 { return 0.03 * sin(3.0 * t + f.phase); }
fn kernel(u: f32, t: f32) -> Kernel {
    let c = fract(u + kernel_sway(t) + 9.0) * f32(KERNEL_ROWS);
    let row = u32(c) % KERNEL_ROWS;
    let along = read(t).z / KERNEL_LENGTH * kernel_pace(row) + 0.5 * f32(row % 2u) + kernel_shift(row);
    let j = floor(along);
    let id = kernel_id(row, i32(j));

    // The gaps between neighbours are never quite level.
    let y = (along - j - 0.5) * 2.0 + 0.2 * (kernel_own(id + 1u) - 0.5) * f.bumps;
    let x = (fract(c) - 0.5) * 2.0 + 0.16 * (kernel_own(id) - 0.5) * f.bumps;
    return Kernel(id, vec2f(x + 0.1 * y * (kernel_own(id + 2u) - 0.5), y));
}
// Where the point `at` of kernel `j` of a row sits on the skin.
fn kernel_place(row: u32, j: i32, at: vec2f) -> vec2f {
    let id = kernel_id(row, j);
    let along = f32(j) + 0.5 + (at.y - 0.2 * (kernel_own(id + 1u) - 0.5) * f.bumps) / 2.0
        - 0.5 * f32(row % 2u) - kernel_shift(row);
    let t = place_at(along / kernel_pace(row) * KERNEL_LENGTH);
    let u = (f32(row) + 0.5 + (at.x - 0.16 * (kernel_own(id) - 0.5) * f.bumps) / 2.0) / f32(KERNEL_ROWS);
    return vec2f(u - kernel_sway(t), t);
}

// The place along the outline at the length `s` from the foot.
fn place_at(s: f32) -> f32 {
    var a = 0u;
    var b = STEPS;
    while b - a > 1u {
        let middle = (a + b) / 2u;
        if f.outline[middle].z <= s { a = middle; } else { b = middle; }
    }
    let gap = f.outline[b].z - f.outline[a].z;
    return (f32(a) + (s - f.outline[a].z) / select(gap, 1.0, gap == 0.0)) / f32(STEPS);
}

// How deep the folds of an old skin become.
fn wither() -> f32 {
    switch f.form {
        case COCONUT: { return 0.0; }
        case WATERMELON: { return 0.01; }
        case MAIZE: { return 0.015; }
        case PUMPKIN, BUTTERNUT, ONION, GARLIC, PINEAPPLE: { return 0.02; }
        case BANANA_FINGER, BANANA_HAND: { return 0.03; }
        case CARROT, AUBERGINE: { return 0.08; }
        case PEPPER, BEAN_POD: { return 0.1; }
        case CHILLI: { return 0.12; }
        default: { return 0.05; }
    }
}

// The surface before it is bent or laid down. `u` runs round the piece in turns, `t` from foot
// to stalk.
fn skin_point(u: f32, t: f32) -> vec3f {
    let a = u * TAU + f.shift.x * sin(u * TAU + 1.0) + f.shift.y * sin(2.0 * u * TAU);
    let here = read(t);
    let r = here.x;
    let y = here.y;
    let ends = min(1.0, 3.2 * r / f.wide);

    // Ribs, edges and what is special to one kind.
    var k = 1.0 - groove(u) * ends;
    k *= 1.0 - f.edge_depth * (0.5 - 0.5 * cos(f.edges * u * TAU)) * ends;
    k *= 1.0 + f.belly * cos(a - 1.57) * sin(PI * t) * (0.35 + t);
    switch f.form {
        case PEACH: { k *= 1.0 - 0.08 * suture(u) * ends; }
        case PINEAPPLE, LYCHEE: {
            let dome = eye(u, t).dome;
            if f.form == PINEAPPLE { k *= 0.975 + 0.05 * dome * ends; }
            else { k *= 0.965 + 0.06 * sqrt(dome) * ends; }
        }
        case MAIZE: { k *= 0.985 + 0.03 * abs(sin(16.0 * PI * u)) * ends; }
        default: {}
    }
    k *= 1.0 - crease(u, t) * ends;

    // Lumps, and rings of a carrot that swell unevenly between its grooves.
    let p = vec3f(cos(a) * r, y, -sin(a) * r);
    let q = p * 1.35 / f.wide;
    let lump = solid(q + vec3f(9.0, 0.0, 0.0)) + 0.45 * solid(2.3 * q + vec3f(0.0, 4.0, 0.0)) - 0.725;
    k *= 1.0 + f.wobble * f.vary * f.bumps * 1.7 * lump * ends;
    if f.form == CARROT {
        k *= 1.0 + 0.05 * f.bumps * (solid(vec3f(3.0 + p.x * 0.3, y * 1.5, 5.0 + p.z * 0.3)) - 0.5) * ends;
    }

    // Old fruit dries out and its skin falls into folds.
    if f.old > 0.0 {
        let fold = 1.0 - abs(2.0 * solid(q * vec3f(2.6, 1.1, 2.6) + vec3f(3.0, 0.0, 7.0)) - 1.0);
        k *= 1.0 - f.old * (0.02 + wither() * fold * fold) * ends;
    }
    let sink = select(0.0, groove(u) * -3.0 * ends * exp(-r), f.crest > 0.0 && t > 0.5);
    return vec3f(p.x * k, y + sink, p.z * k * f.flat_);
}

// Curves the axis: a bend towards X, then one towards Z.
fn curve(at: vec3f) -> vec3f {
    var p = at;
    if abs(f.bend) >= 1e-5 {
        let a = f.bend * (p.y - f.top / 2.0);
        let r = 1.0 / f.bend - p.x;
        // 1/k - r cos(a), written so that a slight bend keeps its digits.
        p.x = 2.0 * sin(a / 2.0) * sin(a / 2.0) / f.bend + p.x * cos(a);
        p.y = f.top / 2.0 + r * sin(a);
    }
    if abs(f.side) >= 1e-5 {
        let a = f.side * (p.y - f.top / 2.0);
        let r = 1.0 / f.side - p.z;
        p.z = 2.0 * sin(a / 2.0) * sin(a / 2.0) / f.side + p.z * cos(a);
        p.y = f.top / 2.0 + r * sin(a);
    }
    return p;
}
