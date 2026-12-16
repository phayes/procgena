import package::flora_paint_common::{Texel, p, noise, rand};

// Jitter one veil fragment per occupied cell. Wrap its random address
// while keeping distances local so fragments can span either seam.
fn paint_cap(uv:vec2f)->Texel {
    let count = i32(round(15.0 / p.groove_scale));
    let at = fract(uv) * f32(count);
    let fine = noise(uv, 253u, 251u) - 0.5;
    let warp = vec2f(noise(uv, 88u, 87u), noise(uv.yx, 95u, 93u)) - 0.5;
    var edge = 1.0;
    var dome = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let offset = vec2i(x, y);
            let cell = (vec2i(at) + offset + vec2i(count)) % vec2i(count);
            let k = 5u * u32(cell.x + count * cell.y);
            if (rand(p.seed, k) >= p.coverage) { continue; }
            let center = vec2f(rand(p.seed, k+1u), rand(p.seed, k+2u));
            let radius = mix(0.085, 0.278, rand(p.seed, k+3u));
            let delta = fract(at) - vec2f(offset) - center + warp * 0.066;
            let aspect = mix(0.83, 1.17, rand(p.seed, k+4u));
            let d = length(delta * vec2f(aspect, 1.0/aspect)) + fine * 0.021;
            edge = min(edge, d - radius);
            dome = max(dome, 1.0 - d*d/(radius*radius));
        }
    }
    let width = max(0.028, f32(count)/f32(p.size));
    let veil = 1.0 - smoothstep(-width, width, edge);
    let rim = 1.0 - smoothstep(0.0, 0.07, abs(edge));
    let skin = noise(uv + 0.055 * (noise(uv.yx, 8u, 9u) - 0.5), 5u, 5u) - 0.5;
    let mottling = noise(uv, 10u, 11u) - 0.5;
    let tone = skin + 0.55 * mottling;
    let grain = fine * p.grain;
    let pores = smoothstep(0.42, 0.49, fine) * p.weathering;
    let red = p.bark + (p.bark - p.accent) * tone * p.contrast;
    let white = p.highlight + 0.055 * (dome - 0.5);
    let rgb = mix(red, white, veil) + grain * 0.075 - pores * 0.45 - rim * 0.035;
    let height = saturate(0.45 + skin * 0.84 + mottling * 0.18 + dome * 0.123 + grain * 0.026);
    let rough = p.roughness + 0.098 * veil - 0.15 * tone + grain * 0.17;
    return Texel(vec4f(saturate(rgb), 1.0), vec3f(0.985 - rim*0.11, saturate(rough), 0.0), height*p.ridges);
}
