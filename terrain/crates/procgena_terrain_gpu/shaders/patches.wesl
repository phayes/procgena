//! Smooth random patches, one independent pattern per region. Every value is
//! as likely as any other between 0 and 1, so comparing two regions' values
//! against their shares divides the ground in those shares.
import package::procgena_gradient::terrain_hash;

// A region's pattern seen from one block of samples. Cells count patches from
// the World origin along the pattern's own axes. The fine cells roughen the
// edges of the coarse ones. Matches Patch in field/cover.rs.
public struct Patch {
    cell: vec2i,
    fraction: vec2f,
    fine_cell: vec2i,
    fine_fraction: vec2f,
    // The pattern's first axis, as long as the number of patches in a metre.
    axis: vec2f,
    seed: u32,
    // Fine cells along the side of a coarse cell.
    fineness: f32,
    region: vec2i,
}

// How far the fine pattern moves the edge of a patch, in patch widths.
const ROUGHNESS = 0.3;

fn unit(cell: vec2i, seed: u32) -> f32 {
    return (f32(terrain_hash(cell, seed) >> 9u) + 0.5) / 8388608.;
}

// Blend two independent uniform values, then undo the bunching around ½ that
// blending causes. The result is uniform again whatever t is.
fn even(a: f32, b: f32, t: f32) -> f32 {
    let x = mix(a, b, t);
    let small = min(t, 1. - t);
    if small < 1.e-4 { return x; }
    let large = 1. - small;
    if x < small { return x * x / (2. * small * large); }
    if x > large { return 1. - (1. - x) * (1. - x) / (2. * small * large); }
    return (x - 0.5 * small) / large;
}

fn pattern(origin: vec2i, uv: vec2f, seed: u32) -> f32 {
    let step = floor(uv);
    let c = origin + vec2i(step);
    let f = uv - step;
    let t = f * f * (3. - 2. * f);
    let near = even(unit(c, seed), unit(c + vec2i(1, 0), seed), t.x);
    let far = even(unit(c + vec2i(0, 1), seed), unit(c + vec2i(1, 1), seed), t.x);
    return even(near, far, t.y);
}

// The region's value at p, in metres from the block's origin.
public fn patch_value(own: Patch, p: vec2f) -> f32 {
    let along = vec2f(dot(own.axis, p), own.axis.x * p.y - own.axis.y * p.x);
    let fine = own.fine_fraction + along * own.fineness;
    let shift = vec2f(
        pattern(own.fine_cell, fine, own.seed ^ 0x5bd1e995u),
        pattern(own.fine_cell, fine, own.seed ^ 0x27d4eb2fu)) - 0.5;
    let at = own.fraction + along + ROUGHNESS * shift;
    return clamp(pattern(own.cell, at, own.seed), 1.e-6, 1. - 1.e-6);
}
