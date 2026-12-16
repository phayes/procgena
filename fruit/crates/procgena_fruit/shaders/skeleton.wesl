// One ordered stream grows the cluster. A second stream keyed by the
// stable item index varies colour and shape without perturbing placement.
import package::surface::{UP, TAU, PI, rotate};
import package::planning::{controls, data};
import package::rng::hash::{pcg3d, unit_float};

const X = vec3f(1, 0, 0);
const Z = vec3f(0, 0, 1);
const GOLDEN = 2.399963;
var<private> seed: u32;
var<private> counter: u32;
var<private> count: u32;
var<private> stalks: u32;
var<private> reach: f32;
var<private> face: vec3f;
var<private> down: vec3f;

fn next() -> f32 {
    let h = pcg3d(vec3u(counter, seed, 0x5eedu)).x;
    counter++;
    return unit_float(h);
}

fn symmetric(variance: f32) -> f32 {
    return -variance + (2.0 * variance) * next();
}

fn derive(x: u32, k: u32) -> u32 {
    return pcg3d(vec3u(x, k, 0x7e44a1d5u)).x;
}

fn variation(key: u32, index: u32) -> f32 {
    return -1.0 + 2.0 * unit_float(pcg3d(vec3u(index, key, 0x5eedu)).x);
}

// Match glam's sign-sensitive orthonormal frame, including -0.
fn pair(n: vec3f) -> mat2x3f {
    let s = bitcast<f32>((bitcast<u32>(n.z) & 0x80000000u) | 0x3f800000u);
    let a = -1.0 / (s + n.z);
    let b = n.x * n.y * a;
    return mat2x3f(vec3f(1.0 + s * n.x * n.x * a, s * b, -s * n.x),
        vec3f(b, s + n.y * n.y * a, -n.y));
}

fn arc(a: vec3f, b: vec3f) -> vec4f {
    let d = dot(a, b);
    if d > 0.99999905 { return vec4f(0, 0, 0, 1); }
    if d < -0.99999905 { return vec4f(pair(a)[1], cos(PI * 0.5)); }
    return normalize(vec4f(cross(a, b), 1.0 + d));
}

fn product(a: vec4f, b: vec4f) -> vec4f {
    return vec4f(a.w * b.xyz + b.w * a.xyz + cross(a.xyz, b.xyz), a.w * b.w - dot(a.xyz, b.xyz));
}

fn turn(a: vec3f, b: vec3f, t: f32) -> vec3f {
    var q = arc(a, b);
    if q.w < 0.0 { q = -q; }
    let id = vec4f(0, 0, 0, 1);
    if q.w > 0.9995 { return rotate(normalize(mix(id, q, t)), a); }
    let angle = acos(q.w);
    return rotate((id * sin(angle * (1.0 - t)) + q * sin(angle * t)) / sin(angle), a);
}

fn tilted(n: vec3f, basis: mat2x3f, azimuth: f32) -> vec3f {
    let spread = radians(controls[2].x);
    let lateral = basis[0] * cos(azimuth) + basis[1] * sin(azimuth);
    return n * cos(spread) + lateral * sin(spread);
}

// Word zero stores the counts and path reach. Items occupy a reserved
// prefix. A stalk record contains a header and at most nine points.
fn item_word(k: u32) -> u32 { return 1u + 5u * k; }
fn stalk_word(k: u32) -> u32 { return item_word(u32(controls[1].w)) + 10u * k; }

fn item(origin: vec3f, dir: vec3f, shrink: f32, parent: u32, distance: f32) {
    let k = item_word(count);
    let size = controls[4].x * (1.0 + symmetric(controls[4].y)) * shrink;
    let a = TAU * next() * 0.5;
    let rotation = product(arc(UP, dir), vec4f(UP * sin(a), cos(a)));
    let key = derive(derive(seed, bitcast<u32>(controls[0].y)), count);
    let v = controls[5];
    data[k] = vec4f(origin, size);
    data[k + 1u] = rotation;
    data[k + 2u] = vec4f(distance, f32(parent), variation(key, 0u) * v.x, variation(key, 1u) * v.y * 0.25);
    data[k + 3u] = vec4f(vec3f(variation(key, 3u), variation(key, 4u), variation(key, 5u)) * v.w,
        variation(key, 6u) * controls[4].w * PI);
    data[k + 4u] = vec4f(1.0 + variation(key, 2u) * v.z, 0, 0, 0);
    count++;
    reach = max(reach, distance);
}

struct Path {
    points: array<vec3f, 9>,
    headings: array<vec3f, 8>,
    segments: u32,
    len: f32,
}

fn record(path: Path, base: f32, parent: u32) -> u32 {
    let k = stalk_word(stalks);
    data[k] = vec4f(base, f32(parent), f32(path.segments), 0);
    var along = 0.0;
    for (var i = 0u; i <= path.segments; i++) {
        if i > 0u { along += distance(path.points[i - 1u], path.points[i]); }
        data[k + i + 1u] = vec4f(path.points[i], base + along);
    }
    reach = max(reach, base + along);
    stalks++;
    return stalks; // One-based. Zero means the cluster origin.
}

fn curve(origin: vec3f, initial: vec3f, to: vec3f, bend: f32, droop: f32, len: f32, n: u32) -> Path {
    var path: Path;
    path.len = len;
    path.segments = n;
    path.points[0] = origin;
    let step = len / f32(n);
    for (var k = 0u; k < n; k++) {
        let f = (f32(k) + 0.5) / f32(n);
        let dir = turn(initial, turn(to, down, droop * f), min(f / bend, 1.0));
        path.points[k + 1u] = path.points[k] + dir * step;
        path.headings[k] = dir;
    }
    return path;
}

struct Sample { p: vec3f, t: vec3f }
fn sample_path(path: Path, f: f32) -> Sample {
    let x = saturate(f) * f32(path.segments);
    let k = min(u32(x), path.segments - 1u);
    return Sample(mix(path.points[k], path.points[k + 1u], x - f32(k)), path.headings[k]);
}

fn branch(a: Sample, azimuth: f32, shrink: f32, parent: u32, base: f32) {
    let dir = tilted(a.t, pair(a.t), azimuth);
    let len = controls[3].z * shrink;
    if len > 0.0 {
        var path: Path;
        path.segments = 1u;
        path.points[0] = a.p;
        path.points[1] = a.p + dir * len;
        let stalk = record(path, base, parent);
        item(path.points[1], dir, shrink, stalk, base + len);
    } else {
        item(a.p, dir, shrink, parent, base);
    }
}

fn grow() {
    seed = bitcast<u32>(controls[0].x);
    let kind = u32(controls[0].z);
    let facing = u32(controls[0].w);
    face = select(Z, UP, facing == 2u);
    down = select(select(UP, -UP, facing == 1u), -Z, facing == 2u);
    let shape = controls[2];
    let stalk = controls[3];
    let len = stalk.z;
    var n = 1u;
    if kind != 0u {
        n = max(1u, u32(floor(controls[1].x * (1.0 + symmetric(controls[1].y)) + 0.5)));
    }
    if kind <= 1u {
        for (var i = 0u; i < n; i++) {
            var dir = UP;
            if kind == 1u {
                dir = tilted(UP, mat2x3f(X, Z), (f32(i) + symmetric(0.25)) * (TAU / f32(n)));
            }
            if len > 0.0 {
                let path = curve(vec3f(0), face, dir, 1.0, 0.0, len, 4u);
                let parent = record(path, 0.0, 0u);
                item(path.points[4], dir, 1.0, parent, len);
            } else {
                item(vec3f(0), dir, 1.0, 0u, 0.0);
            }
        }
    } else {
        let axis = curve(vec3f(0), face, UP, 0.25, shape.z, shape.y + select(0.0, len, kind == 4u), 8u);
        let root = record(axis, 0.0, 0u);
        let phase = TAU * next();
        let sides = select(n, min(u32(stalk.x), n), kind == 3u);
        for (var j = 0u; j < sides; j++) {
            let f = (f32(j) + 0.5) / f32(sides);
            let shrink = 1.0 - shape.w * f;
            let azimuth = phase + f32(j) * GOLDEN;
            let base = f * axis.len;
            if kind == 4u {
                let d = len + f * shape.y;
                let p = sample_path(axis, select(0.0, d / axis.len, axis.len > 0.0));
                item(p.p, tilted(p.t, pair(p.t), azimuth), shrink, root, d);
            } else if kind == 2u {
                branch(sample_path(axis, f), azimuth, shrink, root, base);
            } else {
                let p = sample_path(axis, f);
                let dir = tilted(p.t, pair(p.t), azimuth);
                let side = curve(p.p, dir, dir, 1.0, shape.z, stalk.y * shape.y * shrink, 4u);
                let parent = record(side, base, root);
                let here = n / sides + u32(j < n % sides);
                for (var k = 0u; k < here; k++) {
                    let g = (f32(k) + 0.5) / f32(here);
                    branch(sample_path(side, g), f32(j) + f32(k) * GOLDEN, shrink, parent, base + g * side.len);
                }
            }
        }
    }
    data[0] = vec4f(f32(count), f32(stalks), reach, 0);
}
