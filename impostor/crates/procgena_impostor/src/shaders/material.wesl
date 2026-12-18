// Writes the material texture, whose level `m` lines up with the colour's
// level `m + 1`. Each texel averages the 2 × 2 block of the level above it
// weighted by the colour's unscaled alpha there, exactly as `reduce.wesl`
// weights colour, so material and colour change at the same places.
//
// `first_material` writes level 0 from the drawn full-size material, each
// full-size texel taking its values from the same texel as its colour did
// when filled. `smaller_material` writes each later level from the one
// above. Both run with the `Level` of the colour level they line up with.

import package::atlas::{Atlas, Level, screen_corner, stored_byte};
import package::drawn::resolved_material;
import package::shares::share;
import constants::NONE;

@group(0) @binding(0) var<uniform> level: Level;
// The colour level above, whose alpha weighs the block at level 1. Later
// levels read their unscaled alpha from `alpha` instead. Binding 1 is the
// drawn colour, which resolving 4 samples reads.
@group(0) @binding(10) var previous: texture_2d<f32>;
// As the coverage pass leaves them.
@group(0) @binding(3) var<storage, read> alpha: array<u32>;
// As the search pass leaves them.
@group(0) @binding(4) var<storage, read> sources: array<u32>;
// The full-size layout, for `first_material`.
@group(0) @binding(8) var<uniform> atlas: Atlas;
// The material level above, for `smaller_material`.
@group(0) @binding(9) var previous_material: texture_2d<f32>;

@vertex fn screen(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return screen_corner(i);
}

// The unscaled alpha byte of texel `p` of the colour level above.
fn previous_alpha(p: vec2u) -> u32 {
    if level.level == 1u {
        return stored_byte(textureLoad(previous, vec2i(p), 0).a);
    }
    return alpha[level.previous_offset + p.y * level.size * 2u + p.x];
}

// The weights of the 2 × 2 block above texel `p`, summed and divided as
// `reduce.wesl` does. Where nothing is covered, every texel weighs the same.
fn block_weights(p: vec2u) -> array<f32, 4> {
    var weights: array<f32, 4>;
    var total = 0.;
    for (var corner = 0u; corner < 4u; corner++) {
        weights[corner] = share(previous_alpha(p * 2u + vec2u(corner & 1u, corner >> 1u)));
        total += weights[corner];
    }
    for (var corner = 0u; corner < 4u; corner++) {
        weights[corner] = select(.25, weights[corner] / total, total > 0.);
    }
    return weights;
}

// The drawn material of full-size texel `q`, from the texel its colour was
// filled from.
fn filled_material(q: vec2u) -> vec4f {
    let source = sources[q.y * atlas.size + q.x];
    if source == NONE {
        return resolved_material(vec2i(q));
    }
    let origin = q / atlas.view * atlas.view + vec2u(source & 0xffffu, source >> 16u);
    return resolved_material(vec2i(origin));
}

@fragment fn first_material(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let p = vec2u(position.xy);
    let weights = block_weights(p);
    var material = vec4f(0.);
    for (var corner = 0u; corner < 4u; corner++) {
        material += filled_material(p * 2u + vec2u(corner & 1u, corner >> 1u)) * weights[corner];
    }
    return material;
}

@fragment fn smaller_material(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let p = vec2u(position.xy);
    let weights = block_weights(p);
    var material = vec4f(0.);
    for (var corner = 0u; corner < 4u; corner++) {
        let q = vec2i(p * 2u + vec2u(corner & 1u, corner >> 1u));
        material += textureLoad(previous_material, q, 0) * weights[corner];
    }
    return material;
}
