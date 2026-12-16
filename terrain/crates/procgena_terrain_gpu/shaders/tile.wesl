// Compact, row-major samples. Only the exact predicates use centimetres.
public struct Sample { point: vec3i, height: f32 }
public struct Tile {
    stride: u32, origin: u32, step: u32, revision: u32,
    edges: vec4u,
    slot: u32,
}
// Perimeter vertices precede the 3 × 3 interior anchors in the seed.
public const INNER_ANCHORS = 9u;
public const PROBES = 4225u;
public struct State {
    status: u32, tolerance: u32, capacity: u32, passes: u32,
}
public const RUN = 0u;
public const MEASURE = 1u;
public const DONE = 2u;
public const FULL = 3u;
public const BAD_INPUT = 4u;
public const BAD_FLIP = 5u;
public const BAD_CACHE = 6u;
public const BAD_CONTRACT = 7u;
public const BAD_AUDIT = 8u;
public const BAD_TOPOLOGY = 9u;

public fn offset(p: vec2i) -> u32 {
    return u32(p.y * 65 + p.x);
}

public fn finite_height(h: f32) -> bool {
    // Reserve headroom for conversion to signed centimetres.
    return (bitcast<u32>(h) & 0x7fffffffu) <= bitcast<u32>(20000000.);
}

public fn centimetres(h: f32) -> i32 {
    return i32(round(select(0., h, finite_height(h))*100.));
}

public fn tolerance(step: u32) -> u32 { return 50u*step-1u; }
