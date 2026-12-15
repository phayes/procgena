//! Procgena's four gradients for a 2D noise cell, with the original seed
//! mapping over the signed 32-bit range.
import nibe_gpu::hash::integer::pcg3d;
import nibe_gpu::noise::gradient::gradient_direction;

// For signed i32 cells, sign-extension into the high word of the CPU's
// i64 coordinate folds to 0 for non-negative values and 0x61c88647 otherwise.
@must_use
public fn terrain_hash(cell: vec2i, seed: u32) -> u32 {
    let high = select(vec2u(0u), vec2u(0x61c88647u), cell < vec2i(0));
    let bits = bitcast<vec2u>(cell) ^ high;
    return pcg3d(vec3u(bits, seed)).x;
}

fn corner(cell: vec2i, seed: u32) -> vec2f {
    return gradient_direction(terrain_hash(cell, seed) >> 28u);
}

/// Returns the columns for Nibe's gradient_noise_cell, gradient_noise_cell_grad
/// and gradient_noise_cell_hessian. Both cell components must be below the
/// largest i32 so the far corners fit. Apply the fold after each addition.
@must_use
public fn terrain_gradients(cell: vec2i, seed: u32) -> mat4x2f {
    return mat4x2f(
        corner(cell, seed), corner(cell + vec2i(1, 0), seed),
        corner(cell + vec2i(0, 1), seed), corner(cell + vec2i(1, 1), seed),
    );
}
