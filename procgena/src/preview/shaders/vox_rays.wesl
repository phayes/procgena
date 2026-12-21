import constants::{SIDE, STRATA};

// Orthographic ray columns. Reserve the last three words for allocation
// counters, one per mip. Zero is a miss regardless of albedo.
@group(0) @binding(10) var<storage, read_write> rays: array<atomic<u32>>;
const WIDTH = SIDE * STRATA;
const RAY_WORDS = 3u * WIDTH * WIDTH * SIDE;
fn ray(axis: u32, xy: vec2u, layer: u32) -> u32 {
    return xy.x + WIDTH * (xy.y + WIDTH * (layer + SIDE * axis));
}
fn backwards(xy: vec2u) -> bool { return ((xy.x ^ xy.y) & 1u) != 0u; }
