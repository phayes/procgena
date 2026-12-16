// A 64-word limb header carries the independent end profiles and spikes.
// Frames follow in (position, tangent, normal, binormal) order. The first
// limb owns up to 512 frames, the other limbs up to 128.
import package::planning::{controls, data};
import package::surface::{UP, TAU, PI, rotate};
import package::noise::derive;
const X = vec3f(1, 0, 0);
const Z = vec3f(0, 0, 1);
const FIRST = 4120u;
const LIMB_WORDS = 576u;

fn limb(i: u32) -> u32 { return FIRST + select(1536u, 0u, i == 0u) + LIMB_WORDS * i; }
fn frame_at(k: u32, j: u32) -> u32 { return k + 64u + 4u * j; }
fn card_at(i: u32) -> u32 { return limb(u32(controls[23].z)) + 3u * i; }
fn support_at(i: u32) -> u32 { return card_at(u32(controls[23].w)) + i; }
fn seed(key: f32) -> u32 { return derive(bitcast<u32>(controls[0].x), bitcast<u32>(key)); }
fn safe(v: vec3f, fallback: vec3f) -> vec3f { return select(normalize(v), fallback, dot(v, v) == 0.0); }

fn perpendicular(v: vec3f, t: vec3f) -> vec3f {
    let p = v - t * dot(v, t);
    if dot(p, p) > 1e-10 { return normalize(p); }
    let s = bitcast<f32>((bitcast<u32>(t.z) & 0x80000000u) | 0x3f800000u);
    let a = -1.0 / (s + t.z);
    return vec3f(t.x * t.y * a, s + t.y * t.y * a, -t.y);
}

struct Frame {
    p: vec3f,
    t: vec3f,
    n: vec3f,
    b: vec3f,
}
fn radial(f: Frame, a: f32) -> vec3f { return f.n * cos(a) + f.b * sin(a); }
fn frame(k: u32, u: f32) -> Frame {
    let last = u32(data[k + 2u].x) - 1u;
    let x = saturate(u) * f32(last);
    let i = min(u32(x), last - 1u);
    let t = x - f32(i);
    let j = frame_at(k, i);
    let pos = mix(data[j].xyz, data[j + 4u].xyz, t);
    let a = data[j + 1u].xyz;
    let tangent = safe(mix(a, data[j + 5u].xyz, t), a);
    let normal = perpendicular(mix(data[j + 2u].xyz, data[j + 6u].xyz, t), tangent);
    return Frame(pos, tangent, normal, cross(tangent, normal));
}

fn nominal(k: u32, u: f32, theta: f32) -> f32 {
    let shape = data[k + 1u];
    let s = u * shape.z;
    let t = saturate((s - shape.w) / max(shape.z - shape.w, 1e-6));
    let r = shape.x + (shape.y - shape.x) * t;
    if k != FIRST || controls[0].y != 2.0 { return r; }
    let flare = controls[9];
    let x = saturate((s - shape.w) / (flare.y * controls[0].w));
    var lobes = 1.0;
    if flare.w > 0.0 { lobes += controls[10].x * cos(flare.w * theta + data[k + 2u].y); }
    return r * (1.0 + flare.z * (1.0 - x) * (1.0 - x) * lobes);
}

fn offset(k: u32, f: Frame, theta: f32, r: f32) -> vec3f {
    let delta = radial(f, theta) * r;
    let squash = data[k + 2u].z;
    if squash <= 0.0 { return delta; }
    let up = perpendicular(UP, f.t);
    let along = dot(delta, up);
    let across = delta - up * along;
    return across * (1.0 + 0.5 * squash) + up * along * (1.0 - squash);
}

fn tangent(k: u32, i: u32, n: u32) -> vec3f {
    let a = data[frame_at(k, max(1u, i) - 1u)].xyz;
    let b = data[frame_at(k, min(n - 1u, i + 1u))].xyz;
    return safe(b - a, X);
}

fn transport(k: u32, up: vec3f) {
    let n = u32(data[k + 2u].x);
    var previous = tangent(k, 0u, n);
    var normal = perpendicular(up, previous);
    var len = 0.0;
    for (var i = 0u; i < n; i++) {
        let t = tangent(k, i, n);
        let j = frame_at(k, i);
        let axis = cross(previous, t);
        let sine = length(axis);
        if sine >= 1e-7 {
            let v = axis / sine;
            let cosine = clamp(dot(previous, t), -1.0, 1.0);
            normal = normal * cosine + cross(v, normal) * sine + v * dot(v, normal) * (1.0 - cosine);
        }
        normal = perpendicular(normal, t);
        data[j + 1u] = vec4f(t, 0);
        data[j + 2u] = vec4f(normal, 0);
        data[j + 3u] = vec4f(cross(t, normal), 0);
        previous = t;
        if i > 0u { len += distance(data[j - 4u].xyz, data[j].xyz); }
    }
    data[k + 1u].z = len;
}

// The single growth invocation reuses six aligned knots in [9,15) and
// arc samples in [16,4113) for each limb. Passing dynamically indexed
// vec3 knots by value can collapse one coordinate on Metal.
fn knot(index: u32, p: vec3f) {
    data[9u + index] = vec4f(p, 0);
}

// Oversample first, then address the Catmull-Rom spline at equal arc
// length intervals.
fn through(k: u32, segments: u32, n: u32, up: vec3f) {
    let fine = n * 8u;
    var along = 0.0;
    var previous = data[9u].xyz;
    for (var i = 0u; i <= fine; i++) {
        let x = f32(i) / f32(fine) * f32(segments);
        let j = min(u32(x), segments - 1u);
        let t = x - f32(j);
        let t2 = t * t;
        let t3 = t2 * t;
        let p0 = data[8u + max(1u, j)].xyz;
        let p1 = data[9u + j].xyz;
        let p2 = data[10u + j].xyz;
        let p3 = data[9u + min(j + 2u, segments)].xyz;
        let pos = 0.5 * (2.0 * p1 + (p2 - p0) * t
            + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
            + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3);
        along += distance(pos, previous);
        data[16u + i] = vec4f(pos, along);
        previous = pos;
    }
    var j = 16u;
    for (var i = 0u; i < n; i++) {
        let goal = along * f32(i) / f32(n - 1u);
        while j + 1u < 16u + fine && data[j + 1u].w < goal { j++; }
        let a = data[j];
        let b = data[j + 1u];
        let t = saturate((goal - a.w) / max(1e-12, b.w - a.w));
        data[frame_at(k, i)] = vec4f(mix(a.xyz, b.xyz, t), 0);
    }
    data[k + 2u].x = f32(n);
    transport(k, up);
}
