// Writes the full-size level: every covered texel resolved as drawn, and
// every empty texel of a view with anything in it given the colour, normal
// and depth of the nearest covered texel of that view, with alpha 0.
// Views with nothing in them are written as drawn.

import package::atlas::{Atlas, Pair, screen_corner};
import package::drawn::resolved;
import constants::NONE;

@group(0) @binding(0) var<uniform> atlas: Atlas;
// As the search pass leaves them.
@group(0) @binding(4) var<storage, read> sources: array<u32>;

@vertex fn screen(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return screen_corner(i);
}

@fragment fn fill(@builtin(position) position: vec4f) -> Pair {
    let p = vec2u(position.xy);
    let source = sources[p.y * atlas.size + p.x];
    if source == NONE {
        let own = resolved(vec2i(p));
        return Pair(own.colour, own.detail);
    }
    let origin = p / atlas.view * atlas.view + vec2u(source & 0xffffu, source >> 16u);
    let texel = resolved(vec2i(origin));
    if all(origin == p) {
        return Pair(texel.colour, texel.detail);
    }
    return Pair(vec4f(texel.colour.rgb, 0.), texel.detail);
}
