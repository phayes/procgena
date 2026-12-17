// Each byte's share of 255, worked out on the CPU, so the GPU's coverage
// arithmetic starts from the same values as the CPU reference.

import package::atlas::to_byte;

@group(0) @binding(6) var<uniform> shares: array<vec4f, 64>;

// `byte` / 255, for a byte from 0 to 255.
fn share(byte: u32) -> f32 {
    return shares[byte >> 2u][byte & 3u];
}

// Alpha byte `byte` times `scale`, as the byte a smaller level stores.
fn scaled(byte: u32, scale: f32) -> u32 {
    return to_byte(share(byte) * scale);
}
