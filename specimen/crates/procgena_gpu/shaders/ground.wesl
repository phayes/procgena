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
