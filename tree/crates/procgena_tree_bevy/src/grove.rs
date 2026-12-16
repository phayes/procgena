//! Tree Ecotope layers: many generated trees spread over ground and drawn by one
//! entity.

mod draw;
mod prepare;
mod promote;

pub(crate) use draw::update_grove_draws;
pub use prepare::{GrovePreparing, GroveReady, PrepareGrove, grove_variants};
pub(crate) use prepare::{PreparedTrees, start_preparing, stop_preparing, track_preparing};
pub use promote::{GroveHit, GroveTrees, PromotedTree};
pub(crate) use promote::{demote_trees, sync_promoted_trees};

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext};
use bevy::camera::primitives::Aabb;
use bevy::math::DVec2;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use procgena_biome::{AssetOptions, Ecotope, EcotopeRecipe, PlacementArea, PlacementInput};
use procgena_core::chain::{Lod, Step};
use procgena_core::{CopyAddress, FlatGround, Ground, HeightGrid, child_seed};
use procgena_specimen::{GeneratedSpecimen, Specimen, TagFilter};
use procgena_tree::{LodDetail, TreeOptions};

struct TreeCopy {
    tree: usize,
    variant: u32,
    address: CopyAddress,
    transform: bevy::math::Affine3A,
}

fn species(
    ecotope: &Ecotope,
) -> impl Iterator<
    Item = (
        &procgena_core::ChildKey,
        &procgena_core::ChildKey,
        &TreeOptions,
        u32,
    ),
> {
    ecotope.order().into_iter().flat_map(|(layer, settings)| {
        settings.entries.iter().filter_map(move |(key, e)| {
            let AssetOptions::Tree(tree) = e.asset.options() else {
                return None;
            };
            Some((layer, key, tree, e.placement.variants))
        })
    })
}

fn specimen(
    grove: &Ecotope,
    index: usize,
    slot: u32,
) -> (Arc<TreeOptions>, procgena_core::SpecimenId) {
    let (layer, key, tree, _) = species(grove).nth(index).expect("placed tree entry");
    let layer_seed = child_seed(grove.default_seed, "ecotope.layer", layer);
    let seed = child_seed(layer_seed, "ecotope.entry", key);
    let mut options = tree.clone();
    let id = options.specimen_id(seed, slot);
    options.default_seed = id.seed() as i32;
    (Arc::new(options), id)
}

use crate::clusters::TreeClusters;
use crate::impostor::TreeImpostorAssets;
use crate::material::TreeMaterial;
use crate::spawn::{
    CacheState, Generated, HeldTreeKeys, SpawnSettings, TreeCache, TreeKey, TreePartKind,
};

/// A tree Ecotope, such as a grove or a woodland, spread over a rectangle of
/// ground centred on this entity.
///
/// Add it after installing [`TreePlugin`](crate::TreePlugin). The grove
/// draws all its trees itself, without an entity per tree, so one grove can
/// hold thousands of trees, up to
/// the placement budget. Trees of the
/// same species and shape variant share their meshes, and switch detail
/// levels and sway in the wind like single trees. The grove entity gets a
/// [`GroveInstances`] listing every tree, and a [`GroveAssets`]
/// with their meshes; to give one tree an entity of its own, see
/// [`PromotedTree`].
///
/// Changing the component updates the grove in place: trees that keep their
/// spot, species and shape stay as they are, and only trees of a changed
/// species are generated again. Lowering the density only removes trees.
/// Removing the component removes the trees.
///
/// The grove is drawn in every 3D camera while its entity is visible.
/// Trellis wires are not drawn in groves.
#[derive(Component, Debug, Clone, PartialEq)]
#[require(Transform, Visibility)]
pub struct GroveParams {
    /// Which trees grow, and how they vary.
    pub ecotope: GroveSource,
    /// Width (X) and depth (Z) of the ground, in metres. Each side must be
    /// above 0 and at most the placement budget.
    pub size: Vec2,
    /// The ground the trees stand on.
    pub ground: GroveGround,
}

impl GroveParams {
    /// An Ecotope on flat ground at the entity's height, `size` metres across.
    pub fn new(ecotope: Ecotope, size: Vec2) -> Self {
        Self {
            ecotope: GroveSource::Options(Arc::new(ecotope)),
            size,
            ground: GroveGround::Flat,
        }
    }

    /// A recipe's Ecotope on flat ground, `size` metres across.
    pub fn recipe(recipe: &EcotopeRecipe, size: Vec2) -> Self {
        Self::new(recipe.ecotope.clone(), size)
    }

    /// The same Ecotope, standing on its parent's surface instead; see
    /// [`GroveGround::Host`].
    pub fn on_host(mut self, filter: TagFilter, cell: f32) -> Self {
        self.ground = GroveGround::Host { filter, cell };
        self
    }
}

/// Where a [`GroveParams`] gets its Ecotope.
#[derive(Debug, Clone, PartialEq)]
pub enum GroveSource {
    /// An Ecotope held in memory.
    Options(Arc<Ecotope>),
    /// An Ecotope recipe loaded from a `.ecotope.yml` file. The trees
    /// wait for the file to load, and update when the file changes if Bevy
    /// is watching asset files.
    Asset(Handle<GroveAsset>),
}

/// The ground a [`GroveParams`] stands its trees on.
#[derive(Debug, Clone, PartialEq)]
pub enum GroveGround {
    /// Flat ground at the entity's height.
    Flat,
    /// The surface of the entity's parent, which must have a
    /// [`GeneratedSpecimen`], such as terrain or a rock from another procgena
    /// generator.
    ///
    /// Spawn the grove as a child of that host and leave its own transform
    /// at its default. The ground is the highest surface of the specimen's
    /// first level that `filter` matches, read in the host's own
    /// coordinates with its Y as up and sampled every `cell` metres. Trees
    /// are left out where it has no surface. Sizes and spacings stay in
    /// world metres however the host is scaled, but a host stretched
    /// differently along different axes is rejected with
    /// [`GroveBuildError::NonUniformScale`].
    ///
    /// The grove waits until the host has its specimen, and updates when the
    /// specimen, the host's scale or these settings change. If the host loses
    /// its specimen, the trees are removed.
    Host {
        /// Which parts of the host's specimen count as ground.
        filter: TagFilter,
        /// Spacing of the ground samples in metres. Must be positive.
        cell: f32,
    },
}

/// A tree Ecotope recipe loaded from a `.ecotope.yml` file for
/// [`GroveSource::Asset`].
///
/// The file may name a built-in recipe as its `base` and give only what
/// differs; see [`EcotopeRecipe::from_yaml`]. Its key is the file name
/// without `.ecotope.yml`. Files with invalid settings fail to load.
#[derive(Asset, TypePath, Debug, Clone, PartialEq)]
pub struct GroveAsset(pub EcotopeRecipe);

/// One tree of a grove, where it was placed.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedTree {
    /// The tree's species: its position in the ordered tree entries.
    pub tree: usize,
    /// Which of the species' shape variants it is.
    pub variant: u32,
    /// The spot it stands on; see `CopyAddress`. A spot keeps its
    /// address through edits that leave a tree on it.
    pub address: CopyAddress,
    /// Where the tree stands, and how it is sized, leaned and turned, relative
    /// to the grove entity.
    pub transform: Transform,
    /// The tree's species variant: its position in
    /// [`GroveAssets::variants`].
    pub(crate) slot: u32,
}

/// Every tree of a grove. The plugin adds it to the grove entity when the
/// trees are placed and replaces it whenever they are placed again, so
/// `Changed<GroveInstances>` finds groves whose trees moved.
///
/// Groves draw their trees through the shared instanced renderer (an
/// `InstanceBatch` on the grove entity); the trees are not entities. To give
/// one tree an entity of its own, for a collider or to interact with it, see
/// [`PromotedTree`](crate::PromotedTree).
#[derive(Component, Debug, Clone)]
pub struct GroveInstances {
    trees: Arc<[PlacedTree]>,
    by_address: Arc<HashMap<CopyAddress, u32>>,
}

impl GroveInstances {
    fn new(trees: Vec<PlacedTree>) -> Self {
        let by_address = trees
            .iter()
            .enumerate()
            .map(|(index, tree)| (tree.address, index as u32))
            .collect();
        Self {
            trees: trees.into(),
            by_address: Arc::new(by_address),
        }
    }

    /// The trees, in no particular order.
    pub fn trees(&self) -> &[PlacedTree] {
        &self.trees
    }

    /// The tree standing on the spot at `address`, if any.
    pub fn get(&self, address: &CopyAddress) -> Option<&PlacedTree> {
        self.index_of(address)
            .map(|index| &self.trees[index as usize])
    }

    /// The position of the tree on the spot at `address` in
    /// [`trees`](Self::trees).
    pub(crate) fn index_of(&self, address: &CopyAddress) -> Option<u32> {
        self.by_address.get(address).copied()
    }
}

/// The meshes and materials of a grove's trees: one entry for each species
/// variant that has trees. The plugin adds it with
/// [`GroveInstances`] and updates it as the variants finish generating.
#[derive(Component, Clone)]
pub struct GroveAssets {
    variants: Arc<[GroveVariant]>,
}

impl GroveAssets {
    /// The variants, in the order [`PlacedTree`]s refer to them.
    pub fn variants(&self) -> &[GroveVariant] {
        &self.variants
    }

    /// The variant of `tree`.
    pub fn of(&self, tree: &PlacedTree) -> &GroveVariant {
        &self.variants[tree.slot as usize]
    }

    /// Whether every variant has finished generating, successfully or not.
    fn settled(&self) -> bool {
        self.variants.iter().all(GroveVariant::settled)
    }
}

impl fmt::Debug for GroveAssets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.variants.iter()).finish()
    }
}

/// One species variant of a grove, and what it is drawn with once generated.
#[derive(Clone)]
pub struct GroveVariant {
    tree: usize,
    variant: u32,
    options: Arc<TreeOptions>,
    key: TreeKey,
    generated: Option<Arc<Generated>>,
    failed: bool,
    /// The impostor drawn when the tree is small on screen, once baked.
    impostor: Option<TreeImpostorAssets>,
}

impl GroveVariant {
    /// The species: its position in the ordered tree entries.
    pub fn tree(&self) -> usize {
        self.tree
    }

    /// Which of the species' shape variants this is.
    pub fn variant(&self) -> u32 {
        self.variant
    }

    /// The variant's tree settings.
    pub fn options(&self) -> &Arc<TreeOptions> {
        &self.options
    }

    /// Whether the variant's meshes are ready. A variant that is still
    /// generating, or whose settings were rejected, draws no trees.
    pub fn is_ready(&self) -> bool {
        self.generated.is_some()
    }

    /// The variant's tree's size before it is scaled, in metres, once
    /// generated: the bounding-sphere diameter of its game-level mesh. Each
    /// tree's drawing steps switch by this times its largest scale (see
    /// [`procgena_core::chain`]).
    pub fn diameter(&self) -> Option<f32> {
        self.generated.as_ref().map(|g| g.diameter())
    }

    /// The variant's tree as a tagged specimen, in the tree's own coordinates,
    /// once generated. Use it to build colliders.
    pub fn specimen(&self) -> Option<&Arc<Specimen>> {
        self.generated.as_ref().map(|g| &g.specimen)
    }

    /// The parts of the variant's game-level mesh, then of its lower mesh;
    /// empty until the variant is ready.
    pub fn parts(&self) -> impl Iterator<Item = GrovePart<'_>> {
        self.generated.iter().flat_map(|generated| {
            generated
                .parts()
                .map(|(step, kind, mesh, material)| GrovePart {
                    step,
                    kind,
                    mesh: &mesh.mesh,
                    material,
                    bounds: mesh.extent,
                })
        })
    }

    /// The variant's fruit and flower clusters, with the details its two
    /// meshes are built at, which choose the clusters each one shows;
    /// `None` until the variant is ready.
    pub(crate) fn clusters(&self) -> Option<(&[TreeClusters], &Lod<LodDetail>)> {
        self.generated
            .as_ref()
            .map(|g| (g.clusters.as_slice(), &g.lod))
    }

    /// Whether the variant is drawn as an impostor when small on screen.
    /// Until its impostor is baked, its lower mesh is drawn until the cull.
    pub fn has_impostor(&self) -> bool {
        self.impostor.is_some()
    }

    /// The variant's impostor, once baked.
    pub(crate) fn impostor(&self) -> Option<&TreeImpostorAssets> {
        self.impostor.as_ref()
    }

    /// Whether generation has ended, successfully or not.
    fn settled(&self) -> bool {
        self.generated.is_some() || self.failed
    }

    /// Whether `cache` has news for the variant: the end of its generation,
    /// or its impostor.
    fn has_news(&self, cache: &TreeCache) -> bool {
        if !self.settled() {
            return !matches!(cache.state(self.key), CacheState::Pending);
        }
        self.generated.is_some() && self.impostor.is_none() && cache.impostor(self.key).is_some()
    }

    /// Fills in the variant's generation result and impostor from `cache`,
    /// where they are ready.
    fn refresh(&mut self, cache: &TreeCache) {
        if !self.settled() {
            match cache.state(self.key) {
                CacheState::Ready(generated) => self.generated = Some(generated.clone()),
                CacheState::Failed => self.failed = true,
                CacheState::Pending => {}
            }
        }
        if self.generated.is_some() && self.impostor.is_none() {
            self.impostor = cache.impostor(self.key).cloned();
        }
    }
}

impl fmt::Debug for GroveVariant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GroveVariant")
            .field("tree", &self.tree)
            .field("variant", &self.variant)
            .field("ready", &self.is_ready())
            .field("failed", &self.failed)
            .finish_non_exhaustive()
    }
}

/// One mesh a grove variant draws at one mesh step.
#[derive(Debug, Clone, Copy)]
pub struct GrovePart<'a> {
    /// The step: [`Step::Game`] or [`Step::Lower`].
    pub step: Step,
    /// What the mesh is.
    pub kind: TreePartKind,
    /// The mesh, in the tree's own coordinates.
    pub mesh: &'a Handle<Mesh>,
    /// Its material.
    pub material: &'a Handle<TreeMaterial>,
    /// Bounds of the mesh, in the tree's own coordinates. Wind sway is not
    /// included.
    pub bounds: Aabb,
}

/// How much a grove draws: its tree count, and the vertices and triangles
/// of all its trees at each mesh step. The plugin adds it when the grove
/// finishes building, before [`GroveFinished`].
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct GroveStats {
    /// Trees in the grove, including any whose variant failed to generate.
    pub trees: usize,
    /// Sizes of every drawable tree's game-level mesh, then of its lower
    /// mesh, by [`Step::index`].
    pub levels: [GroveLevelSize; 2],
}

/// The size of a grove's trees at one mesh step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GroveLevelSize {
    /// Vertices of every tree at this step.
    pub vertices: usize,
    /// Triangles of every tree at this step.
    pub triangles: usize,
}

/// Present on a grove while its trees are being placed or generated,
/// including while it waits for its file or its host.
#[derive(Component, Debug, Default)]
pub struct GroveGenerating;

/// Triggered on a grove entity when a build ends, successfully or not.
///
/// On success every tree of the grove has been placed and generated, and the
/// grove has its [`GroveInstances`], [`GroveAssets`] and
/// [`GroveStats`].
#[derive(EntityEvent, Debug, Clone, PartialEq)]
pub struct GroveFinished {
    /// The grove entity.
    pub entity: Entity,
    /// `Ok` when the trees are in place, or why the grove could not be built.
    pub result: Result<(), GroveBuildError>,
}

/// Why a grove could not be built.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum GroveBuildError {
    /// A setting is out of range, or the Ecotope asks for too many trees.
    Placement(String),
    /// No part of the host's specimen matched the ground filter.
    NoGround,
    /// [`GroveGround::Host`]'s `cell` is not positive.
    BadCell,
    /// The grove's host is scaled differently along different axes.
    NonUniformScale,
}

impl fmt::Display for GroveBuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Placement(error) => write!(f, "{error}"),
            Self::NoGround => write!(f, "no part of the grove's host matches its ground filter"),
            Self::BadCell => write!(f, "the grove's ground cell size must be positive"),
            Self::NonUniformScale => write!(f, "the grove's host has a non-uniform scale"),
        }
    }
}

impl std::error::Error for GroveBuildError {}

/// Reads and checks tree Ecotope recipe files with the `.ecotope.yml`
/// extension.
#[derive(Debug, Default, TypePath)]
pub(crate) struct GroveLoader;

impl AssetLoader for GroveLoader {
    type Asset = GroveAsset;
    type Settings = ();
    type Error = BevyError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        context: &mut LoadContext<'_>,
    ) -> Result<GroveAsset, BevyError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let file_name = context
            .path()
            .path()
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let key = file_name.strip_suffix(".ecotope.yml").unwrap_or(file_name);
        let recipe = EcotopeRecipe::from_yaml(key, std::str::from_utf8(&bytes)?)?;
        Ok(GroveAsset(recipe))
    }

    fn extensions(&self) -> &[&str] {
        &["ecotope.yml"]
    }
}

// --------------------------------------------------------------------------
// Build inputs

/// Everything a grove's placement depends on. When a grove's input differs
/// from its last one, it is placed again.
#[derive(Debug, Clone)]
pub(crate) struct Input {
    grove: Arc<Ecotope>,
    size: Vec2,
    ground: InputGround,
}

#[derive(Debug, Clone)]
enum InputGround {
    Flat,
    /// A host's specimen, with the host's (uniform) world scale.
    Host {
        filter: TagFilter,
        cell: f32,
        host: Arc<Specimen>,
        scale: f32,
    },
}

impl InputGround {
    /// True when both are the same ground. Host specimens can be large, so
    /// they are compared by identity (the same shared copy), not content.
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Flat, Self::Flat) => true,
            (
                Self::Host {
                    filter: f,
                    cell: c,
                    host: h,
                    scale: s,
                },
                Self::Host {
                    filter: g,
                    cell: d,
                    host: i,
                    scale: t,
                },
            ) => f == g && c == d && Arc::ptr_eq(h, i) && s == t,
            _ => false,
        }
    }

    /// The host's world scale, or 1 for flat ground.
    fn scale(&self) -> f32 {
        match self {
            Self::Flat => 1.0,
            Self::Host { scale, .. } => *scale,
        }
    }
}

impl Input {
    /// True when this input places `grove` at `size` on `ground`.
    fn is(&self, grove: &Ecotope, size: Vec2, ground: &InputGround) -> bool {
        self.size == size && self.ground.same(ground) && *self.grove == *grove
    }
}

/// On a grove while its placement runs on a background thread.
#[derive(Component)]
pub(crate) struct Placing {
    input: Input,
    task: Task<Result<Vec<TreeCopy>, GroveBuildError>>,
}

/// The input of the grove's last finished placement, successful or not, so
/// it isn't placed again until the input changes.
#[derive(Component)]
pub(crate) struct Placed {
    input: Input,
    /// Whether the placement failed. A failed grove has no trees and has
    /// already reported its error.
    failed: bool,
}

/// What a grove needs this frame.
enum Wanted<'a> {
    /// Nothing yet: its file or its host's specimen isn't available.
    Wait,
    /// Place `grove` at `size` on `ground`, or fail with `error` if given.
    Place {
        grove: GroveRef<'a>,
        size: Vec2,
        ground: InputGround,
        error: Option<GroveBuildError>,
    },
}

/// A grove borrowed from its component or its loaded file.
enum GroveRef<'a> {
    Shared(&'a Arc<Ecotope>),
    Loaded(&'a Ecotope),
}

impl GroveRef<'_> {
    fn get(&self) -> &Ecotope {
        match self {
            Self::Shared(grove) => grove,
            Self::Loaded(grove) => grove,
        }
    }

    fn to_arc(&self) -> Arc<Ecotope> {
        match self {
            Self::Shared(grove) => Arc::clone(grove),
            Self::Loaded(grove) => Arc::new((*grove).clone()),
        }
    }
}

// --------------------------------------------------------------------------
// Systems

/// Starts a background placement for every grove whose input differs from
/// its running or last finished placement, and marks groves that are
/// waiting.
#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub(crate) fn start_groves(
    mut commands: Commands,
    groves: Query<(
        Entity,
        &GroveParams,
        Option<&ChildOf>,
        Option<&Placing>,
        Option<&Placed>,
        Has<GroveGenerating>,
    )>,
    hosts: Query<&GeneratedSpecimen>,
    transforms: TransformHelper,
    assets: Res<Assets<GroveAsset>>,
) {
    for (entity, params, parent, placing, placed, generating) in &groves {
        let want = wanted(params, parent, &hosts, &transforms, &assets);
        let Wanted::Place {
            grove,
            size,
            ground,
            error,
        } = want
        else {
            // While waiting, remove trees laid on a host that lost its
            // specimen.
            if placing.is_some() || placed.is_some() {
                clear_trees(&mut commands, entity);
                commands.entity(entity).remove::<(Placing, Placed)>();
            }
            if !generating {
                commands.entity(entity).insert(GroveGenerating);
            }
            continue;
        };

        // Let a running placement land before starting the next, so a grove
        // edited every frame still updates. Skip groves already placed for
        // this input.
        if placing.is_some() || placed.is_some_and(|p| p.input.is(grove.get(), size, &ground)) {
            continue;
        }
        let input = Input {
            grove: grove.to_arc(),
            size,
            ground,
        };
        if let Some(error) = error {
            fail(&mut commands, entity, input, error);
            continue;
        }
        let task_input = input.clone();
        let task = AsyncComputeTaskPool::get().spawn(async move { place(&task_input) });
        commands
            .entity(entity)
            .insert((GroveGenerating, Placing { input, task }));
    }
}

/// Works out what grove, size and ground `params` asks for this frame.
fn wanted<'a>(
    params: &'a GroveParams,
    parent: Option<&ChildOf>,
    hosts: &Query<&GeneratedSpecimen>,
    transforms: &TransformHelper,
    assets: &'a Assets<GroveAsset>,
) -> Wanted<'a> {
    let grove = match &params.ecotope {
        GroveSource::Options(grove) => GroveRef::Shared(grove),
        GroveSource::Asset(handle) => match assets.get(handle) {
            Some(asset) => GroveRef::Loaded(&asset.0.ecotope),
            None => return Wanted::Wait,
        },
    };
    let (filter, cell) = match &params.ground {
        GroveGround::Flat => {
            return Wanted::Place {
                grove,
                size: params.size,
                ground: InputGround::Flat,
                error: None,
            };
        }
        GroveGround::Host { filter, cell } => (filter, *cell),
    };

    // Wait for the host's specimen. Work out the host's world scale from its
    // parents, because Bevy may not have updated it yet this frame.
    let host = parent.map(ChildOf::parent);
    let found = host.and_then(|h| {
        Some((
            hosts.get(h).ok()?,
            transforms.compute_global_transform(h).ok()?,
        ))
    });
    let Some((specimen, transform)) = found else {
        return Wanted::Wait;
    };
    let (scale, _, _) = transform.to_scale_rotation_translation();
    let tolerance = scale.abs().max_element() * 1e-4;
    let uniform = scale.x > 0.0
        && (scale.x - scale.y).abs() <= tolerance
        && (scale.x - scale.z).abs() <= tolerance;
    let error = if !uniform {
        Some(GroveBuildError::NonUniformScale)
    } else if !(cell > 0.0 && cell.is_finite()) {
        Some(GroveBuildError::BadCell)
    } else {
        None
    };
    Wanted::Place {
        grove,
        size: params.size,
        ground: InputGround::Host {
            filter: filter.clone(),
            cell,
            host: specimen.0.clone(),
            scale: scale.x,
        },
        error,
    }
}

/// Removes a grove's trees, records `input` as attempted, and reports
/// `error`.
fn fail(commands: &mut Commands, entity: Entity, input: Input, error: GroveBuildError) {
    error!("procgena_tree_bevy: cannot build grove: {error}");
    clear_trees(commands, entity);
    commands
        .entity(entity)
        .remove::<(Placing, GroveGenerating)>()
        .insert(Placed {
            input,
            failed: true,
        });
    commands.trigger(GroveFinished {
        entity,
        result: Err(error),
    });
}

/// Ground read from a host's specimen in the host's units, given in world
/// metres by multiplying by the host's scale.
struct ScaledGround {
    grid: HeightGrid,
    scale: f32,
}

impl Ground for ScaledGround {
    fn height(&self, p: DVec2) -> f32 {
        self.grid.height(p / f64::from(self.scale)) * self.scale
    }

    // Scaling both the positions and the heights leaves the slope as it is.
    fn gradient(&self, p: DVec2) -> Vec2 {
        self.grid.gradient(p / f64::from(self.scale))
    }
}

/// Places the grove described by `input`, in metres from the grove entity,
/// with the grove's own seed. Runs on a background thread.
fn place(input: &Input) -> Result<Vec<TreeCopy>, GroveBuildError> {
    // The grove entity's transform puts the area's centre in the world.
    let area = PlacementArea::new(DVec2::ZERO, input.size);
    let at = |ground: &dyn Ground| {
        input
            .grove
            .place(&PlacementInput::new(ground, area, input.grove.default_seed))
    };
    let placement = match &input.ground {
        InputGround::Flat => at(&FlatGround),
        InputGround::Host {
            filter,
            cell,
            host,
            scale,
        } => {
            let grid = host
                .height_grid(0, filter, cell / scale)
                .ok_or(GroveBuildError::NoGround)?;
            let ground = ScaledGround {
                grid,
                scale: *scale,
            };
            at(&ground)
        }
    };
    placement
        .map(|p| {
            let indices: HashMap<_, _> = species(&input.grove)
                .enumerate()
                .map(|(i, (layer, key, _, _))| ((layer, key), i))
                .collect();
            let mut trees = Vec::new();
            for layer in p.layers() {
                for instance in layer.copies() {
                    if let Some(&tree) = indices.get(&(layer.key(), &instance.entry)) {
                        trees.push(TreeCopy {
                            tree,
                            variant: instance.variant,
                            address: instance.address,
                            transform: instance.transform,
                        });
                    }
                }
            }
            trees
        })
        .map_err(GroveBuildError::Placement)
}

/// Gives each grove whose placement finished its new trees, and starts
/// generating any species variant that isn't cached yet.
pub(crate) fn finish_placing(
    mut commands: Commands,
    mut placing: Query<(Entity, &mut Placing, Option<&GroveAssets>)>,
    mut cache: ResMut<TreeCache>,
    settings: Res<SpawnSettings>,
) {
    for (entity, mut p, old_assets) in &mut placing {
        let Some(result) = block_on(poll_once(&mut p.task)) else {
            continue;
        };
        let input = p.input.clone();
        let instances = match result {
            Ok(instances) => instances,
            Err(error) => {
                fail(&mut commands, entity, input, error);
                continue;
            }
        };
        commands.entity(entity).remove::<Placing>().insert(Placed {
            input: input.clone(),
            failed: false,
        });

        // One variant entry for each species variant that has trees. A
        // variant the grove had before keeps its generated meshes.
        let mut slots: HashMap<(usize, u32), u32> = HashMap::new();
        let mut variants: Vec<GroveVariant> = Vec::new();
        let shrink = 1.0 / input.ground.scale();
        let trees = instances
            .into_iter()
            .map(|instance| {
                let pair = (instance.tree, instance.variant);
                let slot = *slots.entry(pair).or_insert_with(|| {
                    let (options, specimen) =
                        specimen(&input.grove, instance.tree, instance.variant);
                    let key = cache.request_specimen(&options, specimen, &settings);
                    let kept = old_assets
                        .and_then(|old| old.variants.iter().find(|v| v.key == key && v.settled()));
                    variants.push(GroveVariant {
                        tree: instance.tree,
                        variant: instance.variant,
                        options,
                        key,
                        generated: kept.and_then(|v| v.generated.clone()),
                        failed: kept.is_some_and(|v| v.failed),
                        impostor: kept.and_then(|v| v.impostor.clone()),
                    });
                    variants.len() as u32 - 1
                });
                PlacedTree {
                    tree: instance.tree,
                    variant: instance.variant,
                    address: instance.address,
                    transform: Transform::from_matrix(
                        Mat4::from_scale(Vec3::splat(shrink)) * Mat4::from(instance.transform),
                    ),
                    slot,
                }
            })
            .collect();

        let keys = variants.iter().map(|v| v.key).collect();
        commands.entity(entity).insert((
            GroveInstances::new(trees),
            GroveAssets {
                variants: variants.into(),
            },
            HeldTreeKeys(keys),
        ));
    }
}

/// Fills in each grove's variants as they finish generating and as their
/// impostors are baked.
pub(crate) fn refresh_grove_assets(mut groves: Query<&mut GroveAssets>, cache: Res<TreeCache>) {
    for mut assets in &mut groves {
        if !assets.variants.iter().any(|v| v.has_news(&cache)) {
            continue;
        }
        let mut variants = assets.variants.to_vec();
        for variant in &mut variants {
            variant.refresh(&cache);
        }
        assets.variants = variants.into();
    }
}

/// Ends the build of each placed grove once every variant has finished
/// generating: adds its [`GroveStats`] and reports it with
/// [`GroveFinished`].
#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub(crate) fn finish_groves(
    mut commands: Commands,
    groves: Query<
        (Entity, &Placed, &GroveInstances, &GroveAssets),
        (With<GroveGenerating>, Without<Placing>),
    >,
    meshes: Res<Assets<Mesh>>,
) {
    for (entity, placed, instances, assets) in &groves {
        if placed.failed || !assets.settled() {
            continue;
        }
        commands
            .entity(entity)
            .remove::<GroveGenerating>()
            .insert(grove_stats(instances, assets, &meshes));
        commands.trigger(GroveFinished {
            entity,
            result: Ok(()),
        });
    }
}

/// Counts the trees of a grove and the vertices and triangles they draw at
/// each mesh step.
fn grove_stats(
    instances: &GroveInstances,
    assets: &GroveAssets,
    meshes: &Assets<Mesh>,
) -> GroveStats {
    let mut counts = vec![0usize; assets.variants.len()];
    for tree in instances.trees() {
        counts[tree.slot as usize] += 1;
    }
    let mut levels = [GroveLevelSize::default(); 2];
    for (variant, count) in assets.variants.iter().zip(counts) {
        for part in variant.parts() {
            let Some(mesh) = meshes.get(part.mesh) else {
                continue;
            };
            let level = &mut levels[part.step.index()];
            level.vertices += count * mesh.count_vertices();
            level.triangles += count * mesh.indices().map_or(0, |i| i.len() / 3);
        }
    }
    GroveStats {
        trees: instances.trees().len(),
        levels,
    }
}

/// Removes the trees and build state of groves that lost their
/// [`GroveParams`].
pub(crate) fn remove_groves(mut commands: Commands, mut removed: RemovedComponents<GroveParams>) {
    for entity in removed.read() {
        if commands.get_entity(entity).is_ok() {
            clear_trees(&mut commands, entity);
            commands
                .entity(entity)
                .remove::<(Placing, Placed, GroveGenerating)>();
        }
    }
}

/// Removes a grove's trees.
fn clear_trees(commands: &mut Commands, entity: Entity) {
    commands
        .entity(entity)
        .remove::<(GroveInstances, GroveAssets, GroveStats, HeldTreeKeys)>();
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::time::{Duration, Instant};

    use procgena_core::CellId;
    use procgena_core_bevy::LodQuality;
    use procgena_core_bevy::instanced::{InstanceBatch, InstancedAttached, SpecimenCache};
    use procgena_specimen::{Part, SurfaceMesh, tags};
    use procgena_tree::{AddressPrefix, TreeRecipe};

    use super::*;
    use bevy::camera::visibility::VisibilityRange;
    use bevy::mesh::MeshTag;

    use crate::spawn::{
        SpawnSettings, TreeGenerating, TreeParams, TreePart, TreePartKind, TreeRecipeAsset,
        finish_generation, mesh_ranges, part_range, prune_cache, reset_changed_trees, spawn_parts,
        start_generation,
    };
    use crate::wind::Wind;

    /// Results of every [`GroveFinished`] event, in order.
    #[derive(Resource, Default)]
    struct Finished(Vec<Result<(), GroveBuildError>>);

    /// An app with the grove and tree systems in the plugin's order and no
    /// impostors, without rendering or loading textures.
    fn grove_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .init_asset::<TreeMaterial>()
            .init_asset::<TreeRecipeAsset>()
            .init_asset::<GroveAsset>()
            .init_resource::<Wind>()
            .init_resource::<TreeCache>()
            .init_resource::<Finished>()
            .init_resource::<LodQuality>()
            .insert_resource(SpawnSettings {
                textures: false,
                card_root: "textures".into(),
                card_compression: procgena_tree::TextureCompression::Bc7,

                impostor: None,
                fruit_impostor: None,
            })
            .add_systems(
                Update,
                (
                    remove_groves,
                    finish_placing,
                    start_groves,
                    stop_preparing,
                    start_preparing,
                    sync_promoted_trees,
                    demote_trees,
                    reset_changed_trees,
                    start_generation,
                    finish_generation,
                    spawn_parts,
                    refresh_grove_assets,
                    prune_cache,
                    finish_groves,
                    update_grove_draws,
                    track_preparing,
                )
                    .chain(),
            )
            .init_resource::<SpecimenCache>()
            .add_observer(|event: On<GroveFinished>, mut finished: ResMut<Finished>| {
                finished.0.push(event.result.clone());
            });
        app
    }

    /// A small grove of two quick-to-build species, two variants each.
    fn small_grove() -> Ecotope {
        EcotopeRecipe::from_yaml(
            "small",
            "ecotope:
  layers:
    trees:
      algorithm: points
      priority: 900
      entries:
        bushes: {tree: bush_2, variants: 2, density: 0.1, spacing: 0.6}
        pines: {tree: pine_small, variants: 2, density: 0.052, spacing: 0.6}
",
        )
        .unwrap()
        .ecotope
    }

    fn scaled(factor: f32) -> Ecotope {
        let mut grove = small_grove();
        for entry in grove
            .layers
            .values_mut()
            .flat_map(|layer| layer.entries.values_mut())
        {
            entry.placement.density *= factor;
        }
        grove
    }
    fn replace_tree(grove: &mut Ecotope, index: usize) {
        let e = grove
            .layers
            .values_mut()
            .next()
            .unwrap()
            .entries
            .values_mut()
            .nth(index)
            .unwrap();
        e.asset = procgena_biome::Asset::new("tree", "oak_small".into()).unwrap();
    }

    const SIZE: Vec2 = Vec2::new(12.0, 12.0);

    /// Updates the app until `grove` loses [`GroveGenerating`].
    fn update_until_finished(app: &mut App, grove: Entity) {
        let deadline = Instant::now() + Duration::from_secs(60);
        app.update();
        while app.world().entity(grove).contains::<GroveGenerating>() {
            assert!(Instant::now() < deadline, "grove did not finish");
            std::thread::sleep(Duration::from_millis(1));
            app.update();
        }
    }

    /// A placed tree and the generated variant it is drawn from, compared by
    /// identity. It holds the variant, so its address can't be reused by a
    /// later one while the test still compares against it.
    #[derive(Clone)]
    struct Drawn {
        tree: PlacedTree,
        generated: Option<*const Generated>,
        _held: Option<Arc<Generated>>,
    }

    impl PartialEq for Drawn {
        fn eq(&self, other: &Self) -> bool {
            self.tree == other.tree && self.generated == other.generated
        }
    }

    impl fmt::Debug for Drawn {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Drawn")
                .field("tree", &self.tree)
                .field("generated", &self.generated)
                .finish()
        }
    }

    /// The grove's trees by the spot they stand on.
    fn trees(app: &App, grove: Entity) -> HashMap<CopyAddress, Drawn> {
        let entity = app.world().entity(grove);
        let (Some(instances), Some(assets)) =
            (entity.get::<GroveInstances>(), entity.get::<GroveAssets>())
        else {
            return HashMap::new();
        };
        instances
            .trees()
            .iter()
            .map(|tree| {
                let held = assets.of(tree).generated.clone();
                let drawn = Drawn {
                    tree: tree.clone(),
                    generated: held.as_ref().map(Arc::as_ptr),
                    _held: held,
                };
                (tree.address, drawn)
            })
            .collect()
    }

    fn set_grove(app: &mut App, entity: Entity, grove: Ecotope) {
        app.world_mut()
            .get_mut::<GroveParams>(entity)
            .unwrap()
            .ecotope = GroveSource::Options(Arc::new(grove));
    }

    #[test]
    fn a_grove_places_its_trees_and_shares_each_variants_meshes() {
        let mut app = grove_app();
        let grove = small_grove();
        let entity = app
            .world_mut()
            .spawn(GroveParams::new(grove.clone(), SIZE))
            .id();
        update_until_finished(&mut app, entity);
        assert_eq!(app.world().resource::<Finished>().0, vec![Ok(())]);

        // Every placed tree, and no tree entities.
        let area = PlacementArea::new(DVec2::ZERO, SIZE);
        let input = PlacementInput::new(&FlatGround, area, grove.default_seed);
        let placed = grove.place(&input).unwrap();
        let drawn = trees(&app, entity);
        assert!(drawn.len() > 4);
        assert_eq!(drawn.len(), placed.layers()[0].copies().len());
        assert!(drawn.values().all(|d| d.generated.is_some()));
        assert!(app.world().entity(entity).get::<Children>().is_none());

        // At most two variants of each of two species: four shared variants.
        let assets = app.world().get::<GroveAssets>(entity).unwrap();
        assert!(assets.variants().len() <= 4);
        let distinct: HashSet<_> = drawn.values().map(|d| d.generated).collect();
        assert_eq!(distinct.len(), assets.variants().len());
        for variant in assets.variants() {
            let parts: Vec<_> = variant.parts().collect();
            assert!(!parts.is_empty() && variant.specimen().is_some());
            assert!(
                parts
                    .iter()
                    .all(|p| p.bounds.half_extents.max_element() > 0.0)
            );
        }

        // The stats count every tree's vertices at each mesh step, fewer
        // for the lower mesh.
        let stats = app.world().get::<GroveStats>(entity).unwrap();
        assert_eq!(stats.trees, drawn.len());
        let meshes = app.world().resource::<Assets<Mesh>>();
        let instances = app.world().get::<GroveInstances>(entity).unwrap();
        for step in [Step::Game, Step::Lower] {
            let vertices: usize = instances
                .trees()
                .iter()
                .flat_map(|tree| assets.of(tree).parts())
                .filter(|part| part.step == step)
                .map(|part| meshes.get(part.mesh).unwrap().count_vertices())
                .sum();
            let level = &stats.levels[step.index()];
            assert_eq!(level.vertices, vertices, "{step:?}");
            assert!(level.triangles > 0, "{step:?}");
        }
        assert!(stats.levels[1].triangles < stats.levels[0].triangles);
    }

    #[test]
    fn a_grove_keeps_its_variants_cached_until_it_is_removed() {
        let mut app = grove_app();
        let entity = app
            .world_mut()
            .spawn(GroveParams::new(small_grove(), SIZE))
            .id();
        update_until_finished(&mut app, entity);
        let keys = app.world().get::<HeldTreeKeys>(entity).unwrap().clone();
        let cached = |app: &App| {
            let cache = app.world().resource::<TreeCache>();
            keys.0
                .iter()
                .filter(|key| matches!(cache.state(**key), CacheState::Ready(_)))
                .count()
        };
        assert_eq!(cached(&app), keys.0.len());

        // A single tree coming and going prunes the cache; the grove's
        // variants stay.
        let tree = app
            .world_mut()
            .spawn(TreeParams::recipe(TreeRecipe::bush_1()))
            .id();
        app.update();
        app.world_mut().entity_mut(tree).despawn();
        app.update();
        assert_eq!(cached(&app), keys.0.len());

        // Removing the grove lets them go.
        app.world_mut().entity_mut(entity).remove::<GroveParams>();
        app.update();
        app.update();
        assert_eq!(cached(&app), 0);
    }

    #[test]
    fn lowering_density_keeps_the_remaining_trees_untouched() {
        let mut app = grove_app();
        let entity = app
            .world_mut()
            .spawn(GroveParams::new(small_grove(), SIZE))
            .id();
        update_until_finished(&mut app, entity);
        let before = trees(&app, entity);

        let sparse = scaled(0.5);
        set_grove(&mut app, entity, sparse);
        update_until_finished(&mut app, entity);
        let after = trees(&app, entity);

        assert!(!after.is_empty() && after.len() < before.len());
        for (id, tree) in &after {
            assert_eq!(before.get(id), Some(tree), "a kept tree changed");
        }
        assert_eq!(app.world().resource::<Finished>().0.len(), 2);
    }

    #[test]
    fn changing_one_species_rebuilds_only_its_trees() {
        let mut app = grove_app();
        let entity = app
            .world_mut()
            .spawn(GroveParams::new(small_grove(), SIZE))
            .id();
        update_until_finished(&mut app, entity);
        let before = trees(&app, entity);

        let mut changed = small_grove();
        replace_tree(&mut changed, 1);
        set_grove(&mut app, entity, changed);
        update_until_finished(&mut app, entity);
        let after = trees(&app, entity);

        assert_eq!(after.len(), before.len());
        for (id, drawn) in &after {
            let old = &before[id];
            assert_eq!(
                drawn.tree.transform, old.tree.transform,
                "trees keep their spot"
            );
            if drawn.tree.tree == 0 {
                assert_eq!(
                    drawn.generated, old.generated,
                    "the unchanged species was rebuilt"
                );
            } else {
                assert_ne!(
                    drawn.generated, old.generated,
                    "the changed species kept its meshes"
                );
            }
        }
    }

    #[test]
    fn a_grove_edited_every_frame_keeps_updating() {
        // A wide, sparse grove, so each placement visits many sites and
        // takes longer than a frame.
        let wide = Vec2::splat(300.0);
        let sparse = |per_hectare: f32| scaled(per_hectare / 1520.);
        let mut app = grove_app();
        let entity = app
            .world_mut()
            .spawn(GroveParams::new(sparse(40.0), wide))
            .id();
        update_until_finished(&mut app, entity);
        let first: HashSet<CopyAddress> = trees(&app, entity).into_keys().collect();

        // Drag the density down a little every frame, as a slider would.
        let mut changed = false;
        for step in 1..=40 {
            set_grove(&mut app, entity, sparse(40.0 - step as f32 * 0.5));
            app.update();
            let now: HashSet<CopyAddress> = trees(&app, entity).into_keys().collect();
            changed |= now != first;
        }
        assert!(
            changed,
            "the trees never changed while the grove was being edited"
        );
    }

    fn rooted_grove() -> Ecotope {
        let mut grove = small_grove();
        for entry in grove
            .layers
            .values_mut()
            .flat_map(|l| l.entries.values_mut())
        {
            entry.placement.sink = 0.1;
        }
        grove
    }

    #[test]
    fn a_new_host_specimen_moves_the_trees_and_a_missing_surface_is_reported() {
        let mut app = grove_app();
        let level = |height: f32| {
            let mut ground = SurfaceMesh::ground(16.0, 4);
            ground.positions.iter_mut().for_each(|p| p[1] = height);
            GeneratedSpecimen(Arc::new(Specimen::single(vec![Part::new(
                [tags::GROUND],
                ground,
            )])))
        };
        let host = app
            .world_mut()
            .spawn((level(0.0), Transform::default()))
            .id();
        let entity = app
            .world_mut()
            .spawn((
                GroveParams::new(rooted_grove(), SIZE)
                    .on_host(TagFilter::any_of([tags::GROUND]), 0.5),
                ChildOf(host),
            ))
            .id();
        update_until_finished(&mut app, entity);
        let height = |app: &mut App| {
            let drawn = trees(app, entity);
            drawn.values().next().unwrap().tree.transform.translation.y
        };
        assert!((height(&mut app) + 0.1).abs() < 1e-3);

        // A new specimen on the host places the trees again, on its surface.
        app.world_mut().entity_mut(host).insert(level(3.0));
        update_until_finished(&mut app, entity);
        assert!((height(&mut app) - 2.9).abs() < 1e-3);

        // A filter that matches nothing has no ground.
        app.world_mut()
            .get_mut::<GroveParams>(entity)
            .unwrap()
            .ground = GroveGround::Host {
            filter: TagFilter::any_of([tags::BARK]),
            cell: 0.5,
        };
        update_until_finished(&mut app, entity);
        assert_eq!(
            app.world().resource::<Finished>().0.last(),
            Some(&Err(GroveBuildError::NoGround))
        );
        assert!(trees(&app, entity).is_empty());
    }

    #[test]
    fn setting_the_same_grove_again_does_nothing() {
        let mut app = grove_app();
        let entity = app
            .world_mut()
            .spawn(GroveParams::new(small_grove(), SIZE))
            .id();
        update_until_finished(&mut app, entity);
        let before = trees(&app, entity);

        // An equal grove in a new copy, and a plain change notification.
        set_grove(&mut app, entity, small_grove());
        app.update();
        app.world_mut()
            .get_mut::<GroveParams>(entity)
            .unwrap()
            .set_changed();
        app.update();
        assert!(!app.world().entity(entity).contains::<GroveGenerating>());
        assert_eq!(trees(&app, entity), before);
        assert_eq!(app.world().resource::<Finished>().0.len(), 1);
    }

    #[test]
    fn host_ground_waits_for_its_specimen_and_follows_its_scale() {
        let mut app = grove_app();
        let host = app
            .world_mut()
            .spawn((
                Transform::from_scale(Vec3::splat(2.0)),
                Visibility::default(),
            ))
            .id();
        let entity = app
            .world_mut()
            .spawn((
                GroveParams::new(rooted_grove(), SIZE)
                    .on_host(TagFilter::any_of([tags::GROUND]), 0.25),
                ChildOf(host),
            ))
            .id();
        app.update();
        assert!(app.world().entity(entity).contains::<GroveGenerating>());
        assert!(trees(&app, entity).is_empty());

        // A level square 1 unit up and 8 units across: 16 m wide and 2 m up
        // in the world, enough for the whole 12 m grove.
        let mut ground = SurfaceMesh::ground(8.0, 8);
        for p in &mut ground.positions {
            p[1] += 1.0;
        }
        let specimen = Specimen::single(vec![Part::new([tags::GROUND], ground)]);
        app.world_mut()
            .entity_mut(host)
            .insert(GeneratedSpecimen(Arc::new(specimen)));
        update_until_finished(&mut app, entity);
        let placed = trees(&app, entity);
        assert!(!placed.is_empty());

        // The 0.1 m sink is 0.05 host units. The host doubles the
        // scale, so a unit tree must be drawn at half scale locally.
        for drawn in placed.values() {
            let transform = &drawn.tree.transform;
            assert!((transform.translation.y - 0.95).abs() < 1e-3);
            assert!(transform.scale.abs_diff_eq(Vec3::splat(0.5), 1e-4));
        }

        // Losing the specimen removes the trees.
        app.world_mut()
            .entity_mut(host)
            .remove::<GeneratedSpecimen>();
        app.update();
        app.update();
        assert!(trees(&app, entity).is_empty());
        assert!(app.world().entity(entity).contains::<GroveGenerating>());
    }

    #[test]
    fn a_bad_ground_cell_is_reported() {
        let mut app = grove_app();
        let ground = SurfaceMesh::ground(8.0, 2);
        let specimen = Specimen::single(vec![Part::new([tags::GROUND], ground)]);
        let host = app
            .world_mut()
            .spawn((GeneratedSpecimen(Arc::new(specimen)), Transform::default()))
            .id();
        let entity = app
            .world_mut()
            .spawn((
                GroveParams::new(small_grove(), SIZE)
                    .on_host(TagFilter::any_of([tags::GROUND]), 0.0),
                ChildOf(host),
            ))
            .id();
        app.update();
        assert!(!app.world().entity(entity).contains::<GroveGenerating>());
        assert_eq!(
            app.world().resource::<Finished>().0,
            vec![Err(GroveBuildError::BadCell)]
        );
    }

    #[test]
    fn removing_the_component_removes_the_trees() {
        let mut app = grove_app();
        let entity = app
            .world_mut()
            .spawn(GroveParams::new(small_grove(), SIZE))
            .id();
        update_until_finished(&mut app, entity);
        assert!(!trees(&app, entity).is_empty());

        app.world_mut().entity_mut(entity).remove::<GroveParams>();
        app.update();
        assert!(trees(&app, entity).is_empty());
    }

    #[test]
    fn a_grove_asset_places_trees_and_follows_its_changes() {
        let mut app = grove_app();
        let handle = app
            .world_mut()
            .resource_mut::<Assets<GroveAsset>>()
            .add(GroveAsset(EcotopeRecipe {
                key: "small".into(),
                name: "Small".into(),
                description: "".into(),
                group: "File".into(),
                ecotope: small_grove(),
            }));
        let entity = app
            .world_mut()
            .spawn(GroveParams {
                ecotope: GroveSource::Asset(handle.clone()),
                size: SIZE,
                ground: GroveGround::Flat,
            })
            .id();
        update_until_finished(&mut app, entity);
        let full = trees(&app, entity).len();
        assert!(full > 0);

        // Editing the loaded grove updates the trees.
        let sparse = scaled(0.5);
        app.world_mut()
            .resource_mut::<Assets<GroveAsset>>()
            .get_mut(&handle)
            .unwrap()
            .0
            .ecotope = sparse;
        update_until_finished(&mut app, entity);
        assert!(trees(&app, entity).len() < full);
    }

    #[test]
    fn ecotope_files_load_partial_settings() {
        // Write a partial Ecotope file into a fresh asset folder.
        let dir = std::env::temp_dir().join(format!(
            "procgena_tree_bevy_grove_assets_{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("woods.ecotope.yml"),
            "base: pine_stand\necotope:\n  default_seed: 9\n",
        )
        .unwrap();

        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin {
                file_path: dir.to_string_lossy().into_owned(),
                ..default()
            },
        ))
        .init_asset::<GroveAsset>()
        .register_asset_loader(GroveLoader);
        let handle = app
            .world()
            .resource::<AssetServer>()
            .load::<GroveAsset>("woods.ecotope.yml");
        let deadline = Instant::now() + Duration::from_secs(30);
        while !app
            .world()
            .resource::<Assets<GroveAsset>>()
            .contains(&handle)
        {
            assert!(Instant::now() < deadline, "the Ecotope file did not load");
            std::thread::sleep(Duration::from_millis(1));
            app.update();
        }
        std::fs::remove_dir_all(&dir).unwrap();

        // Omitted settings keep the base's.
        let mut expected = EcotopeRecipe::pine_stand().ecotope.clone();
        expected.default_seed = 9;

        let assets = app.world().resource::<Assets<GroveAsset>>();
        let recipe = &assets.get(&handle).unwrap().0;
        assert_eq!(recipe.ecotope, expected);
        assert_eq!(recipe.key, "woods");
    }

    /// Marks a host's own component on a promoted tree.
    #[derive(Component)]
    struct Collider;

    /// Whether `entity` has tree parts as children.
    fn has_parts(app: &App, entity: Entity) -> bool {
        let world = app.world();
        world
            .get::<Children>(entity)
            .is_some_and(|kids| kids.iter().any(|c| world.entity(c).contains::<TreePart>()))
    }

    /// A finished small grove and its trees.
    fn finished_grove(app: &mut App) -> (Entity, HashMap<CopyAddress, Drawn>) {
        let grove = app
            .world_mut()
            .spawn(GroveParams::new(small_grove(), SIZE))
            .id();
        update_until_finished(app, grove);
        let drawn = trees(app, grove);
        (grove, drawn)
    }

    /// Checks that a grove draws its fruit as attached rows: one table per
    /// variant, whose rows name slots after the variants' own, and fruit
    /// specimens shared by variants with the same fruit settings, drawn once.
    #[test]
    fn grove_fruit_is_drawn_as_rows_on_its_variants() {
        let mut app = grove_app();
        let ecotope = EcotopeRecipe::from_yaml(
            "apples",
            "ecotope:
  layers:
    orchard:
      algorithm: points
      priority: 900
      entries:
        apples: {tree: apple, variants: 2, density: 0.09}
",
        )
        .unwrap()
        .ecotope;
        let grove = app.world_mut().spawn(GroveParams::new(ecotope, SIZE)).id();
        update_until_finished(&mut app, grove);

        let world = app.world();
        let drawn = world.get::<InstanceBatch>(grove).unwrap();
        let rows = world.get::<InstancedAttached>(grove).unwrap();
        let variants = world.get::<GroveAssets>(grove).unwrap().variants().len();
        assert_eq!(variants, 2);
        assert_eq!(rows.tables.len(), variants, "one table per variant");

        // Both variants grow apples from the same fruit settings, so they
        // share one slot per fruit specimen.
        let fruit_slots = TreeRecipe::apple()
            .tree
            .fruit
            .as_ref()
            .unwrap()
            .default_slots as usize;
        assert_eq!(drawn.slots.len(), variants + fruit_slots);
        // Each row is drawn on the tree's game-level mesh or its lower
        // mesh, never on its impostor.
        for table in rows.tables.iter() {
            assert!(!table.is_empty(), "every variant bears fruit");
            let game = procgena_core_bevy::instanced::AttachedRow::steps([Step::Game]);
            let lower = procgena_core_bevy::instanced::AttachedRow::steps([Step::Lower]);
            assert!(table.iter().any(|row| row.host_steps == game));
            assert!(table.iter().all(|row| {
                (variants..drawn.slots.len()).contains(&(row.slot as usize))
                    && (row.host_steps == game || row.host_steps == lower)
            }));
        }
        for slot in &drawn.slots[variants..] {
            assert!(!slot.parts.is_empty(), "fruit slots have meshes");
        }
    }

    #[test]
    fn a_promoted_tree_is_an_ordinary_tree_until_it_is_demoted() {
        let mut app = grove_app();
        let (grove, drawn) = finished_grove(&mut app);
        let tree = drawn.values().next().unwrap().tree.clone();

        // The grove draws every tree, and an idle grove keeps its copies and
        // slots instead of uploading them again.
        let batch = |app: &App| app.world().get::<InstanceBatch>(grove).unwrap().clone();
        let trees = app
            .world()
            .get::<GroveInstances>(grove)
            .unwrap()
            .trees()
            .len();
        let before = batch(&app);
        assert_eq!(before.copies.len(), trees);
        for _ in 0..10 {
            app.update();
        }
        let idle = batch(&app);
        assert!(Arc::ptr_eq(&before.copies, &idle.copies));
        assert!(Arc::ptr_eq(&before.slots, &idle.slots));

        let promoted = app
            .world_mut()
            .spawn((PromotedTree::new(grove, tree.address), Collider))
            .id();
        app.update();

        // The grove leaves the promoted tree out, which draws itself.
        app.update();
        assert_eq!(batch(&app).copies.len(), trees - 1);

        // The entity is the grove's tree, with its parts, in the grove.
        let entity = app.world().entity(promoted);
        let assets = app.world().get::<GroveAssets>(grove).unwrap();
        let options = assets.of(&tree).options();
        assert!(matches!(entity.get::<TreeParams>(), Some(TreeParams::Options(o)) if o == options));
        assert_eq!(entity.get::<Transform>(), Some(&tree.transform));
        assert_eq!(entity.get::<ChildOf>().map(ChildOf::parent), Some(grove));
        assert!(!entity.contains::<TreeGenerating>());
        assert!(has_parts(&app, promoted));

        // The grove copy's size is its variant's diameter times its scale.
        let instances = app.world().get::<GroveInstances>(grove).unwrap();
        let copy = before.copies[instances.index_of(&tree.address).unwrap() as usize];
        let diameter = assets.of(&tree).diameter().unwrap();
        let scale = tree.transform.scale.max_element();
        assert!((copy.size - diameter * scale).abs() < 1e-5);
        assert!(copy.wind_phase > 0.0);

        // Its parts sway with the copy's wind phase and switch where the
        // copy's do, so promotion changes nothing on screen.
        let quality = app.world().resource::<LodQuality>().0;
        let nearest = part_range(&mesh_ranges(copy.size, quality)[0]).unwrap();
        let mut checked = 0;
        for child in app.world().get::<Children>(promoted).unwrap() {
            let child = app.world().entity(*child);
            let Some(part) = child.get::<TreePart>() else {
                continue;
            };
            if !matches!(part.kind, TreePartKind::Bark | TreePartKind::Leaves) {
                continue;
            }
            let tag = child.get::<MeshTag>().unwrap();
            assert_eq!(tag.value, copy.wind_phase.to_bits());
            if part.step == Step::Game {
                let range = child.get::<VisibilityRange>().unwrap();
                assert_eq!(range.end_margin, nearest.end_margin);
            }
            checked += 1;
        }
        assert!(checked > 0);

        // Demoting removes the tree but keeps the host's components.
        app.world_mut()
            .entity_mut(promoted)
            .remove::<PromotedTree>();
        app.update();
        let entity = app.world().entity(promoted);
        assert!(entity.contains::<Collider>());
        assert!(!entity.contains::<TreeParams>());
        assert!(!has_parts(&app, promoted));

        // The grove draws the tree again.
        app.update();
        assert_eq!(batch(&app).copies.len(), trees);
    }

    #[test]
    fn promoting_a_spot_without_a_tree_is_reported_and_keeps_the_entity() {
        let mut app = grove_app();
        let (grove, drawn) = finished_grove(&mut app);
        let missing = (0..)
            .map(|x| AddressPrefix::ALONE.copy(CellId::new(x, 0), 0))
            .find(|address| !drawn.contains_key(address))
            .unwrap();
        let promoted = app
            .world_mut()
            .spawn((PromotedTree::new(grove, missing), Collider))
            .id();
        app.update();
        let entity = app.world().entity(promoted);
        assert!(entity.contains::<Collider>());
        assert!(!entity.contains::<PromotedTree>() && !entity.contains::<TreeParams>());
    }

    #[test]
    fn promoted_trees_follow_their_grove() {
        let mut app = grove_app();
        let (grove, before) = finished_grove(&mut app);

        // Promote every tree.
        let promoted: Vec<(CopyAddress, Entity)> = before
            .values()
            .map(|d| {
                let id = d.tree.address;
                (id, app.world_mut().spawn(PromotedTree::new(grove, id)).id())
            })
            .collect();
        app.update();

        // Thinning the grove despawns the promoted trees whose spot emptied
        // and keeps the rest.
        let sparse = scaled(0.5);
        set_grove(&mut app, grove, sparse.clone());
        update_until_finished(&mut app, grove);
        let after = trees(&app, grove);
        let (kept, gone): (Vec<_>, Vec<_>) =
            promoted.iter().partition(|(id, _)| after.contains_key(id));
        assert!(!kept.is_empty() && !gone.is_empty());
        assert!(
            gone.iter()
                .all(|(_, e)| app.world().get_entity(*e).is_err())
        );
        assert!(kept.iter().all(|(_, e)| app.world().get_entity(*e).is_ok()));

        // A new shape for a species with promoted trees left reaches them.
        let species = after[&kept[0].0].tree.tree;
        let mut reshaped = sparse;
        replace_tree(&mut reshaped, species);
        set_grove(&mut app, grove, reshaped);
        update_until_finished(&mut app, grove);
        app.update();
        let assets = app.world().get::<GroveAssets>(grove).unwrap().clone();
        let instances = app.world().get::<GroveInstances>(grove).unwrap().clone();
        for (id, entity) in kept {
            let options = assets.of(instances.get(&id).unwrap()).options();
            let params = app.world().get::<TreeParams>(entity);
            assert!(matches!(params, Some(TreeParams::Options(o)) if o == options));
            assert!(has_parts(&app, entity));
        }
    }

    #[test]
    fn grove_trees_are_found_by_ray_and_by_distance() {
        use bevy::ecs::system::RunSystemOnce;

        let mut app = grove_app();
        let (grove, drawn) = finished_grove(&mut app);
        let target = drawn.values().next().unwrap().tree.clone();
        let base = target.transform.translation;

        let (down, up, near) = app
            .world_mut()
            .run_system_once(move |trees: GroveTrees| {
                let above = base + Vec3::Y * 100.0;
                let down = trees.ray_cast(Ray3d::new(above, Dir3::NEG_Y));
                let up = trees.ray_cast(Ray3d::new(above, Dir3::Y));
                let near: Vec<CopyAddress> =
                    trees.within(base, 3.0).map(|(_, t)| t.address).collect();
                (down, up, near)
            })
            .unwrap();

        // Straight down onto a tree hits a tree over that spot; straight up
        // from above every crown hits nothing.
        let hit = down.expect("a ray down onto a tree hits");
        assert_eq!(hit.grove, grove);
        assert!(
            hit.point.y > base.y && (hit.distance - (100.0 - hit.point.y + base.y)).abs() < 1e-3
        );
        assert!(up.is_none());

        // The trees within 3 m of the tree's base, the tree included.
        let expected: HashSet<CopyAddress> = drawn
            .values()
            .filter(|d| d.tree.transform.translation.distance(base) <= 3.0)
            .map(|d| d.tree.address)
            .collect();
        assert!(expected.contains(&target.address));
        assert_eq!(near.into_iter().collect::<HashSet<_>>(), expected);
    }

    /// Every [`GroveReady`] event's entity, in order.
    #[derive(Resource, Default)]
    struct Ready(Vec<Entity>);

    /// Spawns a [`PrepareGrove`] for `grove` and updates until it reports
    /// ready, returning its entity and the keys of the trees it holds.
    fn prepare(app: &mut App, grove: Ecotope) -> (Entity, Vec<TreeKey>) {
        app.init_resource::<Ready>().add_observer(
            |event: On<GroveReady>, mut ready: ResMut<Ready>| {
                ready.0.push(event.entity);
            },
        );
        let entity = app.world_mut().spawn(PrepareGrove::new(grove)).id();
        let deadline = Instant::now() + Duration::from_secs(60);
        app.update();
        while !app.world().resource::<Ready>().0.contains(&entity) {
            assert!(Instant::now() < deadline, "grove was not prepared");
            std::thread::sleep(Duration::from_millis(1));
            app.update();
        }
        let keys = app
            .world()
            .get::<PreparedTrees>(entity)
            .unwrap()
            .keys
            .clone();
        (entity, keys)
    }

    /// How many of `keys` are generated and cached.
    fn cached(app: &App, keys: &[TreeKey]) -> usize {
        let cache = app.world().resource::<TreeCache>();
        keys.iter()
            .filter(|key| matches!(cache.state(**key), CacheState::Ready(_)))
            .count()
    }

    #[test]
    fn grove_variants_lists_every_variant_of_every_species() {
        let grove = small_grove();
        let variants = grove_variants(&grove);
        assert_eq!(variants.len(), 4);
        let ids: HashSet<_> = variants.iter().map(|v| v.cache_key()).collect();
        assert_eq!(ids.len(), 4, "variants differ");
        assert_ne!(variants[0].default_seed, variants[1].default_seed);
        assert_eq!(
            variants[2].bark,
            procgena_tree::TreeRecipe::pine_small().tree.bark
        );
    }

    #[test]
    fn a_prepared_grove_is_placed_from_the_prepared_trees() {
        let mut app = grove_app();
        let (preparer, prepared) = prepare(&mut app, small_grove());

        // Every variant is generated; with impostors off, that's all.
        let progress = *app.world().get::<GrovePreparing>(preparer).unwrap();
        assert_eq!(progress, GrovePreparing { done: 4, total: 4 });
        assert_eq!(cached(&app, &prepared), 4);

        // The grove's trees are all among them, so nothing new is generated.
        let grove = app
            .world_mut()
            .spawn(GroveParams::new(small_grove(), SIZE))
            .id();
        update_until_finished(&mut app, grove);
        let held = app.world().get::<HeldTreeKeys>(grove).unwrap().0.clone();
        assert!(!held.is_empty());
        assert!(held.iter().all(|key| prepared.contains(key)));

        // Despawning the preparer keeps the trees the grove uses.
        app.world_mut().entity_mut(preparer).despawn();
        app.update();
        assert_eq!(cached(&app, &held), held.len());
    }

    #[test]
    fn prepared_trees_stay_cached_until_the_component_is_removed() {
        let mut app = grove_app();
        let (preparer, prepared) = prepare(&mut app, small_grove());

        // A single tree coming and going prunes the cache; the prepared
        // trees stay.
        let tree = app
            .world_mut()
            .spawn(TreeParams::recipe(TreeRecipe::bush_1()))
            .id();
        app.update();
        app.world_mut().entity_mut(tree).despawn();
        app.update();
        assert_eq!(cached(&app, &prepared), prepared.len());

        // Removing the component lets them go, and its progress with them.
        app.world_mut()
            .entity_mut(preparer)
            .remove::<PrepareGrove>();
        app.update();
        app.update();
        assert_eq!(cached(&app, &prepared), 0);
        assert!(!app.world().entity(preparer).contains::<GrovePreparing>());
    }
}
