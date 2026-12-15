const TAU = 6.28318530718;
const PI = 3.14159265359;
const UP = vec3f(0, 1, 0);

struct Patch {
    end: u32,
    data: u32,
    mode: u32,
    flags: u32,
    sides: u32,
    rows: u32,
    part: u32,
    instance: u32,
}
@group(0) @binding(1)
var<storage, read> words: array<vec4f>;
struct Point {
    p: vec3f,
    n: vec3f,
    colour: vec3f,
    uv: vec2f,
    material: u32,
}

fn rotate(q: vec4f, p: vec3f) -> vec3f {
    // Keep the same operation order as the native section and leaf frames.
    return p * (q.w * q.w - dot(q.xyz, q.xyz)) + q.xyz * (2.0 * dot(p, q.xyz))
        + cross(q.xyz, p) * (2.0 * q.w);
}

fn radial(angle: f32) -> vec3f {
    return vec3f(cos(angle), 0, sin(angle));
}

fn unit(v: vec3f) -> vec3f {
    return v * inverseSqrt(max(1e-32, dot(v, v)));
}
