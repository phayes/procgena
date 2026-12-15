//! Read-only input to surface tessellators. Reuse the same resting pose,
//! crown, section frames and irregular cut profiles across backends.
use crate::limb::{HollowEnd, Limb, Role};
use crate::seed_keys::{BARK_CRACKS, BARK_PATCHES, HOLLOW_WALL, LEAF_KEEP};
use crate::{DeadwoodDetail, Piece, SizeClass};
use glam::{Quat, Vec3};
use procgena_core::hash::seed_for;

/// A limb in its final resting pose. Angles are in radians, lengths in metres.
pub struct Sweep<'a>(&'a Limb);

/// A cap ring's fraction of the rim radius and height above its cutting plane.
#[derive(Clone, Copy)]
pub struct Cut {
    pub rho: f32,
    pub height: f32,
    pub rim_height: f32,
    pub wall: f32,
}

impl Piece {
    pub fn sweeps(&self) -> impl Iterator<Item = (usize, Sweep<'_>)> {
        [SizeClass::Trunk, SizeClass::Limb, SizeClass::Branch]
            .into_iter()
            .flat_map(|size| {
                self.limbs()
                    .iter()
                    .enumerate()
                    .filter(move |(_, l)| l.size == size)
                    .map(|(i, l)| (i, Sweep(l)))
            })
    }
    pub fn decay_factors(&self) -> (f32, f32) {
        (self.decay.weathering, self.decay.rot)
    }
    pub fn leaf_frames(&self, share: f32) -> impl Iterator<Item = (Vec3, Quat, f32)> + '_ {
        let seed = seed_for(self.options().default_seed, LEAF_KEEP);
        self.cards
            .iter()
            .filter(move |c| crate::leaves::keeps(seed, c.spray, share))
            .map(|c| (c.origin, c.orientation, c.size))
    }
}

impl Sweep<'_> {
    pub fn resolution(&self, d: &DeadwoodDetail, main_radius: f32) -> (u32, u32, u32) {
        crate::mesh::resolution(self.0, d, main_radius)
    }
    pub fn is_main(&self) -> bool {
        self.0.role == Role::Main
    }
    pub fn is_root(&self) -> bool {
        self.0.role == Role::Root
    }
    pub fn length(&self) -> f32 {
        self.0.length()
    }
    pub fn radius(&self) -> f32 {
        self.0.base_radius()
    }
    pub fn nominal_radius(&self, u: f32, angle: f32) -> f32 {
        self.0.nominal_radius(u, angle)
    }
    pub fn noise_seeds(&self) -> [u32; 4] {
        let seed = self.0.seed;
        [
            seed,
            seed_for(seed, BARK_PATCHES),
            seed_for(seed, BARK_CRACKS),
            seed_for(seed, HOLLOW_WALL),
        ]
    }
    pub fn bumps(&self) -> [f32; 4] {
        let l = self.0;
        [l.lumps, l.lump_scale, l.bark.stripped, l.bark.patch_size]
    }
    pub fn bark(&self) -> [f32; 3] {
        let b = self.0.bark;
        [b.thickness, b.cracks, b.plate_size]
    }
    pub fn hollow(&self) -> Option<(f32, f32)> {
        self.0.hollow.as_ref().map(|h| (h.ratio, h.roughness))
    }
    pub fn end_open(&self, e: usize) -> bool {
        self.0
            .hollow_span()
            .is_some_and(|(a, b)| matches!([a, b][e], HollowEnd::Open(_)))
    }
    pub fn end_wood(&self, e: usize) -> bool {
        self.0.ends[e].shows_wood()
    }
    pub fn plane(&self, e: usize) -> (Vec3, Vec3) {
        let l = self.0;
        let plane = l.frame(l.end_plane(e));
        (plane.position, plane.tangent * Limb::end_sign(e))
    }
    pub fn cut(&self, e: usize, theta: f32, f: f32, bark: bool) -> Cut {
        let l = self.0;
        let inside = if self.end_open(e) {
            l.hollow_rho(e, theta)
        } else {
            0.
        };
        let start = if bark {
            1.
        } else if self.end_wood(e) {
            l.bark_rho(e, theta)
        } else {
            1.
        };
        let stop = if bark { l.bark_rho(e, theta) } else { inside };
        let rho = if f == 1. {
            stop
        } else {
            start + (stop - start) * f
        };
        Cut {
            rho,
            height: l.ends[e].height(rho, theta),
            rim_height: l.ends[e].height(1., theta),
            wall: l.wall_end(e, theta),
        }
    }
    pub fn wall(&self, t: f32, angle: f32) -> f32 {
        self.0.wall_u(t, angle)
    }
    /// At a closed end of the cavity, the second number is the depth of its bowl.
    pub fn hollow_limit(&self, e: usize, theta: f32) -> Option<(f32, Option<f32>)> {
        let l = self.0;
        let (a, b) = l.hollow_span()?;
        Some(match [a, b][e] {
            HollowEnd::Open(i) => (l.inner_end(i, l.hollow_rho(i, theta), theta), None),
            HollowEnd::Closed(u) => (u, Some(0.5 * l.inner_radius(u, 0.))),
        })
    }
    /// Centre and unit displacement for an angular station, with ovality applied.
    pub fn frame(&self, u: f32, theta: f32) -> (Vec3, Vec3, Vec3) {
        let frame = self.0.frame(u);
        (
            frame.position,
            self.0.offset(&frame, theta, 1.),
            frame.tangent,
        )
    }
}
