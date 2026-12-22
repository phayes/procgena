// What placement keeps for each cell and each copy. Positions and radii are in
// 1/256 m, relative to the origin of their tile.

// A cell's candidate. The cell has none if `species` is zero.
public struct Site {
    cell: vec2i,
    at: vec2i,
    rank: u32,
    share: u32,
    species: u32,
    probe: u32,
    radius: i32,
    spacing: i32,
    scale: f32,
    extent: f32,
}

public struct Copy {
    cell: vec2i,
    species: u32,
    variant: u32,
    axis_x: vec4f,
    axis_y: vec4f,
    axis_z: vec4f,
    gradient: vec2f,
    radius: f32,
    owned: u32,
    at: vec2i,
    // Radius of its footprint, with the layer's clearance.
    clearance: i32,
    // For solid copies, the next one in the same bin, counted from 1, and
    // GIVES_WAY.
    link: u32,
}

// Set in the link of a copy that an earlier layer took the place of.
public const GIVES_WAY = 0x80000000u;

// Whether two discs overlap, `delta` apart and with radii that add up to `r`.
public fn overlaps(delta: vec2i, r: i32) -> bool {
    let v = abs(delta);
    if any(v >= vec2i(r)) { return false; }
    // Squares of up to 46340 add up within 32 bits. Only discs given by the
    // caller are ever larger.
    if r > 46340 { return length(vec2f(v)) < f32(r); }
    let u = vec2u(v);
    return u.x * u.x + u.y * u.y < u32(r) * u32(r);
}
