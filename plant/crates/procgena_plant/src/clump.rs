//! Deterministic local layout shared by specimen meshes and placed plant cover.
#[cfg(test)]
use std::f32::consts::TAU;

use glam::Vec2;
use procgena_specimen::gpu::Compute;

use crate::PlantParams;

/// One root in a plant specimen. All of its stems share this origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crown {
    /// Local XZ offset in metres.
    pub offset: Vec2,
    /// Stem zero's seed. Further stems use the same indexed hashes as the field renderer.
    pub seed: u32,
    /// Direction in turns from +Z towards +X, before instance rotation.
    pub facing: f32,
}

impl Crown {
    /// Whether this crown uses the accent shape. Matches the field shader.
    #[must_use]
    pub fn is_accent(self, share: f32) -> bool {
        let gpu = Compute::headless().expect("crown compute adapter");
        crate::tables::query(&gpu, self.seed, [1., 0., 0., 0.], Some(share))
            .expect("crown accent query")[0][0]
            != 0.
    }
}

impl PlantParams {
    /// Distribute roots over equal-area rings with a jittered golden angle.
    /// A single crown remains on the origin. Tufting pulls roots inward and fans
    /// the stems outwards, just as in a continuous field.
    pub fn crowns(&self, seed: u32) -> impl Iterator<Item = Crown> + '_ {
        let gpu = Compute::headless().expect("crown compute adapter");
        self.crowns_with_compute(&gpu, seed)
            .expect("crown query")
            .into_iter()
    }

    /// Read one specimen's GPU crown layout on the caller's device.
    ///
    /// # Errors
    /// Reports a capacity or readback failure.
    pub fn crowns_with_compute(&self, gpu: &Compute, seed: u32) -> Result<Vec<Crown>, String> {
        let config = [
            self.crowns_per_clump as f32,
            self.clump_radius,
            self.tufts,
            self.tuft_size,
        ];
        Ok(crate::tables::query(gpu, seed, config, None)?
            .into_iter()
            .map(|[x, z, key, facing]| Crown {
                offset: Vec2::new(x, z),
                seed: key.to_bits(),
                facing,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crowns_have_separate_origins_and_a_stable_layout() {
        let grass = PlantParams::MEADOW_GRASS;
        let roots: Vec<_> = grass.crowns(42).collect();
        assert_eq!(roots.len(), 12);
        assert_eq!(roots, grass.crowns(42).collect::<Vec<_>>());
        assert_ne!(roots[2].offset, grass.crowns(43).nth(2).unwrap().offset);
        for (i, root) in roots.iter().enumerate() {
            assert!(root.offset.length() <= 0.23);
            assert!(
                roots[..i]
                    .iter()
                    .all(|p| p.offset != root.offset && p.seed != root.seed)
            );
        }
        let single = PlantParams {
            crowns_per_clump: 1,
            ..grass
        };
        assert_eq!(single.crowns(7).next().unwrap().offset, Vec2::ZERO);
    }

    #[test]
    fn tight_tufts_face_outwards() {
        for crown in crate::test_library::plant("marram").crowns(19) {
            let (x, z) = (TAU * crown.facing).sin_cos();
            assert!(Vec2::new(x, z).dot(crown.offset.normalize()) > 0.999);
        }
    }
}
