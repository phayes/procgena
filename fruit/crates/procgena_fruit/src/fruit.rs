//! One generated fruit or flower cluster: a specimen of a fruit pool.

use procgena_core::chain::Lod;
use procgena_core::{PartStep, SpecimenId};

use crate::gpu::{self, Compute};
use crate::{
    ClusterDetail, ClusterItem, ClusterStalk, FlowerRecipe, FruitMesh, FruitOptions, FruitRecipe,
    FruitSkeleton, OptionsError,
};

/// One fruit or flower cluster, grown from its settings and its
/// [`SpecimenId`], ready to mesh at any detail.
///
/// ```
/// use procgena_core::library::{Library, assets_dir};
/// use procgena_fruit::{ClusterDetail, Fruit, FruitRecipe};
///
/// let mut library = Library::new();
/// library.register::<FruitRecipe>();
/// library.load_assets(&assets_dir())?;
/// let recipe = library.resolve::<FruitRecipe>("apple")?;
/// let apple = Fruit::from_recipe(&recipe)?;
/// let meshes = apple.meshes();
/// assert!(meshes.lower.triangle_count() < meshes.game.triangle_count());
/// let full = apple.mesh(&ClusterDetail::FULL);
/// assert!(full.triangle_count() > meshes.game.triangle_count());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Fruit {
    options: FruitOptions,
    id: SpecimenId,
    skeleton: FruitSkeleton,
}

impl Fruit {
    /// Grows specimen `slot` of `options`' pool in a World seeded with
    /// `world_seed`. The same inputs always grow the same cluster.
    ///
    /// # Errors
    ///
    /// Returns invalid settings or a GPU generation failure.
    pub fn new(options: FruitOptions, world_seed: u32, slot: u32) -> Result<Self, OptionsError> {
        options.validate()?;
        Self::with_compute(
            &Compute::headless().map_err(OptionsError::Gpu)?,
            options,
            world_seed,
            slot,
        )
    }

    /// Grow a cluster on a renderer's compute device and retain its stable part records.
    ///
    /// # Errors
    /// Returns invalid settings or a GPU generation failure.
    pub fn with_compute(
        compute: &Compute,
        options: FruitOptions,
        world_seed: u32,
        slot: u32,
    ) -> Result<Self, OptionsError> {
        options.validate()?;
        let id = options.specimen_id(world_seed, slot);
        let skeleton = gpu::skeleton(compute, &options, id.seed())?;
        Ok(Self {
            options,
            id,
            skeleton,
        })
    }

    /// Grows the first specimen of a recipe on its own, using its
    /// [`default_seed`](FruitOptions::default_seed) as the World seed.
    ///
    /// # Errors
    ///
    /// Returns the first setting out of range, which a built-in recipe
    /// never has.
    pub fn from_recipe(recipe: &FruitRecipe) -> Result<Self, OptionsError> {
        let options = recipe.fruit.clone();
        let seed = options.default_seed;
        Self::new(options, seed, 0)
    }

    /// Grows the flower recipe `recipe` as [`from_recipe`](Self::from_recipe)
    /// grows a fruit recipe.
    ///
    /// # Errors
    ///
    /// Returns the first setting out of range, which a built-in recipe
    /// never has.
    pub fn from_flower_recipe(recipe: &FlowerRecipe) -> Result<Self, OptionsError> {
        let options = recipe.flower.clone();
        let seed = options.default_seed;
        Self::new(options, seed, 0)
    }

    /// The settings the cluster was grown from.
    pub fn options(&self) -> &FruitOptions {
        &self.options
    }

    /// The specimen's id.
    pub fn id(&self) -> SpecimenId {
        self.id
    }

    /// The cluster's stalks and items.
    pub fn skeleton(&self) -> &FruitSkeleton {
        &self.skeleton
    }

    /// The radius of the ball around the cluster's attachment that holds
    /// all of it, in metres; see [`FruitSkeleton::radius`].
    pub fn radius(&self) -> f32 {
        self.skeleton.radius()
    }

    /// The cluster's size on screen is measured by: the diameter of the
    /// ball [`radius`](Self::radius) describes. Pass it, times the copy's
    /// scale, to [`DistanceChain::factor`](procgena_core::chain::DistanceChain::factor).
    pub fn size(&self) -> f32 {
        2.0 * self.radius()
    }

    /// The cluster's mesh at `detail`, in the cluster frame.
    ///
    /// # Panics
    /// Panics if the native GPU is unavailable or exceeds capacity. Use
    /// [`Self::mesh_with`] to handle these errors explicitly.
    pub fn mesh(&self, detail: &ClusterDetail) -> FruitMesh {
        let compute = Compute::headless().expect("native fruit compute adapter");
        self.mesh_with(&compute, detail)
            .expect("native fruit mesh generation")
    }

    /// Read an indexed mesh generated on the supplied device.
    ///
    /// # Errors
    /// Reports GPU capacity and transfer failures.
    pub fn mesh_with(
        &self,
        compute: &Compute,
        detail: &ClusterDetail,
    ) -> Result<FruitMesh, OptionsError> {
        gpu::mesh(compute, &self.options, self.id.seed(), *detail)
    }

    /// The details of the cluster's two meshes: its
    /// [`game_level`](FruitOptions::game_level), and the coarser detail
    /// derived from it.
    pub fn lod(&self) -> Lod<ClusterDetail> {
        Lod::from_game(self.options.game_level)
    }

    /// The cluster's game-level mesh and its lower mesh, in the cluster
    /// frame.
    pub fn meshes(&self) -> Lod<FruitMesh> {
        self.lod().map(|detail| self.mesh(&detail))
    }
}

/// The part kind key of a cluster's stalks: step `stalk k` names
/// [`FruitSkeleton::stalks`]`[k]`.
pub const STALK_PART: &str = "fruit.part.stalk";
/// The part kind key of a cluster's items: step `item k` names
/// [`FruitSkeleton::items`]`[k]`.
pub const ITEM_PART: &str = "fruit.part.item";

/// A part of a cluster that a [`PartStep`] names.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FruitPart<'a> {
    /// A supporting stalk or main stem.
    Stalk(&'a ClusterStalk),
    /// One fruit or flower.
    Item(&'a ClusterItem),
}

impl Fruit {
    /// The part that `step` names in this cluster, or `None` when its kind
    /// is not [`STALK_PART`] or [`ITEM_PART`], its index is out of range, or
    /// it is pinned to another specimen. The same step names the same part
    /// at every level of detail.
    pub fn part(&self, step: PartStep) -> Option<FruitPart<'_>> {
        if step.pin != self.id {
            return None;
        }
        let index = step.index as usize;
        if step.kind == PartStep::kind_of(STALK_PART) {
            self.skeleton.stalks.get(index).map(FruitPart::Stalk)
        } else if step.kind == PartStep::kind_of(ITEM_PART) {
            self.skeleton.items.get(index).map(FruitPart::Item)
        } else {
            None
        }
    }

    /// The step naming item `index` of this cluster.
    pub fn item_step(&self, index: u32) -> PartStep {
        PartStep::new(ITEM_PART, index, self.id)
    }
}
