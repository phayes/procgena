//! Native woody growth. Follows TreeGen's grow.js draw order, including
//! the generic growth draws overridden by the oak crown profile.
use crate::flora_reference::{Plan, Recipe, rng::Rng};
use glam::{DQuat, DVec3, Vec3};
use procgena_flora::{Settings, growth_settings};
use std::f64::consts::PI;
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

fn rows(p: &Settings) -> usize {
    if p.close { 3 } else { 2 }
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
    let p = &growth_settings(recipe);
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
    ao::shade(&mut tree.plan, p.height, 3 * rows(p), p.leaf_size, false);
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
