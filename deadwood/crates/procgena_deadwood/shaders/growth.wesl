// Sequential draw order is part of a specimen's identity. Every limb
// carries an independent surface stream, even after earlier rejections.
import package::surface::{UP, PI, TAU, rotate};
import package::noise::derive;
import package::streams::{reset, rand, ranged, jitter, axis_angle};
import package::planning::{controls, data};
import package::body::axis::{FIRST, X, Z, limb, knot, through, seed, frame, nominal, radial, safe};
import package::body::limb::{finish, reach, main_ends, visible};

const TAPER = vec4f(4, 0, 0, 0);
const MIN_RADIUS = 0.001;
var<private> count: u32;

fn setting(value: f32, fallback: f32) -> f32 { return select(value, fallback, value < 0.0); }

fn decay() {
    let d = controls[1].y;
    let stripped = setting(controls[4].y, smoothstep(1.5, 4.0, d));
    let stub = setting(controls[5].y, 1.0 - 0.85 * smoothstep(2.0, 4.5, d));
    let child = setting(controls[5].z, 1.0 - 0.8 * smoothstep(2.0, 4.0, d));
    let twig = setting(controls[5].w, 1.0 - smoothstep(0.8, 2.2, d));
    let oval = setting(controls[3].y, 0.45 * smoothstep(3.0, 5.0, d));
    let sag = setting(controls[3].z, smoothstep(1.0, 4.0, d));
    let default_depth = select(max(0.05, 0.3 * smoothstep(3.5, 5.0, d)), 0.0, controls[0].y == 2.0);
    data[0] = vec4f(0, 0, setting(controls[3].w, default_depth) * controls[0].w, 0);
    data[1] = vec4f(stripped, stub, child, twig);
    data[2] = vec4f(oval, sag, smoothstep(2.0, 5.0, d), smoothstep(2.5, 5.0, d));
    data[3] = vec4f(0, 0, 0, smoothstep(1.0, 4.0, d));
    data[4] = vec4f(X, 0);
    data[5] = vec4f(UP, 0);
    data[6] = vec4f(Z, 0);
    data[7] = vec4f(0);
}

fn main_stem() {
    reset(seed(controls[15].x));
    let key = seed(controls[15].y);
    let stump = controls[0].y == 2.0;
    let diameter = controls[0].w;
    let len = controls[0].z;
    let depth = select(0.0, controls[9].x * diameter, stump);
    let total = len + depth;
    var direction = X;
    var across = UP;
    var other = Z;
    var start = vec3f(0);
    if stump {
        let angle = ranged(0.0, TAU);
        let lean = axis_angle(vec3f(cos(angle), 0, sin(angle)), radians(controls[2].x));
        direction = rotate(lean, UP);
        across = rotate(lean, X);
        other = rotate(lean, Z);
        start = -direction * depth;
    }
    let turn = ranged(0.0, TAU);
    let bend = across * cos(turn) + other * sin(turn);
    let wobble = min(controls[2].z * diameter, 0.1 * total / 5.0);
    for (var i = 0u; i < 6u; i++) {
        let t = f32(i) / 5.0;
        var p = start + direction * total * t + bend * controls[2].y * len * sin(PI * t);
        if i > 0u && i < 5u {
            let a = ranged(-wobble, wobble);
            let b = ranged(-wobble, wobble);
            p += across * a + other * b;
        }
        knot(i, p);
    }
    data[FIRST] = vec4f(0, 0, 0, bitcast<f32>(key));
    data[FIRST + 1u] = vec4f(0.5 * diameter, 0.5 * diameter * controls[1].x, 0, depth);
    data[FIRST + 2u] = vec4f(0, 0, 0, controls[2].w);
    through(FIRST, 5u, u32(clamp(total / diameter * 8.0, 16.0, 512.0)), across);
    main_ends();
    if stump { data[FIRST + 2u].y = ranged(0.0, TAU); }
    count = 1u;
}

fn append_limb(role: u32, parent: u32, u: f32, r: vec2f, key: u32, tips: vec4f,
    len: f32, segments: u32, up: vec3f) {
    if count >= u32(controls[23].z) {
        data[7].w = 1.0;
        return;
    }
    let k = limb(count);
    count++;
    let root = role == 4u;
    data[k] = vec4f(f32(role), f32(parent + 1u), u, bitcast<f32>(key));
    data[k + 1u] = vec4f(r, 0, 0);
    data[k + 2u] = vec4f(0, 0, 0, controls[2].w * select(0.5, 1.0, root));
    data[k + 3u] = vec4f(0);
    let n = u32(clamp(len / (2.0 * r.x) * 4.0, select(4.0, 6.0, root), 128.0));
    through(k, segments, n, up);
    let flat = !root && 2.0 * reach(tips, r.y) > 0.8 * len;
    finish(k, 0u, vec4f(0), 0.0);
    finish(k, 1u, select(tips, vec4f(0), flat), select(data[2].z, 0.0, root));
}

fn sprout(role: u32, parent: u32, u: f32, theta: f32, angle: f32, extent: f32,
    radii: vec2f, sink: f32, curl: f32, droop: f32, tip: vec4f, key: u32) {
    let p = limb(parent);
    let f = frame(p, u);
    let v = radial(f, theta);
    let radius = nominal(p, u, theta);
    let base = f.p + v * radius * (1.0 - sink);
    let dir = normalize(f.t * cos(angle) + v * sin(angle));
    let side = safe(cross(dir, f.t), f.n);
    let len = extent + radius * sink / max(sin(angle), 0.2);
    for (var i = 0u; i < 4u; i++) {
        let t = f32(i) / 3.0;
        knot(i, base + dir * len * t + side * curl * len * t * t - UP * droop * len * t * t);
    }
    append_limb(role, parent, u, radii, key, tip, len, 3u, v);
}

fn stubs() {
    reset(seed(controls[16].x));
    let key = seed(controls[16].y);
    let span = visible();
    let extent = (span.y - span.x) * data[FIRST + 1u].z;
    let config = controls[6];
    let total = u32(floor(config.x * extent + 0.5));
    let sink = select(0.7, clamp(1.0 - controls[12].x - 0.08, 0.1, 0.7), data[FIRST + 3u].z > 0.0);
    for (var i = 0u; i < total; i++) {
        let u = ranged(span.x, span.y);
        let theta = ranged(0.0, TAU);
        let angle = radians(config.y) * jitter(0.2);
        let ratio = config.z * jitter(0.25);
        let len = config.w * controls[0].w * jitter(0.4);
        let snapped = rand() < 0.65;
        if rand() >= data[1].y { continue; }
        let r = max(MIN_RADIUS, nominal(FIRST, u, theta) * ratio);
        let tip = select(vec4f(0, 20, 0, 0), vec4f(3, 0.3, 2, 0.5), snapped);
        sprout(1u, 0u, u, theta, angle, len, vec2f(r,r * 0.85), sink, 0.0, 0.0, tip, derive(key,i));
    }
}

fn children() {
    let b = controls[7];
    reset(seed(controls[16].z));
    let key = seed(controls[16].w);
    var sprouted = 0u;
    var first = 0u;
    var last = 1u;
    for (var level = 0u; level < u32(b.x); level++) {
        let begin = count;
        for (var p = first; p < last; p++) {
            let n = u32(floor(b.y * select(1.0,0.7,level == 1u) + 0.5));
            let phase = ranged(0.0, TAU);
            for (var i = 0u; i < n; i++) {
                let u = ranged(0.15, 0.95);
                let theta = phase + f32(i) * 2.399963 + ranged(-0.3, 0.3);
                let angle = radians(b.z) * jitter(0.25);
                let ratio = b.w * jitter(0.2);
                let factor = jitter(0.3);
                let curl = ranged(-0.08, 0.08);
                let broken = rand() < 0.15 + 0.15 * controls[1].y;
                if rand() >= data[1].z { continue; }
                let pr = nominal(limb(p),u,theta);
                let r = max(MIN_RADIUS,min(pr * ratio, 0.9 * pr));
                let len = data[limb(p) + 1u].z * controls[8].x * factor * (1.15 - 0.5 * u);
                let tip = select(TAPER, vec4f(3, 0.4, 2, 0.6), broken);
                sprouted++;
                sprout(2u,p,u,theta,angle,len,vec2f(r,max(r * 0.35, MIN_RADIUS)),0.5,curl,0.03,tip,derive(key,sprouted));
            }
        }
        if begin == count { break; }
        first = begin;
        last = count;
    }
    for (var p = first; p < last; p++) {
        for (var j = 0u; j < u32(controls[8].y); j++) {
            let u = ranged(0.2, 0.98);
            let theta = ranged(0.0, TAU);
            let angle = radians(ranged(25.0, 70.0));
            let factor = jitter(0.4);
            let curl = ranged(-0.15, 0.15);
            if rand() >= data[1].w { continue; }
            let r = max(MIN_RADIUS, nominal(limb(p),u,theta) * 0.45);
            let len = data[limb(p)+1u].z * controls[8].z * factor;
            sprouted++;
            sprout(3u,p,u,theta,angle,len,vec2f(r,max(r * 0.3, MIN_RADIUS)),0.5,curl,0.0,TAPER,derive(key,sprouted));
        }
    }
}

fn roots() {
    reset(seed(controls[17].x));
    let key = seed(controls[17].y);
    let d = controls[0].w;
    let u = (data[FIRST+1u].w + 0.15 * controls[9].y * d) / data[FIRST+1u].z;
    let f = frame(FIRST,u);
    let pitch = radians(controls[10].z);
    let inset = select(0.45, min(0.9, controls[12].x + 0.1), data[FIRST+3u].z > 0.0);
    let lobes = controls[9].w;
    for (var i = 0u; i < u32(controls[10].y); i++) {
        let slot = (f32(i) + ranged(-0.15, 0.15)) / controls[10].y;
        var theta = slot * TAU;
        if lobes > 0.0 {
            let x = slot * lobes;
            let lobe = sign(x) * floor(abs(x) + 0.5);
            theta = (lobe * TAU - data[FIRST+2u].y) / lobes;
        }
        let len = controls[10].w * d * jitter(0.3);
        let r = max(MIN_RADIUS, controls[11].x * (0.5 * d) * jitter(0.25));
        let wiggle = ranged(-0.1, 0.1);
        let v = radial(f,theta);
        let flat = safe(v - UP * v.y, v);
        let dir = normalize(flat * cos(pitch) - UP * sin(pitch));
        let base = f.p + v * nominal(FIRST,u,theta) * inset;
        let side = safe(cross(dir,UP), X);
        for (var j = 0u; j < 5u; j++) {
            let t = f32(j) / 4.0;
            knot(j, base + dir * len * t - UP * 0.12 * len * t * t + side * wiggle * len * t);
        }
        append_limb(4u,0u,u,vec2f(r,max(MIN_RADIUS,0.25 * r)),derive(key,i),TAPER,len,4u,UP);
    }
}

@compute @workgroup_size(1)
fn grow_axes() {
    decay();
    main_stem();
    stubs();
    if controls[0].y == 1.0 { children(); }
    if controls[0].y == 2.0 { roots(); }
    data[0].x = f32(count);
}
