// Marks of a known size on a skin: pores, freckles, seeds, eyes, scratches and rot. Each is drawn
// around its own point, so it stays round near the ends and runs on across the closing line.
// After ProcThreeTree 2.31.0, nature/produce-texture.js. See fruit/LICENSE-TreeGen.
import package::produce_figure::{f, ramp, read, solid, PI, TAU};
import package::produce_paint::{look, hex, place, squared, stage, steep};

// `Stamp` in src/produce/marks.rs.
struct Stamp {
    // Places around the skin and along it.
    at: vec2f,
    // Radius in centimetres.
    size: f32,
    kind: u32,
    // sRGB, and its strength.
    ink: vec4f,
    // What the numbers mean depends on the kind.
    own: vec4f,
    // The part of the maps that it may touch: left, bottom, right and top.
    bounds: vec4f,
}
@group(0) @binding(2) var<storage, read> stamps: array<Stamp>;

const DOT=0u; const LINE=1u; const ROT=2u; const PORE=3u; const SEED=4u; const WART=5u;
const BUD_EYE=6u; const CLEFT=7u; const FLOWER_BUD=8u;

struct Corner {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) id: u32,
}
@vertex
fn stamp(@builtin(vertex_index) i: u32, @builtin(instance_index) id: u32) -> Corner {
    // A texel of room on every side keeps rounding from cutting a rim.
    let box = stamps[id].bounds + vec4f(-1.0, -1.0, 1.0, 1.0) / look.size;
    let far = vec2f(f32(i & 1u), f32(i >> 1u));
    let at = mix(box.xy, box.zw, far);
    return Corner(vec4f(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0), id);
}

// Colour over what is there, and what adds to height and roughness.
var<private> cover: vec4f;
var<private> lift: f32;
var<private> gloss: f32;
fn ink(c: vec3f, amount: f32) {
    let a = saturate(amount);
    cover = vec4f(c * a, a) + cover * (1.0 - a);
}

struct Marked {
    @location(0) colour: vec4f,
    @location(1) surface: vec4f,
}

@fragment
fn mark(corner: Corner) -> Marked {
    let s = stamps[corner.id];
    let texel = corner.position.xy;

    // The way from the mark's own point over the skin, in centimetres.
    let here = read(place(texel.y));
    let own = read(s.at.y);
    let r = max(0.004 * f.wide, (here.x + own.x) / 2.0);
    let around = (texel.x / look.size - look.skin.x) / look.skin.z - s.at.x;
    let way = vec2f(around * TAU * r, here.z - own.z);
    let e = length(way) / s.size;
    if e >= 1.0 || abs(around) > 0.5 { discard; }

    let q = way / s.size;
    switch s.kind {
        case DOT: { dot_(s, way, e); }
        case LINE: { line(s, e); }
        case ROT: { rot(s, q, e); }
        case PORE: { pore(s, q, e); }
        case SEED: { seed(s, q, e); }
        case WART: { wart(s, e); }
        case BUD_EYE: { bud_eye(q); }
        case CLEFT: { cleft(s, way); }
        default: { flower_bud(s, e); }
    }
    return Marked(cover, vec4f(lift * steep(texel.y), gloss, 0.0, 0.0));
}

// `own`: half its width, strength, height and roughness.
fn dot_(s: Stamp, way: vec2f, e: f32) {
    let d = length(way / vec2f(s.own.x, s.size));
    if d >= 1.0 { return; }
    let m = squared(1.0 - d * d) * s.own.y;
    ink(s.ink.rgb, s.ink.a * min(1.0, 1.7 * m));
    lift = s.own.z * m;
    gloss = s.own.w * m;
}

// One step of a line. `own`: strength, height, roughness and how soon the ink is full.
fn line(s: Stamp, e: f32) {
    let k = (1.0 - e) * s.own.x;
    ink(s.ink.rgb, s.ink.a * min(1.0, s.own.w * k));
    lift = s.own.y * k;
    gloss = s.own.z * k;
}

// A soft brown patch with a ragged edge. `own.x` tells one from the next.
fn rot(s: Stamp, q: vec2f, e: f32) {
    let way = s.own.x;
    let edge = 0.95 - e + 0.75 * (solid(vec3f(q.x * 1.3 + way, q.y * 1.3, way)) - 0.5)
        + 0.3 * (solid(vec3f(q.x * 4.0, q.y * 4.0 + way, way)) - 0.5);
    let a = ramp(0.0, 0.6, edge) * ramp(1.0, 0.8, e);
    ink(s.ink.rgb, s.ink.a * a);
    lift = -0.012 * f.wide * a;
    gloss = 0.16 * a;
}

// One of the three pores of a coconut, whose number is `own.x`.
fn pore(s: Stamp, q: vec2f, e: f32) {
    let d = e + 0.1 * sin(4.0 * atan2(q.y, q.x) + s.own.x);
    ink(hex(0x3a281cu), ramp(0.82, 0.6, d));
    ink(hex(0x8a6a4au), 0.65 * ramp(0.4, 0.2, d));
    lift = -0.28 * ramp(0.8, 0.35, d) + 0.05 * exp(-squared((d - 0.82) / 0.1));
    gloss = -0.2 * ramp(0.6, 0.4, d);
}

// The seed of a strawberry in a pit of its own. `own.x` is how ripe it is.
fn seed(s: Stamp, q: vec2f, e: f32) {
    let ground = stage(mix(look.base, hex(0xd5dda0u), 0.88), look.base * 0.72);
    ink(ground * 0.6, 0.5 * ramp(0.85, 0.45, e));
    let d = length(vec2f(q.x / 0.21, (q.y - 0.012 / s.size) / 0.36));
    let on = ramp(1.0, 0.8, d);
    ink(mix(look.accent, hex(0xc08f3cu), s.own.x), on);
    ink(hex(0x6b4a2bu), 0.4 * on * ramp(0.5, 1.0, d));
    lift = -0.05 * ramp(1.0, 0.15, e) + 0.05 * sqrt(max(0.0, 1.0 - d * d));
    gloss = 0.18 * on;
}

// The blunt wart of a cucumber with the pale scar of a spine.
fn wart(s: Stamp, e: f32) {
    ink(s.ink.rgb, s.ink.a * ramp(1.0, 0.6, e));
    ink(hex(0xd9d9aeu), 0.85 * ramp(0.3, 0.14, e));
    lift = 0.075 * squared(1.0 - e * e);
}

// The eye of a potato: a sprout bud under a curved brow.
fn bud_eye(q: vec2f) {
    let brow = exp(-squared((q.y - 0.22 + 0.55 * q.x * q.x) / 0.11)) * ramp(0.95, 0.45, abs(q.x));
    let pit = exp(-squared(q.x / 0.42) - squared((q.y + 0.04) / 0.2));
    ink(hex(0x5a4431u), 0.5 * pit + 0.35 * brow * ramp(0.05, 0.35, q.y + 0.1));
    lift = 0.035 * brow - 0.13 * pit + 0.075 * exp(-squared(q.x / 0.11) - squared((q.y + 0.05) / 0.09));
}

// The level cleft where a side root of a carrot came out, under a swollen lip. `own`: depth,
// thickness, sag and number.
fn cleft(s: Stamp, way: vec2f) {
    let x = way.x / s.size;
    let thick = s.own.y;
    let d = way.y - s.own.z * x * x - 0.03 * s.size * sin(5.0 * x + s.own.w);
    let ends = ramp(1.0, 0.35, abs(x)) * s.own.x;
    let a = exp(-squared(d / thick)) * ends;
    let lip = exp(-squared((d - 2.6 * thick) / (1.7 * thick))) * ends;
    ink(hex(0x6e3413u), 0.72 * a);
    ink(hex(0xf4b47au), 0.24 * lip);
    lift = -0.085 * a + 0.034 * lip;
    gloss = 0.18 * a;
}

// A closed flower of broccoli. `own.x` is how far its rosette stands out.
fn flower_bud(s: Stamp, e: f32) {
    let dome = sqrt(max(0.0, 1.0 - e * e));
    ink(s.ink.rgb * (0.58 + 0.56 * dome), ramp(1.0, 0.75, e));
    lift = s.size * 0.8 * dome * (0.6 + s.own.x);
}
