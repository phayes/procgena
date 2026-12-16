import package::surface::{UP, TAU, rotate, radial};
import package::planning::{data, controls};
import package::streams::{reset, rand, ranged, axis_angle, qmul};
import package::noise::derive;
import package::body::shape::body_at;

var<private> workspace: u32;
fn member_at(i: u32) -> u32 {
    if workspace != 0u { return workspace + 5u * i; }
    return body_at(u32(controls[0].z)) + 5u * i;
}

struct Proxy {
    root: vec3f,
    stem: vec4f,
    cap: vec4f,
}

fn segment_distance(p: vec3f, other: Proxy) -> f32 {
    let delta = other.stem.xyz - other.root;
    let len = dot(delta, delta);
    let t = select(0.0, saturate(dot(p - other.root, delta) / len), len > 0.0);
    return distance(p, other.root + t * delta);
}

fn hits(a: Proxy, b: Proxy, gap: f32) -> bool {
    if distance(a.cap.xyz, b.cap.xyz) < a.cap.w + b.cap.w + gap { return true; }
    if segment_distance(a.cap.xyz, b) < a.cap.w + b.stem.w + gap { return true; }
    if segment_distance(b.cap.xyz, a) < b.cap.w + a.stem.w + gap { return true; }
    for (var i = 0u; i <= 8u; i++) {
        let p = mix(a.root, a.stem.xyz, f32(i) / 8.0);
        if segment_distance(p, b) < a.stem.w + b.stem.w + gap { return true; }
    }
    return false;
}

fn arrange(seed: u32, imported: bool) -> u32 {
    let n = u32(controls[0].w);
    let variants = u32(controls[0].z);
    if n == 1u && !imported {
        let k = member_at(0u);
        data[k] = vec4f(0, 0, 0, 1);
        data[k + 1u] = vec4f(0, 0, 0, 1);
        data[k + 2u] = vec4f(0);
        return 1u;
    }
    reset(derive(seed, bitcast<u32>(controls[14].z)));
    let reach = controls[0].y * 0.5;
    let gap = reach * controls[2].x;
    let ring_radius = controls[2].y * reach * 2.0;
    let layout_id = u32(controls[1].x);
    var scales: array<f32, 64>;
    for (var i = 0u; i < n; i++) {
        let scale = 1.0 - ranged(0.0, controls[1].y);
        var j = i;
        while j > 0u && scales[j - 1u] < scale {
            scales[j] = scales[j - 1u];
            j--;
        }
        scales[j] = scale;
    }
    let angle0 = ranged(0.0, TAU);
    var placed = 0u;
    for (var k = 0u; k < n; k++) {
        let scale = scales[k];
        let variant = min(u32(rand() * f32(variants)), variants - 1u);
        let b = body_at(variant);
        var base = vec3f(0);
        var dir = vec3f(0);
        var slide = 5.0;
        if layout_id == 0u {
            dir = radial(angle0 + f32(k) / f32(n) * TAU + ranged(-0.3, 0.3));
        } else if layout_id == 1u {
            base.x = (f32(k) - (f32(n) - 1.0) * 0.5) * reach * 0.9;
            dir.z = select(-1.0, 1.0, k % 2u == 0u);
        } else {
            let step = controls[2].w * TAU / f32(n);
            dir = radial(angle0 + (f32(k) + 0.5 + ranged(-0.3, 0.3)) * step);
            base = dir * (ring_radius * (1.0 + ranged(-1.0, 1.0) * controls[2].z));
            slide = 2.5;
        }
        var amount = 0.2;
        if k != 0u || layout_id != 0u { amount = ranged(0.4, 1.0); }
        var turn = ranged(0.0, TAU);
        if controls[1].w > 0.0 { turn = -atan2(dir.z, dir.x) + (turn / TAU - 0.5) * 0.6; }
        let lean = axis_angle(normalize(cross(UP, dir)), radians(controls[1].z * amount));
        let rotation = qmul(lean, axis_angle(UP, turn));
        var end: vec4f;
        var tip: vec4f;
        if imported {
            end = controls[30u + 2u * variant];
            tip = controls[31u + 2u * variant];
        } else {
            end = vec4f(data[b + 7u].xyz, data[b + 6u].w);
            tip = vec4f(data[b + 8u].xyz, data[b + 1u].y);
        }
        let stem = rotate(rotation, end.xyz * scale);
        let cap = rotate(rotation, (end.xyz + tip.xyz) * 0.5 * scale);
        for (var step = 0u; step <= 24u; step++) {
            let offset = base + dir * (reach * slide * f32(step) / 24.0);
            let candidate = Proxy(offset, vec4f(offset + stem, end.w * scale), vec4f(offset + cap, tip.w * scale));
            var clear = true;
            for (var i = 0u; i < placed; i++) {
                let j = member_at(i);
                let other = Proxy(data[j].xyz, data[j + 3u], data[j + 4u]);
                if hits(other, candidate, gap) { clear = false; break; }
            }
            if !clear { continue; }
            let j = member_at(placed);
            data[j] = vec4f(offset, scale);
            data[j + 1u] = rotation;
            data[j + 2u] = vec4f(f32(variant), 0, 0, 0);
            data[j + 3u] = candidate.stem;
            data[j + 4u] = candidate.cap;
            placed++;
            break;
        }
    }
    return placed;
}
