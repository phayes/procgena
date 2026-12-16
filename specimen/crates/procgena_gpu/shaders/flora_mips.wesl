// Foliage mip chain that keeps alpha-tested coverage at every distance.
//
// `filter_level` builds the raw chain from unscaled alpha. `gains` and `correct`
// then fix each atlas quadrant independently, so a dense flower head cannot hide
// a fine leaf on a neighbouring tile. Corrected alpha never feeds the next mip.
//
// Textures hold sRGB-encoded bytes. The base is square with a power-of-two size,
// and at least 8 texels wide for trees. Alpha is corrected in integers, because
// rounding ties would otherwise depend on the adapter's float division.

// Alpha byte that passes the 0.43 cutout: ceil(255 * 0.43).
const CUTOFF = 110u;

// Wanted peak in a 4x4 crown tile, leaving headroom for bilinear filtering:
// round(CUTOFF / 0.7).
const CROWN_PEAK = 157u;

// Shared by all levels of one texture.
struct Stats {
    // Base texels in each quadrant that pass the cutoff.
    covered: array<atomic<u32>, 4>,
    // Raw alpha of the 1x1 mip.
    final_alpha: u32,
}

// One per level.
struct Bins {
    // Raw alpha histograms, 256 bins for each quadrant in turn.
    histogram: array<atomic<u32>, 1024>,
    // Alpha to raise to the cutoff in each quadrant. The gain is
    // CUTOFF / threshold, kept as a ratio so that it stays exact.
    thresholds: array<u32, 4>,
}

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var dst: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(2) var<storage, read_write> stats: Stats;
@group(0) @binding(3) var<storage, read_write> bins: Bins;
// x: base size, y: 1 for a tree, z: 1 for foliage or 0 for bark, w: unused.
@group(0) @binding(4) var<uniform> cfg: vec4u;

fn load_bytes(position: vec2u) -> vec4u {
    return vec4u(round(textureLoad(src, position, 0) * 255.0));
}

fn store_bytes(position: vec2u, bytes: vec4u) {
    textureStore(dst, position, vec4f(bytes) / 255.0);
}

// Quadrants run left to right, then top to bottom.
fn quadrant_of(position: vec2u, size: u32) -> u32 {
    let far_half = vec2u(position >= vec2u(size / 2u));
    return far_half.x + 2u * far_half.y;
}

fn srgb_to_linear(bytes: vec3u) -> vec3f {
    let x = vec3f(bytes) / 255.0;
    return select(
        pow((x + 0.055) / 1.055, vec3f(2.4)),
        x / 12.92,
        x <= vec3f(0.04045),
    );
}

// Quantizes to 4096 steps first, like the upstream lookup table.
fn linear_to_srgb(color: vec3f) -> vec3u {
    let x = floor(color * 4096.0 + 0.5) / 4096.0;
    let encoded = select(
        1.055 * pow(x, vec3f(1.0 / 2.4)) - 0.055,
        12.92 * x,
        x <= vec3f(0.0031308),
    );
    return vec3u(floor(255.0 * encoded + 0.5));
}

// Counts the visible base texels in each quadrant. `src` is the base.
@compute @workgroup_size(8, 8)
fn coverage(@builtin(global_invocation_id) id: vec3u) {
    let size = textureDimensions(src);
    if any(id.xy >= size) {
        return;
    }
    if load_bytes(id.xy).a >= CUTOFF {
        atomicAdd(&stats.covered[quadrant_of(id.xy, size.x)], 1u);
    }
}

// Halves the previous raw level and records the alpha histogram of the result.
@compute @workgroup_size(8, 8)
fn filter_level(@builtin(global_invocation_id) id: vec3u) {
    let size = textureDimensions(dst);
    if any(id.xy >= size) {
        return;
    }

    let corner = id.xy * 2u;
    let a = load_bytes(corner);
    let b = load_bytes(corner + vec2u(1u, 0u));
    let c = load_bytes(corner + vec2u(0u, 1u));
    let d = load_bytes(corner + vec2u(1u, 1u));
    let weight = a.a + b.a + c.a + d.a;

    // Weight color by alpha. Fully transparent texels keep a plain average.
    var color = (a.rgb + b.rgb + c.rgb + d.rgb + 2u) >> vec3u(2u);
    if weight != 0u {
        let sum = srgb_to_linear(a.rgb) * f32(a.a)
            + srgb_to_linear(b.rgb) * f32(b.a)
            + srgb_to_linear(c.rgb) * f32(c.a)
            + srgb_to_linear(d.rgb) * f32(d.a);
        color = linear_to_srgb(sum / f32(weight));
    }
    let alpha = (weight + 2u) >> 2u;
    store_bytes(id.xy, vec4u(color, alpha));

    if size.x == 1u {
        stats.final_alpha = alpha;
    } else {
        atomicAdd(&bins.histogram[quadrant_of(id.xy, size.x) * 256u + alpha], 1u);
    }
}

// Finds the alpha threshold that restores one quadrant's base coverage.
// `src` is this level's raw mip.
@compute @workgroup_size(1)
fn gains(@builtin(global_invocation_id) id: vec3u) {
    let quadrant = id.x;
    if quadrant >= 4u {
        return;
    }

    // Base texels behind each texel of this level.
    let size = textureDimensions(src).x;
    let ratio = cfg.x / size;
    let footprint = ratio * ratio;
    let wanted = (atomicLoad(&stats.covered[quadrant]) + footprint / 2u) / footprint;

    var threshold = CUTOFF;
    // The 2x2 and 1x1 levels have too few samples to match an area.
    if size >= 4u && wanted > 0u {
        var total = 0u;
        for (var alpha = 255u; alpha > 0u; alpha--) {
            let count = atomicLoad(&bins.histogram[quadrant * 256u + alpha]);
            total += count;
            if total >= wanted {
                // Choose the closer side of a tied bin.
                let excess = total - wanted;
                let shortfall = wanted - (total - count);
                threshold = select(alpha, alpha + 1u, excess > shortfall);
                break;
            }
        }
    }
    // Never lower alpha that is already opaque enough.
    bins.thresholds[quadrant] = min(threshold, CUTOFF);
}

// round(alpha * min(2.6, CUTOFF / threshold)), limited to a byte.
fn preserve_alpha(alpha: u32, threshold: u32) -> u32 {
    if threshold >= CUTOFF {
        return alpha;
    }
    // CUTOFF / threshold > 13 / 5
    if 13u * threshold < 5u * CUTOFF {
        return min(255u, (26u * alpha + 5u) / 10u);
    }
    // Upstream's f64 product lands just below 247.5 for thresholds 48, 72 and
    // 96, and so rounds down. Every other tie rounds up.
    if 4u * alpha == 9u * threshold && threshold % 24u == 0u {
        return 247u;
    }
    return min(255u, (2u * CUTOFF * alpha + threshold) / (2u * threshold));
}

// min(CUTOFF + 12, round(5.2 * alpha)): lifts a final sample just above the
// cutoff, with a gain limit so that only tiles with real content return.
fn lift_alpha(alpha: u32) -> u32 {
    return min(CUTOFF + 12u, (52u * alpha + 5u) / 10u);
}

// Raises a 4x4 crown tile towards CROWN_PEAK by at most 1.6. `alpha` is already
// preserved, so the tile's peak is measured on preserved alpha too.
fn retain_crown_tile(position: vec2u, alpha: u32, threshold: u32) -> u32 {
    let corner = (position / 2u) * 2u;
    var peak = 0u;
    for (var i = 0u; i < 4u; i++) {
        let raw = load_bytes(corner + vec2u(i % 2u, i / 2u)).a;
        peak = max(peak, preserve_alpha(raw, threshold));
    }
    if peak == 0u || peak >= CROWN_PEAK {
        return alpha;
    }
    // CROWN_PEAK / peak > 8 / 5
    if 8u * peak < 5u * CROWN_PEAK {
        return (16u * alpha + 5u) / 10u;
    }
    return (2u * CROWN_PEAK * alpha + peak) / (2u * peak);
}

// Applies the quadrant's gain, then keeps a tree's crown visible in the last
// three levels, where rounding its area to zero could erase it.
fn correct_alpha(position: vec2u, size: u32, raw: u32) -> u32 {
    let quadrant = quadrant_of(position, size);
    let threshold = bins.thresholds[quadrant];
    var alpha = raw;
    if size >= 4u {
        alpha = preserve_alpha(raw, threshold);
    }
    if cfg.y == 0u || size > 4u || stats.final_alpha >= CUTOFF {
        return alpha;
    }

    // The single texel stands for all quadrants.
    if size == 1u {
        let covered = atomicLoad(&stats.covered[0]) + atomicLoad(&stats.covered[1])
            + atomicLoad(&stats.covered[2]) + atomicLoad(&stats.covered[3]);
        return select(alpha, lift_alpha(alpha), covered > 0u);
    }
    // Only restore tiles with visible texels in the base.
    if atomicLoad(&stats.covered[quadrant]) == 0u {
        return alpha;
    }
    if size == 2u {
        return select(alpha, lift_alpha(alpha), alpha < CUTOFF);
    }
    return retain_crown_tile(position, alpha, threshold);
}

// Writes the final mip from this level's raw mip. Bark is copied unchanged.
@compute @workgroup_size(8, 8)
fn correct(@builtin(global_invocation_id) id: vec3u) {
    let size = textureDimensions(dst);
    if any(id.xy >= size) {
        return;
    }
    var bytes = load_bytes(id.xy);
    if cfg.z != 0u {
        bytes.a = correct_alpha(id.xy, size.x, bytes.a);
    }
    store_bytes(id.xy, bytes);
}
