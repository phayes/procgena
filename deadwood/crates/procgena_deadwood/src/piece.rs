//! [`Piece`]: one generated piece of dead wood, resting on the ground.

use procgena_core::chain::Step;

use crate::decay::Decay;
use crate::detail::{DeadwoodDetail, DeadwoodLod};
use crate::gpu::{Compute, Settled};
use crate::leaves::Card;
use crate::limb::Limb;
use crate::mesh::DeadwoodMesh;
use crate::options::{DeadwoodOptions, OptionsError};
use crate::recipes::DeadwoodRecipe;
use crate::settle::RestingPose;

/// A generated piece of dead wood: a log, a fallen branch or a stump.
///
/// Creating a piece builds its shape and rests it on flat ground at
/// `y = 0`, with Y up. Meshes are made on request at any level of detail,
/// and every level has the same outline and resting position, so a
/// renderer can swap between them without the piece jumping.
#[derive(Debug, Clone)]
pub struct Piece {
    pub(crate) options: DeadwoodOptions,
    pub(crate) settled: Settled,
    pub(crate) limbs: Vec<Limb>,
    pub(crate) pose: RestingPose,
    pub(crate) decay: Decay,
    /// Every leaf card, placed on the settled stem.
    pub(crate) cards: Vec<Card>,
}

impl PartialEq for Piece {
    fn eq(&self, other: &Self) -> bool {
        self.options == other.options
            && self.limbs == other.limbs
            && self.pose == other.pose
            && self.decay == other.decay
            && self.cards == other.cards
    }
}

impl Piece {
    /// Builds a piece from `options` and rests it on the ground.
    ///
    /// # Errors
    ///
    /// Returns the first invalid setting; see
    /// [`DeadwoodOptions::validate`].
    pub fn new(options: DeadwoodOptions) -> Result<Self, OptionsError> {
        options.validate()?;
        let gpu = Compute::headless().map_err(OptionsError::Gpu)?;
        Settled::grow(&gpu, options).map_err(OptionsError::Gpu)
    }

    /// Use an existing compute device and reuse its compiled pipelines.
    ///
    /// # Errors
    ///
    /// Reports invalid options, GPU limits and readback failures.
    pub fn with_compute(gpu: &Compute, options: DeadwoodOptions) -> Result<Self, OptionsError> {
        options.validate()?;
        Settled::grow(gpu, options).map_err(OptionsError::Gpu)
    }

    /// Builds a piece from a recipe's settings. To adjust settings first,
    /// clone [`DeadwoodRecipe::deadwood`], edit it, and pass it to
    /// [`Self::new`] instead.
    ///
    /// # Errors
    ///
    /// Returns the first invalid setting; see [`DeadwoodOptions::validate`].
    /// Built-in recipes always pass; a recipe read from a file was checked
    /// when it was read.
    pub fn from_recipe(recipe: &DeadwoodRecipe) -> Result<Self, OptionsError> {
        Self::new(recipe.deadwood.clone())
    }

    /// The options the piece was built from.
    pub fn options(&self) -> &DeadwoodOptions {
        &self.options
    }

    /// Where the piece came to rest, and its suggested burial depth.
    pub fn pose(&self) -> &RestingPose {
        &self.pose
    }

    /// Number of stems: the main stem plus every stub, side branch, twig and
    /// root.
    pub fn stem_count(&self) -> usize {
        self.limbs.len()
    }

    /// Builds the game-level mesh: the options' own
    /// [`game_level`](DeadwoodOptions::game_level), sized for this piece (see
    /// [`DeadwoodDetail::sized_for`]). This is the piece's real shape.
    ///
    /// # Panics
    ///
    /// Panics if the mesh needs more vertices than fit in a 32-bit index.
    pub fn mesh(&self) -> DeadwoodMesh {
        self.mesh_with_detail(&self.options.game_level.sized_for(&self.options))
    }

    /// Builds the mesh at `detail`.
    ///
    /// # Panics
    ///
    /// Panics if `detail` is invalid (see [`DeadwoodDetail::validate`]) or
    /// the mesh needs more vertices than fit in a 32-bit index.
    pub fn mesh_with_detail(&self, detail: &DeadwoodDetail) -> DeadwoodMesh {
        assert!(detail.validate().is_ok(), "invalid detail: {detail:?}");
        self.try_mesh_with_detail(detail)
            .expect("deadwood GPU mesh generation failed")
    }

    /// Build a native indexed mesh and report any GPU capacity or transfer error.
    ///
    /// # Errors
    ///
    /// Reports invalid detail settings, GPU limits and readback failures.
    pub fn try_mesh_with_detail(
        &self,
        detail: &DeadwoodDetail,
    ) -> Result<DeadwoodMesh, OptionsError> {
        detail.validate()?;
        self.settled
            .mesh(&self.options, detail)
            .map_err(OptionsError::Gpu)
    }

    /// The details of the two meshes a renderer draws: the options'
    /// [`game_level`](DeadwoodOptions::game_level) and the coarser mesh
    /// after it, both sized for this piece (see
    /// [`DeadwoodDetail::sized_for`]).
    pub fn lod(&self) -> DeadwoodLod {
        self.options
            .game_level
            .lod()
            .map(|detail| detail.sized_for(&self.options))
    }

    /// Builds the two meshes a renderer draws, nearest first: the
    /// game-level mesh (the same as [`Self::mesh`]) and the coarser mesh
    /// drawn when the piece is small on screen. A renderer draws the
    /// piece's impostor after them.
    ///
    /// # Panics
    ///
    /// Panics if a mesh needs more vertices than fit in a 32-bit index.
    pub fn lod_meshes(&self) -> [(Step, DeadwoodMesh); 2] {
        self.lod()
            .meshes()
            .map(|(step, detail)| (step, self.mesh_with_detail(detail)))
    }

    /// Returns the stems, for other modules of this crate.
    pub(crate) fn limbs(&self) -> &[Limb] {
        &self.limbs
    }
}
