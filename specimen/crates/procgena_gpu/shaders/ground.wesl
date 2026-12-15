import package::surface::{TAU, Patch, Point, words, unit};
import package::noise::noise;
import nibe_gpu::hash::integer::pcg3d;

// The deadwood generator uses additive octave seeds.
fn field(p: vec3f, seed: u32, n: u32) -> f32 {
    var s = 0.0;
    var norm = 0.0;
    var w = 1.0;
    for(var i = 0u; i < n; i++) {
        s += w * noise(p / w, seed + i * 0x9e3779b9u);
        norm += w;
        w *= 0.5;
    }
    return s / norm;
}

fn cell_border(p: vec3f, seed: u32) -> f32 {
    var near = 1e9;
    var next = 1e9;
    for(var i = 0u; i < 27u; i++) {
        let b = floor(p) + vec3f(f32(i % 3u), f32(i / 3u % 3u), f32(i / 9u)) - 1.0;
        let v = vec3u(vec3i(b));
        let h = pcg3d(vec3u(v.x ^ seed, v.y, v.z + ((seed << 7u) | (seed >> 25u))));
        let d = distance(p, b + vec3f(h >> vec3u(8u)) / 16777216.0);
        next = min(next, max(near, d));
        near = min(near, d);
    }
    return next - near;
}

fn log_surface(p: Patch, xy: vec2u) -> Point {
    let k = p.data;
    let seed = bitcast<vec4u>(words[k]);
    let b = words[k + 1u];
    let style = words[k + 2u];
    let shape = words[k + 3u];
    let j = xy.x % p.sides;
    let i = k + 9u + 4u * (xy.y * p.sides + j);
    let centre = words[i];
    let axis = words[i + 1u];
    let cut = words[i + 2u];
    let theta = f32(j) / f32(p.sides) * TAU;
    let dir = vec2f(cos(theta), sin(theta));
    let wrap = vec3f(dir * shape.x, centre.w * shape.y);
    var bare = b.z;
    if bare > 0.0 && bare < 1.0 {
        let threshold = 0.55 - 1.1 * bare;
        bare = smoothstep(threshold - 0.05, threshold + 0.05, field(wrap / b.w, seed.y, 3u));
    }
    let relief = 1.0 + b.x * field(wrap * (b.y / (TAU * shape.x)), seed.x, 2u);
    let depth = style.x * axis.w;
    var r = axis.w * relief - depth * bare;
    if style.y > 0.0 && bare < 1.0 {
        let cell = wrap / vec3f(style.z, style.z, 3.0 * style.z);
        let crack = 1.0 - smoothstep(0.0, 0.12, cell_border(cell, seed.z));
        r -= style.y * depth * crack * (1.0 - bare);
    }
    if words[i + 3u].x > 0.0 {
        r = min(
                r * 0.9,
                shape.z * axis.w * (1.0 + shape.w * field(wrap * (2.0 / shape.x), seed.w, 2u)),
            );
    }
    let pos = (centre.xyz + axis.xyz * r) * cut.w + cut.xyz;
    let bark = words[k + 4u];
    let weather = words[k + 5u];
    let sap = words[k + 6u];
    let heart = words[k + 7u];
    let rot = words[k + 8u].xyz;
    let decay = weather.w * (0.6 + 0.4 * noise(pos * 3.0, 0xf07u));
    var color = mix(
            mix(bark.xyz, weather.xyz, bark.w),
            mix(sap.xyz, weather.xyz, 0.5 * bark.w),
            bare,
        );
    var mat = u32(sap.w);
    var n = unit(axis.xyz);
    var uv = vec2f(f32(xy.x) / f32(p.sides), wrap.z / (TAU * shape.x));
    if style.w > 0.5 {
        n = vec3f(0);
        uv = 0.5 + dir * cut.w * 0.5;
    }
    if style.w == 2.0 {
        mat = u32(heart.w) * 3u;
        color = mix(heart.xyz, sap.xyz, smoothstep(0.55, 0.8, cut.w));
    }
    color = mix(color, rot, 0.6 * decay);
    if style.w >= 3.0 {
        color = mix(rot, heart.xyz, 0.3);
        mat = 0u;
    }
    return Point(pos, n, color, uv, mat);
}

fn ribbon(p: Patch, xy: vec2u) -> Point {
    let i = p.data + 1u + 3u * xy.y;
    let origin = words[i];
    let a = words[i + 1u];
    let c = words[p.data];
    return Point(
            origin.xyz + a.xyz * origin.w * (f32(xy.x) * 2.0 - 1.0),
            cross(words[i + 2u].xyz, a.xyz),
            c.xyz,
            vec2f(f32(xy.x), a.w),
            u32(c.w),
        );
}
