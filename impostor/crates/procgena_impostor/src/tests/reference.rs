//! Today's CPU filling and smaller levels from `procgena_impostor_bevy`
//! (`dilate.rs` and `mips.rs`), copied as the reference the GPU finishing
//! is compared with. The only changes: the smallest view and the cut-off
//! are parameters rather than constants, `dilate` also returns each texel's
//! distance to its source, and the unit tests are left out.

use std::collections::VecDeque;

/// Whether an albedo texel with alpha `alpha` survives a cut-out at
/// `cutoff`.
pub fn covers(alpha: u8, cutoff: f32) -> bool {
    f32::from(alpha) / 255.0 >= cutoff
}

/// Fills every uncovered texel of every view from the nearest covered texel
/// of the same view, as `procgena_impostor_bevy`'s `dilate`. Returns, per texel,
/// the Chebyshev distance to the texel it was filled from (0 for covered
/// texels), or `None` where nothing in the view is covered.
pub fn dilate(
    albedo: &mut [u8],
    normal: &mut [u8],
    size: u32,
    frames: u32,
    cutoff: f32,
) -> Vec<Option<u32>> {
    let mut distances = vec![None; (size * size) as usize];
    if frames == 0 || !size.is_multiple_of(frames) {
        return distances;
    }
    let view = size / frames;
    for cell_y in 0..frames {
        for cell_x in 0..frames {
            dilate_view(
                albedo,
                normal,
                &mut distances,
                size,
                view,
                cell_x * view,
                cell_y * view,
                cutoff,
            );
        }
    }
    distances
}

#[allow(clippy::too_many_arguments)]
fn dilate_view(
    albedo: &mut [u8],
    normal: &mut [u8],
    distances: &mut [Option<u32>],
    size: u32,
    view: u32,
    left: u32,
    top: u32,
    cutoff: f32,
) {
    let index = |x: u32, y: u32| ((top + y) * size + left + x) as usize * 4;

    let mut filled = vec![false; (view * view) as usize];
    let mut queue = VecDeque::new();
    for y in 0..view {
        for x in 0..view {
            if covers(albedo[index(x, y) + 3], cutoff) {
                filled[(y * view + x) as usize] = true;
                distances[index(x, y) / 4] = Some(0);
                queue.push_back((x, y));
            }
        }
    }

    while let Some((x, y)) = queue.pop_front() {
        let from = index(x, y);
        for (dx, dy) in [
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ] {
            let (Some(nx), Some(ny)) = (x.checked_add_signed(dx), y.checked_add_signed(dy)) else {
                continue;
            };
            if nx >= view || ny >= view || filled[(ny * view + nx) as usize] {
                continue;
            }
            filled[(ny * view + nx) as usize] = true;
            let to = index(nx, ny);
            albedo.copy_within(from..from + 3, to);
            normal.copy_within(from..from + 4, to);
            distances[to / 4] = distances[from / 4].map(|d| d + 1);
            queue.push_back((nx, ny));
        }
    }
}

/// The colour and normal atlases of one impostor at every mip level, the
/// full-size level first.
pub struct MipChains {
    pub albedo: Vec<Vec<u8>>,
    pub normal: Vec<Vec<u8>>,
}

/// Builds the mip levels as `procgena_impostor_bevy`'s `mip_chains`, stopping
/// before a view would be smaller than `min_view` and keeping each view's
/// share of texels at or above `cutoff`.
pub fn mip_chains(
    albedo: &[u8],
    normal: &[u8],
    size: u32,
    frames: u32,
    min_view: u32,
    cutoff: f32,
) -> MipChains {
    let mut chains = MipChains {
        albedo: vec![albedo.to_vec()],
        normal: vec![normal.to_vec()],
    };
    if frames == 0 || !size.is_multiple_of(frames) {
        return chains;
    }

    let view = size / frames;
    let coverage: Vec<f32> = (0..frames * frames)
        .map(|cell| {
            view_coverage(
                albedo,
                size,
                view,
                cell % frames,
                cell / frames,
                1.0,
                cutoff,
            )
        })
        .collect();

    let mut level_size = size;
    let mut level_view = view;
    let mut unscaled = albedo.to_vec();
    while level_view.is_multiple_of(2) && level_view / 2 >= min_view {
        let (albedo, normal) = halve(
            &unscaled,
            chains.normal.last().expect("level 0 is always present"),
            level_size,
            false,
        );
        level_size /= 2;
        level_view /= 2;
        unscaled = albedo.clone();
        let mut albedo = albedo;
        for (cell, &target) in coverage.iter().enumerate() {
            let (x, y) = (cell as u32 % frames, cell as u32 / frames);
            keep_coverage(&mut albedo, level_size, level_view, x, y, target, cutoff);
        }
        chains.albedo.push(albedo);
        chains.normal.push(normal);
    }
    chains
}

/// Halves a `size × size` colour and normal atlas pair, averaging each
/// 2 × 2 block, as `procgena_impostor_bevy`'s `halve`. With `keep_length`, the
/// averaged normal keeps its length rather than being made unit length,
/// which the original couldn't do.
pub fn halve(albedo: &[u8], normal: &[u8], size: u32, keep_length: bool) -> (Vec<u8>, Vec<u8>) {
    let half = size / 2;
    let mut small_albedo = Vec::with_capacity((half * half * 4) as usize);
    let mut small_normal = Vec::with_capacity((half * half * 4) as usize);
    for y in 0..half {
        for x in 0..half {
            let texels = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .map(|(dx, dy)| (((y * 2 + dy) * size + x * 2 + dx) * 4) as usize);

            let weights = texels.map(|t| f32::from(albedo[t + 3]) / 255.0);
            let total: f32 = weights.iter().sum();
            let weight = |i: usize| {
                if total > 0.0 {
                    weights[i] / total
                } else {
                    0.25
                }
            };
            for channel in 0..3 {
                let linear: f32 = (0..4)
                    .map(|i| srgb_to_linear(albedo[texels[i] + channel]) * weight(i))
                    .sum();
                small_albedo.push(linear_to_srgb(linear));
            }
            small_albedo.push(to_byte(total / 4.0));

            let mut sum = [0.0f32; 3];
            for (i, &t) in texels.iter().enumerate() {
                for (axis, value) in sum.iter_mut().enumerate() {
                    *value += (f32::from(normal[t + axis]) / 255.0 * 2.0 - 1.0) * weight(i);
                }
            }
            let length = sum.iter().map(|v| v * v).sum::<f32>().sqrt();
            for value in sum {
                let unit = if length > 0.0 && !keep_length {
                    value / length
                } else {
                    value
                };
                small_normal.push(to_byte(unit * 0.5 + 0.5));
            }
            let depth: f32 = (0..4)
                .map(|i| f32::from(normal[texels[i] + 3]) * weight(i))
                .sum();
            small_normal.push(depth.round().clamp(0.0, 255.0) as u8);
        }
    }
    (small_albedo, small_normal)
}

/// The share of one view's texels whose alpha, multiplied by `scale`, is
/// at least `cutoff`. `x` and `y` pick the view; `view` is its size.
pub fn view_coverage(
    albedo: &[u8],
    size: u32,
    view: u32,
    x: u32,
    y: u32,
    scale: f32,
    cutoff: f32,
) -> f32 {
    let mut covered = 0u32;
    for row in y * view..(y + 1) * view {
        for column in x * view..(x + 1) * view {
            let alpha = f32::from(albedo[((row * size + column) * 4 + 3) as usize]) / 255.0;
            if alpha * scale >= cutoff {
                covered += 1;
            }
        }
    }
    covered as f32 / (view * view) as f32
}

fn keep_coverage(
    albedo: &mut [u8],
    size: u32,
    view: u32,
    x: u32,
    y: u32,
    target: f32,
    cutoff: f32,
) {
    if target <= 0.0 {
        return;
    }

    let (mut low, mut high) = (0.0f32, 256.0f32);
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        if view_coverage(albedo, size, view, x, y, middle, cutoff) < target {
            low = middle;
        } else {
            high = middle;
        }
    }
    let below = view_coverage(albedo, size, view, x, y, low, cutoff);
    let above = view_coverage(albedo, size, view, x, y, high, cutoff);
    let scale = if target - below < above - target {
        low
    } else {
        high
    };
    for row in y * view..(y + 1) * view {
        for column in x * view..(x + 1) * view {
            let index = ((row * size + column) * 4 + 3) as usize;
            albedo[index] = to_byte(f32::from(albedo[index]) / 255.0 * scale);
        }
    }
}

pub fn srgb_to_linear(value: u8) -> f32 {
    let v = f32::from(value) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

pub fn linear_to_srgb(value: f32) -> u8 {
    let v = if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    };
    to_byte(v)
}

/// A 0–1 value as a byte, clamped.
pub fn to_byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}
