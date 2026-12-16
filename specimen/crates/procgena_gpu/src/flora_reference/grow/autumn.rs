//! Autumn light exposure and pigment, evaluated once per attachment.
//! Reuse its roll draw so seasonal colour never shifts a shoot.
use super::{DVec3, Settings, linear};
use crate::flora_reference::noise::Noise;

fn smooth(x: f64, low: f64, high: f64) -> f64 {
    let t = ((x - low) / (high - low)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub(super) struct Autumn {
    noise: Noise,
    mix: f64,
    mean: DVec3,
    atlas: DVec3,
    gold: DVec3,
    late: DVec3,
}

impl Autumn {
    pub(super) fn new(p: &Settings) -> Option<Self> {
        if p.autumn <= 0. || p.conifer() {
            return None;
        }
        let mix = smooth(p.autumn, 0., 0.32);
        let weight = if p.shape == "bloom" && p.organ == "native" {
            0.015
        } else {
            0.3
        };
        let mean = p.leaf_colour.lerp(p.tip_colour, weight);
        let green = DVec3::from(mean.to_array().map(|x| {
            if x < 0.0031308 {
                12.92 * x
            } else {
                1.055 * x.powf(1. / 2.4) - 0.055
            }
        }));
        let atlas = green.lerp(DVec3::new(0.94, 0.88, 0.69), mix);
        let atlas = DVec3::from(atlas.to_array().map(|x| {
            if x < 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        }));
        Some(Self {
            noise: Noise::new(p.seed + 13),
            mix,
            mean,
            atlas,
            gold: linear("#e8b82e"),
            late: linear(&p.autumn_colour),
        })
    }

    pub(super) fn tint(
        &self,
        p: &Settings,
        base: DVec3,
        roll: f64,
        tint: DVec3,
        shade: f64,
    ) -> DVec3 {
        let [x, y, z] = (base / p.height).to_array();
        let outer = ((x - p.lean * y).hypot(z) / p.spread).min(1.);
        let high = ((y - p.start) / (1. - p.start)).clamp(0., 1.);
        let patch = self.noise.noise(x + z * 0.41, y + z * 0.57, 5, 5);
        let cluster = self.noise.noise(z - x * 0.55, y + x * 0.3, 17, 15);
        let exposure = 0.32 * high + 0.16 * outer + 0.38 * patch + 0.2 * cluster;
        let onset = (0.99 - exposure - (roll - 0.5) * 0.13).clamp(0.105, 0.77);
        let t = p.autumn - onset;
        let dry = smooth(t, 0.35, 0.76);
        let colour = self
            .gold
            .lerp(self.late, smooth(t + (cluster - 0.5) * 0.18, 0.04, 0.37))
            .lerp(self.gold, 0.16 * (1. - dry) * (1. - roll * 0.7))
            * (shade * (0.85 + 0.21 * roll) * (1. - dry * 0.41));
        let value = (tint * self.mean).lerp(colour, smooth(t, -0.09, 0.12))
            / self.atlas.max(DVec3::splat(0.001));
        value - (value - DVec3::ONE).max(DVec3::ZERO) * self.mix
    }
}
