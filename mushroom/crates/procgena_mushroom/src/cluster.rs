//! Clusters: several mushrooms of one species growing together, in a tuft,
//! a row or a fairy ring.

use crate::options::{OptionsError, int_range, within};
use glam::{Affine3A, Quat, Vec3};
use serde::{Deserialize, Serialize};

/// Largest allowed [`ClusterOptions::stems`].
pub const MAX_STEMS: u32 = 64;
/// Largest allowed [`ClusterOptions::variants`].
pub const MAX_VARIANTS: u32 = 16;
/// How the mushrooms of a cluster are arranged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClusterLayout {
    /// A tuft: members spread around a shared centre and lean outward.
    #[default]
    Tuft,
    /// A row, as mushrooms grow along a crack or a fallen branch.
    Line,
    /// A fairy ring: members spaced around a wide circle, as mushrooms grow
    /// at the edge of a fungus spreading underground. See
    /// [`FairyRingOptions`].
    FairyRing,
}

/// Settings for a [`ClusterLayout::FairyRing`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FairyRingOptions {
    /// Radius of the circle as a multiple of the cap diameter, from 1
    /// through 200. Real fairy rings are often several metres across.
    pub radius: f32,
    /// How far members stray from the circle, inward or outward, as a
    /// fraction of its radius, from 0 (exactly on it) through 0.5.
    pub width: f32,
    /// How much of the circle carries mushrooms, from 0.05 (a short arc)
    /// through 1 (the whole ring).
    pub arc: f32,
}

impl Default for FairyRingOptions {
    fn default() -> Self {
        Self {
            radius: 12.0,
            width: 0.08,
            arc: 1.0,
        }
    }
}

/// How many mushrooms grow together, and how they are arranged. Part of
/// [`MushroomOptions::cluster`].
///
/// With one stem, the mushroom grows alone, exactly as the rest of its
/// options describe. With more, each member is a slightly different copy:
/// the [`crate::Mushroom`] is then the whole group.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClusterOptions {
    /// How many mushrooms grow together, from 1 (a single mushroom) up to
    /// [`MAX_STEMS`]. A member that can't find room is left out, so a
    /// cluster can end up smaller.
    pub stems: u32,
    /// How the members are arranged.
    pub layout: ClusterLayout,
    /// How much smaller than the full size members can be, from 0 (all the
    /// same size) through 0.9 (from a tenth of the size up to the full
    /// size).
    pub size_variation: f32,
    /// Most a member leans away from the cluster, in degrees, from 0
    /// through 60.
    pub lean: f32,
    /// How far each member's stem bends away from the cluster's centre, as
    /// a multiple of its height, from 0 through 1. Above 0, stems start
    /// close together and fan outward, replacing
    /// [`StemOptions::lean`](crate::StemOptions::lean); combine it with
    /// [`StemOptions::upturn`](crate::StemOptions::upturn) so the caps turn
    /// back up. 0 keeps each stem's own lean, pointing in a random
    /// direction.
    pub sweep: f32,
    /// Smallest gap between members, as a fraction of the cap radius, from
    /// 0 through 2.
    pub spacing: f32,
    /// How many different meshes the members are copies of, from 1 through
    /// [`MAX_VARIANTS`]. Fewer variants are cheaper to draw; more look less
    /// repetitive. A cluster never has more variants than stems.
    pub variants: u32,
    /// The circle used by [`ClusterLayout::FairyRing`].
    pub fairy_ring: FairyRingOptions,
}

impl Default for ClusterOptions {
    fn default() -> Self {
        Self {
            stems: 1,
            layout: ClusterLayout::Tuft,
            size_variation: 0.6,
            lean: 25.0,
            sweep: 0.0,
            spacing: 0.05,
            variants: 3,
            fairy_ring: FairyRingOptions::default(),
        }
    }
}

impl ClusterOptions {
    /// Checks every setting against the range given in its documentation.
    ///
    /// # Errors
    ///
    /// Returns the first setting found out of range.
    pub fn validate(&self) -> Result<(), OptionsError> {
        int_range("cluster.stems", self.stems, 1, MAX_STEMS)?;
        within("cluster.size_variation", self.size_variation, 0.0, 0.9)?;
        within("cluster.lean", self.lean, 0.0, 60.0)?;
        within("cluster.sweep", self.sweep, 0.0, 1.0)?;
        within("cluster.spacing", self.spacing, 0.0, 2.0)?;
        int_range("cluster.variants", self.variants, 1, MAX_VARIANTS)?;
        let f = &self.fairy_ring;
        within("cluster.fairy_ring.radius", f.radius, 1.0, 200.0)?;
        within("cluster.fairy_ring.width", f.width, 0.0, 0.5)?;
        within("cluster.fairy_ring.arc", f.arc, 0.05, 1.0)
    }
}

/// One placed copy of a mushroom: which body to draw, and where.
///
/// To draw it, apply [`transform`](Self::transform) to the body's mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MushroomInstance {
    /// Which mushroom to draw: an index into the `bodies()` list of the
    /// mushroom or attachment that made this instance.
    pub variant: u32,
    /// Position of the stem base, in metres.
    pub translation: Vec3,
    /// Rotation applied to the mushroom, which grows along +Y before
    /// rotating.
    pub rotation: Quat,
    /// Size multiplier, the same along every axis.
    pub scale: f32,
}

impl MushroomInstance {
    /// Returns the transform that places the body's mesh: scale, then
    /// rotate, then move.
    pub fn transform(&self) -> Affine3A {
        Affine3A::from_scale_rotation_translation(
            Vec3::splat(self.scale),
            self.rotation,
            self.translation,
        )
    }
}
