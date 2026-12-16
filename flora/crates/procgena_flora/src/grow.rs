//! Native woody growth. Follows TreeGen's grow.js draw order, including
//! the generic growth draws overridden by the oak crown profile.
use crate::{Plan, Recipe, rng::Rng};
use glam::{DQuat, DVec3, Vec3};
use std::{f64::consts::PI, ops::Deref};
mod ao;
mod autumn;
mod crown;
mod foliage;
mod path;
mod socket;
mod wood;
use path::sample;
const UP: DVec3 = DVec3::Y;

fn signed(rng: &mut Rng) -> f64 {
    rng.next_f64() * 2. - 1.
}
fn radial(a: f64) -> DVec3 {
    DVec3::new(a.cos(), 0., a.sin())
}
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

#[derive(Default)]
struct Trunk {
    path: Vec<DVec3>,
    sides: usize,
    loops: f64,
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
    fn rows(&self) -> usize {
        if self.close { 3 } else { 2 }
    }
}

struct Axis {
    id: usize,
    points: Vec<DVec3>,
}
impl Axis {
    fn at(&self, t: f64) -> DVec3 {
        sample(&self.points, t)
    }
}
#[derive(Clone, Copy)]
struct Limb {
    parent: usize,
    t: f64,
    origin: DVec3,
    delta: DVec3,
    radius: f64,
    segments: usize,
    sides: usize,
    level: usize,
    arch: f64,
    end: f64,
}
struct Growth<'a> {
    p: &'a Settings,
    rng: Rng,
    leaf: Rng,
    trunk: Trunk,
    plan: Plan,
    caps: Vec<wood::Cap>,
    autumn: Option<autumn::Autumn>,
}

pub(crate) fn grow(recipe: &Recipe) -> Plan {
    let p = &Settings::new(recipe);
    let mut tree = Growth {
        p,
        rng: Rng::new(p.seed),
        leaf: Rng::new(p.seed + 893),
        trunk: Trunk::default(),
        plan: Plan::default(),
        caps: vec![],
        autumn: autumn::Autumn::new(p),
    };
    let stem = if p.bush {
        0.028
    } else if p.fir {
        0.97
    } else {
        0.82
    };
    let delta = DVec3::new(
        p.height * p.lean * if p.bush { 0.14 } else { 1. },
        p.height * stem,
        0.,
    );
    let trunk = tree.limb(Limb {
        parent: 0,
        t: 0.,
        origin: DVec3::ZERO,
        delta,
        radius: p.radius,
        segments: 36,
        sides: 32,
        level: 0,
        arch: 0.,
        end: 0.,
    });
    let mut roots = socket::Roots::new(p);
    for i in 0..9 {
        let d = (i as f64 + 0.16 * tree.r()) * PI * 2. / 9.;
        let t = 0.015 + 0.026 * tree.rng.next_f64();
        let delta = radial(d) * (p.radius * (1.72 + p.flare + tree.r() * 0.48))
            - UP * (p.radius * (p.height / 10.) * 0.63);
        let limb = Limb {
            parent: 0,
            t,
            origin: trunk.at(t),
            delta,
            radius: p.radius * (0.24 + p.flare * 0.21),
            segments: 8,
            sides: 10,
            level: 1,
            arch: -0.06,
            end: 0.,
        };
        if p.bush {
            tree.limb(limb);
        } else {
            let (points, _) = path::path(p, &mut tree.rng, &limb, true);
            roots.trace(p, &tree.trunk, &mut tree.plan, &points);
        }
    }
    tree.crown(&trunk);
    let start = tree.plan.wood.count();
    for cap in tree.caps {
        cap.emit(&mut tree.plan);
    }
    ao::shade(&mut tree.plan, p.height, 3 * p.rows(), p.leaf_size, false);
    for tint in &mut tree.plan.wood.tint[start..] {
        for (c, heart) in tint.iter_mut().zip([1.35, 1.05, 0.72]) {
            *c = (*c as f64 * 0.42 + heart * 0.58) as f32;
        }
    }
    tree.plan
}
impl Growth<'_> {
    fn r(&mut self) -> f64 {
        signed(&mut self.rng)
    }
    fn j(&mut self) -> f64 {
        signed(&mut self.leaf)
    }
}

#[cfg(test)]
mod tests;
