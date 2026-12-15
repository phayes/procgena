// Keep Procgena's lattice addressing and octave seeds bit compatible.
import nibe_gpu::hash::integer::pcg3d;
import nibe_gpu::hash::float::hash_to_unit_f32;
fn lattice(v: vec3u, seed: u32) -> f32 {
    let p = vec3u(v.x ^ seed, v.y, v.z + ((seed << 13u) | (seed >> 19u)));
    return 2.0 * hash_to_unit_f32(pcg3d(p).x) - 1.0;
}

fn noise(p: vec3f, seed: u32) -> f32 {
    let cell = vec3u(vec3i(floor(p)));
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    var l: array<f32, 8>;
    for(var i = 0u; i < 8u; i++) {
        l[i] = lattice(cell + ((vec3u(i) >> vec3u(0, 1, 2)) & vec3u(1)), seed);
    }
    return mix(
            mix(mix(l[0], l[1], w.x), mix(l[2], l[3], w.x), w.y),
            mix(mix(l[4], l[5], w.x), mix(l[6], l[7], w.x), w.y),
            w.z,
        );
}

fn derive(seed: u32, salt: u32) -> u32 {
    return pcg3d(vec3u(seed, salt, 0x7e44a1d5u)).x;
}

fn fbm(p: vec3f, seed: u32, octaves: u32) -> f32 {
    var sum = 0.0;
    var norm = 0.0;
    var weight = 1.0;
    for(var i = 0u; i < octaves; i++) {
        sum += weight * noise(p / weight, derive(seed, i));
        norm += weight;
        weight *= 0.5;
    }
    return sum / norm;
}
