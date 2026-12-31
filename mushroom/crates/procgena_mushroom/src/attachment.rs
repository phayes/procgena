//! Mushrooms attached to a host specimen, such as a rock.

use std::fmt;

use glam::Vec3;
use procgena_core::chain::Step;
use procgena_core::placement::Placement;
use procgena_core::{DEFAULT_BASE_SEED, specimen_seed};
use procgena_specimen::{Specimen, SurfaceError, TagFilter};
use serde::{Deserialize, Serialize};

use crate::cluster::MushroomInstance;
use crate::gpu;
use crate::mushroom::MushroomBody;
use crate::options::{MushroomOptions, OptionsError, non_negative, positive, within};
use crate::specimen::specimen_from_meshes;

/// The most growing spots an attachment on a host ([`AttachedMushrooms::on`])
/// makes, however large the surface or high the density.
pub const MAX_SITES: u32 = 20_000;

/// Settings for [`AttachedMushrooms::on`], in host specimen units.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttachmentOptions {
    /// Picks the growing spots, sizes, turns, which variant grows at each
    /// spot and how each spot's cluster is laid out. The same seeds,
    /// settings and host always give the same attachment.
    pub default_seed: u32,
    /// The project's base seed, which the shapes of the variants come from:
    /// [`DEFAULT_BASE_SEED`] unless it has its own.
    pub base_seed: u32,
    /// Which parts of the host mushrooms grow on, chosen by their tags, such
    /// as ground or rock; see [`procgena_specimen::tags`]. Only used by
    /// [`AttachedMushrooms::on`].
    pub grows_on: TagFilter,
    /// Which way is up, in the host specimen's coordinates. Any length other
    /// than zero. Only used by [`AttachedMushrooms::on`].
    pub up: Vec3,
    /// Growing spots per square metre of suitable surface. Must be zero or
    /// positive. Fewer may fit because of
    /// [`min_spacing`](Self::min_spacing), and an attachment on a host never
    /// makes more than [`MAX_SITES`].
    pub density: f32,
    /// Steepest surface mushrooms grow on, in degrees from level, from 0
    /// (flat only) through 180 (anywhere, even overhangs).
    pub max_slope: f32,
    /// Smallest distance between growing spots, in metres. Must be zero or
    /// positive. A spot that grows a cluster counts as one spot, however
    /// wide the cluster.
    pub min_spacing: f32,
    /// Smallest size of what grows at a spot, as a multiple of the species'
    /// size. Must be positive. A cluster, such as a fairy ring, is scaled as
    /// a whole.
    pub scale_min: f32,
    /// Largest size of what grows at a spot, as a multiple of the species'
    /// size; at least `scale_min`.
    pub scale_max: f32,
    /// How much mushrooms tilt with a sloping surface instead of growing
    /// straight up, from 0 (straight up) through 1 (square to the surface).
    pub follow_surface: f32,
    /// How each mushroom is set on the ground, or `None` for the species'
    /// own [`MushroomOptions::ground_placement`]. Lengths in it are shares
    /// of each stem's radius at the ground. [`conform`](Placement::conform)
    /// must be from 0 through 1, and [`embed`](Placement::embed) and any
    /// [`max_bend`](Placement::max_bend) zero or more.
    ///
    /// [`AttachedMushrooms::on`] uses only its `embed`, to sink each stem
    /// into the host's surface.
    pub placement: Option<Placement>,
}

impl Default for AttachmentOptions {
    fn default() -> Self {
        Self {
            default_seed: 1,
            base_seed: DEFAULT_BASE_SEED,
            grows_on: TagFilter::any_of([procgena_specimen::tags::GROUND]),
            up: Vec3::Y,
            density: 4.0,
            max_slope: 50.0,
            min_spacing: 0.15,
            scale_min: 0.6,
            scale_max: 1.1,
            follow_surface: 0.5,
            placement: None,
        }
    }
}

impl AttachmentOptions {
    /// Checks every setting against the range given in its documentation.
    ///
    /// # Errors
    ///
    /// Returns the first setting found out of range.
    pub fn validate(&self) -> Result<(), OptionsError> {
        if !self.up.is_finite() || self.up.length_squared() == 0.0 {
            return Err(OptionsError::FloatOutOfRange {
                field: "attachment.up",
                value: self.up.length(),
                requirement: "non-zero",
            });
        }
        non_negative("attachment.density", self.density)?;
        within("attachment.max_slope", self.max_slope, 0.0, 180.0)?;
        non_negative("attachment.min_spacing", self.min_spacing)?;
        positive("attachment.scale_min", self.scale_min)?;
        within(
            "attachment.scale_max",
            self.scale_max,
            self.scale_min,
            f32::MAX,
        )?;
        within("attachment.follow_surface", self.follow_surface, 0.0, 1.0)?;
        if let Some(p) = &self.placement {
            within("attachment.placement.conform", p.conform, 0.0, 1.0)?;
            non_negative("attachment.placement.embed", p.embed)?;
            if let Some(bend) = p.max_bend {
                non_negative("attachment.placement.max_bend", bend)?;
            }
        }
        Ok(())
    }

    /// Returns the placement to use for `mushroom`: [`placement`](Self::placement)
    /// if set, otherwise the species' own
    /// [`ground_placement`](MushroomOptions::ground_placement).
    pub fn placement_for(&self, mushroom: &MushroomOptions) -> Placement {
        self.placement
            .unwrap_or_else(|| mushroom.ground_placement())
    }
}

/// Why an attachment could not be made.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum AttachmentError {
    /// No part of the host's most detailed level matched
    /// [`AttachmentOptions::grows_on`].
    NoSurface,
    /// The host's matching parts are not a usable mesh, for example because
    /// a triangle refers to a missing vertex.
    Surface(SurfaceError),
    /// A setting is out of range.
    Options(OptionsError),
}

impl fmt::Display for AttachmentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AttachmentError::NoSurface => {
                write!(f, "no part of the host matches the attachment's tag filter")
            }
            AttachmentError::Surface(e) => write!(f, "the host surface is invalid: {e}"),
            AttachmentError::Options(e) => write!(f, "invalid attachment options: {e}"),
        }
    }
}

impl std::error::Error for AttachmentError {}

impl From<OptionsError> for AttachmentError {
    fn from(e: OptionsError) -> Self {
        AttachmentError::Options(e)
    }
}

/// Mushrooms spread over another generator's output: a
/// [`procgena_specimen::Specimen`] such as a rock or ground patch, called the
/// host.
///
/// The result is a list of placed [`instances`](Self::instances), each a
/// copy of one of a few [`bodies`](Self::bodies), in the host's
/// coordinates. A renderer can mesh each body once and draw every instance
/// from it, which is far cheaper than one big mesh. Use
/// [`specimen`](Self::specimen) if you do need a single mesh.
#[derive(Debug, Clone)]
pub struct AttachedMushrooms {
    pub(crate) bodies: Vec<MushroomBody>,
    pub(crate) instances: Vec<MushroomInstance>,
}
impl AttachedMushrooms {
    /// Spreads mushrooms like `mushroom` over `host`.
    ///
    /// Each growing spot grows the mushroom as its options describe: a
    /// single mushroom, or a whole cluster such as a tuft or a fairy ring
    /// when [`ClusterOptions::stems`](crate::ClusterOptions::stems) is more
    /// than one. Every spot gets its own variations, picked from
    /// [`ClusterOptions::variants`](crate::ClusterOptions::variants)
    /// different bodies. For a single mushroom these are the specimens in
    /// slots 0, 1, … of the mushroom's pool; for a cluster they are the
    /// bodies of the specimen in slot 0. Each specimen is seeded from its
    /// [`SpecimenId`](procgena_core::SpecimenId), with
    /// [`AttachmentOptions::base_seed`] as the base seed, and the mushroom's
    /// own [`default_seed`](MushroomOptions::default_seed) is not used.
    ///
    /// Mushrooms grow only on the parts of the host's most detailed level
    /// that [`AttachmentOptions::grows_on`] picks, and only where the surface is
    /// no steeper than [`AttachmentOptions::max_slope`]. A cluster's members are
    /// dropped straight down onto that surface, so a fairy ring follows
    /// uneven ground; a member with no such surface below or above it is
    /// left out. If no surface is gentle enough, the attachment is empty rather
    /// than an error. Mushrooms in a cluster are kept apart from each
    /// other, but not from neighbouring spots, so a cluster can touch a
    /// nearby mushroom.
    ///
    /// # Errors
    ///
    /// Returns [`AttachmentError::NoSurface`] if no part matches,
    /// [`AttachmentError::Surface`] if the matching parts are malformed, and
    /// [`AttachmentError::Options`] if a setting in `mushroom` or `options` is
    /// out of range.
    pub fn on(
        host: &Specimen,
        mushroom: &MushroomOptions,
        options: &AttachmentOptions,
    ) -> Result<Self, AttachmentError> {
        options.validate()?;
        mushroom.validate()?;
        let gpu = gpu::Compute::headless().map_err(OptionsError::Gpu)?;
        Self::with_compute(&gpu, host, mushroom, options)
    }

    /// Scatter on the caller's device and retain it for subsequent meshes.
    ///
    /// # Errors
    /// Reports unavailable host surfaces, invalid options and GPU failures.
    pub fn with_compute(
        gpu: &gpu::Compute,
        host: &Specimen,
        mushroom: &MushroomOptions,
        options: &AttachmentOptions,
    ) -> Result<Self, AttachmentError> {
        options.validate()?;
        mushroom.validate()?;
        let cluster = &mushroom.cluster;
        let specimen_seed = |slot| specimen_seed(options.base_seed, slot);
        let bodies = if cluster.stems == 1 {
            (0..cluster.variants)
                .map(|slot| MushroomBody::single(gpu, mushroom, specimen_seed(slot)))
                .collect::<Result<Vec<_>, _>>()?
        } else {
            gpu::grow(gpu, mushroom, specimen_seed(0), Some(cluster.variants))?.0
        };
        let part = host
            .merged(0, &options.grows_on)
            .ok_or(AttachmentError::NoSurface)?;
        let surface = part.surface().map_err(AttachmentError::Surface)?;
        let instances = gpu::scatter(gpu, &surface, &bodies, mushroom, options)?;
        Ok(Self { bodies, instances })
    }

    /// Returns the different single mushrooms the instances are copies of.
    pub fn bodies(&self) -> &[MushroomBody] {
        &self.bodies
    }

    /// The placed mushrooms in host coordinates.
    pub fn instances(&self) -> &[MushroomInstance] {
        &self.instances
    }

    /// Combines every instance into one [`Specimen`], with the game-level
    /// meshes and the lower meshes as its two levels, and parts of the same
    /// kind merged. This can be a large mesh; drawing
    /// [`instances`](Self::instances) is usually cheaper.
    pub fn specimen(&self) -> Specimen {
        self.try_specimen()
            .expect("attached mushroom mesh generation")
    }

    /// Build both placed levels and report device or capacity errors.
    ///
    /// # Errors
    /// Returns a GPU error if either level cannot be emitted or read.
    pub fn try_specimen(&self) -> Result<Specimen, OptionsError> {
        let lod = self.bodies[0].options().game_level.lod();
        let levels = [
            (
                Step::Game,
                gpu::placed(&self.bodies, &self.instances, &lod.game, None)?,
            ),
            (
                Step::Lower,
                gpu::placed(&self.bodies, &self.instances, &lod.lower, None)?,
            ),
        ];
        Ok(specimen_from_meshes(&levels))
    }
}
