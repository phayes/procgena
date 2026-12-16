//! Canopy ambient occlusion, baked into the vertex tints.

use crate::flora_reference::Plan;

/// Cells along each axis of the density field.
const N: usize = 48;
/// Cells in one horizontal layer of the field.
const LAYER: usize = N * N;
/// Width of the field, in plant heights.
const EXTENT: f64 = 1.7;

/// Integrates canopy density in a coarse voxel field, then shades every wood
/// and foliage vertex by the density above it.
///
/// `h` is the plant height and `blade_stride` the number of vertices in each
/// leaf blade, which must not be zero. Call this once all geometry is in
/// place, but before tinting heartwood, so that the canopy does not darken
/// broken wood. `native` softens the shading for plants with their own leaf
/// model.
pub(super) fn shade(plan: &mut Plan, h: f64, blade_stride: usize, leaf_scale: f64, native: bool) {
    // Accumulate in `f64` and store `f32`, like the original typed array.
    let mut density = vec![0.0_f32; N * LAYER];

    // Each blade adds its area at its first vertex.
    let blade_density = leaf_scale.powi(2) * 0.48;
    for &pos in plan.foliage.pos.iter().step_by(blade_stride) {
        let cell = &mut density[voxel(pos, h)];
        *cell = (f64::from(*cell) + blade_density) as f32;
    }

    // Carry density downwards, spreading part of it to the four neighbours.
    for y in (0..N - 1).rev() {
        for z in 1..N - 1 {
            for x in 1..N - 1 {
                let i = x + z * N + y * LAYER;
                let above = i + LAYER;
                let at = |j: usize| f64::from(density[j]);
                let sides = at(above - 1) + at(above + 1) + at(above - N) + at(above + N);
                let total = at(i) + 0.86 * (at(above) * 0.4 + 0.15 * sides);
                density[i] = total as f32;
            }
        }
    }

    for surface in [&mut plan.wood, &mut plan.foliage] {
        for (&pos, tint) in surface.pos.iter().zip(&mut surface.tint) {
            let ao = 0.18 + 0.82 * (-f64::from(density[voxel(pos, h)]) * 1.28).exp();
            let light = if native { 0.48 + 0.52 * ao } else { ao };
            for channel in tint {
                *channel = (f64::from(*channel) * light) as f32;
            }
        }
    }
}

/// Index of the voxel holding `pos`. Positions outside the field use its
/// nearest edge cell.
fn voxel([x, y, z]: [f32; 3], h: f64) -> usize {
    // The float-to-integer cast floors, and clamps negative values to zero.
    let cell =
        |v: f32, shift: f64| (((f64::from(v) / h + shift) * N as f64 / EXTENT) as usize).min(N - 1);
    cell(x, 0.85) + N * cell(z, 0.85) + LAYER * cell(y, 0.08)
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::*;

    const HEIGHT: f64 = 10.0;
    const BLADE_STRIDE: usize = 6;

    /// One wood vertex, one voxel layer below a single blade.
    fn shaded_twig() -> Plan {
        let mut plan = Plan::default();
        plan.wood
            .vertex(DVec3::new(0.0, 4.7, 0.0), DVec3::Y, 0.0, 0.0, DVec3::ONE);
        for _ in 0..BLADE_STRIDE {
            plan.foliage
                .vertex(DVec3::new(0.0, 5.0, 0.0), DVec3::Y, 0.0, 0.0, DVec3::ONE);
        }
        plan
    }

    fn assert_tint(tint: [f32; 3], expected: f64) {
        for channel in tint {
            assert!(
                (f64::from(channel) - expected).abs() < 1e-6,
                "{channel} is not {expected}"
            );
        }
    }

    #[test]
    fn bare_wood_keeps_its_tint() {
        for native in [false, true] {
            let mut plan = Plan::default();
            plan.wood
                .vertex(DVec3::ZERO, DVec3::Y, 0.0, 0.0, DVec3::splat(0.5));
            shade(&mut plan, HEIGHT, BLADE_STRIDE, 1.0, native);
            assert_tint(plan.wood.tint[0], 0.5);
        }
    }

    #[test]
    fn a_blade_counts_once_and_shades_the_wood_below() {
        let mut plan = shaded_twig();
        shade(&mut plan, HEIGHT, BLADE_STRIDE, 1.0, false);

        let ao = |density: f64| 0.18 + 0.82 * (-density * 1.28).exp();
        for &tint in &plan.foliage.tint {
            assert_tint(tint, ao(0.48));
        }
        assert_tint(plan.wood.tint[0], ao(0.48 * 0.4 * 0.86));
    }

    #[test]
    fn native_leaves_soften_the_shading() {
        let mut plain = shaded_twig();
        let mut native = shaded_twig();
        shade(&mut plain, HEIGHT, BLADE_STRIDE, 1.0, false);
        shade(&mut native, HEIGHT, BLADE_STRIDE, 1.0, true);

        let ao = f64::from(plain.wood.tint[0][0]);
        assert_tint(native.wood.tint[0], 0.48 + 0.52 * ao);
    }

    #[test]
    fn positions_outside_the_field_use_its_edge_cells() {
        assert_eq!(voxel([-1e3; 3], HEIGHT), 0);
        assert_eq!(voxel([1e3; 3], HEIGHT), N * LAYER - 1);
    }
}
