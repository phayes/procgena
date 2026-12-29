// procgena_core::Rng. Each independent seed key starts at draw zero.
import nibe_gpu::hash::integer::pcg3d;
import nibe_gpu::hash::float::hash_to_unit_f32;
import package::surface::UP;

var<private> seed: u32;
var<private> counter: u32;

fn reset(s: u32) {
    seed = s;
    counter = 0u;
}

fn next_u32() -> u32 {
    let h = pcg3d(vec3u(counter, seed, 0x5eedu)).x;
    counter++;
    return h;
}

fn rand() -> f32 {
    return hash_to_unit_f32(next_u32());
}

fn ranged(lo: f32, hi: f32) -> f32 { return lo + (hi - lo) * rand(); }
fn jitter(amount: f32) -> f32 { return ranged(1.0 - amount, 1.0 + amount); }

fn qmul(a: vec4f, b: vec4f) -> vec4f {
    return vec4f(a.w * b.xyz + b.w * a.xyz + cross(a.xyz, b.xyz), a.w * b.w - dot(a.xyz, b.xyz));
}

fn axis_angle(axis: vec3f, angle: f32) -> vec4f {
    return vec4f(axis * sin(0.5 * angle), cos(0.5 * angle));
}

// The shortest turn from direction `a` to direction `b`. Both must have length 1 and must not
// point exactly opposite ways.
fn between(a: vec3f, b: vec3f) -> vec4f {
    return normalize(vec4f(cross(a, b), 1.0 + dot(a, b)));
}

fn frame(tangent: vec3f) -> vec4f {
    if tangent.y > 0.99999905 { return vec4f(0, 0, 0, 1); }
    if tangent.y < -0.99999905 { return vec4f(0, 0, -1, 0); }
    return normalize(vec4f(cross(UP, tangent), 1.0 + tangent.y));
}
