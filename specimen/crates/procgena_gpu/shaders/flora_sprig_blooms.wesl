// The model of a tree's head of flowers or fruit: a truss, spike, globe or single flower.
// `src/flora_maps/blooms.rs` describes the head of each species, and `Bloom::triangles` there
// counts its triangles. ProcThreeTree 2.31.0 src/tree-flower-geometry.js.
//
// A head is worked out along +Z from the origin, in units that `bloom.unit` turns into heads,
// and then turned to +X like every other sprig.
//
// Shader compilers copy a function to every place that calls it, and run out of room if large
// ones are called from many. So `part_of` describes every piece of every kind of flower, and
// one loop draws them.

import package::flora_common::{p, PI, SHOOT_SPRIGS};
import package::flora_sprig_flowers::vary;
import package::flora_sprig_mesh::{begin_model, finish_model, triangle, FLOWER_STALK, FRUIT, PETAL};
import package::flora_sprig_organs::organ_length;
import package::surface::Point;

// Values of `Bloom::head`, `kind`, `style`, `solid` and `profile`, which the enums in
// `src/flora_maps/blooms.rs` name.
const ONE = 1u;
const BALL = 2u;
const FLAT = 3u;
const SPIKE = 4u;
const CONE = 5u;
const MOP = 6u;

const OPEN = 1u;
const BELL = 2u;
const SABRE = 3u;
const PEA = 4u;
const LIPPED = 5u;
const FLORET = 6u;
const PUFF = 7u;
const RIPE = 8u;
const VEIL = 9u;

const ROUND = 0u;
const NOTCH = 1u;
const STRAP = 3u;
const POINTED = 4u;
const LOBE = 5u;
const PAPERY = 6u;

const BEAD = 0u;
const SPHERE = 1u;
const DROP = 2u;
const STAR = 7u;
const STALK = 10u;
const TUBE = 11u;
const CUP = 12u;
const TRUMPET = 13u;

struct Bloom {
    head: u32, kind: u32, count: u32, style: u32,
    spread: f32, size: f32, stem: f32, stem_width: f32,
    cover: f32, rise: f32, low: f32, high: f32,
    taper: f32, shrink: f32, lean: f32, lean_tip: f32,
    // Angle of every flower about the way it faces, or a negative number if they differ.
    spin: f32, sag: f32, berries: f32, steps: u32,
    // One more than the outline of the spike's core, or 0 for none.
    solid: u32, unit: f32, petals: u32, whorls: u32,
    wide: f32, cup: f32, curl: f32, fold: f32,
    claw: f32, tube: f32, bore: f32, boss_size: f32,
    boss_height: f32, boss_at: f32, stamen: f32, stamen_spread: f32,
    stamen_width: f32, stamens: u32, long: f32, lip: f32,
    throat: f32, waist: f32, lobe: f32, lobe_cup: f32,
    lobes: u32, eye_reach: f32, arch: f32, keel_length: f32,
    hairs: u32, hair: f32, core: f32, hair_cover: f32,
    profile: u32, sides: u32, shade: f32, girth: f32,
    ribs: u32, rib: f32, shades: u32, fine: u32,
    // Where the heads grow, which `flora_blooms.wesl` reads.
    pose: u32, length: f32, light: f32, most_light: f32,
    per: f32, wood: f32, apex: f32, trunk: f32,
    along: vec2f, apex_at: vec2f,
    outer: f32, crest: f32,
    // How many models of different heads there are.
    versions: u32,
    // On a tree with a season, the length of its heads as a share of their full length. 0 on
    // other trees.
    grown: f32,
    // Colours in linear light. The fourth number is 0 for a part that there isn't.
    petal: vec4f, stalk: vec4f, eye: vec4f, boss: vec4f,
    anther: vec4f, filament: vec4f, marked: vec4f, tube_colour: vec4f,
    keel: vec4f, sepals: vec4f, core_low: vec4f, core_high: vec4f,
    calyx: vec4f, hues: array<vec4f, 5>,
}
@group(0) @binding(14) var<storage, read> bloom: Bloom;

// The index of the first model of a head. On trees whose sprigs are whole shoots it follows
// those, and otherwise it takes the place of the first picture of a flower.
fn bloom_model() -> u32 {
    return select(2u, 24u, p.sprigs == SHOOT_SPRIGS);
}

// The version of the head being built, from 0.
var<private> version: u32;

// The angle between one flower and the next: the golden angle.
const TURN = 2.39996323;

// Half the width of a petal at stations from its foot to its tip, five to a `style`.
const FINE = array<vec2f, 35>(
    vec2f(0.2, 0.44), vec2f(0.45, 0.88), vec2f(0.7, 1), vec2f(0.9, 0.78), vec2f(1, 0.36),
    vec2f(0.2, 0.42), vec2f(0.45, 0.84), vec2f(0.72, 1), vec2f(0.93, 0.86), vec2f(1, 0.58),
    vec2f(0.18, 0.13), vec2f(0.36, 0.2), vec2f(0.58, 0.88), vec2f(0.8, 1), vec2f(1, 0.46),
    vec2f(0.24, 0.72), vec2f(0.6, 1), vec2f(0.88, 0.8), vec2f(1, 0.36), vec2f(1, 0.36),
    vec2f(0.22, 0.72), vec2f(0.45, 1), vec2f(0.76, 0.62), vec2f(1, 0.05), vec2f(1, 0.05),
    vec2f(0.06, 0.86), vec2f(0.35, 1), vec2f(0.7, 0.92), vec2f(0.9, 0.66), vec2f(1, 0.28),
    vec2f(0.14, 0.6), vec2f(0.34, 0.96), vec2f(0.6, 1), vec2f(0.82, 0.6), vec2f(1, 0.06),
);
// The same for simple petals, three to a `style`.
const PLAIN = array<vec2f, 21>(
    vec2f(0.5, 0.94), vec2f(0.87, 0.82), vec2f(1, 0.36),
    vec2f(0.56, 0.92), vec2f(0.92, 0.9), vec2f(1, 0.62),
    vec2f(0.3, 0.16), vec2f(0.68, 1), vec2f(1, 0.5),
    vec2f(0.55, 1), vec2f(1, 0.42), vec2f(1, 0.42),
    vec2f(0.48, 1), vec2f(1, 0.05), vec2f(1, 0.05),
    vec2f(0.12, 0.9), vec2f(0.6, 1), vec2f(1, 0.36),
    vec2f(0.3, 0.86), vec2f(0.66, 0.9), vec2f(1, 0.12),
);

// Points along shapes that are turned about an axis, six to a shape: the height, from -1 to 1,
// and the radius. Shapes with fewer points repeat the last one.
const LATHES = array<vec2f, 60>(
    vec2f(-1, 0), vec2f(-0.6, 0.8), vec2f(0.35, 0.94), vec2f(1, 0), vec2f(1, 0), vec2f(1, 0),
    vec2f(-1, 0), vec2f(-0.78, 0.62), vec2f(-0.25, 0.97), vec2f(0.35, 0.94), vec2f(0.82, 0.57), vec2f(1, 0),
    vec2f(-1, 0), vec2f(-0.75, 0.3), vec2f(0.1, 0.72), vec2f(0.6, 1), vec2f(1, 0), vec2f(1, 0),
    vec2f(-1, 0), vec2f(-0.88, 0.62), vec2f(-0.3, 0.92), vec2f(0.55, 1), vec2f(0.92, 0.62), vec2f(1, 0),
    vec2f(-1, 0), vec2f(-0.8, 0.9), vec2f(0.8, 1), vec2f(1, 0), vec2f(1, 0), vec2f(1, 0),
    vec2f(-1, 0), vec2f(-0.93, 0.78), vec2f(-0.2, 1), vec2f(0.7, 0.93), vec2f(1, 0), vec2f(1, 0),
    vec2f(-1, 0), vec2f(-0.72, 0.72), vec2f(0, 1), vec2f(0.6, 0.72), vec2f(1, 0), vec2f(1, 0),
    vec2f(-1, 0), vec2f(-0.35, 0.94), vec2f(0.45, 0.9), vec2f(1, 0), vec2f(1, 0), vec2f(1, 0),
    vec2f(-1, 0), vec2f(0.05, 1), vec2f(1, 0), vec2f(1, 0), vec2f(1, 0), vec2f(1, 0),
    vec2f(-1, 0), vec2f(-0.86, 0.94), vec2f(-0.35, 1), vec2f(0.4, 0.74), vec2f(1, 0), vec2f(1, 0),
);
const POINTS = array<u32, 14>(4u, 6u, 5u, 6u, 4u, 5u, 5u, 4u, 3u, 5u, 2u, 2u, 2u, 5u);

// The height and radius of a turned shape at row `j`, as fractions of its own.
fn lathe_row(shape: u32, j: u32) -> vec2f {
    if shape < 10u {
        return LATHES[6u * shape + j];
    }
    let end = f32(j);
    switch shape {
        case STALK: {
            return vec2f(end, 1.0 - 0.28 * end);
        }
        case TUBE: {
            return vec2f(end, 0.4 + 0.6 * end);
        }
        case CUP: {
            return vec2f(end, 0.5 + 0.5 * end);
        }
        default: {
            let flare = mix(bloom.throat, bloom.lip, 0.8);
            let radii = array<f32, 5>(0.24, bloom.waist, bloom.throat, flare, bloom.lip);
            return vec2f(array<f32, 5>(0.0, 0.3, 0.72, 0.93, 1.0)[j], radii[j]);
        }
    }
}

// Two directions square to `axis` and to each other.
struct Frame {
    a: vec3f,
    b: vec3f,
}
fn frame(axis: vec3f) -> Frame {
    let a = normalize(cross(axis, select(vec3f(1, 0, 0), vec3f(0, 0, 1), abs(axis.z) < 0.9)));
    return Frame(a, cross(axis, a));
}
// The direction at `angle` around `axis`.
fn ray(axis: vec3f, angle: f32) -> vec3f {
    let f = frame(axis);
    return f.a * cos(angle) + f.b * sin(angle);
}

// Quarters of the close-up pictures that `paint_bloom` in `flora_heads.wesl` paints.
const RIBBED = 0u;
const VEINED = 1u;
const GRAINY = 3u;
fn cell(panel: u32, s: f32, t: f32) -> vec2f {
    let at = 0.055 + 0.89 * vec2f(s, t);
    if panel == VEINED {
        return vec2f(0, 0.5) + 0.5 * at;
    }
    return vec2f(select(0.75, 0.5, panel == RIBBED), 0.5) + vec2f(0.25, 0.5) * at;
}

fn corner(at: vec3f, normal: vec3f, colour: vec3f, uv: vec2f) -> Point {
    let size = organ_length() * bloom.unit;
    return Point(size * at.zxy, normal.zxy, colour, uv, 2u);
}

// What a part of a flower is drawn as.
const NOTHING = 0u;
const TURNED = 1u;
const LAMINA = 2u;
const THREAD = 3u;

struct Part {
    form: u32,
    // Part class for rigs and export.
    rig: u32,
    at: vec3f,
    // The axis of a turned shape, or the way that the flower of a petal faces. For a thread,
    // the place where it ends.
    axis: vec3f,
    // The direction that a petal points in from the middle of the flower.
    out: vec3f,
    // Outline of a turned shape or a petal.
    shape: u32,
    sides: u32,
    panel: u32,
    // Radius and length of a turned shape. The length of a petal, and half its width as a
    // fraction of that. Half the width of a thread's end.
    radius: f32,
    reach: f32,
    ribs: f32,
    rib: f32,
    spin: f32,
    // How soon the colour of the foot fades into that of the tip, as a fraction of the length.
    blend: f32,
    cup: f32,
    curl: f32,
    fold: f32,
    light: f32,
    low: vec3f,
    high: vec3f,
    // Colour at the foot of a petal, if its fourth number is 1.
    claw: vec4f,
    claw_reach: f32,
}

fn nothing() -> Part {
    var part: Part;
    part.form = NOTHING;
    return part;
}

fn turned(shape: u32, at: vec3f, axis: vec3f, radius: f32, reach: f32, sides: u32, low: vec3f, high: vec3f) -> Part {
    var part: Part;
    part.form = TURNED;
    part.rig = PETAL;
    part.at = at;
    part.axis = axis;
    part.shape = shape;
    part.sides = max(3u, 2u * sides / (2u + p.organ_detail));
    part.panel = GRAINY;
    part.radius = radius;
    part.reach = reach;
    part.blend = 1.0;
    part.low = low;
    part.high = high;
    return part;
}

fn stalk(low: vec3f, high: vec3f, radius: f32) -> Part {
    let way = high - low;
    let span = length(way);
    var part = turned(STALK, low, way / max(span, 1e-6), radius, span, 4u, bloom.stalk.rgb, bloom.stalk.rgb);
    part.sides = 4u;
    part.panel = RIBBED;
    part.rig = FLOWER_STALK;
    return part;
}

fn lamina(at: vec3f, axis: vec3f, out: vec3f, reach: f32, shape: u32, wide: f32, cup: f32, curl: f32, fold: f32, colour: vec3f) -> Part {
    var part: Part;
    part.form = LAMINA;
    part.rig = PETAL;
    part.at = at;
    part.axis = axis;
    part.out = out;
    part.shape = shape;
    part.panel = VEINED;
    part.radius = wide;
    part.reach = reach;
    part.cup = cup;
    part.curl = curl;
    part.fold = fold;
    part.light = 1.0;
    part.low = colour;
    part.high = colour;
    part.claw_reach = 0.35;
    return part;
}

fn thread(low: vec3f, high: vec3f, width: f32, colour: vec3f, tip: vec3f, i: u32) -> Part {
    var part: Part;
    part.form = THREAD;
    part.rig = PETAL;
    part.at = low;
    part.axis = high;
    part.panel = GRAINY;
    part.radius = width;
    part.spin = 1.7 * f32(i);
    part.low = colour;
    part.high = tip;
    return part;
}

// One flower of the head: its place, the way it faces, its size and its turn about that way.
struct Flower {
    at: vec3f,
    axis: vec3f,
    size: f32,
    spin: f32,
    petal: vec3f,
    // Where its stalk leaves the head's stem.
    foot: vec3f,
    stalked: bool,
}

fn flower_at(i: u32) -> Flower {
    var f: Flower;
    f.petal = bloom.petal.rgb;
    if bloom.shades > 0u {
        f.petal = bloom.hues[i % min(5u, bloom.shades)].rgb;
    }
    f.spin = select(bloom.spin, 1.9 * f32(i), bloom.spin < 0.0);
    f.stalked = true;
    f.size = bloom.size;

    let n = f32(bloom.count);
    let t = (f32(i) + 0.5) / n;
    let a = f32(i) * TURN;
    let around = vec3f(cos(a), sin(a), 0);
    let up = vec3f(0, 0, 1);
    switch bloom.head {
        case ONE: {
            f.at = up * bloom.stem;
            f.axis = up;
            f.spin = 0.0;
            f.stalked = false;
        }
        case BALL: {
            let z = 1.0 - 2.0 * t * bloom.cover;
            f.axis = around * sqrt(max(0.0, 1.0 - z * z)) + up * z;
            f.foot = up * bloom.stem;
            f.at = f.foot + f.axis * (bloom.spread * (1.0 + 0.1 * sin(17.0 * f32(i))));
            f.size *= 0.94 + 0.1 * cos(5.0 * f32(i));
        }
        case FLAT: {
            let q = sqrt(t);
            f.foot = up * bloom.stem;
            f.at = f.foot + around * (bloom.spread * q)
                + up * (bloom.rise * (1.0 - 0.42 * t) + 0.02 * sin(11.0 * f32(i)));
            f.axis = normalize(around * (0.5 * q) + up);
            f.size *= 0.94 + 0.1 * cos(5.0 * f32(i));
        }
        case CONE: {
            // Flowers crowd around side branches, which get shorter towards the tip.
            let each = clamp(u32(round(0.6 * sqrt(n))), 2u, 8u);
            let branch = i / each;
            let seed = 41u * version + 3u * branch;
            let rank = min(1.0, (f32(branch) + 0.5) * f32(each) / n);
            let z = mix(bloom.low, min(1.0, bloom.high), 1.0 - 0.98 * sqrt(1.0 - rank));
            let envelope = 1.0 - (z - bloom.low) / (1.0 - bloom.low);
            let turn = f32(branch) * TURN + 1.3 * f32(version) + 0.8 * (vary(seed) - 0.5);
            let out = vec3f(cos(turn), sin(turn), 0);
            let way = normalize(out + 0.5 * up);

            // They stand all around the branch, and the last one ends it.
            let ends = (i + 1u) % each == 0u || i + 1u == bloom.count;
            let place = (f32(i % each) + 0.6) / f32(each);
            let q = bloom.spread * envelope * (0.7 + 0.4 * vary(seed + 1u)) * (0.4 + 0.6 * place);
            let side = cross(up, out) * cos(a) + cross(way, cross(up, out)) * sin(a);
            let lean = mix(bloom.lean, bloom.lean_tip, rank);
            let beside = select(0.24 * bloom.spread * (0.4 + 0.6 * envelope), 0.0, ends);
            f.at = up * z + way * q + side * beside;
            f.axis = normalize(out * cos(lean) + up * sin(lean) + 0.6 * side);
            // The stalk of the last flower is the branch itself.
            f.foot = up * z + way * select(0.92 * q, 0.0, ends);
            f.stalked = bloom.solid == 0u;
        }
        default: {
            // Spikes keep their width.
            let z = mix(bloom.low, 1.0, t);
            f.size *= 1.0 - bloom.shrink * t;
            let q = bloom.spread * (1.0 - bloom.taper * t);
            let lean = mix(bloom.lean, bloom.lean_tip, t);
            f.at = around * q + up * z;
            f.axis = around * cos(lean) + up * sin(lean);
            f.foot = up * max(0.0, z - 0.5 * q);
            f.stalked = q > 0.03 && bloom.solid == 0u;
        }
    }
    return f;
}

// How many parts `part_of` has for one flower.
fn part_count() -> u32 {
    switch bloom.kind {
        case OPEN: {
            return 2u + bloom.petals * bloom.whorls + bloom.stamens;
        }
        case BELL: {
            return 7u;
        }
        case SABRE: {
            return 2u;
        }
        case PEA, LIPPED: {
            return 5u;
        }
        case FLORET: {
            return 1u + bloom.petals;
        }
        case PUFF: {
            return 1u + bloom.hairs;
        }
        case VEIL: {
            return 3u;
        }
        default: {
            return 2u;
        }
    }
}

// Part `k` of flower `f`.
fn part_of(f: Flower, k: u32) -> Part {
    let r = f.size;
    let petal = f.petal;
    let eye = select(petal, bloom.eye.rgb, bloom.eye.w > 0.0);
    let boss = bloom.boss.rgb;
    let threads = select(petal, bloom.filament.rgb, bloom.filament.w > 0.0);
    switch bloom.kind {
        case OPEN: {
            let mouth = f.at + f.axis * (r * bloom.tube);
            let blades = bloom.petals * bloom.whorls;
            if k == 0u {
                if bloom.tube <= 0.0 {
                    return nothing();
                }
                let foot = select(petal, bloom.tube_colour.rgb, bloom.tube_colour.w > 0.0);
                var tube = turned(TUBE, f.at, f.axis, r * bloom.bore, r * bloom.tube, 7u, foot, petal);
                tube.panel = VEINED;
                return tube;
            }
            if k == 1u {
                if bloom.boss.w == 0.0 {
                    return nothing();
                }
                let at = mouth + f.axis * (r * bloom.boss_at);
                return turned(BEAD, at, f.axis, r * bloom.boss_size, r * bloom.boss_height, 7u, boss, boss);
            }
            if k < 2u + blades {
                let i = (k - 2u) % bloom.petals;
                let whorl = f32((k - 2u) / bloom.petals);
                let a = f.spin + (f32(i) + 0.5 * whorl) * 2.0 * PI / f32(bloom.petals);
                let reach = r * (1.0 - 0.17 * whorl) * (1.0 + 0.05 * sin(7.0 * f32(i) + f.spin));
                let cup = bloom.cup + 0.42 * whorl + 0.07 * sin(5.0 * f32(i) + f.spin);
                let hue = select(petal, bloom.marked.rgb, i == 0u && bloom.marked.w > 0.0);
                var blade = lamina(
                    mouth, f.axis, ray(f.axis, a), reach, bloom.style, bloom.wide, cup, bloom.curl, bloom.fold, hue,
                );
                blade.claw = bloom.eye;
                blade.claw_reach = bloom.claw;
                return blade;
            }
            let i = k - 2u - blades;
            let t = sqrt((f32(i) + 0.5) / f32(bloom.stamens));
            let tip = mouth + f.axis * (r * bloom.stamen * (1.0 - 0.32 * t * t))
                + ray(f.axis, f32(i) * TURN) * (r * bloom.stamen_spread * t);
            return thread(mouth, tip, 0.6 * r * bloom.stamen_width, threads, bloom.anther.rgb, i);
        }
        case BELL: {
            if k == 0u {
                var body = turned(TRUMPET, f.at, f.axis, r, r * bloom.long, 15u, eye, petal);
                body.panel = VEINED;
                body.ribs = 5.0;
                body.rib = 0.12;
                body.spin = f.spin;
                body.blend = bloom.eye_reach;
                return body;
            }
            if k == 1u {
                if bloom.boss.w == 0.0 {
                    return nothing();
                }
                let at = f.at + f.axis * (0.86 * r * bloom.long);
                var middle = turned(BEAD, at, f.axis, 0.24 * r, 0.5 * r, 4u, boss, boss);
                middle.sides = 4u;
                return middle;
            }
            if bloom.lobes == 0u {
                return nothing();
            }
            let out = ray(f.axis, f.spin + 2.0 * PI * f32(k - 2u) / 5.0);
            let at = f.at + f.axis * (0.96 * r * bloom.long) + out * (0.84 * r * bloom.lip);
            var lip = lamina(at, f.axis, out, r * bloom.lobe, LOBE, 0.72, bloom.lobe_cup, -0.5, 0.3, petal);
            lip.light = 1.2;
            return lip;
        }
        case SABRE: {
            if k == 0u {
                var cup = turned(CUP, f.at, f.axis, 0.085 * r, 0.24 * r, 6u, bloom.calyx.rgb, bloom.calyx.rgb);
                cup.panel = RIBBED;
                return cup;
            }
            // One long banner folds around the rest of the flower.
            return lamina(
                f.at + f.axis * (0.18 * r), ray(f.axis, f.spin), f.axis, 0.86 * r, STRAP, bloom.wide, 0.12,
                -bloom.arch, 0.95, petal,
            );
        }
        case PEA: {
            let up = ray(f.axis, f.spin);
            let keel = select(petal, bloom.keel.rgb, bloom.keel.w > 0.0);
            if k == 0u {
                var calyx = turned(DROP, f.at, f.axis, 0.17 * r, 0.22 * r, 5u, bloom.stalk.rgb, bloom.stalk.rgb);
                calyx.panel = RIBBED;
                return calyx;
            }
            if k == 1u {
                var banner = lamina(f.at, f.axis, up, 0.86 * r, NOTCH, bloom.wide, 0.75, -0.35, 0.24, petal);
                banner.claw = bloom.eye;
                banner.claw_reach = 0.45;
                return banner;
            }
            if k == 2u {
                return lamina(f.at, up, f.axis, r * bloom.keel_length, POINTED, 0.3, -0.2, 0.45, 1.05, keel);
            }
            let side = select(-1.9, 1.9, k == 4u);
            return lamina(f.at, f.axis, ray(f.axis, f.spin + side), 0.66 * r, ROUND, 0.34, 0.95, 0.0, 0.3, keel);
        }
        case LIPPED: {
            let mouth = f.at + f.axis * (0.42 * r);
            if k == 0u {
                var tube = turned(CUP, f.at, f.axis, 0.13 * r, 0.42 * r, 7u, bloom.stalk.rgb, petal);
                tube.panel = VEINED;
                return tube;
            }
            if k == 1u {
                return lamina(mouth, ray(f.axis, f.spin), f.axis, 0.62 * r, STRAP, 0.24, 0.35, -1.1, 0.6, petal);
            }
            let side = 0.62 * (f32(k) - 3.0);
            let out = ray(f.axis, f.spin + PI + side);
            var apron = lamina(mouth, f.axis, out, r * select(0.55, 0.68, k == 3u), LOBE, 0.26, 0.35, -0.9, -0.2, petal);
            apron.claw = bloom.eye;
            apron.claw_reach = 0.6;
            return apron;
        }
        case FLORET: {
            if k == 0u {
                if bloom.boss.w == 0.0 {
                    return nothing();
                }
                var disc = turned(BEAD, f.at, f.axis, 0.24 * r, 0.24 * r, 4u, boss, boss);
                disc.sides = 4u;
                return disc;
            }
            let out = ray(f.axis, f.spin + 2.0 * PI * f32(k - 1u) / f32(bloom.petals));
            var blade = lamina(
                f.at, f.axis, out, r, bloom.style, bloom.wide, bloom.cup, bloom.curl, bloom.fold, petal,
            );
            blade.claw = bloom.eye;
            blade.claw_reach = bloom.claw;
            return blade;
        }
        case PUFF: {
            if k == 0u {
                if bloom.core <= 0.0 {
                    return nothing();
                }
                let hue = select(petal, boss, bloom.boss.w > 0.0);
                return turned(SPHERE, f.at, f.axis, r * bloom.core, r * bloom.core, 10u, hue, hue);
            }
            let i = k - 1u;
            let z = 1.0 - (2.0 * f32(i) + 1.0) / f32(bloom.hairs) * bloom.hair_cover;
            let way = ray(f.axis, f.spin + f32(i) * TURN) * sqrt(max(0.0, 1.0 - z * z)) + f.axis * z;
            let foot = f.at + way * (0.8 * r * select(0.1, bloom.core, bloom.core > 0.0));
            let tip = f.at + way * (r * (0.93 + 0.09 * sin(13.0 * f32(i))));
            return thread(foot, tip, 0.62 * r * bloom.hair, threads, bloom.anther.rgb, i);
        }
        case VEIL: {
            if k == 2u {
                return turned(BEAD, f.at + f.axis * (0.16 * r), f.axis, 0.13 * r, 0.14 * r, 9u, boss, boss);
            }
            let out = ray(f.axis, f.spin + PI * f32(k));
            return lamina(f.at, f.axis, out, r * select(0.72, 1.0, k == 0u), PAPERY, 0.44, 0.45, 1.25, -0.3, petal);
        }
        default: {
            if k == 1u {
                if bloom.boss.w == 0.0 {
                    return nothing();
                }
                let size = r * bloom.boss_size;
                var end = turned(BEAD, f.at + f.axis * r, f.axis, size, size, 6u, boss, boss);
                end.rig = FRUIT;
                return end;
            }
            var fruit = turned(bloom.profile, f.at, f.axis, r * bloom.girth, r, 12u, petal * bloom.shade, petal);
            fruit.sides = bloom.sides;
            fruit.ribs = f32(bloom.ribs);
            fruit.rib = select(0.0, bloom.rib, bloom.ribs > 0u);
            fruit.spin = f.spin;
            fruit.rig = FRUIT;
            return fruit;
        }
    }
}

// What holds the flowers of the head: its stem, then the core of its spike or its sepals.
fn structure(k: u32) -> Part {
    let up = vec3f(0, 0, 1);
    if k == 0u {
        let along = select(bloom.stem, bloom.high, bloom.head == SPIKE || bloom.head == CONE);
        if along <= 0.0 {
            return nothing();
        }
        return stalk(vec3f(0), up * along, bloom.stem_width);
    }
    if bloom.solid != 0u && k == 1u {
        let low = select(bloom.petal.rgb, bloom.core_low.rgb, bloom.core_low.w > 0.0);
        let high = select(bloom.petal.rgb, bloom.core_high.rgb, bloom.core_high.w > 0.0);
        let half = 0.5 * (1.0 - bloom.low);
        return turned(bloom.solid - 1u, up * (bloom.low + half), up, bloom.spread, half, 14u, low, high);
    }
    if bloom.sepals.w > 0.0 {
        let out = ray(up, 1.2566 * f32(k));
        return lamina(up * (bloom.stem - 0.02), up, out, 1.7 * bloom.spread, ROUND, 0.42, 0.25, 0.0, 0.18, bloom.sepals.rgb);
    }
    return nothing();
}

// Point `side` of row `j` of a turned shape.
fn turned_point(part: Part, f: Frame, j: u32, side: u32) -> Point {
    let last = POINTS[part.shape] - 1u;
    let row = lathe_row(part.shape, j);
    let t = f32(j) / f32(last);
    let angle = 2.0 * PI * f32(side) / f32(part.sides);
    let out = f.a * cos(part.spin + angle) + f.b * sin(part.spin + angle);
    let swell = select(1.0, 1.0 + part.rib * cos(part.ribs * angle), row.y > 0.3);

    // Light follows the slope of the outline.
    let before = lathe_row(part.shape, max(j, 1u) - 1u);
    let after = lathe_row(part.shape, min(j + 1u, last));
    let slope = vec2f((after.x - before.x) * part.reach, (before.y - after.y) * part.radius);
    var normal = normalize(out * max(slope.x, 1e-6) + part.axis * slope.y);
    if row.y == 0.0 {
        normal = part.axis * select(1.0, -1.0, j == 0u);
    }
    let colour = mix(part.low, part.high, min(1.0, t / part.blend)) * (0.9 + 0.12 * t);
    let at = part.at + part.axis * (row.x * part.reach) + out * (row.y * part.radius * swell);
    return corner(at, normal, colour, cell(part.panel, f32(side) / f32(part.sides), t));
}

fn draw_turned(part: Part, number: u32) {
    let f = frame(part.axis);
    for (var j = 0u; j + 1u < POINTS[part.shape]; j++) {
        for (var side = 0u; side < part.sides; side++) {
            let a = turned_point(part, f, j, side);
            let b = turned_point(part, f, j, side + 1u);
            let c = turned_point(part, f, j + 1u, side + 1u);
            let d = turned_point(part, f, j + 1u, side);
            triangle(a, b, c, part.rig, number);
            triangle(a, c, d, part.rig, number);
        }
    }
}

// Colour of a petal at `t` along it.
fn petal_colour(part: Part, t: f32) -> vec3f {
    let foot = pow(max(0.0, 1.0 - t / part.claw_reach), 0.7) * part.claw.w;
    return mix(part.high, part.claw.rgb, foot);
}

// A petal curves along its midrib, and its two halves fold up from there.
fn draw_lamina(part: Part, number: u32) {
    let fine = bloom.fine != 0u;
    let halves = select(1u, 2u, fine);
    let rows = select(3u, 5u, fine);
    let across = cross(part.axis, part.out);
    var middle = part.at;
    var from_t = 0.0;
    let up = part.axis * cos(part.cup) - part.out * sin(part.cup);
    let foot = corner(middle, up, 0.86 * petal_colour(part, 0.0), cell(part.panel, 0.5, 0.0));
    var last = array<Point, 3>(foot, foot, foot);
    for (var j = 0u; j < rows; j++) {
        var row = PLAIN[3u * part.shape + j];
        if fine {
            row = FINE[5u * part.shape + j];
        }
        let angle = part.cup + 0.5 * part.curl * (row.x + from_t);
        let ahead = part.out * cos(angle) + part.axis * sin(angle);
        let above = part.axis * cos(angle) - part.out * sin(angle);
        middle += ahead * ((row.x - from_t) * part.reach);
        from_t = row.x;

        let half = row.y * part.radius * part.reach;
        var next = last;
        for (var i = 0u; i <= halves; i++) {
            let x = 2.0 * f32(i) / f32(halves) - 1.0;
            var at = middle + across * (x * half) + above * (abs(x) * part.fold * half);
            if part.shape == NOTCH && j + 1u == rows && x == 0.0 {
                at -= part.out * (0.13 * part.reach);
            }
            let normal = normalize(above - across * (x * part.fold));
            let light = part.light * (0.92 + 0.1 * row.x - select(0.0, 0.05, x == 0.0));
            next[i] = corner(at, normal, light * petal_colour(part, row.x), cell(part.panel, f32(i) / f32(halves), row.x));
        }
        for (var i = 0u; i < halves; i++) {
            triangle(last[i], next[i], next[i + 1u], part.rig, number);
            if j > 0u {
                triangle(last[i], next[i + 1u], last[i + 1u], part.rig, number);
            }
        }
        last = next;
    }
}

// A stamen or hair: a sliver that is broad at its tip, where the pollen is.
fn draw_thread(part: Part, number: u32) {
    let way = normalize(part.axis - part.at);
    let side = ray(way, part.spin);
    let normal = cross(way, side);
    triangle(
        corner(part.at, normal, 0.92 * part.low, cell(part.panel, 0.5, 0.0)),
        corner(part.axis + side * part.radius, normal, part.high, cell(part.panel, 0.2, 1.0)),
        corner(part.axis - side * part.radius, normal, part.high, cell(part.panel, 0.8, 1.0)),
        part.rig,
        number,
    );
}

fn draw(part: Part, number: u32) {
    switch part.form {
        case TURNED: {
            draw_turned(part, number);
        }
        case LAMINA: {
            draw_lamina(part, number);
        }
        case THREAD: {
            draw_thread(part, number);
        }
        default: {}
    }
}

// Which way down is for a head that faces `bloom.pose`, in the frame that the head is worked
// out in. `place_blooms` in `flora_blooms.wesl` turns such heads to match.
fn downwards() -> vec3f {
    // A head that faces out rises a little. Its model has -Y as down, which is -X here.
    let rise = select(0.62, 0.5 * PI, bloom.pose == 2u);
    return vec3f(-cos(rise), 0, -sin(rise));
}

// Adds the fingers or strings of beads of a mop, which bend over by their weight.
fn grow_mop() {
    let down = downwards();
    let beaded = bloom.berries > 0.0;
    let sides = select(6u, 3u, beaded);
    let steps = f32(bloom.steps);
    for (var i = 0u; i < bloom.count; i++) {
        let a = f32(i) * TURN;
        let q = sqrt((f32(i) + 0.5) / f32(bloom.count));
        var way = normalize(vec3f(q * cos(a), q * sin(a), 1.15 - q));
        let long = bloom.spread * (0.78 + 0.22 * sin(5.0 * f32(i)));
        let hue = select(bloom.petal.rgb, bloom.hues[i % max(1u, bloom.shades)].rgb, bloom.shades > 0u);

        var at = vec3f(0, 0, bloom.stem);
        var last: array<Point, 7>;
        for (var j = 0u; j <= bloom.steps; j++) {
            let t = f32(j) / steps;
            if j > 0u {
                way = normalize(way + down * (bloom.sag / steps));
                at += way * (long / steps);
            }
            // Rows alternate between packed buds and the gaps that part them.
            var radius = bloom.size * (1.0 - 0.3 * t) * select(1.0, 0.55, j == 0u);
            if j == bloom.steps {
                radius = 0.2 * bloom.size;
            } else if j % 2u == 0u && !beaded {
                radius *= 0.6;
            }
            let green = select(select(0.0, 0.8, j == 0u), 1.0, beaded);
            let colour = mix(hue, bloom.stalk.rgb, green);

            let f = frame(way);
            var next: array<Point, 7>;
            for (var k = 0u; k <= sides; k++) {
                let angle = 2.0 * PI * f32(k) / f32(sides) + f32(j);
                let out = f.a * cos(angle) + f.b * sin(angle);
                let light = select(0.82, 1.08, (j + k) % 2u == 1u);
                next[k] = corner(at + out * radius, out, light * colour, cell(GRAINY, f32(k) / f32(sides), t));
            }
            for (var k = 0u; k < sides && j > 0u; k++) {
                triangle(last[k], last[k + 1u], next[k + 1u], PETAL, i + 1u);
                triangle(last[k], next[k + 1u], next[k], PETAL, i + 1u);
            }
            last = next;

            if beaded && j > 0u {
                // Berries stand on short stalks around a thin arm.
                let size = bloom.berries * (0.8 + 0.4 * abs(sin(f32(i * 7u + j * 3u))));
                let place = at + ray(way, 2.4 * f32(j) + f32(i)) * (bloom.size + 0.8 * size);
                let shade = select(
                    bloom.petal.rgb, bloom.hues[(i * 3u + j * j) % max(1u, bloom.shades)].rgb, bloom.shades > 0u,
                );
                var berry = turned(STAR, place, way, size, size, 6u, shade, shade);
                berry.rig = FRUIT;
                draw_turned(berry, i + 1u);
            }
        }
    }
}

// Builds model `id` if it is a head.
fn grow_bloom(id: u32) {
    if id < bloom_model() || id >= bloom_model() + bloom.versions {
        return;
    }
    version = id - bloom_model();
    begin_model(id);
    let mop = bloom.head == MOP;
    if mop {
        grow_mop();
    }
    // The stem and what it carries come first, then each flower with its stalk.
    let count = select(bloom.count, 0u, mop);
    for (var i = 0u; i <= count; i++) {
        var flower: Flower;
        if i > 0u {
            flower = flower_at(i - 1u);
        }
        let parts = select(1u + part_count(), 6u, i == 0u);
        for (var k = 0u; k < parts; k++) {
            var part = nothing();
            if i == 0u {
                part = structure(k);
            } else if k > 0u {
                part = part_of(flower, k - 1u);
            } else if flower.stalked {
                part = stalk(flower.foot, flower.at, 0.007);
            }
            draw(part, i);
        }
    }
    finish_model(id);
}
