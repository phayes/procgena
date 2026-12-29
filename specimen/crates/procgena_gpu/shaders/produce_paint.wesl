// What the painters of fruit and vegetables share: the settings, the ink, noise that repeats
// with the maps, and the way from a texel to the skin. Colours are sRGB from 0 to 1, as
// ProcThreeTree mixes them, and relief is in centimetres. After ProcThreeTree 2.31.0,
// nature/produce-texture.js and noise.js. See fruit/LICENSE-TreeGen.
import package::produce_figure::{f, rand, read, solid, TAU};

// `Look` in src/produce/maps.rs.
struct Look {
    // Colours of the skin in sRGB.
    base: vec3f,
    roughness: f32,
    accent: vec3f,
    dirt: f32,
    // The skin's part of the maps: left, bottom, width and height.
    skin: vec4f,
    flesh: vec4f,
    // Width of the maps, and the row above the skin.
    size: f32,
    split: f32,
}
@group(0) @binding(1) var<uniform> look: Look;

// The colour, relief and roughness of the texel that is being painted.
var<private> ink: vec3f;
var<private> relief: f32;
var<private> rough: f32;

fn fill(c: vec3f) { ink = c; }
fn to(c: vec3f, k: f32) { ink += (c - ink) * saturate(k); }
fn light(k: f32) { ink *= k; }

fn hex(c: u32) -> vec3f { return vec3f(f32(c >> 16u), f32((c >> 8u) & 255u), f32(c & 255u)) / 255.0; }
fn squared(x: f32) -> f32 { return x * x; }

// The colour of a skin between its unripe and its old one.
fn stage(young: vec3f, late: vec3f) -> vec3f {
    return mix(mix(look.base, young, f.unripe), late, min(1.0, f.old));
}
fn ripe() -> f32 { return min(1.0, f.old); }

// Three octaves of noise in space, around 0.
fn fbm(p: vec3f) -> f32 {
    return solid(p) * 0.55 + solid(p * 2.1 + vec3f(5.0, 0.0, 0.0)) * 0.3
        + solid(p * 4.3 + vec3f(0.0, 9.0, 0.0)) * 0.15 - 0.5;
}

// Folds of a skin that dried out, where noise in space crosses its middle.
fn folds(p: vec3f) -> f32 { return f.old * abs(fbm(p)); }

fn tile(cell: vec2i, size: vec2i) -> f32 {
    let at = ((cell % size) + size) % size;
    return rand(f.seed + 13u, u32(at.y * 256 + at.x));
}
// Noise from 0 to 1 that repeats with the maps, with `w` by `h` features.
fn noise(u: f32, v: f32, w: i32, h: i32) -> f32 {
    let p = vec2f(u, v) * vec2f(f32(w), f32(h));
    let cell = vec2i(floor(p));
    var a = fract(p);
    a *= a * (3.0 - 2.0 * a);
    let size = vec2i(w, h);
    return mix(mix(tile(cell, size), tile(cell + vec2i(1, 0), size), a.x),
        mix(tile(cell + vec2i(0, 1), size), tile(cell + vec2i(1, 1), size), a.x), a.y);
}
// The distance to the edge between two of `w` by `h` irregular cells.
fn crack(u: f32, v: f32, w: i32, h: i32) -> f32 {
    let p = vec2f(u, v) * vec2f(f32(w), f32(h));
    let cell = vec2i(floor(p));
    let size = vec2i(w, h);
    var first = 8.0;
    var second = 8.0;
    for (var i = 0; i < 9; i++) {
        let step = vec2i(i % 3, i / 3) - 1;
        let at = ((cell + step) % size + size) % size;
        let k = u32(at.y * 256 + at.x);
        let site = vec2f(rand(f.seed + 13u, k), rand(f.seed + 13u, (k + 8117u) & 65535u));
        let way = vec2f(step) + site - fract(p);
        let d = dot(way, way);
        if d < first {
            second = first;
            first = d;
        } else {
            second = min(second, d);
        }
    }
    return sqrt(second) - sqrt(first);
}

// The place on the outline of a row of the maps. The margins repeat the ends.
fn place(y: f32) -> f32 { return saturate((y / look.size - look.skin.y) / look.skin.w); }

// Turns relief in centimetres into height, so that a slope stays true all over the skin: the
// renderer scales a normal by the denser of the two axes of the maps.
fn unit() -> f32 { return look.skin.z / (TAU * f.wide * 0.018); }
fn steep(y: f32) -> f32 {
    let t = place(y);
    let tall = look.skin.w * look.size;
    let wide = look.skin.z * look.size;
    let r = max(0.02 * f.wide, read(t).x);
    let low = max(0.0, t - 0.5 / tall);
    let high = min(1.0, t + 0.5 / tall);
    let pace = (read(high).z - read(low).z) / (high - low);
    let across = wide / (TAU * f.wide);
    return min(3.0, max(wide / (TAU * r), tall / pace) / across) * unit();
}

// A point of the skin: where it lies before it is bent, its places around and along, and its
// distance from the axis.
struct Spot {
    p: vec3f,
    u: f32,
    t: f32,
    r: f32,
}
fn spot(texel: vec2f) -> Spot {
    let u = (texel.x / look.size - look.skin.x) / look.skin.z;
    let t = place(texel.y);
    let here = read(t);
    let a = u * TAU;
    return Spot(vec3f(cos(a) * here.x, here.y, -sin(a) * here.x), fract(u), t, here.x);
}

struct Painted {
    @location(0) colour: vec4f,
    // Height, roughness and occlusion.
    @location(1) surface: vec4f,
}

// The corners of one triangle over the whole target.
fn corner(i: u32) -> vec4f {
    return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
