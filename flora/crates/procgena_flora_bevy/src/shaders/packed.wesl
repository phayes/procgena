// The split vertices that `split` writes, which the impostor's sphere is
// measured from.

// One split vertex, in the order of the crate's Bevy vertex layout:
// position and normal X, normal Y and Z and UV, tangent, then colour.
struct Packed {
    pos_nx: vec4f, nyz_uv: vec4f, tangent: vec4f, colour: vec4f,
}

// Whether the triangle that starts at vertex `first` is one to read: all
// three of its vertices lie below both the `live` vertex count and the
// `stored` length of the vertex buffer.
fn live_triangle(first: u32, live: u32, stored: u32) -> bool {
    return first + 2u < min(live, stored);
}
