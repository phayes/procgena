//! Per-vertex wind weights for foliage.
//!
//! Each vertex stores four normalized bytes: bend weight, phase, flexibility
//! and size.

use glam::Vec3;

use crate::flora_reference::{Plan, Recipe};

/// Vertices across one row of a standard leaf blade.
const BLADE_WIDTH: usize = 3;

/// Fills `plan.foliage.wind` with one entry per foliage vertex, replacing any
/// earlier contents.
///
/// Attached blades bend from their own base and crossed cards bend as a whole.
/// Any other foliage stays still.
pub(crate) fn leaf_wind(plan: &mut Plan, p: &Recipe) {
    let count = plan.foliage.count();
    let foliage = &mut plan.foliage;
    foliage.wind.clear();
    foliage.wind.resize(count, [0; 4]);
    if count == 0 {
        return;
    }

    let uniform_blades = plan.leaves > 0 && count.is_multiple_of(plan.leaves);
    if !plan.blades.is_empty() && uniform_blades {
        let stride = count / plan.leaves;
        let blades = foliage.pos.chunks_exact(stride);
        let winds = foliage.wind.chunks_exact_mut(stride);
        for (id, (points, wind)) in (0_u32..).zip(blades.zip(winds)) {
            fill_blade(points, wind, id, p.seed);
        }
    } else if !p.planes.is_empty() {
        // Crossed cards bend together, including vertices on intersecting planes.
        for (pos, wind) in foliage.pos.iter().zip(&mut foliage.wind) {
            *wind = card_wind(pos[1], p.height);
        }
    }
}

/// Weights one blade from its fixed first row to its free last row. The phase
/// and flexibility come from a hash of the blade's `id` and the plant's seed.
fn fill_blade(points: &[[f32; 3]], wind: &mut [[u8; 4]], id: u32, seed: u32) {
    let rows = points.len() / BLADE_WIDTH;
    debug_assert!(
        rows > 1 && points.len().is_multiple_of(BLADE_WIDTH),
        "a blade needs at least two rows of {BLADE_WIDTH} vertices"
    );

    // Measure along the midrib.
    let root = BLADE_WIDTH / 2;
    let tip = root + (rows - 1) * BLADE_WIDTH;
    let midrib = |i: usize| Vec3::from(points[i]).as_dvec3();
    let span = midrib(root).distance(midrib(tip)).max(0.0001);

    let hash = (id + 1).wrapping_mul(0x9e37_79b1) ^ seed.wrapping_mul(0x27d4_eb2d);
    let phase = (hash >> 24) as u8;
    let flex = ((hash >> 12) & 255) as u8;
    let size = unorm(span);
    for (row, vertices) in wind.as_chunks_mut::<BLADE_WIDTH>().0.iter_mut().enumerate() {
        let weight = unorm(row as f64 / (rows - 1) as f64);
        vertices.fill([weight, phase, flex, size]);
    }
}

/// Wind for a crossed-card vertex at height `y` on a plant of `height`.
fn card_wind(y: f32, height: f64) -> [u8; 4] {
    [
        unorm(f64::from(y) / height),
        unorm(0.4),
        unorm(0.62),
        unorm(height),
    ]
}

/// Packs a value into a normalized byte, clamping it to 0–1.
fn unorm(value: f64) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A straight blade of three-vertex rows, `length` metres long.
    fn blade(rows: usize, length: f32) -> Vec<[f32; 3]> {
        (0..rows)
            .flat_map(|row| {
                let y = length * row as f32 / (rows - 1) as f32;
                [[-0.1, y, 0.0], [0.0, y, 0.0], [0.1, y, 0.0]]
            })
            .collect()
    }

    fn blade_wind(rows: usize, length: f32, id: u32, seed: u32) -> Vec<[u8; 4]> {
        let points = blade(rows, length);
        let mut wind = vec![[0; 4]; points.len()];
        fill_blade(&points, &mut wind, id, seed);
        wind
    }

    #[test]
    fn blades_are_fixed_at_the_base_and_free_at_the_tip() {
        let wind = blade_wind(2, 0.5, 0, 0);
        assert_eq!(wind[..3], [[0, 158, 119, 128]; 3]);
        assert_eq!(wind[3..], [[255, 158, 119, 128]; 3]);
    }

    #[test]
    fn weight_rises_evenly_along_the_rows() {
        let weights: Vec<u8> = blade_wind(3, 0.5, 0, 0).iter().map(|w| w[0]).collect();
        assert_eq!(weights, [0, 0, 0, 128, 128, 128, 255, 255, 255]);
    }

    #[test]
    fn phase_and_flexibility_depend_on_blade_and_seed() {
        let wind = blade_wind(2, 0.5, 1, 1);
        assert_eq!(wind[0], [0, 27, 161, 128]);
    }

    #[test]
    fn long_blades_clamp_their_size() {
        assert_eq!(blade_wind(2, 3.0, 0, 0)[0][3], 255);
    }

    #[test]
    fn cards_bend_by_height() {
        assert_eq!(card_wind(1.0, 2.0), [128, 102, 158, 255]);
        assert_eq!(card_wind(-1.0, 2.0)[0], 0);
        assert_eq!(card_wind(3.0, 2.0)[0], 255);
        assert_eq!(card_wind(0.0, 0.5)[3], 128);
    }
}
