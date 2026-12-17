// Writes one smaller level from the level above: each texel averages its
// 2 × 2 block, with colour in linear light, and colour, normal and depth
// weighted by the block's unscaled alpha. The normal is made unit length,
// or with the `keep_length` feature keeps the length of the average. Alpha
// is this level's unscaled alpha times its view's scale.

import package::atlas::{Level, Pair, screen_corner, stored_byte};
import package::shares::{scaled, share};

@group(0) @binding(0) var<uniform> level: Level;
// The level above, whose colour reads back in linear light.
@group(0) @binding(1) var previous: texture_2d<f32>;
@group(0) @binding(2) var previous_detail: texture_2d<f32>;
// As the coverage pass leaves them.
@group(0) @binding(3) var<storage, read> alpha: array<u32>;
@group(0) @binding(5) var<storage, read> scales: array<f32>;

@vertex fn screen(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return screen_corner(i);
}

// The unscaled alpha byte of texel `p` of the level above.
fn previous_alpha(p: vec2u) -> u32 {
    if level.level == 1u {
        return stored_byte(textureLoad(previous, vec2i(p), 0).a);
    }
    return alpha[level.previous_offset + p.y * level.size * 2u + p.x];
}

@fragment fn reduce(@builtin(position) position: vec4f) -> Pair {
    let p = vec2u(position.xy);

    // The block's weights, summed in the CPU reference's order. Where
    // nothing is covered, every texel weighs the same.
    var weights: array<f32, 4>;
    var total = 0.;
    for (var corner = 0u; corner < 4u; corner++) {
        weights[corner] = share(previous_alpha(p * 2u + vec2u(corner & 1u, corner >> 1u)));
        total += weights[corner];
    }
    for (var corner = 0u; corner < 4u; corner++) {
        weights[corner] = select(.25, weights[corner] / total, total > 0.);
    }

    var colour = vec3f(0.);
    var normal = vec3f(0.);
    var depth = 0.;
    for (var corner = 0u; corner < 4u; corner++) {
        let q = vec2i(p * 2u + vec2u(corner & 1u, corner >> 1u));
        let detail = textureLoad(previous_detail, q, 0);
        colour += textureLoad(previous, q, 0).rgb * weights[corner];
        normal += (detail.rgb * 2. - 1.) * weights[corner];
        depth += detail.a * weights[corner];
    }
    // Kept as averaged, or made unit length.
    @if(keep_length)
    let unit = normal;
    @if(!keep_length)
    let size = length(normal);
    @if(!keep_length)
    let unit = select(normal, normal / size, size > 0.);

    let cell = p / level.view;
    let scale = scales[level.scale_offset + cell.y * level.views + cell.x];
    // Alpha as the exact byte the coverage pass counted on.
    let own = alpha[level.alpha_offset + p.y * level.size + p.x];
    return Pair(vec4f(colour, share(scaled(own, scale))), vec4f(unit * .5 + .5, depth));
}
