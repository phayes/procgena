//! Generate trees in background tasks and display their game-level mesh,
//! lower mesh and impostor as child entities.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext};
use bevy::camera::primitives::{Aabb, MeshAabb};
use bevy::camera::visibility::VisibilityRange;
use bevy::math::Affine3A;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use bevy::transform::helper::TransformHelper;
use procgena_core::chain::{DistanceChain, Lod, Step, ViewScale};
use procgena_core::{LodRange, PoolId, Quality, SpecimenId};
use procgena_core_bevy::instanced::largest_scale;
use procgena_core_bevy::{LodQuality, visibility_range};
use procgena_impostor_bevy::BakeSettings;
use procgena_specimen::{GeneratedSpecimen, Specimen};
use procgena_tree::{
    ClusterPart, LodDetail, MeshBuffers, OptionsError, TextureSize, Tree, TreeCacheKey, TreeMesh,
    TreeOptions, TreeRecipe, TrellisWire,
};

use crate::clusters::{
    BuiltClusters, ClusterImpostors, TreeClusters, add_meshes, build_clusters, single_tree_clusters,
};
use crate::impostor::{ImpostorShown, TreeImpostorAssets};
use crate::material::{
    BarkTextures, LeafTextures, TreeMaterial, bark_material, flower_material, fruit_material,
    leaf_material, trellis_material,
};
use crate::material_key::{BarkKey, LeafKey, TrellisKey};
use crate::mesh::{bark_mesh, cluster_mesh, leaf_mesh};
use crate::wind::Wind;

/// A generated tree positioned by this entity's transform.
///
/// Add this component to an entity after installing [`TreePlugin`](crate::TreePlugin).
/// The tree appears when background generation finishes, as bark and leaf
/// children for each drawing step: its game-level mesh, its lower mesh and,
/// once baked, its impostor, each shown at the sizes on screen the shared
/// [`DistanceChain`] gives it. Visible trellis wires get their own children.
/// [`TreeOptions::game_level`] sets the game-level mesh's detail; the lower
/// mesh is derived from it.
/// Trees with identical options share meshes and materials. Once the parts
/// spawn, the entity also gets a [`GeneratedSpecimen`] describing the tree's
/// meshes, which other generators, such as clumps of snow or moss, grow on.
/// Changing this component rebuilds its parts; removing it despawns the
/// generated children and removes the [`GeneratedSpecimen`].
#[derive(Component, Debug, Clone, PartialEq)]
#[require(Transform, Visibility)]
pub enum TreeParams {
    /// Generate from options supplied in memory. Use [`TreeParams::new`] to wrap owned options.
    Options(Arc<TreeOptions>),
    /// Load a recipe from a `.tree.yml` file and build its options.
    /// The tree waits for the asset to load and rebuilds when Bevy reports it modified.
    /// Live file edits require Bevy asset watching to be enabled.
    Asset(Handle<TreeRecipeAsset>),
}

impl TreeParams {
    /// Creates a tree component from options. Generation starts after it is spawned.
    pub fn new(options: TreeOptions) -> Self {
        Self::Options(Arc::new(options))
    }

    /// Creates a tree component using the settings of a recipe.
    pub fn recipe(recipe: &TreeRecipe) -> Self {
        Self::new(recipe.tree.clone())
    }
}

/// A tree recipe loaded from a `.tree.yml` file for [`TreeParams::Asset`].
///
/// The file can name another recipe as its `base` and give only what
/// differs, and name its fruit and flowers by recipe. It is read through the
/// app's [`AssetLibrary`](procgena_core_bevy::AssetLibrary), so these may
/// be built-in recipes or the library's project recipes. Its key is the
/// file name without `.tree.yml`. Files with unknown or out-of-range
/// settings, or that name a recipe the library doesn't have, fail to load.
#[derive(Asset, TypePath, Debug, Clone, PartialEq)]
pub struct TreeRecipeAsset(pub TreeRecipe);

/// Identifies a generated child entity that draws one part of a [`TreeParams`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TreePart {
    /// Which drawing step this part belongs to. Trellis wires and clusters
    /// use [`Step::Game`].
    pub step: Step,
    /// The geometry drawn by this child entity.
    pub kind: TreePartKind,
}

/// Parts that can be drawn as children of a tree entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TreePartKind {
    /// The trunk and branches, drawn together.
    Bark,
    /// The tree's leaves, drawn together.
    Leaves,
    /// The tree's fruit and flower clusters. One child draws them all
    /// through the shared instanced renderer of `procgena_core_bevy` (an
    /// `InstanceBatch` with its `InstancedAttached`): each cluster is
    /// drawn at the step its own size on screen gives, until the tree's
    /// impostor takes over. Its step is [`Step::Game`].
    Clusters,
    /// A single support wire for a trellis.
    Trellis,
    /// The tree's impostor: one quad showing a baked view of the tree,
    /// drawn when the tree is small on screen; see
    /// [`TreePlugin::impostor`](crate::TreePlugin::impostor).
    Impostor,
}

/// Loads `.tree.yml` recipe files through the app's recipe library, which
/// finds the recipes a file names, rejecting text that isn't a recipe file
/// and unknown or out-of-range settings.
#[derive(Debug, TypePath)]
pub(crate) struct TreeRecipeLoader {
    /// The app's library, as it is when a load starts.
    pub(crate) library: procgena_core_bevy::LoaderLibrary,
}

impl AssetLoader for TreeRecipeLoader {
    type Asset = TreeRecipeAsset;
    type Settings = ();
    type Error = BevyError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        context: &mut LoadContext<'_>,
    ) -> Result<TreeRecipeAsset, BevyError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let file_name = context
            .path()
            .path()
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let key = file_name.strip_suffix(".tree.yml").unwrap_or(file_name);
        let recipe = self
            .library
            .get()
            .read::<TreeRecipe>(key, std::str::from_utf8(&bytes)?)?;
        Ok(TreeRecipeAsset(recipe))
    }

    fn extensions(&self) -> &[&str] {
        &["tree.yml"]
    }
}

/// Bark resolution with textures enabled. Use 1k at the game level
/// and 512 for the lower mesh.
pub(crate) fn bark_texture_size(step: Step) -> TextureSize {
    match step {
        Step::Game => TextureSize::Size1k,
        Step::Lower | Step::Impostor => TextureSize::Size512,
    }
}

/// Texture location and format, and the impostors, copied from the plugin
/// configuration.
#[derive(Resource, Debug, Clone)]
pub(crate) struct SpawnSettings {
    pub textures: bool,
    pub card_root: String,
    pub card_compression: procgena_tree::TextureCompression,

    pub impostor: Option<BakeSettings>,
    /// How fruit and flower clusters' impostors are baked. They are drawn
    /// once the tree's own impostor is baked; unused without it.
    pub fruit_impostor: Option<BakeSettings>,
}

/// The fade bands of each step of the shared [`DistanceChain`], by
/// [`Step::index`], for a copy `size` metres across (its bounding-sphere
/// diameter) seen through a [`ViewScale::DEFAULT`] camera at `quality`.
pub(crate) fn chain_ranges(size: f32, quality: Quality) -> [LodRange; 3] {
    let factor = DistanceChain::factor(size, ViewScale::DEFAULT);
    DistanceChain::DEFAULT.ranges(factor, quality)
}

/// The fade bands of the game-level and lower meshes of a tree with no
/// impostor: like [`chain_ranges`], but the lower mesh is drawn on until the
/// cull, where the impostor would have ended.
pub(crate) fn mesh_ranges(size: f32, quality: Quality) -> [LodRange; 2] {
    let [game, lower, impostor] = chain_ranges(size, quality);
    let lower = LodRange {
        fade_in: lower.fade_in,
        fade_out: impostor.fade_out,
    };
    [game, lower]
}

/// The size a tree copy's steps switch by: `diameter`, the tree's
/// bounding-sphere diameter as built, times the largest scale of
/// `transform`, as the shared renderer measures it for the tree's clusters.
pub(crate) fn copy_size(diameter: f32, transform: &Affine3A) -> f32 {
    diameter * largest_scale(transform)
}

/// The [`copy_size`] a tree's fade bands were last worked out for.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct RangedSize(pub(crate) f32);

/// Works out the fade bands of finished trees again when they are scaled, so
/// their parts switch where their clusters do.
#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub(crate) fn resize_ranges(
    mut commands: Commands,
    mut trees: Query<
        (
            &TreeKey,
            &GlobalTransform,
            &Children,
            &mut RangedSize,
            Has<ImpostorShown>,
        ),
        Changed<GlobalTransform>,
    >,
    parts: Query<&TreePart>,
    cache: Res<TreeCache>,
    quality: Res<LodQuality>,
) {
    for (key, transform, children, mut ranged, impostor) in &mut trees {
        let CacheState::Ready(generated) = cache.state(*key) else {
            continue;
        };
        let size = copy_size(generated.diameter(), &transform.affine());
        if (size - ranged.0).abs() <= 1e-4 * ranged.0 {
            continue;
        }
        ranged.0 = size;

        // Clusters follow the scale by themselves, and trellis wires are
        // drawn at every distance.
        let chain = chain_ranges(size, quality.0);
        let meshes = mesh_ranges(size, quality.0);
        let ranges = if impostor { &chain[..] } else { &meshes[..] };
        for &child in children {
            let Ok(part) = parts.get(child) else {
                continue;
            };
            if matches!(part.kind, TreePartKind::Trellis | TreePartKind::Clusters) {
                continue;
            }
            if let Some(range) = ranges.get(part.step.index()).and_then(part_range) {
                commands.entity(child).insert(range);
            }
        }
    }
}

/// The wind phase, from 0 to 1, of a tree drawn on its own. Trees without
/// it sway with phase 0.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct TreeWindPhase(pub(crate) f32);

/// The tree's [`TreeOptions::cache_key`], used to find shared generation
/// results. Entities with the same key reuse one [`Generated`] entry.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct TreeKey(TreeCacheKey);

impl TreeKey {
    /// An id that tells this tree from every other, for finding its stored
    /// data. A tree built on its own has no slot in a World's pool, so the
    /// id holds the tree's own seed (its options' `default_seed`) in place
    /// of a base seed, with slot 0. The tree doesn't grow from the id's
    /// [`SpecimenId::seed`].
    pub(crate) fn specimen_id(self) -> SpecimenId {
        SpecimenId::new(self.0.seed as u32, self.0.pool, 0)
    }

    /// The kind and content hash of the tree's settings, leaving out its
    /// seed and detail.
    pub(crate) fn settings(self) -> PoolId {
        self.0.pool
    }

    /// The seed the tree is grown from: its options' `default_seed`.
    pub(crate) fn seed(self) -> u32 {
        self.0.seed as u32
    }

    /// The hash of the game levels of the tree and its attached fruit,
    /// which fix its meshes but not its specimen id.
    pub(crate) fn detail(self) -> u64 {
        self.0.detail
    }
}

/// Present on a [`TreeParams`] entity while its tree is being prepared.
///
/// The plugin adds this whenever a tree is spawned or its [`TreeParams`] changes,
/// and removes it once the tree's parts have been spawned or generation has
/// failed. A [`TreeFinished`] event is triggered at the same moment. While a
/// `.tree.yml` asset has not loaded yet, the marker stays on.
#[derive(Component, Debug, Default)]
pub struct TreeGenerating;

/// Triggered on a [`TreeParams`] entity when preparing its tree ends.
///
/// Observe it on the entity, or globally, to learn when a new or changed tree
/// has appeared. On success the tree's [`TreePart`] children are queued with
/// the same commands, so they exist once this frame's commands have run.
#[derive(EntityEvent, Debug, Clone, PartialEq)]
pub struct TreeFinished {
    /// The tree entity.
    pub entity: Entity,
    /// `Ok` when the parts were spawned, or why the options were rejected.
    pub result: Result<(), OptionsError>,
}

/// A part’s Bevy mesh and its bounds.
pub(crate) struct PartMesh<M> {
    pub(crate) mesh: M,
    /// Bounds of the part, in tree coordinates. Wind sway is not included.
    pub(crate) extent: Aabb,
}

/// Meshes produced by a background task for one mesh step; each is absent
/// when the step has no triangles of that kind.
struct LevelMeshes {
    bark: Option<PartMesh<Mesh>>,
    leaves: Option<PartMesh<Mesh>>,
}

/// What a background task generates for one tree.
struct TaskMeshes {
    /// The game-level mesh, then the lower mesh.
    levels: [LevelMeshes; 2],
    /// The details the two meshes were built at.
    lod: Lod<LodDetail>,
    /// The game-level mesh's [`TreeMesh::bounding_diameter`].
    diameter: f32,
    /// The tree as a tagged specimen.
    specimen: Arc<Specimen>,
    /// The cluster specimens and tables, drawn instanced.
    clusters: Vec<BuiltClusters>,
    /// The game-level mesh's fruit and flowers, each merged into one mesh,
    /// for the impostor bake only; empty without an impostor.
    baked_clusters: Vec<(ClusterPart, Mesh)>,
}

/// A generated tree, or the validation error that prevented generation.
type TaskOutput = Result<TaskMeshes, OptionsError>;

/// Mesh handles and materials for one mesh step.
struct LevelAssets {
    /// Bark mesh, absent when this step contains no bark triangles.
    bark: Option<PartMesh<Handle<Mesh>>>,
    /// Leaf mesh, absent when this step contains no leaf triangles.
    leaves: Option<PartMesh<Handle<Mesh>>>,
    /// Bark material for this step's image size, shared by trees with
    /// matching bark settings.
    bark_material: Handle<TreeMaterial>,
    /// Leaf material, shared by both steps and by trees with matching leaf
    /// settings.
    leaf_material: Handle<TreeMaterial>,
}

/// Meshes and materials reused by trees with identical options.
pub(crate) struct Generated {
    /// The game-level mesh, then the lower mesh.
    levels: [LevelAssets; 2],
    /// The details the two meshes were built at, which also choose the
    /// clusters each one keeps.
    pub(crate) lod: Lod<LodDetail>,
    /// The game-level mesh's bounding-sphere diameter, in metres.
    diameter: f32,
    /// The tree's fruit and flower cluster specimens and tables.
    pub(crate) clusters: Vec<TreeClusters>,
    /// The game-level mesh's fruit and flowers, merged, with their
    /// materials, for the impostor bake only.
    pub(crate) baked_clusters: Vec<(Handle<Mesh>, Handle<TreeMaterial>)>,
    /// One cylinder mesh and material shared by all wires, plus each wire's placement.
    pub(crate) trellis: Option<(Handle<Mesh>, Handle<StandardMaterial>, Vec<Transform>)>,
    /// The tree as a tagged specimen, shared by every tree with these options.
    pub(crate) specimen: Arc<Specimen>,
    /// The texture recipe its bark is painted with, when textures are on.
    pub(crate) bark_kind: String,
    /// The leaf kind its cards are drawn from, when textures are on.
    pub(crate) leaf_kind: String,
}

impl Generated {
    /// A sphere around every mesh part at both steps, in the tree's own
    /// coordinates, enlarged by `allowance` for wind sway; a point at the
    /// origin for a tree with no parts.
    pub(crate) fn bounds(&self, allowance: f32) -> (Vec3, f32) {
        let (min, max) = self.parts().map(|(_, _, part, _)| part.extent).fold(
            (Vec3::INFINITY, Vec3::NEG_INFINITY),
            |(min, max), aabb: Aabb| (min.min(aabb.min().into()), max.max(aabb.max().into())),
        );
        if min.x > max.x {
            return (Vec3::ZERO, 0.0);
        }
        let center = (min + max) / 2.0;
        (center, (max - center).length() * allowance)
    }

    /// Every mesh part of both mesh steps, game level first, with its
    /// material. Trellis wires and clusters are not included.
    pub(crate) fn parts(
        &self,
    ) -> impl Iterator<
        Item = (
            Step,
            TreePartKind,
            &PartMesh<Handle<Mesh>>,
            &Handle<TreeMaterial>,
        ),
    > {
        [Step::Game, Step::Lower]
            .into_iter()
            .zip(&self.levels)
            .flat_map(move |(step, level)| {
                [
                    (TreePartKind::Bark, &level.bark, &level.bark_material),
                    (TreePartKind::Leaves, &level.leaves, &level.leaf_material),
                ]
                .into_iter()
                .filter_map(move |(kind, mesh, material)| {
                    Some((step, kind, mesh.as_ref()?, material))
                })
            })
    }

    /// The tree's size before it is scaled, in metres: the bounding-sphere
    /// diameter of its game-level mesh, which its steps switch by.
    pub(crate) fn diameter(&self) -> f32 {
        self.diameter
    }
}

enum Entry {
    Pending(Task<TaskOutput>, Arc<TreeOptions>),
    Ready(Arc<Generated>),
    Failed(OptionsError),
}

/// Where a tree's generation stands in the [`TreeCache`].
pub(crate) enum CacheState<'a> {
    /// Still generating, or never requested.
    Pending,
    Ready(&'a Arc<Generated>),
    /// Generation failed; the error has been logged.
    Failed,
}

/// Reuses generated trees when their options match. Trees with different shapes
/// can still share texture images and materials (surface colour, texture and shine)
/// when those settings match, avoiding duplicate assets.
#[derive(Resource, Default)]
pub(crate) struct TreeCache {
    trees: HashMap<TreeKey, Entry>,
    bark_textures: HashMap<(String, TextureSize), BarkTextures>,
    /// Leaf images by leaf kind.
    leaf_textures: HashMap<String, LeafTextures>,
    bark_materials: HashMap<BarkKey, Handle<TreeMaterial>>,
    leaf_materials: HashMap<LeafKey, Handle<TreeMaterial>>,
    trellis_materials: HashMap<TrellisKey, Handle<StandardMaterial>>,
    /// Shared fruit appearance, retained even when no trees use it.
    fruit_material: Option<Handle<TreeMaterial>>,
    /// Shared flower appearance, retained even when no trees use it.
    flower_material: Option<Handle<TreeMaterial>>,
    /// Each generated tree's impostor, once baked, from the shared
    /// [`Impostors`](procgena_impostor_bevy::Impostors) cache.
    impostors: HashMap<TreeKey, TreeImpostorAssets>,
}

impl TreeCache {
    /// Starts generating a tree with `options` in the background unless one
    /// is cached or generating already, and returns its key.
    pub(crate) fn request(
        &mut self,
        options: &Arc<TreeOptions>,
        settings: &SpawnSettings,
    ) -> TreeKey {
        let key = TreeKey(options.cache_key());
        self.trees.entry(key).or_insert_with(|| {
            let bake = settings.impostor.is_some();
            let task_options = options.clone();
            let task =
                AsyncComputeTaskPool::get().spawn(async move { generate(&task_options, bake) });
            Entry::Pending(task, options.clone())
        });
        key
    }

    /// Generated trees whose impostor isn't ready yet.
    pub(crate) fn ready_without_impostor(&self) -> Vec<(TreeKey, Arc<Generated>)> {
        self.trees
            .iter()
            .filter(|(key, _)| !self.impostors.contains_key(key))
            .filter_map(|(key, entry)| match entry {
                Entry::Ready(generated) => Some((*key, generated.clone())),
                _ => None,
            })
            .collect()
    }

    /// Keeps the baked impostor of `key`, if the tree is still cached.
    pub(crate) fn impostor_ready(&mut self, key: TreeKey, assets: TreeImpostorAssets) {
        if self.trees.contains_key(&key) {
            self.impostors.insert(key, assets);
        }
    }

    /// The impostor of `key`, once baked.
    pub(crate) fn impostor(&self, key: TreeKey) -> Option<&TreeImpostorAssets> {
        self.impostors.get(&key)
    }

    /// How the tree with `key` stands.
    pub(crate) fn state(&self, key: TreeKey) -> CacheState<'_> {
        match self.trees.get(&key) {
            Some(Entry::Ready(generated)) => CacheState::Ready(generated),
            Some(Entry::Failed(_)) => CacheState::Failed,
            Some(Entry::Pending(..)) | None => CacheState::Pending,
        }
    }
}

/// Removes generated children when a tree changes or loses its [`TreeParams`] component.
/// Changed trees are marked to generate replacement parts; unrelated children are kept.
pub(crate) fn reset_changed_trees(
    mut commands: Commands,
    changed: Query<(Entity, Option<&Children>), Changed<TreeParams>>,
    mut removed: RemovedComponents<TreeParams>,
    children: Query<&Children>,
    parts: Query<(), With<TreePart>>,
) {
    let despawn_parts = |commands: &mut Commands, kids: Option<&Children>| {
        for &child in kids.into_iter().flatten() {
            if parts.contains(child) {
                commands.entity(child).despawn();
            }
        }
    };
    for (entity, kids) in &changed {
        despawn_parts(&mut commands, kids);
        commands
            .entity(entity)
            .remove::<(TreeKey, GeneratedSpecimen, ImpostorShown)>()
            .insert(TreeGenerating);
    }
    for entity in removed.read() {
        despawn_parts(&mut commands, children.get(entity).ok());
        if let Ok(mut entity) = commands.get_entity(entity) {
            entity.remove::<(TreeKey, TreeGenerating, GeneratedSpecimen, ImpostorShown)>();
        }
    }
}

/// Marks trees for rebuilding when Bevy reports a change to their recipe asset.
pub(crate) fn reload_modified_options(
    mut events: MessageReader<AssetEvent<TreeRecipeAsset>>,
    mut trees: Query<&mut TreeParams>,
) {
    for event in events.read() {
        if let AssetEvent::Modified { id } = event {
            for mut tree in &mut trees {
                if matches!(&*tree, TreeParams::Asset(handle) if handle.id() == *id) {
                    tree.set_changed();
                }
            }
        }
    }
}

/// Selects trees still waiting for an options key, including assets that have not loaded.
type AwaitingKey = (With<TreeGenerating>, Without<TreeKey>);

/// Assigns an options key to each waiting tree and starts a background task only
/// when those options are not already cached.
pub(crate) fn start_generation(
    mut commands: Commands,
    waiting: Query<(Entity, &TreeParams), AwaitingKey>,
    options_assets: Res<Assets<TreeRecipeAsset>>,
    settings: Res<SpawnSettings>,
    mut cache: ResMut<TreeCache>,
) {
    for (entity, tree) in &waiting {
        let options = match tree {
            TreeParams::Options(options) => options.clone(),
            TreeParams::Asset(handle) => match options_assets.get(handle) {
                Some(asset) => Arc::new(asset.0.tree.clone()),
                None => continue,
            },
        };
        let key = cache.request(&options, &settings);
        commands.entity(entity).insert(key);
    }
}

/// Generates the tree's game-level and lower meshes from one skeleton, and
/// its fruit and flower clusters. With `bake`, the game-level mesh's
/// clusters are also merged for the impostor bake.
fn generate(options: &TreeOptions, bake: bool) -> TaskOutput {
    let tree = Tree::new(options.clone())?;
    let lod = tree.lod();
    let (options, skeleton, game) = tree.into_parts();
    let lower = skeleton.mesh(&options, &lod.lower);
    let meshes = Lod { game, lower };
    let specimen = Arc::new(skeleton.specimen(&lod, &meshes));

    let part = |buffers: &MeshBuffers, convert: &dyn Fn(&MeshBuffers) -> Mesh| {
        (!buffers.indices.is_empty()).then(|| {
            let mesh = convert(buffers);
            let extent = mesh.get_aabb().unwrap_or_default();
            PartMesh { mesh, extent }
        })
    };
    let levels = [&meshes.game, &meshes.lower].map(|mesh: &TreeMesh| LevelMeshes {
        bark: part(&mesh.branches, &|b| bark_mesh(b, &options.bark)),
        leaves: part(&mesh.leaves, &leaf_mesh),
    });

    // The game level's clusters, merged as that mesh composes them.
    let game = &meshes.game;
    let baked_clusters = if bake {
        [
            (ClusterPart::Fruit, &game.fruit),
            (ClusterPart::Flowers, &game.flowers),
        ]
        .into_iter()
        .filter(|(_, buffers)| !buffers.indices.is_empty())
        .map(|(part, buffers)| (part, cluster_mesh(buffers)))
        .collect()
    } else {
        Vec::new()
    };
    Ok(TaskMeshes {
        levels,
        lod,
        diameter: game.bounding_diameter(),
        specimen,
        clusters: build_clusters(&skeleton),
        baked_clusters,
    })
}

/// Collects completed tasks and registers shared meshes and materials.
/// Invalid options are logged and cached as a failed result.
pub(crate) fn finish_generation(
    mut cache: ResMut<TreeCache>,
    settings: Res<SpawnSettings>,
    wind: Res<Wind>,
    (asset_server, procedural, library): procgena_texture_bevy::Sources,
    mut meshes: ResMut<Assets<Mesh>>,
    mut tree_materials: ResMut<Assets<TreeMaterial>>,
    mut standard_materials: ResMut<Assets<StandardMaterial>>,
) {
    let cache = &mut *cache;
    for entry in cache.trees.values_mut() {
        let Entry::Pending(task, options) = entry else {
            continue;
        };
        let Some(output) = block_on(poll_once(task)) else {
            continue;
        };
        let TaskMeshes {
            levels,
            lod,
            diameter,
            specimen,
            clusters,
            baked_clusters,
        } = match output {
            Ok(generated) => generated,
            Err(error) => {
                error!("procgena_tree_bevy: cannot generate tree: {error}");
                *entry = Entry::Failed(error);
                continue;
            }
        };

        // Share matching materials across trees and their two mesh steps:
        // bark at the step's image size, and one leaf material for both.
        // Reuse texture images; with textures disabled, use plain colours.
        let key = LeafKey::new(&options.leaves, settings.textures);
        let leaves = cache
            .leaf_materials
            .entry(key)
            .or_insert_with(|| {
                let textures = settings.textures.then(|| {
                    let kind = &options.leaves.kind;
                    cache
                        .leaf_textures
                        .entry(kind.clone())
                        .or_insert_with(|| {
                            LeafTextures::load(
                                &asset_server,
                                &settings.card_root,
                                kind,
                                settings.card_compression,
                            )
                        })
                        .clone()
                });
                tree_materials.add(leaf_material(&options.leaves, textures.as_ref(), wind.0))
            })
            .clone();
        let [game, lower] = levels;
        let level_assets = [(Step::Game, game), (Step::Lower, lower)].map(|(step, l)| {
            let size = settings.textures.then(|| bark_texture_size(step));
            let key = BarkKey::new(&options.bark, size);
            let bark = cache.bark_materials.entry(key).or_insert_with(|| {
                let textures = size.map(|size| {
                    cache
                        .bark_textures
                        .entry((options.bark.kind.clone(), size))
                        .or_insert_with(|| {
                            let [color, normal, roughness] = procgena_texture_bevy::generate(
                                procedural.as_deref(),
                                library.as_deref(),
                                &asset_server,
                                &options.bark.kind,
                                size.as_str(),
                                procgena_texture_bevy::Layout::Orm,
                            );
                            BarkTextures {
                                color,
                                normal,
                                roughness,
                            }
                        })
                        .clone()
                });
                tree_materials.add(bark_material(&options.bark, textures.as_ref(), wind.0))
            });
            let mut add = |part: Option<PartMesh<Mesh>>| {
                part.map(|p| PartMesh {
                    mesh: meshes.add(p.mesh),
                    extent: p.extent,
                })
            };
            LevelAssets {
                bark: add(l.bark),
                leaves: add(l.leaves),
                bark_material: bark.clone(),
                leaf_material: leaves.clone(),
            }
        });

        // All trees share one fruit material and one flower material because
        // these surface settings do not vary between trees.
        let fruit = cache
            .fruit_material
            .get_or_insert_with(|| tree_materials.add(fruit_material(wind.0)))
            .clone();
        let flowers = cache
            .flower_material
            .get_or_insert_with(|| tree_materials.add(flower_material(wind.0)))
            .clone();
        let trellis = (options.trellis.enabled && options.trellis.visible).then(|| {
            let wires = options.trellis.wires();
            let material = cache
                .trellis_materials
                .entry(TrellisKey::new(&options.trellis))
                .or_insert_with(|| standard_materials.add(trellis_material(&options.trellis)))
                .clone();
            (
                meshes.add(Cylinder::new(options.trellis.cylinder_radius, 1.0)),
                material,
                wires.iter().map(wire_transform).collect(),
            )
        });
        let material = |part| match part {
            ClusterPart::Fruit => fruit.clone(),
            ClusterPart::Flowers => flowers.clone(),
        };
        let baked_clusters = baked_clusters
            .into_iter()
            .map(|(part, mesh)| (meshes.add(mesh), material(part)))
            .collect();
        let clusters = add_meshes(clusters, &mut meshes, material);
        let generated = Generated {
            levels: level_assets,
            lod,
            diameter,
            clusters,
            baked_clusters,
            trellis,
            specimen,
            bark_kind: options.bark.kind.clone(),
            leaf_kind: options.leaves.kind.clone(),
        };
        *entry = Entry::Ready(Arc::new(generated));
    }
}

/// Bevy's visibility range for a part drawn over `range`, or `None` for a
/// part drawn at every distance.
pub(crate) fn part_range(range: &LodRange) -> Option<VisibilityRange> {
    (!range.is_always()).then(|| visibility_range(range))
}

/// Positions, rotates and stretches a unit-height cylinder to connect a wire's endpoints.
fn wire_transform(wire: &TrellisWire) -> Transform {
    let span = wire.end - wire.start;
    Transform {
        translation: (wire.start + wire.end) / 2.0,
        rotation: Quat::from_rotation_arc(Vec3::Y, span.normalize_or(Vec3::Y)),
        scale: Vec3::new(1.0, span.length(), 1.0),
    }
}

/// Adds child entities once a waiting tree's assets are ready, with fade
/// bands for the tree's size and the [`LodQuality`] in use then.
/// Stops waiting after a failed generation attempt. Either way, triggers [`TreeFinished`].
pub(crate) fn spawn_parts(
    mut commands: Commands,
    waiting: Query<(Entity, &TreeKey, Option<&TreeWindPhase>), With<TreeGenerating>>,
    transforms: TransformHelper,
    cache: Res<TreeCache>,
    settings: Res<SpawnSettings>,
    quality: Res<LodQuality>,
) {
    for (entity, key, phase) in &waiting {
        let result = match cache.trees.get(key) {
            Some(Entry::Ready(generated)) => {
                // Drawn without the impostor until `show_impostors` adds it.
                let specimen = key.specimen_id();
                let transform = transforms.compute_global_transform(entity).ok();
                let copy = SingleTree::new(generated, transform, phase);
                let ranges = mesh_ranges(copy.size, quality.0);
                spawn_tree_parts(&mut commands, entity, generated, &ranges, copy);
                let clusters = SingleTreeClusters {
                    specimen,
                    impostor: None,
                    copy,
                };
                spawn_clusters(&mut commands, entity, generated, &settings, clusters);
                commands.entity(entity).insert((
                    GeneratedSpecimen(generated.specimen.clone()),
                    RangedSize(copy.size),
                ));
                Ok(())
            }
            Some(Entry::Failed(error)) => Err(error.clone()),
            Some(Entry::Pending(..)) | None => continue,
        };
        commands.entity(entity).remove::<TreeGenerating>();
        commands.trigger(TreeFinished { entity, result });
    }
}

/// How much a single tree's bounding sphere is enlarged to cover wind sway.
const SWAY_ALLOWANCE: f32 = 1.15;

/// How a tree drawn on its own is drawn as a copy: the size its steps
/// switch by, and its wind phase.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SingleTree {
    /// The tree's bounding-sphere diameter as built times the largest scale
    /// it is drawn at.
    pub(crate) size: f32,
    /// From 0 to 1; see [`TreeWindPhase`].
    pub(crate) wind_phase: f32,
}

impl SingleTree {
    /// The tree `generated`, placed with `transform` (unscaled without one)
    /// and swaying with `phase` (0 without one).
    pub(crate) fn new(
        generated: &Generated,
        transform: Option<GlobalTransform>,
        phase: Option<&TreeWindPhase>,
    ) -> Self {
        Self {
            size: copy_size(
                generated.diameter(),
                &transform.unwrap_or_default().affine(),
            ),
            wind_phase: phase.map_or(0.0, |p| p.0),
        }
    }
}

/// What a single tree's fruit and flower clusters are drawn with.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SingleTreeClusters<'a> {
    /// The tree's specimen id.
    pub(crate) specimen: SpecimenId,
    /// The tree's baked impostor, once it is shown: the tree's steps then
    /// end in it, so clusters stop where it fades in, and clusters with a
    /// baked impostor of their own draw it when they are small on screen.
    pub(crate) impostor: Option<&'a TreeImpostorAssets>,
    /// The tree as a copy.
    pub(crate) copy: SingleTree,
}

/// Spawns the child that draws `tree`'s fruit and flower clusters, if it
/// grows any.
pub(crate) fn spawn_clusters(
    commands: &mut Commands,
    tree: Entity,
    generated: &Generated,
    settings: &SpawnSettings,
    clusters: SingleTreeClusters<'_>,
) {
    let impostors = clusters.impostor.and_then(|assets| {
        settings.fruit_impostor?;
        Some(ClusterImpostors {
            quad: &assets.quad,
            baked: &assets.clusters,
        })
    });
    let Some((batch, attached)) = single_tree_clusters(
        &generated.clusters,
        &generated.lod,
        clusters.specimen,
        clusters.impostor.is_some(),
        generated.bounds(SWAY_ALLOWANCE),
        // The clusters are the tree's children, so its scale is applied when
        // they are drawn.
        SingleTree {
            size: generated.diameter(),
            ..clusters.copy
        },
        impostors,
    ) else {
        return;
    };
    commands.spawn((
        TreePart {
            step: Step::Game,
            kind: TreePartKind::Clusters,
        },
        batch,
        attached,
        ChildOf(tree),
    ));
}

/// Spawns `tree`'s bark, leaf and trellis parts, each mesh step drawn over
/// its fade bands in `ranges`, swaying as `copy`.
fn spawn_tree_parts(
    commands: &mut Commands,
    tree: Entity,
    generated: &Generated,
    ranges: &[LodRange; 2],
    copy: SingleTree,
) {
    for (step, kind, mesh, material) in generated.parts() {
        // The tree shaders read the wind phase from the mesh tag, as the
        // shared renderer writes it for attached fruit's copies.
        let mut part = commands.spawn((
            TreePart { step, kind },
            Mesh3d(mesh.mesh.clone()),
            MeshMaterial3d(material.clone()),
            MeshTag::with_type::<TreeWindPhase>(copy.wind_phase.to_bits()),
            ChildOf(tree),
        ));
        if let Some(range) = part_range(&ranges[step.index()]) {
            part.insert(range);
        }
    }
    if let Some((mesh, material, transforms)) = &generated.trellis {
        for transform in transforms {
            commands.spawn((
                TreePart {
                    step: Step::Game,
                    kind: TreePartKind::Trellis,
                },
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                *transform,
                ChildOf(tree),
            ));
        }
    }
}

/// Removes unused tree generation entries and their unneeded bark, leaf and
/// trellis materials. Their shapes and materials can be freed when nothing else
/// references them. Texture images and shared fruit and flower materials stay
/// cached for reuse.
pub(crate) fn prune_cache(
    mut removed: RemovedComponents<TreeKey>,
    keys: Query<&TreeKey>,
    mut cache: ResMut<TreeCache>,
) {
    if removed.read().count() == 0 {
        return;
    }
    let used: HashSet<&TreeKey> = keys.iter().collect();
    cache.trees.retain(|key, _| used.contains(key));

    // Drop the impostors of trees no longer cached. Bakes already started
    // finish, and stay in the shared cache.
    let cache = &mut *cache;
    cache
        .impostors
        .retain(|key, _| cache.trees.contains_key(key));

    // Preserve materials referenced by the generated trees still in the cache.
    let mut drawn = HashSet::new();
    let mut wires = HashSet::new();
    for entry in cache.trees.values() {
        let Entry::Ready(generated) = entry else {
            continue;
        };
        for level in &generated.levels {
            drawn.insert(level.bark_material.id());
            drawn.insert(level.leaf_material.id());
        }
        if let Some((_, material, _)) = &generated.trellis {
            wires.insert(material.id());
        }
    }
    cache.bark_materials.retain(|_, m| drawn.contains(&m.id()));
    cache.leaf_materials.retain(|_, m| drawn.contains(&m.id()));
    cache
        .trellis_materials
        .retain(|_, m| wires.contains(&m.id()));
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    /// Results of every [`TreeFinished`] event, in order.
    #[derive(Resource, Default)]
    struct Finished(Vec<Result<(), OptionsError>>);

    /// Creates a test app with the spawn systems and no impostors, without
    /// rendering or loading textures.
    fn spawn_app() -> App {
        spawn_app_with(AssetPlugin::default())
    }

    /// Like [`spawn_app`], reading asset files as configured by `assets`,
    /// with the tree recipe loader and the app's library of trees, fruit
    /// and flowers.
    fn spawn_app_with(assets: AssetPlugin) -> App {
        use procgena_core_bevy::AssetLibrary;
        use procgena_tree::procgena_fruit::{FlowerRecipe, FruitRecipe};

        let mut app = App::new();
        AssetLibrary::register::<TreeRecipe>(&mut app);
        AssetLibrary::register::<FruitRecipe>(&mut app);
        AssetLibrary::register::<FlowerRecipe>(&mut app);
        let library = AssetLibrary::loader_library(&mut app);
        app.add_plugins((MinimalPlugins, assets))
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .init_asset::<TreeMaterial>()
            .init_asset::<TreeRecipeAsset>()
            .register_asset_loader(TreeRecipeLoader { library })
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
                    reset_changed_trees,
                    start_generation,
                    finish_generation,
                    spawn_parts,
                )
                    .chain(),
            )
            .add_observer(|event: On<TreeFinished>, mut finished: ResMut<Finished>| {
                finished.0.push(event.result.clone());
            });
        app
    }

    /// Updates the app until `tree` loses [`TreeGenerating`].
    fn update_until_finished(app: &mut App, tree: Entity) {
        let deadline = Instant::now() + Duration::from_secs(30);
        app.update();
        while app.world().entity(tree).contains::<TreeGenerating>() {
            assert!(Instant::now() < deadline, "tree generation did not finish");
            std::thread::sleep(Duration::from_millis(1));
            app.update();
        }
    }

    fn part_count(app: &mut App, tree: Entity) -> usize {
        let mut parts = app.world_mut().query::<(&TreePart, &ChildOf)>();
        parts
            .iter(app.world())
            .filter(|(_, parent)| parent.parent() == tree)
            .count()
    }

    /// The built-in tree recipe `key` from `app`'s library.
    fn tree(app: &App, key: &str) -> TreeRecipe {
        (*app
            .world()
            .resource::<procgena_core_bevy::AssetLibrary>()
            .resolve::<TreeRecipe>(key)
            .unwrap())
        .clone()
    }

    #[test]
    fn recipe_files_name_their_flowers_by_recipe() {
        // Write a file over a built-in tree, naming flowers, into a fresh
        // asset folder.
        let dir = std::env::temp_dir().join(format!(
            "procgena_tree_bevy_fruit_assets_{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("blooming_apple.tree.yml"),
            "base: apple\ntree:\n  default_seed: 9\n  flowers:\n    fruit: dogwood_bloom\n",
        )
        .unwrap();

        let mut app = spawn_app_with(AssetPlugin {
            file_path: dir.to_string_lossy().into_owned(),
            ..default()
        });
        let handle = app
            .world()
            .resource::<AssetServer>()
            .load::<TreeRecipeAsset>("blooming_apple.tree.yml");
        let entity = app
            .world_mut()
            .spawn(TreeParams::Asset(handle.clone()))
            .id();
        update_until_finished(&mut app, entity);
        std::fs::remove_dir_all(&dir).unwrap();

        // Settings the file leaves out keep the base recipe's values, and
        // the flowers are the built-in recipe's.
        let library = app.world().resource::<procgena_core_bevy::AssetLibrary>();
        let dogwood = library
            .resolve::<procgena_tree::procgena_fruit::FlowerRecipe>("dogwood_bloom")
            .unwrap();
        let assets = app.world().resource::<Assets<TreeRecipeAsset>>();
        let recipe = &assets.get(&handle).unwrap().0;
        assert_eq!(recipe.key, "blooming_apple");
        assert_eq!(recipe.tree.default_seed, 9);
        assert_eq!(recipe.tree.fruit, tree(&app, "apple").tree.fruit);
        let flowers = recipe.tree.flowers.as_ref().unwrap();
        assert_eq!(flowers.fruit, dogwood.flower);
        assert!(part_count(&mut app, entity) > 0);
        assert_eq!(app.world().resource::<Finished>().0, vec![Ok(())]);
    }

    #[test]
    fn generating_marker_lasts_until_parts_spawn() {
        let mut app = spawn_app();
        let tree = app
            .world_mut()
            .spawn(TreeParams::recipe(&crate::test_library::tree_recipe(
                "oak_small",
            )))
            .id();

        // The marker is on the tree exactly while it has no parts. A small
        // tree can finish within the frame that starts it, so this is
        // checked after every frame until it finishes.
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            app.update();
            let generating = app.world().entity(tree).contains::<TreeGenerating>();
            assert_eq!(generating, part_count(&mut app, tree) == 0);
            if !generating {
                break;
            }
            assert!(Instant::now() < deadline, "tree generation did not finish");
            std::thread::sleep(Duration::from_millis(1));
        }
        let parts = part_count(&mut app, tree);
        assert!(parts > 0);
        assert_eq!(app.world().resource::<Finished>().0, vec![Ok(())]);

        // Touching the tree replaces its parts. The options are cached, so
        // this finishes within one update.
        app.world_mut()
            .get_mut::<TreeParams>(tree)
            .unwrap()
            .set_changed();
        app.update();
        assert!(!app.world().entity(tree).contains::<TreeGenerating>());
        assert_eq!(part_count(&mut app, tree), parts);
        assert_eq!(app.world().resource::<Finished>().0, vec![Ok(()), Ok(())]);

        // New options generate again, under a new key. A small tree can
        // finish generating within the frame that starts it, so the
        // generation is seen by its key and its finish, not by the marker.
        let old_key = *app.world().get::<TreeKey>(tree).unwrap();
        let mut options = crate::test_library::tree_recipe("oak_small").tree.clone();
        options.default_seed += 1;
        *app.world_mut().get_mut::<TreeParams>(tree).unwrap() = TreeParams::new(options);
        update_until_finished(&mut app, tree);
        assert_ne!(*app.world().get::<TreeKey>(tree).unwrap(), old_key);
        assert!(app.world().resource::<TreeCache>().trees.len() >= 2);
        assert_eq!(app.world().resource::<Finished>().0.len(), 3);
    }

    #[test]
    fn finished_trees_carry_their_specimen_until_they_change() {
        let mut app = spawn_app();
        // A tree carries a specimen exactly when it isn't generating. A small
        // tree can finish within the frame that starts it, so this is checked
        // after every frame rather than at a set one.
        let specimen_matches_state = |app: &App, tree: Entity| {
            let entity = app.world().entity(tree);
            assert_eq!(
                entity.contains::<GeneratedSpecimen>(),
                !entity.contains::<TreeGenerating>()
            );
        };
        let tree = app
            .world_mut()
            .spawn(TreeParams::recipe(&crate::test_library::tree_recipe(
                "oak_small",
            )))
            .id();
        app.update();
        specimen_matches_state(&app, tree);

        // The specimen arrives with the parts and is the tree's own.
        update_until_finished(&mut app, tree);
        let expected = Tree::from_recipe(&crate::test_library::tree_recipe("oak_small"))
            .unwrap()
            .specimen();
        let specimen = app.world().get::<GeneratedSpecimen>(tree).unwrap();
        assert_eq!(*specimen.0, expected);

        // Changing the options replaces the stale specimen with the new
        // tree's once the rebuild ends.
        let mut options = crate::test_library::tree_recipe("oak_small").tree.clone();
        options.default_seed += 1;
        let reseeded = Tree::new(options.clone()).unwrap().specimen();
        assert_ne!(reseeded, expected);
        *app.world_mut().get_mut::<TreeParams>(tree).unwrap() = TreeParams::new(options);
        app.update();
        specimen_matches_state(&app, tree);
        update_until_finished(&mut app, tree);
        let specimen = app.world().get::<GeneratedSpecimen>(tree).unwrap();
        assert_eq!(*specimen.0, reseeded);

        // Removing the request removes the specimen.
        app.world_mut().entity_mut(tree).remove::<TreeParams>();
        app.update();
        assert!(!app.world().entity(tree).contains::<GeneratedSpecimen>());
    }

    /// Checks that a tree without an impostor draws bark and leaves at both
    /// mesh steps, single-sided bark included, each over its step's bands
    /// for the tree's size: the lower mesh until the cull.
    #[test]
    fn both_mesh_steps_are_drawn_over_their_bands() {
        let mut app = spawn_app();
        // Its parent's scale counts too.
        let scale = 1.5;
        let parent = Transform::from_scale(Vec3::splat(2.0));
        let parent = app.world_mut().spawn(parent).id();
        let tree = app
            .world_mut()
            .spawn((
                TreeParams::recipe(&crate::test_library::tree_recipe("oak_small")),
                Transform::from_scale(Vec3::splat(scale / 2.0)),
                ChildOf(parent),
            ))
            .id();
        update_until_finished(&mut app, tree);

        let diameter = Tree::from_recipe(&crate::test_library::tree_recipe("oak_small"))
            .unwrap()
            .mesh()
            .bounding_diameter();
        let ranges = mesh_ranges(diameter * scale, Quality::High);
        let mut parts = app.world_mut().query::<(
            &TreePart,
            &MeshMaterial3d<TreeMaterial>,
            Option<&VisibilityRange>,
        )>();
        let materials = app.world().resource::<Assets<TreeMaterial>>();
        let mut seen = Vec::new();
        for (part, material, range) in parts.iter(app.world()) {
            seen.push((part.step, part.kind));
            let expected = part_range(&ranges[part.step.index()]).unwrap();
            assert!(range == Some(&expected), "{part:?} has the wrong range");
            if part.kind == TreePartKind::Bark {
                let base = &materials.get(&material.0).unwrap().base;
                assert!(base.cull_mode.is_some() && !base.double_sided, "{part:?}");
            }
        }
        seen.sort_by_key(|(step, kind)| (step.index(), *kind as u8));
        assert_eq!(
            seen,
            [
                (Step::Game, TreePartKind::Bark),
                (Step::Game, TreePartKind::Leaves),
                (Step::Lower, TreePartKind::Bark),
                (Step::Lower, TreePartKind::Leaves),
            ]
        );
    }

    /// A turned tree under a stretched parent switches by the size that the
    /// shared renderer gives its clusters, also after the parent is resized.
    #[test]
    fn resized_trees_switch_where_their_clusters_do() {
        let mut app = spawn_app();
        app.add_plugins(TransformPlugin)
            .add_systems(PostUpdate, resize_ranges.after(TransformSystems::Propagate));
        let stretch = |scale: f32| Transform::from_scale(Vec3::new(2.0, 1.0, 1.0) * scale);
        let parent = app.world_mut().spawn(stretch(1.0)).id();
        let recipe = crate::test_library::tree_recipe("oak_small");
        let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_4);
        let tree = app
            .world_mut()
            .spawn((
                TreeParams::recipe(&recipe),
                Transform::from_rotation(turn),
                ChildOf(parent),
            ))
            .id();
        update_until_finished(&mut app, tree);
        let diameter = Tree::from_recipe(&recipe)
            .unwrap()
            .mesh()
            .bounding_diameter();

        for scale in [1.0, 3.0] {
            app.world_mut().entity_mut(parent).insert(stretch(scale));
            app.update();
            let world = stretch(scale).compute_affine() * Affine3A::from_quat(turn);
            let ranges = mesh_ranges(diameter * largest_scale(&world), Quality::High);
            let mut parts = app.world_mut().query::<(&TreePart, &VisibilityRange)>();
            let parts: Vec<_> = parts.iter(app.world()).collect();
            assert_eq!(parts.len(), 4);
            for (part, range) in parts {
                let expected = &ranges[part.step.index()];
                let [found, expected] = [range, &part_range(expected).unwrap()]
                    .map(|r| [r.start_margin.end, r.end_margin.start, r.end_margin.end]);
                for (a, b) in found.into_iter().zip(expected) {
                    assert!((a - b).abs() <= 1e-4 * b.abs(), "{part:?}: {a} and {b}");
                }
            }
        }
    }

    /// Checks that a fruiting tree draws its clusters through one instanced
    /// child: the tree's steps as slot 0, one slot per fruit specimen with
    /// its game-level and lower meshes, and one row per cluster for the
    /// tree's game-level mesh, plus an enlarged row for every cluster its
    /// lower mesh keeps. A tree without fruit gets no such child.
    #[test]
    fn clusters_are_drawn_by_one_instanced_child() {
        let mut app = spawn_app();
        let apple = app
            .world_mut()
            .spawn(TreeParams::recipe(&crate::test_library::tree_recipe(
                "apple",
            )))
            .id();
        let oak = app
            .world_mut()
            .spawn(TreeParams::recipe(&crate::test_library::tree_recipe(
                "oak_small",
            )))
            .id();
        update_until_finished(&mut app, apple);
        update_until_finished(&mut app, oak);

        let mut children = app.world_mut().query::<(
            &TreePart,
            &ChildOf,
            &procgena_core_bevy::instanced::InstanceBatch,
            &procgena_core_bevy::instanced::InstancedAttached,
        )>();
        let clusters: Vec<_> = children.iter(app.world()).collect();
        assert_eq!(clusters.len(), 1, "one clusters child, on the apple tree");
        let (part, parent, batch, attached) = clusters[0];
        assert_eq!(part.kind, TreePartKind::Clusters);
        assert_eq!(parent.parent(), apple);

        // The tree's steps, then the fruit specimens, neither with an
        // impostor yet.
        let tree = Tree::from_recipe(&crate::test_library::tree_recipe("apple")).unwrap();
        let (_, fruit) = tree.skeleton().clusters(ClusterPart::Fruit);
        assert_eq!(batch.slots.len(), 1 + fruit.len());
        assert!(batch.slots[0].parts.is_empty());
        assert!(!batch.slots[0].impostor);
        assert!(batch.slots[0].cull);
        for slot in &batch.slots[1..] {
            assert!(!slot.impostor, "fruit steps");
            assert!(!slot.cull, "the tree decides");
            assert!(!slot.parts.is_empty());
        }
        assert_eq!(batch.copies.len(), 1);

        // Every cluster on the game-level mesh, the ones the lower mesh
        // keeps enlarged on it.
        let lod = tree.lod();
        assert_eq!(lod.game.cluster_stride, 1);
        assert_ne!(lod.game.cluster_scale, lod.lower.cluster_scale);
        let table = tree.skeleton().cluster_table(ClusterPart::Fruit);
        let kept = table
            .iter()
            .filter(|row| row.index % lod.lower.cluster_stride == 0)
            .count();
        assert!(kept < table.len());
        let rows = &attached.tables[0];
        let on = |step| procgena_core_bevy::instanced::AttachedRow::steps([step]);
        let game = rows
            .iter()
            .filter(|row| row.host_steps == on(Step::Game))
            .count();
        let lower = rows
            .iter()
            .filter(|row| row.host_steps == on(Step::Lower))
            .count();
        assert_eq!(game, table.len());
        assert_eq!(lower, kept);
        assert_eq!(rows.len(), game + lower, "no other masks");
        assert!(
            rows.iter()
                .all(|row| (row.slot as usize) < batch.slots.len())
        );
        assert!(rows.iter().all(|row| row.slot >= 1));
    }

    /// Returns the distinct material identifiers for one kind of part on a
    /// tree at `step`, or at both mesh steps without one.
    fn part_materials(
        app: &mut App,
        tree: Entity,
        kind: TreePartKind,
        step: Option<Step>,
    ) -> HashSet<AssetId<TreeMaterial>> {
        let mut parts = app
            .world_mut()
            .query::<(&TreePart, &MeshMaterial3d<TreeMaterial>, &ChildOf)>();
        parts
            .iter(app.world())
            .filter(|(part, _, parent)| {
                part.kind == kind && parent.parent() == tree && step.is_none_or(|s| s == part.step)
            })
            .map(|(_, material, _)| material.0.id())
            .collect()
    }

    /// With textures, the lower mesh draws smaller bark images than the
    /// game-level mesh, so the steps' bark materials differ, while both
    /// steps share one leaf material.
    #[test]
    fn textured_bark_is_sized_by_step_and_leaves_are_shared() {
        let mut app = spawn_app();
        procgena_texture_bevy::install(&mut app);
        app.world_mut().resource_mut::<SpawnSettings>().textures = true;
        let options = crate::test_library::tree_recipe("oak_small").tree.clone();
        assert!(options.bark.textured);
        let tree = app.world_mut().spawn(TreeParams::new(options)).id();
        update_until_finished(&mut app, tree);

        let bark = |app: &mut App, step| part_materials(app, tree, TreePartKind::Bark, Some(step));
        let game = bark(&mut app, Step::Game);
        let lower = bark(&mut app, Step::Lower);
        assert_eq!(game.len(), 1);
        assert_eq!(lower.len(), 1);
        assert!(game.is_disjoint(&lower));
        assert_eq!(
            part_materials(&mut app, tree, TreePartKind::Leaves, None).len(),
            1
        );
        assert_eq!(bark_texture_size(Step::Game), TextureSize::Size1k);
        assert_eq!(bark_texture_size(Step::Lower), TextureSize::Size512);
    }

    #[test]
    fn trees_that_look_the_same_share_materials() {
        let mut app = spawn_app();
        app.add_systems(Update, prune_cache.after(spawn_parts));
        let spawn = |app: &mut App, options: TreeOptions| {
            let tree = app
                .world_mut()
                .spawn(TreeParams::Options(Arc::new(options)))
                .id();
            update_until_finished(app, tree);
            tree
        };
        let oak = crate::test_library::tree_recipe("oak_small").tree.clone();

        // Changing the random seed varies tree shape while preserving the
        // shared bark and leaf materials.
        let first = spawn(&mut app, oak.clone());
        let reseeded = TreeOptions {
            default_seed: oak.default_seed + 1,
            ..oak.clone()
        };
        let second = spawn(&mut app, reseeded);
        for kind in [TreePartKind::Bark, TreePartKind::Leaves] {
            let shared = part_materials(&mut app, first, kind, None);
            assert_eq!(shared.len(), 1, "{kind:?}");
            assert_eq!(
                part_materials(&mut app, second, kind, None),
                shared,
                "{kind:?}"
            );
        }

        // Changing bark colour creates a separate bark material; leaves still
        // share their original material.
        let mut tinted = oak.clone();
        tinted.bark.tint ^= 0x10;
        let third = spawn(&mut app, tinted);
        assert!(
            part_materials(&mut app, third, TreePartKind::Bark, None).is_disjoint(&part_materials(
                &mut app,
                first,
                TreePartKind::Bark,
                None
            ))
        );
        assert_eq!(
            part_materials(&mut app, third, TreePartKind::Leaves, None),
            part_materials(&mut app, first, TreePartKind::Leaves, None)
        );
        assert_eq!(app.world().resource::<TreeCache>().bark_materials.len(), 2);

        // Once the differently coloured tree is removed, its unique bark
        // material is no longer needed in the cache.
        app.world_mut().entity_mut(third).despawn();
        app.update();
        let cache = app.world().resource::<TreeCache>();
        assert_eq!(cache.bark_materials.len(), 1);
        assert_eq!(cache.leaf_materials.len(), 1);
    }

    #[test]
    fn recipe_files_load_partial_options() {
        // Write a partial settings file into a fresh asset folder.
        let dir =
            std::env::temp_dir().join(format!("procgena_tree_bevy_assets_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("tall.tree.yml"),
            "base: oak_small\ntree:\n  default_seed: 9\n  branch:\n    levels: 2\n",
        )
        .unwrap();

        let mut app = spawn_app_with(AssetPlugin {
            file_path: dir.to_string_lossy().into_owned(),
            ..default()
        });
        let handle = app
            .world()
            .resource::<AssetServer>()
            .load::<TreeRecipeAsset>("tall.tree.yml");
        let deadline = Instant::now() + Duration::from_secs(30);
        while !app
            .world()
            .resource::<Assets<TreeRecipeAsset>>()
            .contains(&handle)
        {
            assert!(Instant::now() < deadline, "the recipe file did not load");
            std::thread::sleep(Duration::from_millis(1));
            app.update();
        }
        std::fs::remove_dir_all(&dir).unwrap();

        // Omitted settings keep the base's.
        let mut expected = crate::test_library::tree_recipe("oak_small").tree.clone();
        expected.default_seed = 9;
        expected.branch.levels = 2;
        let assets = app.world().resource::<Assets<TreeRecipeAsset>>();
        let recipe = &assets.get(&handle).unwrap().0;
        assert_eq!(recipe.tree, expected);
        assert_eq!(recipe.key, "tall");
    }

    #[test]
    fn rejected_options_finish_with_their_error() {
        let mut app = spawn_app();
        let mut options = crate::test_library::tree_recipe("oak_small").tree.clone();
        options.branch.sections[0] = 0;
        let tree = app.world_mut().spawn(TreeParams::new(options)).id();

        update_until_finished(&mut app, tree);
        assert_eq!(part_count(&mut app, tree), 0);
        assert_eq!(
            app.world().resource::<Finished>().0,
            vec![Err(OptionsError::ZeroSections { level: 0 })]
        );
    }

    /// The steps switch where the shared chain does for the tree's size on
    /// screen. Without an impostor the lower mesh is drawn until the cull;
    /// with one, the lower mesh hands over to it.
    #[test]
    fn mesh_steps_hand_over_where_the_chain_switches() {
        let chain = DistanceChain::DEFAULT;
        let centre = |band: &std::ops::Range<f32>| (band.start + band.end) / 2.0;
        let close = |a: f32, b: f32| (a - b).abs() <= b * 1e-5;

        let size = 10.0;
        let factor = DistanceChain::factor(size, ViewScale::DEFAULT);
        let [game, lower] = mesh_ranges(size, Quality::High);
        assert_eq!(game.fade_in, 0.0..0.0);
        assert!(close(centre(&game.fade_out), factor / chain.lower_below));
        assert_eq!(lower.fade_in, game.fade_out);
        assert!(close(centre(&lower.fade_out), factor / chain.cull_below));

        // With the impostor, the lower mesh ends where it starts, and it
        // ends at the cull.
        let [chain_game, chain_lower, impostor] = chain_ranges(size, Quality::High);
        assert_eq!(chain_game, game);
        assert_eq!(chain_lower.fade_in, lower.fade_in);
        assert!(close(
            centre(&chain_lower.fade_out),
            factor / chain.impostor_below
        ));
        assert_eq!(impostor.fade_in, chain_lower.fade_out);
        assert_eq!(impostor.fade_out, lower.fade_out);

        // A lower quality setting, and a smaller tree, switch sooner.
        let low = mesh_ranges(size, Quality::Low);
        assert!(centre(&low[1].fade_in) < centre(&lower.fade_in));
        let half = mesh_ranges(size / 2.0, Quality::High);
        assert!(close(
            centre(&half[1].fade_in),
            centre(&lower.fade_in) / 2.0
        ));
    }

    /// A copy switches by its built diameter times its largest scale, in
    /// any axis or direction.
    #[test]
    fn copies_switch_by_their_scaled_diameter() {
        let transform = Affine3A::from_scale(Vec3::new(1.0, 2.0, -3.0));
        assert_eq!(copy_size(4.0, &transform), 12.0);
        assert_eq!(copy_size(4.0, &Affine3A::IDENTITY), 4.0);
    }

    #[test]
    fn wire_cylinders_span_their_wires() {
        let wire = TrellisWire {
            start: Vec3::new(-2.0, 1.0, 3.0),
            end: Vec3::new(4.0, 1.0, 3.0),
        };
        let transform = wire_transform(&wire);
        // Transform both ends of the unit cylinder to check that they reach the wire endpoints.
        let bottom = transform.transform_point(Vec3::new(0.0, -0.5, 0.0));
        let top = transform.transform_point(Vec3::new(0.0, 0.5, 0.0));
        assert!(bottom.abs_diff_eq(wire.start, 1e-5) || bottom.abs_diff_eq(wire.end, 1e-5));
        assert!(top.abs_diff_eq(wire.start, 1e-5) || top.abs_diff_eq(wire.end, 1e-5));
        assert!(!bottom.abs_diff_eq(top, 1e-3));
    }
}
