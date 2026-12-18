// The layout shared by the finishing passes, and the full-screen triangle
// their fragment passes draw.

// The full-size atlas: views along each side, texels along each side of a
// view, and texels along each side of the atlas.
struct Atlas { views: u32, view: u32, size: u32 }

// One smaller level and how its coverage is kept.
struct Level {
    // Views along each side, texels along each side of one of its views,
    // and texels along each side of the level.
    views: u32, view: u32, size: u32,
    // The level's number; 1 is the first level after the full-size one.
    level: u32,
    // Where this level's and the one above's unscaled alpha start in the
    // alpha buffer, in words. The full-size level isn't in the buffer.
    alpha_offset: u32, previous_offset: u32,
    // Where this level's scales start in the scale buffer.
    scale_offset: u32,
    // 1 to scale coverage to the cut-off, 0 to average it.
    kept: u32,
    cutoff: f32,
}

// Corner `i` of one triangle that covers the whole target.
fn screen_corner(i: u32) -> vec4f {
    return vec4f(f32(i & 1u) * 4. - 1., f32(i >> 1u) * 4. - 1., 0., 1.);
}

// The two targets every fragment pass writes: colour with coverage in
// alpha, and the normal packed into 0–1 with depth in alpha.
struct Pair {
    @location(0) colour: vec4f,
    @location(1) detail: vec4f,
}

// `value`, a byte's share of 255, as the nearest byte: halves round up,
// and values outside 0–1 are clamped.
fn to_byte(value: f32) -> u32 {
    let scaled = clamp(value, 0., 1.) * 255.;
    let whole = floor(scaled);
    return u32(whole) + select(0u, 1u, scaled - whole >= .5);
}

// A texture value with 8 bits per channel, as the byte it was stored as.
fn stored_byte(value: f32) -> u32 {
    return u32(value * 255. + .5);
}
