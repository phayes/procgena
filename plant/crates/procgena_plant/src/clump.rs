//! Deterministic local layout shared by specimen meshes and placed plant cover.
use std::f32::consts::TAU;

use glam::Vec2;
use procgena_core::hash::{pcg, pcg2, unit_float};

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
        unit_float(pcg(self.seed ^ 0x2c1b_3c6d)) < share
    }
}

impl PlantParams {
    /// Distribute roots over equal-area rings with a jittered golden angle.
    /// A single crown remains on the origin. Tufting pulls roots inward and fans
    /// the stems outwards, just as in a continuous field.
    pub fn crowns(&self, seed: u32) -> impl Iterator<Item = Crown> + '_ {
        let count = self.crowns_per_clump;
        let random = |s| unit_float(pcg(s));
        let rotation = random(seed ^ 0x8a21);
        let pull = self.tufts * (0.6 + 0.8 * random(seed ^ 0x56bf));
        let radius = self.clump_radius * (1.0 - pull.min(0.95))
            + self.tufts * (self.tuft_size * 0.1).min(self.clump_radius * 0.4);
        (0..count).map(move |index| {
            let seed = if index == 0 {
                seed
            } else {
                pcg2(seed ^ 0x831a_352d, index)
            };
            let angle = rotation + 0.381_966 * index as f32 + 0.10 * (random(seed ^ 0xaced) - 0.5);
            let direction = Vec2::from_angle(TAU * angle);
            let distance = if count == 1 {
                0.0
            } else {
                radius * ((index as f32 + random(seed ^ 0x12aa)) / count as f32).sqrt()
            };
            let mut facing = random(seed ^ 0x66);
            if distance > 0. && self.tufts > 0. {
                let away =
                    Vec2::from_angle(TAU * facing).lerp(direction, (1.5 * self.tufts).min(1.0));
                facing = (away.to_angle() / TAU).rem_euclid(1.0);
            }
            Crown {
                offset: Vec2::new(direction.y, direction.x) * distance,
                seed,
                facing,
            }
        })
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
        for crown in PlantParams::MARRAM.crowns(19) {
            let (x, z) = (TAU * crown.facing).sin_cos();
            assert!(Vec2::new(x, z).dot(crown.offset.normalize()) > 0.999);
        }
    }
}
