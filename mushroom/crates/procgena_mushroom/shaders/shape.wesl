import package::planning::{controls, data};
import package::surface::{UP, TAU, radial, rotate};
import package::streams::{reset, rand, ranged, jitter, frame, qmul, axis_angle};
import package::noise::derive;
import package::cap_shape::cap_local;
import package::body::profiles::{TOP, UNDER, RING, WART, build, total, sample_at};

fn body_at(i: u32) -> u32 { return 1u + i * (WART + u32(controls[11].x)); }

fn sweep(t: f32) -> vec2f {
    let c = controls[7].z;
    let u = controls[7].w;
    let a = pow(t, c);
    let b = pow(1.0 - t, c);
    let da = select(c * pow(t, c - 1.0), 1.0, c == 1.0);
    let db = select(-c * pow(1.0 - t, c - 1.0), -1.0, c == 1.0);
    let sum = a + b;
    let curve = vec2f(a / sum, (da * b - a * db) / (sum * sum));
    let bend = vec2f(a, da);
    return bend + (curve - bend) * u;
}

fn centre(k: u32, t: f32) -> vec3f {
    return UP * (data[k + 1u].z * t) + data[k + 2u].xyz * sweep(t).x;
}
fn tangent(k: u32, t: f32) -> vec3f {
    return normalize(UP * data[k + 1u].z + data[k + 2u].xyz * sweep(t).y);
}
fn radius(k: u32, t: f32) -> f32 {
    let args = data[k + 9u];
    let neck = data[k + 1u].w;
    let taper = args.x + (neck - args.x) * smoothstep(0.0, 1.0, t);
    let swell = 1.0 - smoothstep(0.0, controls[8].z, t);
    return taper + args.y * swell * swell + args.z * smoothstep(0.75, 1.0, t);
}
fn cap_params(k: u32) -> vec4f {
    return vec4f(0, data[k + 1u].y, controls[4].y, controls[4].z * 0.5);
}
fn wave_params(k: u32) -> vec4f {
    return vec4f(controls[3].yz, data[k + 3u].w, data[k + 6u].x);
}
fn cap(k: u32, p: vec2f, theta: f32) -> vec3f {
    let local = cap_local(p, theta, cap_params(k), wave_params(k), data[k + 5u]);
    return data[k + 3u].xyz + rotate(data[k + 4u], local);
}

fn place_warts(k: u32, seed: u32) {
    let settings = controls[11];
    let n = u32(settings.x);
    if n == 0u { return; }
    reset(derive(seed, bitcast<u32>(controls[15].x)));
    let len = total(k + TOP);
    let start = len * (1.0 - settings.w);
    var peak = 1e-3;
    for (var i = 0u; i <= 16u; i++) {
        peak = max(peak, sample_at(k + TOP, start + (len - start) * f32(i) / 16.0).x);
    }
    var count = 0u;
    for (var i = 0u; i < n * 30u && count < n; i++) {
        let s = ranged(start, len);
        let theta = ranged(0.0, TAU);
        let size = data[k + 1u].y * settings.y * jitter(settings.z * 0.99);
        let p = sample_at(k + TOP, s);
        if rand() * peak > p.x { continue; }
        let local = cap(k, p, theta);
        var clear = true;
        for (var j = 0u; j < count; j++) {
            let other = data[k + WART + j];
            if distance(other.xyz, local) < (other.w + size) * 1.1 {
                clear = false;
                break;
            }
        }
        if clear {
            data[k + WART + count] = vec4f(local, size);
            count++;
        }
    }
    data[k + 6u].z = f32(count);
}

fn grow_body(index: u32, vary: bool) {
    let k = body_at(index);
    let size = controls[0].y;
    let r = size * 0.5;
    let keys = bitcast<vec4u>(controls[14]);
    var seed = bitcast<u32>(controls[0].x);
    var stem_height = controls[6].x;
    var cap_height = controls[3].x;
    var lean = controls[7].x;
    var direction = controls[7].y;
    if vary {
        seed = derive(derive(seed, keys.x), index);
        reset(derive(seed, keys.y));
        if index > 0u {
            stem_height *= jitter(0.2);
            cap_height *= jitter(0.1);
        }
        direction = ranged(0.0, 360.0);
        if controls[1].w > 0.0 {
            var amount = 1.0;
            if index > 0u { amount = jitter(0.2); }
            lean = min(1.0, controls[1].w * amount);
            direction = 0.0;
        }
    }
    let height = stem_height * size;
    let neck = controls[6].y * size;
    data[k] = vec4f(bitcast<f32>(seed), cap_height, stem_height, lean);
    data[k + 1u] = vec4f(direction, r, height, neck);
    data[k + 2u] = vec4f(radial(radians(direction)) * lean * height, -1.0);
    data[k + 9u] = vec4f(neck * controls[6].z, neck * controls[8].y, neck * controls[6].w, 0);
    if controls[8].w > 0.0 { data[k + 2u].w = controls[9].x * radius(k, 0.0); }

    var anchors: array<vec2f, 6>;
    let n = u32(controls[4].w);
    for (var i = 0u; i < n; i++) { anchors[i] = controls[24u + i].xy * vec2f(1, cap_height); }
    build(k + TOP, anchors, n, false);
    let top = neck * (1.0 + controls[6].w) / r;
    let rim = anchors[0] - vec2f(0, controls[5].x);
    let join = vec2f(top * 1.02, -controls[5].y);
    anchors[0] = vec2f(0, join.y);
    anchors[1] = vec2f(top * 0.9, join.y);
    anchors[2] = join;
    anchors[3] = (join + rim) * 0.5 - vec2f(0, controls[5].z);
    let m = select(3u, 5u, join.x < rim.x);
    anchors[m - 1u] = rim;
    build(k + UNDER, anchors, m, true);

    reset(derive(seed, keys.w));
    let phase = ranged(0.0, TAU);
    var asym = vec4f(0);
    for (var i = 0u; i < 4u; i++) { asym[i] = ranged(-1.0, 1.0) * controls[4].x * 0.3; }
    let tilt = ranged(0.0, TAU);
    let axis = tangent(k, 1.0);
    let apex = sample_at(k + TOP, total(k + TOP));
    let embed = min(max(0.0, apex.y) * 0.5, 0.08);
    let end = centre(k, 1.0);
    data[k + 3u] = vec4f(end - axis * (embed * r), phase);
    data[k + 4u] = qmul(frame(axis), axis_angle(radial(tilt), radians(controls[3].w)));
    data[k + 5u] = asym;
    data[k + 6u] = vec4f(bitcast<f32>(derive(seed, bitcast<u32>(controls[15].y))), 0, 0, radius(k, 0.0));
    data[k + 7u] = vec4f(end, 0);
    data[k + 8u] = vec4f(cap(k, apex, 0.0), 0);
    if controls[9].y > 0.0 {
        let width = radius(k, controls[9].z);
        let inner = width * 0.97;
        let outer = width * controls[9].w;
        let len = controls[10].x * size;
        anchors[0] = vec2f(outer, -len);
        anchors[1] = vec2f(inner + (outer - inner) * 0.75, -len * 0.45);
        anchors[2] = vec2f(inner, 0);
        build(k + RING, anchors, 3u, false);
        data[k + 6u].y = inner;
    }
    place_warts(k, seed);
}
