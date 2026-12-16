//! Mip levels for alpha-tested foliage atlases.
//!
//! Alpha-tested foliage must survive the same 0.43 cutoff at each distance.
//! Each level is filtered from unscaled alpha, then each atlas quadrant is
//! corrected independently, so a dense flower head cannot hide a fine leaf on
//! a neighbouring tile.
//!
//! Ported from `src/foliage-mips.js` in ProcThreeTree.

use std::sync::LazyLock;

/// Lowest alpha that passes the shader's cutout test: `ceil(255 * 0.43)`.
const CUTOFF: u8 = 110;

/// Linear light for each sRGB byte.
pub(crate) static LINEAR: LazyLock<[f32; 256]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let x = i as f64 / 255.0;
        let linear = if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        };
        linear as f32
    })
});

/// sRGB byte for linear light in steps of 1/4096.
pub(crate) static SRGB: LazyLock<[u8; 4097]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let x = i as f64 / 4096.0;
        let srgb = if x <= 0.0031308 {
            12.92 * x
        } else {
            1.055 * x.powf(1.0 / 2.4) - 0.055
        };
        (255.0 * srgb).round() as u8
    })
});

/// Builds the RGBA8 mip levels below `data`, from `size / 2` down to 1x1.
///
/// `data` is a square sRGB image of `size` by `size` texels holding a 2x2 atlas.
/// Each quadrant keeps its share of texels above the cutoff as closely as a
/// bounded gain allows. With `tree`, the last three levels are also lifted so
/// that a sparse crown does not vanish in the distance.
///
/// # Panics
///
/// Panics if `size` is not a power of two in `8..=4096`, or if `data` does not
/// hold exactly `size * size` RGBA8 texels.
pub fn foliage_mips(data: &[u8], size: u32, tree: bool) -> Vec<Vec<u8>> {
    assert!(
        size.is_power_of_two() && (8..=4096).contains(&size),
        "size must be a power of two in 8..=4096, got {size}"
    );
    let size = size as usize;
    assert_eq!(
        data.len(),
        size * size * 4,
        "data must be size x size RGBA8"
    );

    // Visible texels in each quadrant of the input.
    let half = size / 2;
    let mut coverage = [0_u32; 4];
    for (i, texel) in data.as_chunks::<4>().0.iter().enumerate() {
        if texel[3] >= CUTOFF {
            let (x, y) = (i % size, i / size);
            coverage[usize::from(x >= half) + 2 * usize::from(y >= half)] += 1;
        }
    }

    let mut mips: Vec<Vec<u8>> = Vec::new();
    let mut n = half;
    while n >= 1 {
        // Filter before correcting the source level, so gains never compound.
        let next = filter(mips.last().map_or(data, Vec::as_slice), n);
        if n >= 2
            && let Some(source) = mips.last_mut()
        {
            for (tile, &count) in coverage.iter().enumerate() {
                let share = 4.0 * f64::from(count) / (size * size) as f64;
                preserve(source, n * 2, tile, share);
            }
        }
        mips.push(next);
        n /= 2;
    }

    // Only restore tiles with visible texels after the shader has run.
    if tree && coverage.iter().any(|&count| count > 0) {
        retain_crown(&mut mips, &coverage);
    }
    mips
}

/// Halves `src` to `n` by `n` texels, weighting linear colour by alpha.
///
/// Blocks that are fully transparent average their sRGB bytes directly.
fn filter(src: &[u8], n: usize) -> Vec<u8> {
    let (linear, srgb) = (&*LINEAR, &*SRGB);
    let stride = 8 * n;
    let mut out = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let top = y * stride * 2 + x * 8;
            let bottom = top + stride;
            let texels = [top, top + 4, bottom, bottom + 4];
            let alphas = texels.map(|texel| u32::from(src[texel + 3]));
            let weight: u32 = alphas.iter().sum();
            for channel in 0..3 {
                let samples = texels.map(|texel| src[texel + channel]);
                out.push(if weight == 0 {
                    let sum: u32 = samples.into_iter().map(u32::from).sum();
                    ((sum + 2) >> 2) as u8
                } else {
                    let sum: f64 = samples
                        .into_iter()
                        .zip(alphas)
                        .map(|(s, alpha)| f64::from(linear[usize::from(s)]) * f64::from(alpha))
                        .sum();
                    srgb[(sum * 4096.0 / f64::from(weight)).round() as usize]
                });
            }
            out.push(((weight + 2) >> 2) as u8);
        }
    }
    out
}

/// Scales the alpha of one quadrant of an `n` by `n` level so that about
/// `coverage` (0 to 1) of its texels pass the cutoff.
fn preserve(data: &mut [u8], n: usize, tile: usize, coverage: f64) {
    let side = n / 2;
    let first_row = tile / 2 * side;
    let left = tile % 2 * side * 4;
    let columns = left..left + side * 4;

    let mut histogram = [0_u32; 256];
    for row in data.chunks_exact(n * 4).skip(first_row).take(side) {
        for texel in row[columns.clone()].as_chunks::<4>().0 {
            histogram[usize::from(texel[3])] += 1;
        }
    }

    let target = (coverage * (side * side) as f64).round() as u32;
    if target == 0 {
        return;
    }
    let cutoff = usize::from(CUTOFF);
    let mut threshold = cutoff;
    let mut total = 0;
    for alpha in (1..=255).rev() {
        let below_target = total;
        total += histogram[alpha];
        if total >= target {
            // Choose the closer side of a tied bin.
            threshold = if total - target > target - below_target {
                alpha + 1
            } else {
                alpha
            };
            break;
        }
    }
    // Leave already-opaque texels alone.
    if threshold >= cutoff {
        return;
    }

    // Bound amplification on the last few levels.
    let scale = (cutoff as f64 / threshold as f64).min(2.6);
    for row in data.chunks_exact_mut(n * 4).skip(first_row).take(side) {
        for texel in row[columns.clone()].as_chunks_mut::<4>().0 {
            texel[3] = (f64::from(texel[3]) * scale).round().min(255.0) as u8;
        }
    }
}

/// Lifts the 4x4, 2x2 and 1x1 levels of a tree whose crown would vanish.
///
/// Once a quadrant has only one sample, rounding its target area to zero can
/// erase the whole crown. Leave headroom for bilinear filtering at 4x4, then
/// lift the final samples towards a value just above the cutoff.
fn retain_crown(mips: &mut [Vec<u8>], coverage: &[u32; 4]) {
    // Inputs of at least 8x8 always have these three levels.
    let [.., four, two, one] = mips else {
        return;
    };
    if one[3] >= CUTOFF {
        return;
    }
    let target_peak = (f64::from(CUTOFF) / 0.7).round();
    // Each tile is down to one sample at 2x2. Use the same gain limit as 1x1
    // so sparse blades survive the transition.
    let lift = |alpha: u8| (5.2 * f64::from(alpha)).round().min(f64::from(CUTOFF + 12)) as u8;
    // Alpha byte of each quadrant's first texel at 4x4.
    for (tile, start) in [3_usize, 11, 35, 43].into_iter().enumerate() {
        if coverage[tile] == 0 {
            continue;
        }
        let alpha = &mut two[tile * 4 + 3];
        if *alpha < CUTOFF {
            *alpha = lift(*alpha);
        }
        let samples = [start, start + 4, start + 16, start + 20];
        let peak = f64::from(samples.iter().fold(0, |peak, &i| four[i].max(peak)));
        if peak == 0.0 || peak >= target_peak {
            continue;
        }
        let gain = (target_peak / peak).min(1.6);
        for i in samples {
            four[i] = (f64::from(four[i]) * gain).round() as u8;
        }
    }
    one[3] = lift(one[3]);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A transparent black 8x8 image with opaque white texels at `(x, y)`.
    fn image(opaque: &[(usize, usize)]) -> Vec<u8> {
        let mut data = vec![0; 8 * 8 * 4];
        for &(x, y) in opaque {
            let i = (y * 8 + x) * 4;
            data[i..i + 4].fill(255);
        }
        data
    }

    fn alphas(level: &[u8]) -> Vec<u8> {
        level.iter().skip(3).step_by(4).copied().collect()
    }

    /// Runs `preserve` on the top right quadrant of a 4x4 level whose other
    /// texels have alpha 40, and checks that those stay as they were.
    fn preserve_top_right(quadrant: [u8; 4], coverage: f64) -> [u8; 4] {
        const TOP_RIGHT: [usize; 4] = [2, 3, 6, 7];
        let mut data = vec![40; 4 * 4 * 4];
        for (texel, alpha) in TOP_RIGHT.into_iter().zip(quadrant) {
            data[texel * 4 + 3] = alpha;
        }
        preserve(&mut data, 4, 1, coverage);
        let result = alphas(&data);
        for (texel, &alpha) in result.iter().enumerate() {
            assert!(TOP_RIGHT.contains(&texel) || alpha == 40);
        }
        TOP_RIGHT.map(|texel| result[texel])
    }

    #[test]
    fn filter_weights_linear_colour_by_alpha() {
        // Half white, half black: linear 0.5 is sRGB 187.5, rounded up.
        let half = [
            [255, 255, 255, 255],
            [0, 0, 0, 255],
            [0, 0, 0, 255],
            [255, 255, 255, 255],
        ];
        assert_eq!(filter(half.as_flattened(), 1), [188, 188, 188, 255]);

        // White holds 64 of 256 alpha: linear 0.25 is sRGB 136.96.
        let quarter = [[255, 255, 255, 64], [0, 0, 0, 192], [0; 4], [0; 4]];
        assert_eq!(filter(quarter.as_flattened(), 1), [137, 137, 137, 64]);
    }

    #[test]
    fn filter_averages_bytes_of_transparent_blocks() {
        // (10 + 2) / 4 = 3, (1 + 2) / 4 = 0 and (2 + 2) / 4 = 1.
        let block = [[1, 0, 0, 0], [2, 0, 0, 0], [3, 0, 0, 0], [4, 1, 2, 0]];
        assert_eq!(filter(block.as_flattened(), 1), [3, 0, 1, 0]);
    }

    #[test]
    fn preserve_scales_one_quadrant_to_its_coverage() {
        // Two texels should pass, so 60 becomes the cutoff: scale 110 / 60.
        assert_eq!(
            preserve_top_right([40, 50, 60, 100], 0.5),
            [73, 92, 110, 183]
        );
    }

    #[test]
    fn preserve_takes_the_closer_side_of_a_tied_bin() {
        // Keeping three texels misses a target of one by two; keeping none
        // misses it by one. The threshold is 101, so the scale is 110 / 101.
        assert_eq!(
            preserve_top_right([100, 100, 100, 50], 0.25),
            [109, 109, 109, 54]
        );
    }

    #[test]
    fn preserve_bounds_its_gain() {
        // 110 / 10 is capped at 2.6.
        assert_eq!(preserve_top_right([10; 4], 1.0), [26; 4]);
    }

    #[test]
    fn preserve_leaves_unreachable_and_empty_targets_alone() {
        assert_eq!(preserve_top_right([20, 0, 0, 0], 1.0), [20, 0, 0, 0]);
        assert_eq!(preserve_top_right([20; 4], 0.0), [20; 4]);
    }

    #[test]
    fn levels_are_filtered_from_unscaled_alpha() {
        // At 4x4 both samples are 64 and the target is round(0.5) = 1 texel.
        // Both sides of the bin miss by one, so both samples scale to 110.
        // The 2x2 level still sees 64 + 64: (128 + 2) / 4 = 32.
        let mips = foliage_mips(&image(&[(0, 0), (2, 0)]), 8, false);
        assert_eq!(mips.len(), 3);
        let mut four = [0; 16];
        four[..2].fill(110);
        assert_eq!(alphas(&mips[0]), four);
        assert_eq!(alphas(&mips[1]), [32, 0, 0, 0]);
        assert_eq!(alphas(&mips[2]), [8]);
    }

    #[test]
    fn tree_lifts_a_sparse_crown_in_its_own_quadrant() {
        let corners = [((0, 0), 0), ((7, 0), 3), ((0, 7), 12), ((7, 7), 15)];
        for (tile, (corner, texel)) in corners.into_iter().enumerate() {
            let data = image(&[corner]);
            // Plain alpha is 64, 16 and 4. A tree scales it by 1.6, 5.2 and 5.2.
            for (tree, [a, b, c]) in [(false, [64, 16, 4]), (true, [102, 83, 21])] {
                let mips = foliage_mips(&data, 8, tree);
                let mut four = [0; 16];
                four[texel] = a;
                let mut two = [0; 4];
                two[tile] = b;
                assert_eq!(alphas(&mips[0]), four);
                assert_eq!(alphas(&mips[1]), two);
                assert_eq!(alphas(&mips[2]), [c]);
            }
        }
    }

    #[test]
    fn opaque_and_empty_images_are_unchanged() {
        for value in [0, 255] {
            let mips = foliage_mips(&[value; 8 * 8 * 4], 8, true);
            assert_eq!(mips, [vec![value; 64], vec![value; 16], vec![value; 4]]);
        }
    }
}
