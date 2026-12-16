//! Resolve recipe controls before dispatching GPU growth.
use crate::Recipe;
use glam::DVec3;
use std::ops::Deref;

fn linear(s: &str) -> DVec3 {
    let rgb = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or_default();
    let channel = |shift: u32| {
        let v = ((rgb >> shift) & 255) as f64 / 255.;
        if v < 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    DVec3::new(channel(16), channel(8), channel(0))
}

/// Resolved dimensions and profile values shared by CPU and GPU growth.
/// This step evaluates recipe controls without consuming either random stream.
pub fn growth_settings(recipe: &Recipe) -> Settings {
    Settings::new(recipe)
}

/// Inputs for woody generation after species, habit and height adjustments.
pub struct Settings {
    pub recipe: Recipe,
    pub bush: bool,
    pub fir: bool,
    pub close: bool,
    pub narrow: bool,
    pub shoots: usize,
    pub lateral: f64,
    pub spacing: f64,
    pub buds: f64,
    pub shoot_length: f64,
    pub young: DVec3,
    pub leaf_colour: DVec3,
    pub tip_colour: DVec3,
}
impl Deref for Settings {
    type Target = Recipe;
    fn deref(&self) -> &Recipe {
        &self.recipe
    }
}
impl Settings {
    fn new(recipe: &Recipe) -> Self {
        let mut p = recipe.clone();
        let bush = p.species == "Salal";
        let fir = p.species == "Douglas Fir";
        let shoots = if bush {
            6
        } else if fir {
            4
        } else {
            9
        };
        let height = if bush {
            1.04
        } else if fir {
            29.
        } else {
            10.
        };
        let ratio = if p.height_mode == "natural" {
            p.height / height
        } else {
            1.
        };
        let lateral = ratio.powf(if bush { -0.25 } else { -0.49 }).min(1.65);
        let capacity = (3600. / (p.branches * p.forks * shoots) as f64).clamp(1., 3.4);
        let spacing = ratio.powf(0.78).clamp(0.18, 1.8).min(capacity.sqrt());
        let buds = (capacity / spacing - 1.)
            .min(ratio.powf(0.6) - 1.)
            .clamp(0., 1.);
        match p.habit.as_str() {
            "winter" => p.density = 0.,
            "pruned" => {
                p.start = p.start.max(0.43);
                p.spread *= 0.8;
                p.irregularity *= 0.19;
                p.twist *= 0.75;
                p.density *= 1.21;
            }
            "sapling" => {
                p.height *= 0.63;
                p.radius *= 0.38;
                p.bend *= 0.48;
                p.spread *= 0.68;
                p.flare *= 0.4;
                p.lift = (p.lift + 0.16).min(1.);
                p.branches = ((p.branches as f64 * 0.58).round() as usize).max(5);
                p.forks = p.forks.saturating_sub(2).max(3);
                p.leaf_size *= 1.15;
            }
            "old" => {
                p.radius *= 1.43;
                p.spread *= 1.14;
                p.bend *= 1.36;
                p.twist *= 1.22;
                p.flare *= 1.35;
                p.density *= 0.78;
                p.irregularity = p.irregularity.max(0.82);
            }
            "windswept" => {
                p.lean += 0.23;
                p.lift *= 0.68;
                p.irregularity *= 1.3;
            }
            _ => {}
        }
        if bush {
            match p.variant.as_str() {
                "compact" => {
                    p.height *= 0.79;
                    p.spread *= 0.7;
                }
                "spreading" => {
                    p.height *= 0.84;
                    p.spread *= 1.26;
                }
                _ => {}
            }
        }
        let narrow = p.spread < 0.2;
        let shoot_length = (0.14 * p.height).min(p.leaf_size * (0.57 / 0.174));
        p.spread *= lateral;
        p.leaf_size *= (1. / ratio).min(5.);
        let young = (linear(&p.young_bark) / linear(&p.bark).max(DVec3::splat(0.025)))
            .min(DVec3::splat(5.));
        Self {
            bush,
            fir,
            close: p.detail == "closeup",
            shoots,
            lateral,
            spacing,
            buds,
            narrow,
            shoot_length,
            young,
            leaf_colour: linear(&p.leaf),
            tip_colour: linear(&p.tips),
            recipe: p,
        }
    }
}
impl Settings {
    fn donor(&self) -> &str {
        if self.leaf_source == "native" {
            &self.species
        } else {
            &self.leaf_source
        }
    }
    pub fn conifer(&self) -> bool {
        self.donor() == "Douglas Fir" && self.shape == "needle"
    }
    pub fn native_fir(&self) -> bool {
        self.fir && self.conifer()
    }
    pub fn width(&self) -> f64 {
        self.leaf_width.unwrap_or(match self.donor() {
            "Northern Red Oak" => 0.37,
            "Douglas Fir" | "Silver Birch" => 0.4,
            "Salal" => 0.39,
            _ => 0.35,
        }) * (1. - (1. - self.leaf_age) * 0.24)
    }
}
