import package::surface::{TAU, UP};
import package::planning::{controls, data};
import package::body::axis::{FIRST, frame, nominal, offset};
import package::ground::{field, cell_border};
import package::noise::{noise, derive};
import package::streams::{seed, counter, reset, ranged};

fn end_at(k: u32, e: u32) -> u32 { return k + 8u + 28u * e; }
fn reach(shape: vec4f, r: f32) -> f32 {
    switch u32(shape.x) {
        case 0u: { return tan(radians(shape.y)) * r; }
        case 1u: { return tan(radians(shape.y)) * r + shape.z * r; }
        case 2u: { return 0.5 * r / tan(0.5 * radians(shape.y)) * 1.1; }
        case 3u: { return shape.y * 2.0 * r * (2.0 + shape.w); }
        default: { return r; }
    }
}
fn shrink(shape: vec4f, t: f32) -> vec4f {
    switch u32(shape.x) {
        case 0u, 1u: { return vec4f(shape.x, shape.yz * t, 0); }
        case 2u: { return vec4f(2, 150.0 - (150.0 - shape.y) * t, 0, 0); }
        case 3u: { return vec4f(3, shape.y * t, shape.z, shape.w * t); }
        default: { return shape; }
    }
}
fn finish(k: u32, e: u32, shape: vec4f, soften: f32) {
    let j = end_at(k,e);
    let r = data[k + 1u][e];
    let key = derive(bitcast<u32>(data[k].w), bitcast<u32>(controls[15][2u + e]));
    let old_seed = seed;
    let old_counter = counter;
    reset(key);
    let phase = ranged(0.0, TAU);
    data[j] = shape;
    data[j + 1u] = vec4f(reach(shape,r), r, phase, bitcast<f32>(key));
    data[j + 2u].x = soften;
    if shape.x == 3.0 {
        let jag = shape.y * 2.0 * r;
        for (var i = 0u; i < u32(shape.z); i++) {
            let rho = sqrt(ranged(0.25, 0.95));
            let a = ranged(0.0, TAU);
            let width = ranged(0.1, 0.25);
            let height = jag * 1.5 * ranged(0.4, 1.0) * (1.0 - 0.7 * soften);
            data[j + 3u + i] = vec4f(rho * cos(a), rho * sin(a), width, height);
        }
    }
    seed = old_seed;
    counter = old_counter;
}

fn main_ends() {
    let base = select(controls[13], vec4f(0), controls[0].y == 2.0);
    let tip = controls[14];
    let radii = data[FIRST + 1u].xy;
    let room = controls[0].z * 0.8;
    var a = base;
    var b = tip;
    if 2.0 * (reach(base, radii.x) + reach(tip, radii.y)) > room {
        var lo = 0.0;
        var hi = 1.0;
        for (var i = 0u; i < 24u; i++) {
            let mid = (lo + hi) * 0.5;
            let extent = reach(shrink(base, mid), radii.x) + reach(shrink(tip, mid), radii.y);
            if 2.0 * extent <= room { lo = mid; } else { hi = mid; }
        }
        a = shrink(base, lo);
        b = shrink(tip, lo);
        if 2.0 * (reach(a, radii.x) + reach(b, radii.y)) > room {
            if reach(a, radii.x) >= reach(b, radii.y) { a = vec4f(0); } else { b = vec4f(0); }
        }
        if 2.0 * (reach(a, radii.x) + reach(b, radii.y)) > room {
            a = vec4f(0);
            b = vec4f(0);
        }
    }
    finish(FIRST, 0u, a, data[2].z);
    finish(FIRST, 1u, b, data[2].z);
    let enabled = controls[11].y > 0.0 && controls[0].y != 1.0;
    data[FIRST + 3u] = vec4f(f32(enabled && controls[11].z > 0.0 && controls[0].y != 2.0 && a.x != 4.0),
        f32(enabled && controls[11].w > 0.0 && b.x != 4.0), f32(enabled), 0);
}

fn end_height(k: u32, e: u32, rho: f32, theta: f32) -> f32 {
    let i = end_at(k, e);
    let kind = data[i];
    let args = data[i + 1u];
    let r = args.y;
    let a = theta - args.z;
    let p = rho * vec2f(cos(a), sin(a));
    let key = bitcast<u32>(args.w);
    switch u32(kind.x) {
        case 0u: { return tan(radians(kind.y)) * r * p.x; }
        case 1u: {
            return tan(radians(kind.y)) * r * p.x + kind.z * r * (smoothstep(-0.06, 0.06, p.y) * 2.0 - 1.0);
        }
        case 2u: {
            let scale = r / tan(0.5 * radians(kind.y));
            return scale * (0.5 - abs(p.x)) + 0.05 * scale * noise(vec3f(p * 3.0, 0.5), key);
        }
        case 3u: {
            let jag = kind.y * 2.0 * r * (1.0 - 0.5 * data[i + 2u].x);
            let rough = field(vec3f(p * 2.5, 0.37), key, 3u);
            var spike = 0.0;
            for (var j = 0u; j < u32(kind.z); j++) {
                let s = data[i + 3u + j];
                let w = max(0.0, 1.0 - distance(p, s.xy) / s.z);
                spike = max(spike, s.w * w * w);
            }
            return 0.5 * jag * rough + kind.w * jag * p.x + spike;
        }
        default: { return args.x * sqrt(max(0.0, 1.0 - rho * rho)); }
    }
}

fn plane(k: u32, e: u32) -> f32 {
    let extent = data[end_at(k,e) + 1u].x / data[k + 1u].z;
    return select(extent, 1.0 - extent, e == 1u);
}
fn end_sign(e: u32) -> f32 { return select(-1.0, 1.0, e == 1u); }
fn end_u(k: u32, e: u32, rho: f32, a: f32) -> f32 {
    return plane(k,e) + end_sign(e) * (end_height(k,e,rho,a) / data[k + 1u].z);
}
fn wall(k: u32, t: f32, a: f32) -> f32 {
    if t <= 0.0 { return end_u(k,0u,1.0,a); }
    if t >= 1.0 { return end_u(k,1u,1.0,a); }
    let start = end_u(k,0u,1.0,a);
    return start + (end_u(k,1u,1.0,a) - start) * t;
}

fn visible() -> vec2f {
    var start = plane(FIRST,0u) + 0.05;
    if controls[0].y == 2.0 {
        start = (data[FIRST + 1u].w + controls[9].y * controls[0].w * 0.7) / data[FIRST + 1u].z;
    }
    start = min(start, 0.9);
    return vec2f(start, max(start + 0.01, plane(FIRST,1u) - 0.05));
}

fn wrap(k: u32, u: f32, a: f32) -> vec3f {
    return vec3f(vec2f(cos(a), sin(a)) * data[k + 1u].x, u * data[k + 1u].z);
}
fn bare(k: u32, u: f32, a: f32) -> f32 {
    let stripped = data[1].x;
    if stripped <= 0.0 || stripped >= 1.0 { return stripped; }
    let key = derive(bitcast<u32>(data[k].w), bitcast<u32>(controls[17].z));
    let noise_value = field(wrap(k,u,a) / controls[4].z, key, 3u);
    let threshold = 0.55 - 1.1 * stripped;
    return smoothstep(threshold - 0.05, threshold + 0.05, noise_value);
}
fn outer_radius(k: u32, u: f32, a: f32) -> f32 {
    let r = nominal(k,u,a);
    let p = wrap(k,u,a);
    let key = bitcast<u32>(data[k].w);
    let scale = controls[3].x / (TAU * data[k + 1u].x);
    let bumps = 1.0 + data[k + 2u].w * field(p * scale, key, 2u);
    let depth = controls[4].x * r;
    let raw = bare(k,u,a);
    var result = r * bumps - depth * raw;
    if controls[4].w > 0.0 && raw < 1.0 {
        let plate = controls[5].x;
        let cell = p / vec3f(plate, plate, 3.0 * plate);
        let edge = cell_border(cell, derive(key, bitcast<u32>(controls[17].w)));
        result -= controls[4].w * depth * (1.0 - smoothstep(0.0, 0.12, edge)) * (1.0 - raw);
    }
    return result;
}
fn inner_radius(k: u32, u: f32, a: f32) -> f32 {
    let key = derive(bitcast<u32>(data[k].w), bitcast<u32>(controls[18].x));
    let n = field(wrap(k,u,a) * (2.0 / data[k + 1u].x), key, 2u);
    let r = controls[12].x * nominal(k,u,a) * (1.0 + controls[12].z * n);
    return min(r, 0.9 * outer_radius(k,u,a));
}
fn point(k: u32, u: f32, a: f32) -> vec3f {
    let f = frame(k,u);
    return f.p + offset(k,f,a,outer_radius(k,u,a));
}
fn inner_point(k: u32, u: f32, a: f32) -> vec3f {
    let f = frame(k,u);
    return f.p + offset(k,f,a,inner_radius(k,u,a));
}
fn end_point(k: u32, e: u32, rho: f32, a: f32) -> vec3f {
    let f = frame(k,plane(k,e));
    let axis = f.t * end_sign(e);
    let rim = point(k,end_u(k,e,1.0,a),a) - f.p;
    let along = dot(rim, axis);
    let delta = along - end_height(k,e,1.0,a);
    return f.p + (rim - axis * along) * rho + axis * (end_height(k,e,rho,a) + delta * rho);
}
fn bark_rho(k: u32, e: u32, a: f32) -> f32 {
    let u = end_u(k,e,1.0,a);
    let bark = controls[4].x * nominal(k,u,a) * (1.0 - bare(k,u,a));
    return clamp(1.0 - bark / max(outer_radius(k,u,a), 1e-6), 0.5, 0.995);
}
fn hollow_rho(k: u32, e: u32, a: f32) -> f32 {
    let u = plane(k,e);
    let ratio = inner_radius(k,u,a) / max(1e-6,outer_radius(k,u,a));
    return min(clamp(ratio, 0.05, 0.92), bark_rho(k,e,a) - 0.02);
}
fn hollow_limit(k: u32, e: u32, a: f32) -> f32 {
    if data[k + 3u][e] > 0.0 { return end_u(k,e,hollow_rho(k,e,a),a); }
    let len = data[k + 1u].z;
    let start = 2.0 * data[end_at(k,0u) + 1u].x / len;
    let end = 1.0 - 2.0 * data[end_at(k,1u) + 1u].x / len;
    let bottom = 0.8 * controls[12].x * max(data[k + 1u].x,data[k + 1u].y) / len;
    let room = max(0.01, end - start - bottom);
    return select(end - controls[12].y * room, start + controls[12].y * room, e == 1u);
}
