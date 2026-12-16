//! The GPU-generated query shape. Coordinates are in metres in the
//! mushroom's local frame, Y up with the stem base at the origin.
use crate::profile::Profile;
use crate::rng::smoothstep;
use glam::{Quat, Vec3};

/// A wart placed on top of the cap, for painting into vertex colours.
#[derive(Debug, Clone, Copy)]
pub struct Wart {
    /// Radius in metres.
    pub radius: f32,
    /// Centre of the wart, on the cap surface.
    pub centre: Vec3,
}

/// The annulus's shape, in metres.
#[derive(Debug, Clone)]
pub struct AnnulusShape {
    /// Where on the stem the annulus hangs, from 0 at the base to 1 at the
    /// top.
    pub at: f32,
    /// Side-view outline from the skirt's lower edge up to the stem, as
    /// (distance from the stem's centre line, height below the attachment).
    pub profile: Profile,
    /// Radius where the annulus meets the stem.
    pub inner: f32,
    /// How torn the lower edge is, from 0 through 1.
    pub raggedness: f32,
}

/// Everything needed to compute points on the mushroom's surfaces.
#[derive(Debug, Clone)]
pub struct Shape {
    /// Cap radius in metres.
    pub radius: f32,
    /// Stem height in metres, measured along its height before leaning.
    pub stem_height: f32,
    pub neck_radius: f32,
    pub(crate) base_radius: f32,
    pub(crate) bulb: f32,
    pub(crate) bulb_height: f32,
    /// How far the closed bottom reaches below the ground, in metres, or
    /// `None` when the stem is open at the ground.
    pub bottom_depth: Option<f32>,
    pub(crate) collar: f32,
    pub(crate) lean: Vec3,
    pub(crate) curve: f32,
    pub(crate) upturn: f32,
    pub stem_roughness: f32,
    /// Top outline from rim to top centre, for a cap of radius 1.
    pub top: Profile,
    /// Underside outline from the centre of its closing disc out to the
    /// rim, for a cap of radius 1.
    pub underside: Profile,
    pub lobes: f32,
    pub lobe_depth: f32,
    pub lobe_phase: f32,
    pub asymmetry: [f32; 4],
    pub cap_roughness: f32,
    pub roughness_frequency: f32,
    /// Where the cap's outline origin (its centre at height 0) sits.
    pub cap_origin: Vec3,
    pub(crate) cap_apex: Vec3,
    /// Turns the cap's own +Y axis into the direction it faces.
    pub cap_rotation: Quat,
    pub noise_seed: u32,
    /// The annulus, if the mushroom has one.
    pub annulus: Option<AnnulusShape>,
    /// Warts on the cap.
    pub warts: Vec<Wart>,
}

impl Shape {
    /// Works out the shape for `o`, which must already be validated.
    /// Returns the point on the stem's centre line at `s`, from 0 (base) to
    /// 1 (top).
    pub fn stem_centre(&self, s: f32) -> Vec3 {
        Vec3::Y * (self.stem_height * s) + self.lean * self.sweep(s).0
    }

    /// Returns the unit direction the stem runs in at `s`.
    pub fn stem_tangent(&self, s: f32) -> Vec3 {
        (Vec3::Y * self.stem_height + self.lean * self.sweep(s).1).normalize()
    }

    /// Returns how far along its lean the stem has moved sideways at `s`,
    /// from 0 at the base to 1 at the top, and how fast that changes.
    ///
    /// Without upturn this is `s^curve`, which keeps bending to the top. With
    /// full upturn it is an S-shaped curve that is flat at both ends, so the
    /// stem rises upright, sweeps sideways, and ends upright again.
    fn sweep(&self, s: f32) -> (f32, f32) {
        let c = self.curve;

        // Bending all the way to the top.
        let bend = s.powf(c);
        let bend_slope = c * s.powf(c - 1.0);

        // The S-curve a / (a + b), flat at both ends when `c` is above 1.
        let (a, b) = (s.powf(c), (1.0 - s).powf(c));
        let (da, db) = (c * s.powf(c - 1.0), -c * (1.0 - s).powf(c - 1.0));
        let total = a + b;
        let s_curve = a / total;
        let s_slope = (da * b - a * db) / (total * total);

        let u = self.upturn;
        (
            bend + (s_curve - bend) * u,
            bend_slope + (s_slope - bend_slope) * u,
        )
    }

    /// Returns the rotation that turns +Y into the stem's direction at `s`,
    /// for laying out circles around the stem.
    pub fn stem_frame(&self, s: f32) -> Quat {
        Quat::from_rotation_arc(Vec3::Y, self.stem_tangent(s))
    }

    /// Returns the stem radius at `s` in metres, before surface bumps:
    /// tapering from base to top, plus any bulb and collar.
    pub fn stem_radius(&self, s: f32) -> f32 {
        let taper =
            self.base_radius + (self.neck_radius - self.base_radius) * smoothstep(0.0, 1.0, s);
        let swell = 1.0 - smoothstep(0.0, self.bulb_height, s);
        taper + self.bulb * swell * swell + self.collar * smoothstep(0.75, 1.0, s)
    }
}
