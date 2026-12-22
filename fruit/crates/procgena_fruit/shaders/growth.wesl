// Plan the live grid range for a single cluster. The skeleton prefix stays
// available to hosts that need stable part addresses and wind information.
import package::surface::{PI, TAU, UP, rotate, radial, unit};
import package::planning::{Cursor, append, push, publish, controls, data};
import package::fruit::skeleton::{grow, count, stalks, item_word, stalk_word, face, down, reach, pair, product, arc};

var<private> cursor: Cursor;
var<private> vertices: u32;
var<private> detail: u32;
var<private> flat: bool;
var<private> catkin: bool;
var<private> sides: u32;
var<private> stalk_color: vec4f;
var<private> flutter: f32;

// Convert each red, green, or blue value to the amount of light it represents
// so colors blend correctly. The cap keeps full brightness at 1, because some
// GPUs round it slightly higher.
fn linear(c: f32) -> f32 {
    return min(select(pow((c + 0.055) / 1.055, 2.4), c / 12.92, c < 0.04045), 1.0);
}
fn rgba(hex: f32) -> vec4f {
    let h = u32(hex);
    let rgb = vec3f(vec3u(h >> 16u, h >> 8u, h) & vec3u(255u)) / 255.0;
    return vec4f(linear(rgb.r), linear(rgb.g), linear(rgb.b), 1);
}
fn hue(c: vec4f, turns: f32) -> vec4f {
    let hi = max(c.r, max(c.g, c.b));
    let lo = min(c.r, min(c.g, c.b));
    let d = hi - lo;
    if d == 0.0 || turns == 0.0 { return c; }
    var h = (c.g - c.b) / d;
    if hi != c.r {
        h = select((c.r - c.g) / d + 4.0, (c.b - c.r) / d + 2.0, hi == c.g);
    }
    h += turns * 6.0;
    h -= 6.0 * floor(h / 6.0);
    let x = d * (1.0 - abs(h % 2.0 - 1.0));
    let rgb = array<vec3f, 6>(vec3f(d, x, 0), vec3f(x, d, 0), vec3f(0, d, x),
        vec3f(0, x, d), vec3f(x, 0, d), vec3f(d, 0, x))[min(u32(h), 5u)];
    return vec4f(rgb + vec3f(lo), c.a);
}

fn put(v: vec4f) { var c = cursor; push(&c, v); cursor = c; }

fn grid(mode: u32, tag: vec2u, dims: vec2u, flags: u32) {
    // Native indexed mesh offset and per-item flutter. A supporting stalk
    // carries its own row-wise path distances instead.
    let stalk = select(0u, stalk_word(tag.y), tag.x == 1u);
    put(vec4f(f32(vertices), flutter, f32(stalk), 0));
    var c = cursor;
    append(&c, mode, tag, dims, flags);
    cursor = c;
    if mode == 6u || (mode == 3u && dims.x == 1u) {
        vertices += 3u * dims.x;
    } else {
        vertices += (dims.x + 1u) * (dims.y + 1u);
    }
}

fn tube(tag: vec2u, points: array<vec4f, 9>, n: u32, radius: f32) {
    if radius <= 0.0 { return; }
    var valid = false;
    for (var i = 1u; i <= n; i++) {
        valid = valid || any(points[i].xyz != points[0].xyz);
    }
    if !valid { return; }
    grid(7u, tag, vec2u(sides, n), 0u);
    put(stalk_color);
    var previous = UP;
    var q = vec4f(0, 0, 0, 1);
    var last = vec3f(0);
    for (var i = 0u; i <= n; i++) {
        let delta = points[min(i + 1u, n)].xyz - points[max(i, 1u) - 1u].xyz;
        let t = select(unit(delta), UP, all(delta == vec3f(0)));
        q = product(arc(previous, t), q);
        previous = t;
        var axis = cross(t, face);
        if length(axis) > 0.1 {
            axis = normalize(axis);
        } else {
            axis = last - t * dot(t, last);
            axis = select(unit(axis), pair(t)[1], all(axis == vec3f(0)));
        }
        if dot(axis, last) < 0.0 { axis = -axis; }
        last = axis;
        put(vec4f(points[i].xyz, radius));
        put(select(q, vec4f(axis, 0), sides == 1u));
    }
}

fn fruit(tag: vec2u, at: vec3f, rotation: vec4f, scale: f32, m: f32, turn: f32,
    jitter: vec4f, blush: f32, index: u32) {
    let shape = controls[8];
    let dims = controls[9];
    let stem_shape = controls[10];
    let palette = controls[11];
    let size = scale * (0.3 + 0.7 * m);
    let h = size * shape.x * (1.0 + 0.15 * jitter.z);
    let color = hue(mix(rgba(palette.y), rgba(palette.x), m), turn);
    if flat {
        let t = f32(index) * 0.618034;
        let basis = pair(face);
        let a = TAU * fract(2.0 * t);
        let axis = basis[0] * cos(a) + basis[1] * sin(a);
        let lean = 0.3 * fract(t);
        let n = rotate(vec4f(axis * sin(lean), cos(lean)), face);
        let dir = rotate(rotation, UP);
        let along = dir - n * dot(n, dir);
        let tangent = select(unit(along), pair(n)[1], all(along == vec3f(0)));
        grid(5u, tag, vec2u(6, 1), 2u);
        put(vec4f(at + dir * (0.5 * h), 0));
        put(vec4f(tangent * h * 0.5, 0));
        put(vec4f(cross(n, tangent) * size * 0.5, 0));
        put(color);
        return;
    }
    var resolution = vec2u(dims.yz);
    if detail == 1u { resolution = min(resolution, max(resolution / 2u, vec2u(6, 4))); }
    if detail == 2u { resolution = min(resolution, vec2u(5, 3)); }
    let stem = select(0.0, stem_shape.x * size, !catkin && sides > 1u);
    let dip = shape.y * 0.25 * h;
    grid(4u, tag, resolution, 3u);
    put(vec4f(at, 0.5 * size));
    put(rotation);
    put(vec4f(h, stem, dip, shape.z));
    put(vec4f(shape.w, PI * jitter.x, clamp(dims.x * (1.0 + 0.5 * jitter.y), 0.0, 0.95), 0));
    put(color);
    put(hue(rgba(palette.z), turn));
    put(vec4f(normalize(face - down), saturate(palette.w * blush) * m));
    if stem > 0.0 {
        var points: array<vec4f, 9>;
        for (var i = 0u; i < 5u; i++) {
            let t = f32(i) * 0.25;
            let bend = radial(jitter.w) * (stem_shape.z * 0.3 * stem * sin(PI * t));
            points[i] = vec4f(at + rotate(rotation, bend + UP * (t * (stem + dip))), 0);
        }
        tube(tag, points, 4u, stem_shape.y * size);
    }
    if stem_shape.w > 0.0 && detail == 0u {
        grid(6u, tag, vec2u(5, 0), 0u);
        put(vec4f(at + rotate(rotation, UP) * (stem + h + 0.01 * size), size * 0.15));
        put(rotation);
        put(stalk_color);
    }
}

fn flower(tag: vec2u, at: vec3f, rotation: vec4f, size: f32, m: f32, turn: f32, jitter: vec4f) {
    let shape = controls[8];
    let curl = controls[9];
    let center = controls[10];
    let colors = controls[11];
    let open = min(2.0 * m, 1.0);
    let fade = max(2.0 * m - 1.0, 0.0);
    let bud = hue(rgba(colors.z), turn);
    let faded = hue(rgba(colors.w), turn);
    let petal = mix(mix(bud, hue(rgba(colors.x), turn), open), faded, fade);
    let base = mix(mix(bud, hue(rgba(colors.y), turn), open), faded, fade);
    if catkin {
        let dims = array<vec2u, 3>(vec2u(6, 4), vec2u(4, 3), vec2u(4, 2))[detail];
        let r = size * (0.5 + 0.5 * open);
        grid(4u, tag, dims, 3u);
        put(vec4f(at, r * 0.5));
        put(rotation);
        put(vec4f(1.4 * r, 0, 0, 0));
        put(vec4f(0));
        put(petal);
        put(petal);
        put(vec4f(0));
        return;
    }
    let full = detail == 0u;
    let star = flat || detail == 2u;
    let n = u32(shape.x);
    let centre = center.x * size * 0.5;
    let disc = select(base, mix(base, rgba(center.y), open), center.x > 0.0);
    let rings = select(1u, u32(shape.y), full && !star);
    let segments = select(min(u32(curl.w), 2u), u32(curl.w), full);
    for (var r = 0u; r < rings; r++) {
        let layer = f32(r);
        let factor = max(1.0 - 0.15 * layer, 0.3) * size;
        let len = shape.z * factor * (0.55 + 0.45 * open);
        let width = shape.w * factor * (0.6 + 0.4 * open);
        let cover = min(width * f32(n) / max(1e-30, TAU * (centre * 0.8 + 0.55 * len)), 1.0);
        let style = select(select(0.0, 1.0, star), 2.0, flat);
        for (var j = 0u; j < select(n, 1u, star); j++) {
            let wobble = TAU * fract((f32(j) + jitter.z) * 0.618034);
            let angle = select((TAU * f32(j) + PI * layer + 0.2 * TAU * jitter.x * sin(wobble)) / f32(n), 0.0, star);
            let extent = select(len * (1.0 + 0.25 * jitter.y * cos(wobble)), len, star);
            var resolution = vec2u(2, segments);
            if star { resolution = vec2u(select(2u * n, 1u, flat), 1u); }
            grid(3u, tag, resolution, select(0u, 2u, star));
            put(vec4f(at, angle));
            put(rotation);
            put(vec4f(extent, width, centre * 0.8, 0.01 * size * layer));
            put(vec4f(curl.xy, 0.08 - curl.z * 0.3, 0.1 * layer));
            put(vec4f(open, fade, style, cover * 0.55));
            put(base);
            put(petal);
            put(disc);
        }
    }
    if !star && centre > 0.0 {
        let radius = centre * (0.5 + 0.5 * open);
        grid(4u, tag, select(vec2u(6, 1), vec2u(8, 2), full), 2u);
        put(vec4f(at, radius));
        put(rotation);
        put(vec4f(0.35 * radius, 0, 0, 0));
        put(vec4f(0, 0, 0, 1));
        put(rgba(center.y));
        put(rgba(center.y));
        put(vec4f(0));
    }
}

@compute @workgroup_size(1)
fn plan_fruit() {
    grow();
    cursor.word = stalk_word(stalks);
    detail = u32(controls[6].x);
    catkin = controls[0].z == 4.0;
    flat = !catkin && controls[4].x < controls[7].x;
    sides = array<u32, 3>(6u, 3u, 1u)[detail];
    stalk_color = rgba(controls[7].y);
    let stride = select(max(u32(controls[6].y), 1u), 1u, flat);
    if controls[6].w > 0.0 {
        for (var i = 0u; i < count; i += stride) {
            var parent = u32(data[item_word(i) + 2u].y);
            while parent > 0u {
                let k = stalk_word(parent - 1u);
                if data[k].w > 0.0 { break; }
                data[k].w = 1.0;
                parent = u32(data[k].y);
            }
        }
        for (var j = 0u; j < stalks; j++) {
            let k = stalk_word(j);
            if data[k].w == 0.0 { continue; }
            let n = u32(data[k].z);
            var points: array<vec4f, 9>;
            for (var i = 0u; i <= n; i++) { points[i] = data[k + i + 1u]; }
            tube(vec2u(1, j), points, n, controls[3].w);
        }
    }
    for (var i = 0u; i < count; i += stride) {
        let k = item_word(i);
        let p = data[k];
        let rotation = data[k + 1u];
        let traits = data[k + 2u];
        let jitter = data[k + 3u];
        let scale = p.w * controls[6].z;
        if scale <= 0.0 { continue; }
        let m = saturate(controls[4].z + traits.z);
        flutter = select(0.0, saturate(traits.x / reach), reach > 0.0);
        let tag = vec2u(2, i);
        if controls[7].z == 0.0 {
            fruit(tag, p.xyz, rotation, scale, m, traits.w, jitter, data[k + 4u].x, i / stride);
        } else {
            flower(tag, p.xyz, rotation, scale, m, traits.w, jitter);
        }
    }
    data[0].w = f32(vertices);
    publish(cursor);
}
