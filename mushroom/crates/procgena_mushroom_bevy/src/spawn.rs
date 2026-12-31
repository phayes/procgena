//! Components that request mushrooms, and the systems that build them on
//! background threads and draw them: a mushroom or cluster as child
//! entities, one per mesh step and member plus one impostor, and an attachment
//! through the shared instanced renderer.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext};
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::VisibilityRange;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use bevy::transform::helper::TransformHelper;
use procgena_biome::{AssetOptions, Ecotope, GpuLayer, Mask, PlacementArea, PlacementInput};
use procgena_core::chain::{DistanceChain, Lod, Step, ViewScale};
use procgena_core::{
    ContentHasher, Ground, LodRange, PoolId, Quality, SpecimenId, content_hash, specimen_seed,
};
use procgena_core_bevy::instanced::{
    InstanceBatch, InstancedCopies, InstancedCopy, InstancedPart, InstancedSlot, PartMesh,
    PlacedBuffer, PlacedCopies, PlacedGroup,
};
use procgena_core_bevy::{LoaderLibrary, LodQuality, RenderCompute, visibility_range};
use procgena_impostor_bevy::BakeSettings;
use procgena_mushroom::gpu::Compute;
use procgena_mushroom::{
    AttachedMushrooms, AttachmentError, AttachmentOptions, BodyId, Mushroom, MushroomBody,
    MushroomDetail, MushroomInstance, MushroomOptions, MushroomRecipe, OptionsError, TextureSize,
};
use procgena_specimen::{GeneratedSpecimen, Specimen};
use procgena_texture_bevy::{Layout, TextureCache};

use crate::impostor::{BakedAs, BatchImpostors, SingleImpostor, impostor_key, painted_fingerprint};
use crate::material::{MushroomMaterial, TextureSet, mushroom_material};
use crate::mesh::mushroom_mesh;

/// Asks for one mushroom, or a cluster of them, standing at the entity's
/// position.
///
/// Spawn it after adding [`MushroomPlugin`](crate::MushroomPlugin). The
/// mushroom is built in the background and appears as [`MushroomPart`]
/// children: each member of a cluster (see [`MushroomOptions::cluster`]) at
/// its game level and its lower mesh, and, once baked, one impostor of the
/// whole mushroom or cluster. Which is drawn depends on how large the
/// mushroom or cluster looks on screen, the same for every kind of object
/// (see [`procgena_core::chain`]). Mushrooms with the same options share
/// meshes and materials, so many identical ones are cheap.
///
/// Once the parts appear, the entity also gets a [`GeneratedSpecimen`]
/// describing the mushroom, with every member of a cluster combined, so
/// other generators can grow on it. Changing the options rebuilds the
/// mushroom; removing this component removes the parts and the specimen.
#[derive(Component, Debug, Clone, PartialEq)]
#[require(Transform, Visibility)]
pub enum MushroomParams {
    /// Options held in memory. [`MushroomParams::new`] wraps them for you.
    Options(Arc<MushroomOptions>),
    /// A recipe loaded from a `.mushroom.yml` file. The mushroom waits for
    /// the file to load, and rebuilds when the file changes if Bevy is
    /// watching asset files.
    Asset(Handle<MushroomRecipeAsset>),
}

impl MushroomParams {
    /// Asks for a mushroom made from `options`.
    pub fn new(options: MushroomOptions) -> Self {
        Self::Options(Arc::new(options))
    }

    /// Asks for a mushroom made from a recipe's options.
    pub fn recipe(recipe: &MushroomRecipe) -> Self {
        Self::new(recipe.mushroom.clone())
    }
}

/// Spreads mushrooms over this entity's parent.
///
/// Spawn it as a child of a host: an entity with a [`GeneratedSpecimen`],
/// such as a rock from `procgena_stone_bevy`. Leave this entity's own
/// transform at its default, so the mushrooms line up with the host.
///
/// It waits until the host has its specimen, and rebuilds when the specimen, the
/// host's rotation or scale, or these settings change. If the host loses its
/// specimen, the mushrooms are removed. [`AttachmentOptions::up`] is in world
/// coordinates, and lengths stay in world metres however the host is scaled.
/// A host stretched differently along different axes is rejected with
/// [`MushroomBuildError::NonUniformScale`].
#[derive(Component, Debug, Clone, PartialEq)]
#[require(Transform, Visibility)]
pub struct MushroomAttachmentParams {
    /// The species to grow.
    pub mushroom: Arc<MushroomOptions>,
    /// Where and how densely mushrooms grow.
    pub attachment: AttachmentOptions,
}

/// Draw the mushroom entries of an Ecotope. Place the entity at the
/// area's centre with no rotation or scale. All layers contribute to clearance.
#[derive(Component, Clone)]
#[require(Transform, Visibility)]
pub struct MushroomLayerParams {
    /// Place all layers together and draw their mushrooms.
    pub ecotope: Ecotope,
    /// The project's base seed, which the shapes of the mushrooms come from.
    /// Use [`DEFAULT_BASE_SEED`](procgena_core::DEFAULT_BASE_SEED) if you
    /// have none. Where they grow comes from [`Ecotope::default_seed`].
    pub base_seed: u32,
    /// The ground to grow on.
    pub ground: Arc<dyn Ground>,
    /// Where on the ground to grow, in World metres.
    pub area: PlacementArea,
    /// How much of the density is allowed where, or `None` for all of it.
    pub mask: Option<Arc<dyn Mask>>,
}

impl fmt::Debug for MushroomLayerParams {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MushroomLayerParams")
            .field("ecotope", &self.ecotope)
            .field("base_seed", &self.base_seed)
            .field("area", &self.area)
            .field("mask", &self.mask.is_some())
            .finish_non_exhaustive()
    }
}

/// Draws the mushrooms of one layer that is already placed on the GPU, such as
/// an Ecotope's fungi, relative to this entity.
///
/// Each of the layer's variants is meshed once, however many copies it has,
/// and every copy is drawn through the shared instanced renderer, with no
/// entity per mushroom. A cluster is drawn as it was grown: it moves, turns and
/// leans as a whole, and its members don't follow the ground one by one, unlike
/// with a [`MushroomLayerParams`]. The layer's other kinds of entry are left
/// out. The entity's [`InstanceBatch`] has no list of the copies.
#[derive(Component, Debug, Clone)]
#[require(Transform, Visibility)]
pub struct MushroomPlacedParams {
    /// The placed copies and their variants. They must be on the renderer's
    /// GPU device, or they aren't drawn.
    pub layer: Arc<GpuLayer>,
}

/// A mushroom recipe loaded from a `.mushroom.yml` file for
/// [`MushroomParams::Asset`].
///
/// The file can name another recipe as its `base` and give only what
/// differs. It is read through the app's
/// [`AssetLibrary`](procgena_core_bevy::AssetLibrary), so the base may be a
/// built-in recipe or one of the library's project recipes. Its key is the
/// file name without `.mushroom.yml`. Files with unknown or out-of-range
/// settings, or a base the library doesn't have, fail to load.
#[derive(Asset, TypePath, Debug, Clone, PartialEq)]
pub struct MushroomRecipeAsset(pub MushroomRecipe);

/// Marks a child entity that draws one step of a single mushroom or
/// cluster: one member's game-level or lower mesh, or the impostor of the
/// whole mushroom or cluster. The plugin spawns and removes these; don't
/// add them yourself. Attachments draw their mushrooms through an
/// [`InstanceBatch`] instead.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MushroomPart {
    /// Which mushroom: 0 for a single mushroom, or the member's number in a
    /// cluster. 0 for the impostor, which shows every member.
    pub instance: usize,
    /// Which step of the drawing chain this part draws.
    pub step: Step,
}

/// Present while a mushroom or attachment is being prepared, including while
/// it waits for its options file or its host.
#[derive(Component, Debug, Default)]
pub struct MushroomGenerating;

/// Event triggered on a mushroom or attachment entity when a build ends,
/// successfully or not.
///
/// Observe it on the entity, or globally, to react when mushrooms appear.
/// On success, the new [`MushroomPart`] children have been queued with the
/// same commands, so they exist once this frame's commands have run.
#[derive(EntityEvent, Debug, Clone, PartialEq)]
pub struct MushroomFinished {
    /// The entity that was built.
    pub entity: Entity,
    /// `Ok` when the parts were spawned, or why the build failed.
    pub result: Result<(), MushroomBuildError>,
}

/// Why a mushroom or attachment could not be built.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum MushroomBuildError {
    /// A setting is out of range.
    Options(OptionsError),
    /// The attachment could not grow on its host, for example because no part
    /// of the host matched its tag filter, or a ground layer's area is too
    /// large.
    Attachment(AttachmentError),
    /// Invalid placement request.
    Placement(String),
    /// The attachment's host is scaled differently along different axes.
    NonUniformScale,
}

impl fmt::Display for MushroomBuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MushroomBuildError::Options(e) => write!(f, "{e}"),
            MushroomBuildError::Placement(e) => write!(f, "{e}"),
            MushroomBuildError::Attachment(e) => write!(f, "{e}"),
            MushroomBuildError::NonUniformScale => {
                write!(f, "the attachment's host has a non-uniform scale")
            }
        }
    }
}

impl std::error::Error for MushroomBuildError {}

impl From<OptionsError> for MushroomBuildError {
    fn from(e: OptionsError) -> Self {
        MushroomBuildError::Options(e)
    }
}

/// Loads `.mushroom.yml` recipe files through the app's recipe library,
/// which finds the recipe a file names as its `base`, rejecting text that
/// isn't a recipe file and unknown or out-of-range settings.
#[derive(Debug, TypePath)]
pub(crate) struct MushroomRecipeLoader {
    /// The app's library, as it is when a load starts.
    pub(crate) library: LoaderLibrary,
}

impl AssetLoader for MushroomRecipeLoader {
    type Asset = MushroomRecipeAsset;
    type Settings = ();
    type Error = BevyError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        context: &mut LoadContext<'_>,
    ) -> Result<MushroomRecipeAsset, BevyError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let file_name = context
            .path()
            .path()
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let key = file_name.strip_suffix(".mushroom.yml").unwrap_or(file_name);
        let recipe = self
            .library
            .get()
            .read::<MushroomRecipe>(key, std::str::from_utf8(&bytes)?)?;
        Ok(MushroomRecipeAsset(recipe))
    }

    fn extensions(&self) -> &[&str] {
        &["mushroom.yml"]
    }
}

/// The plugin's settings, for the build systems.
#[derive(Resource, Debug, Clone)]
pub(crate) struct SpawnSettings {
    /// How impostors are baked, or `None` to draw each mushroom's lower
    /// mesh until it is culled.
    pub impostor: Option<BakeSettings>,
    /// Resolution for GPU textures, or None for plain colours.
    pub textures: Option<TextureSize>,
}

// --------------------------------------------------------------------------
// Build inputs and results

/// Everything a build depends on. When an entity's input differs from its
/// last one, it is rebuilt.
#[derive(Debug, Clone)]
enum Input {
    /// One mushroom, or one cluster.
    Single(Arc<MushroomOptions>),
    /// An attachment over a host's specimen, with the host's world rotation and
    /// (uniform) scale.
    Attachment {
        mushroom: Arc<MushroomOptions>,
        attachment: AttachmentOptions,
        host: Arc<Specimen>,
        rotation: Quat,
        scale: f32,
    },
    /// Mushroom entries of an Ecotope over terrain.
    Ground(MushroomLayerParams),
    /// Mushroom entries of a layer that is already placed.
    Placed(Arc<GpuLayer>),
}

// Host specimens can be large, so they are compared by identity (the same
// shared copy) rather than by content, as are grounds, masks and placed
// layers.
impl PartialEq for Input {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Input::Single(a), Input::Single(b)) => a == b,
            (
                Input::Attachment {
                    mushroom: a,
                    attachment: s,
                    host: h,
                    rotation: r,
                    scale: k,
                },
                Input::Attachment {
                    mushroom: b,
                    attachment: t,
                    host: i,
                    rotation: q,
                    scale: l,
                },
            ) => a == b && s == t && Arc::ptr_eq(h, i) && r == q && k == l,
            (Input::Ground(a), Input::Ground(b)) => {
                let same_mask = match (&a.mask, &b.mask) {
                    (Some(m), Some(n)) => Arc::ptr_eq(m, n),
                    (None, None) => true,
                    _ => false,
                };
                a.ecotope == b.ecotope
                    && a.base_seed == b.base_seed
                    && a.area == b.area
                    && Arc::ptr_eq(&a.ground, &b.ground)
                    && same_mask
            }
            (Input::Placed(a), Input::Placed(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// On an entity while its build runs on a background thread.
#[derive(Component)]
pub(crate) struct Building {
    /// What is being built.
    input: Input,
    /// The background work.
    task: Task<Result<Built, MushroomBuildError>>,
    /// The clusters it needs that were grown already, which the cache keeps
    /// meanwhile.
    known: Arc<KnownClusters>,
    /// The clusters of a placed layer that it is growing. Other placed
    /// layers that need them wait until it ends.
    growing: HashSet<ClusterKey>,
}

/// Names one mushroom or cluster grown at one game level: its specimen, and
/// the content hash of its game level.
type ClusterKey = (SpecimenId, u64);

/// Clusters that were grown and uploaded, for a build to use instead of
/// growing them again.
type KnownClusters = HashMap<ClusterKey, Arc<GrownCluster>>;

/// A mushroom or cluster whose bodies are uploaded.
struct GrownCluster {
    /// Its bodies.
    bodies: Vec<GrownBody>,
    /// Every member, placed in the cluster. A member's `variant` is its place
    /// among `bodies`.
    members: Vec<MushroomInstance>,
}

/// One body of a [`GrownCluster`]: a [`BuiltVariant`] whose meshes are
/// uploaded.
struct GrownBody {
    key: BodyKey,
    options: MushroomOptions,
    assets: Arc<VariantAssets>,
    bounds: (Vec3, f32),
    diameter: f32,
}

/// The input of the entity's last finished build, successful or not, so it
/// isn't built again until the input changes.
#[derive(Component)]
pub(crate) struct Attempted(Input);

/// What a background build produces, before anything is handed to Bevy's
/// asset storage.
struct Built {
    /// The different mushrooms to draw.
    variants: Vec<BuiltVariant>,
    /// Where to draw copies of them.
    instances: Vec<MushroomInstance>,
    /// Copies already on the GPU, drawn in place of `instances`.
    placed: Option<BuiltCopies>,
    /// What only a single mushroom or cluster has; `None` for attachments.
    single: Option<BuiltSingle>,
    /// For an attachment, each variant's specimen id and its piece (its body's
    /// place among the specimen's bodies); empty for a mushroom or cluster.
    pieces: Vec<(SpecimenId, u32)>,
}

/// Copies that are already on the GPU.
struct BuiltCopies {
    /// The buffer that holds them.
    source: PlacedBuffer,
    /// The clusters they show.
    clusters: Vec<BuiltCluster>,
    /// For each group of copies, the place in `clusters` of the one it
    /// draws, and the indices of its copies in the buffer.
    groups: Vec<(usize, Range<u32>)>,
}

/// A cluster that groups of copies draw.
struct BuiltCluster {
    key: ClusterKey,
    /// The place of its first body among the build's variants, and how many
    /// bodies it has.
    first: u32,
    bodies: usize,
    /// Every member, placed in the cluster. A member's `variant` counts from
    /// `first`.
    members: Vec<MushroomInstance>,
}

/// What a background build of a single mushroom or cluster produces besides
/// its bodies' meshes.
struct BuiltSingle {
    /// The combined specimen, every member included.
    specimen: Specimen,
    /// The diameter of a sphere around every member, which sets how large
    /// the mushroom or cluster looks on screen.
    diameter: f32,
    /// For each variant, the game-level meshes of every member drawn with it,
    /// placed as in the cluster, for the impostor bake; `None` for a variant
    /// with no triangles.
    bake_meshes: Vec<Option<Mesh>>,
    /// The settings (kind and content hash) and seed the impostor is baked
    /// for, and the hash of the game level it is baked from.
    impostor: (PoolId, u32, u64),
}

/// Names one body meshed at one game level: its id, and the content hash of
/// its game level. Bodies with equal keys share uploaded meshes.
type BodyKey = (BodyId, u64);

/// One variant's game-level and lower meshes.
struct BuiltVariant {
    /// Which body this is.
    key: BodyKey,
    /// The variant's options.
    options: MushroomOptions,
    /// Its meshes.
    meshes: BuiltMeshes,
    /// A sphere around both meshes, as a centre and radius.
    bounds: (Vec3, f32),
    /// The body's bounding diameter (see
    /// [`MushroomBody::bounding_diameter`]), before a copy's scale.
    diameter: f32,
}

/// The meshes of a [`BuiltVariant`].
enum BuiltMeshes {
    /// New ones: the game-level mesh, then the lower mesh.
    New(Box<[BuiltLevel; 2]>),
    /// Those uploaded for an earlier build.
    Uploaded(Arc<VariantAssets>),
}

/// One mesh step's surfaces.
struct BuiltLevel {
    /// The surfaces, or `None` if the mesh has no triangles.
    surfaces: Option<Mesh>,
    /// True if the surfaces must be drawn two-sided.
    double_sided: bool,
}

/// One variant's meshes and materials, after adding them to Bevy's assets.
struct VariantAssets {
    /// The game-level mesh, then the lower mesh.
    levels: [LevelAssets; 2],
    /// The fingerprint of the textures painted on it, as the library held
    /// them when it was uploaded (see [`painted_fingerprint`]).
    painted: [u8; 8],
}

/// One mesh step's mesh and material handles: `None` if it has no
/// triangles.
type LevelAssets = Option<(Handle<Mesh>, Handle<MushroomMaterial>)>;

/// Names a material: the content hash of its settings (see
/// [`material_hash`]), the fingerprints of its cap and stem textures (`None`
/// for one it doesn't draw), and its two-sidedness.
type MaterialKey = (u64, [Option<[u8; 8]>; 2], bool);

/// Uploaded variants and materials, shared by every entity that needs the
/// same ones.
#[derive(Resource, Default)]
pub(crate) struct MushroomCache {
    /// Variants by [`BuiltVariant::key`].
    variants: HashMap<BodyKey, Arc<VariantAssets>>,
    /// The clusters of placed layers, while all their bodies are in
    /// `variants`.
    clusters: KnownClusters,
    materials: HashMap<MaterialKey, Handle<MushroomMaterial>>,
    /// Cap and stem images that mushrooms can share when they use the same texture and size.
    texture_sets: TextureCache<TextureSet>,
}

// --------------------------------------------------------------------------
// Systems

/// Removes the parts, markers and specimen of entities whose mushroom or
/// attachment component was removed.
pub(crate) fn remove_mushrooms(
    mut commands: Commands,
    mut singles: RemovedComponents<MushroomParams>,
    mut attachments: RemovedComponents<MushroomAttachmentParams>,
    mut grounds: RemovedComponents<MushroomLayerParams>,
    mut placed: RemovedComponents<MushroomPlacedParams>,
    children: Query<&Children>,
    parts: Query<(), With<MushroomPart>>,
) {
    let removed: Vec<Entity> = singles
        .read()
        .chain(attachments.read())
        .chain(grounds.read())
        .chain(placed.read())
        .collect();
    for entity in removed {
        despawn_parts(&mut commands, children.get(entity).ok(), &parts);
        if let Ok(mut entity) = commands.get_entity(entity) {
            entity.remove::<(MushroomGenerating, Building, Attempted, Drawn)>();
        }
    }
}

/// What a finished build adds to a mushroom or attachment entity, besides its
/// parts.
type Drawn = (
    GeneratedSpecimen,
    InstanceBatch,
    SingleImpostor,
    BatchImpostors,
);

/// Despawns the [`MushroomPart`]s among `kids`, leaving other children
/// alone.
fn despawn_parts(
    commands: &mut Commands,
    kids: Option<&Children>,
    parts: &Query<(), With<MushroomPart>>,
) {
    for &child in kids.into_iter().flatten() {
        if parts.contains(child) {
            commands.entity(child).despawn();
        }
    }
}

/// What an entity with a mushroom or attachment component needs this frame.
enum Wanted {
    /// Nothing yet: its options file or its host's specimen isn't available.
    Wait,
    /// The input can't be built, for this reason.
    Fail(Input, MushroomBuildError),
    /// The input to build.
    Build(Input),
}

/// Starts a background build for every entity whose input differs from its
/// running or last finished build, and marks entities that are waiting. A
/// placed layer waits while another one grows a cluster it needs, so that no
/// cluster is grown twice.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn start_generation(
    compute: Option<Res<RenderCompute>>,
    mut commands: Commands,
    singles: Query<(Entity, &MushroomParams)>,
    attachments: Query<(Entity, &MushroomAttachmentParams, Option<&ChildOf>)>,
    grounds: Query<(Entity, &MushroomLayerParams)>,
    placed: Query<(Entity, &MushroomPlacedParams)>,
    state: Query<(
        Option<&Building>,
        Option<&Attempted>,
        Option<&Children>,
        Has<MushroomGenerating>,
    )>,
    running: Query<(Entity, &Building)>,
    hosts: Query<&GeneratedSpecimen>,
    transforms: TransformHelper,
    (assets, cache): (Res<Assets<MushroomRecipeAsset>>, Res<MushroomCache>),
    parts: Query<(), With<MushroomPart>>,
) {
    // Work out what each entity needs.
    let mut wanted: Vec<(Entity, Wanted)> = Vec::new();
    for (entity, params) in &singles {
        let options = match params {
            MushroomParams::Options(o) => Some(o.clone()),
            MushroomParams::Asset(handle) => {
                assets.get(handle).map(|a| Arc::new(a.0.mushroom.clone()))
            }
        };
        wanted.push((
            entity,
            options.map_or(Wanted::Wait, |o| Wanted::Build(Input::Single(o))),
        ));
    }
    for (entity, params) in &grounds {
        wanted.push((entity, Wanted::Build(Input::Ground(params.clone()))));
    }
    for (entity, params) in &placed {
        wanted.push((entity, Wanted::Build(Input::Placed(params.layer.clone()))));
    }
    for (entity, params, parent) in &attachments {
        // Wait for the host's specimen. Work out the host's world transform
        // from its parents, because Bevy may not have updated it yet this
        // frame.
        let host = parent.map(ChildOf::parent);
        let found = host.and_then(|h| {
            Some((
                hosts.get(h).ok()?,
                transforms.compute_global_transform(h).ok()?,
            ))
        });
        let Some((specimen, transform)) = found else {
            wanted.push((entity, Wanted::Wait));
            continue;
        };
        let (scale, rotation, _) = transform.to_scale_rotation_translation();
        let input = Input::Attachment {
            mushroom: params.mushroom.clone(),
            attachment: params.attachment.clone(),
            host: specimen.0.clone(),
            rotation,
            scale: scale.x,
        };
        let tolerance = scale.abs().max_element() * 1e-4;
        let uniform =
            (scale.x - scale.y).abs() <= tolerance && (scale.x - scale.z).abs() <= tolerance;
        wanted.push((
            entity,
            if uniform {
                Wanted::Build(input)
            } else {
                Wanted::Fail(input, MushroomBuildError::NonUniformScale)
            },
        ));
    }

    // The builds that are growing each cluster now.
    let mut growing: HashMap<ClusterKey, Entity> = running
        .iter()
        .flat_map(|(entity, building)| building.growing.iter().map(move |key| (*key, entity)))
        .collect();

    // Act on each entity whose input changed.
    for (entity, want) in wanted {
        let Ok((building, attempted, kids, generating)) = state.get(entity) else {
            continue;
        };
        let input = match want {
            Wanted::Wait => {
                // If the host lost its specimen, remove the mushrooms grown
                // on it.
                if building.is_some() || attempted.is_some() {
                    despawn_parts(&mut commands, kids, &parts);
                    commands
                        .entity(entity)
                        .remove::<(Building, Attempted, Drawn)>();
                }
                if !generating {
                    commands.entity(entity).insert(MushroomGenerating);
                }
                continue;
            }
            Wanted::Fail(input, _) | Wanted::Build(input)
                if is_current(&input, building, attempted) =>
            {
                // It may have been waiting for another input until now.
                if building.is_none() && generating {
                    commands.entity(entity).remove::<MushroomGenerating>();
                }
                continue;
            }
            Wanted::Fail(input, error) => {
                despawn_parts(&mut commands, kids, &parts);
                commands
                    .entity(entity)
                    .remove::<(Building, MushroomGenerating, Drawn)>()
                    .insert(Attempted(input));
                commands.trigger(MushroomFinished {
                    entity,
                    result: Err(error),
                });
                continue;
            }
            Wanted::Build(input) => input,
        };
        // Placing a layer again gives new copies of mostly the same clusters.
        let mut known = KnownClusters::new();
        let mut missing = HashSet::new();
        if let Input::Placed(layer) = &input {
            for (key, ..) in placed_clusters(layer) {
                if let Some(grown) = cache.clusters.get(&key) {
                    known.insert(key, grown.clone());
                } else {
                    missing.insert(key);
                }
            }
        }

        // Wait while another layer grows a cluster that this one needs.
        growing.retain(|_, by| *by != entity);
        if missing.iter().any(|key| growing.contains_key(key)) {
            commands
                .entity(entity)
                .remove::<Building>()
                .insert(MushroomGenerating);
            continue;
        }
        growing.extend(missing.iter().map(|key| (*key, entity)));

        // Build it in the background.
        let known = Arc::new(known);
        let (task_input, task_known) = (input.clone(), known.clone());
        let gpu = compute.as_ref().map(|compute| {
            procgena_biome::set_placement_device(compute);
            Compute::clone(compute)
        });
        let task = AsyncComputeTaskPool::get().spawn(async move {
            let gpu = gpu
                .map_or_else(Compute::headless, Ok)
                .map_err(OptionsError::Gpu)?;
            build(&gpu, &task_input, &task_known)
        });
        let building = Building {
            input,
            task,
            known,
            growing: missing,
        };
        commands
            .entity(entity)
            .remove::<GeneratedSpecimen>()
            .insert((MushroomGenerating, building));
    }
}

/// Returns true if `input` is already being built, or was the last thing
/// built and nothing else is being built.
fn is_current(input: &Input, building: Option<&Building>, attempted: Option<&Attempted>) -> bool {
    match building {
        Some(building) => building.input == *input,
        None => attempted.is_some_and(|a| a.0 == *input),
    }
}

/// Each group of copies of `layer`'s mushrooms: its cluster's key, the options
/// that cluster is grown from, and the group's copies.
fn placed_clusters(
    layer: &GpuLayer,
) -> impl Iterator<Item = (ClusterKey, &MushroomOptions, Range<u32>)> {
    layer.groups().filter_map(|group| {
        let entry = &layer.settings().entries[&group.entry];
        let AssetOptions::Mushroom(base) = entry.asset.options() else {
            return None;
        };
        let key = cluster_key(layer.base_seed(), base, group.variant);
        Some((key, base, group.copies))
    })
}

/// Builds the meshes and placements for `input`, each body at its game
/// level and its lower mesh, except the meshes of `known` clusters. Runs on a
/// background thread.
fn build(gpu: &Compute, input: &Input, known: &KnownClusters) -> Result<Built, MushroomBuildError> {
    match input {
        Input::Single(options) => {
            let mushroom = Mushroom::with_compute(gpu, (**options).clone())?;
            let variants = mushroom
                .bodies()
                .iter()
                .map(build_variant)
                .collect::<Result<Vec<_>, _>>()?;
            let options = mushroom.options();
            let game = drawn_lod(options).game;
            let single = BuiltSingle {
                specimen: procgena_mushroom::specimen_from_meshes(&mushroom.try_lod_meshes()?),
                diameter: mushroom.bounding_diameter(),
                bake_meshes: mushroom
                    .placed_variants(&game)?
                    .iter()
                    .map(|m| (m.surfaces.triangle_count() > 0).then(|| mushroom_mesh(&m.surfaces)))
                    .collect(),
                impostor: (options.pool(), options.default_seed, content_hash(&game)),
            };
            Ok(Built {
                variants,
                instances: mushroom.members().to_vec(),
                placed: None,
                single: Some(single),
                pieces: Vec::new(),
            })
        }
        Input::Attachment {
            mushroom,
            attachment,
            host,
            rotation,
            scale,
        } => {
            // Work in the host's own coordinates: turn the world "up" into
            // them, and adjust lengths and sizes for the host's scale so
            // they stay right in world metres.
            let mut options = attachment.clone();
            options.up = rotation.inverse() * attachment.up;
            options.min_spacing /= scale;
            options.density *= scale * scale;
            let mut species = (**mushroom).clone();
            species.size /= scale;
            let built = AttachedMushrooms::with_compute(gpu, host, &species, &options)
                .map_err(MushroomBuildError::Attachment)?;
            let variants = built
                .bodies()
                .iter()
                .map(build_variant)
                .collect::<Result<Vec<_>, _>>()?;
            // The attachment grows slots 0, 1, … of the species' pool.
            let slots = species.cluster.variants;
            let pieces = built
                .bodies()
                .iter()
                .map(|b| body_piece(b.id(), options.base_seed, slots))
                .collect();
            Ok(Built {
                variants,
                instances: built.instances().to_vec(),
                placed: None,
                single: None,
                pieces,
            })
        }
        Input::Ground(params) => {
            let mut input =
                PlacementInput::new(&*params.ground, params.area, params.ecotope.default_seed)
                    .with_base_seed(params.base_seed);
            if let Some(mask) = &params.mask {
                input = input.with_mask(&**mask);
            }
            let placed = params
                .ecotope
                .place(&input)
                .map_err(MushroomBuildError::Placement)?;
            let known = KnownClusters::new();
            let mut clusters = LayerClusters::new(gpu, &known);
            let mut instances = Vec::new();
            for layer in placed.layers() {
                for (name, entry) in &layer.settings.entries {
                    let AssetOptions::Mushroom(base) = entry.asset.options() else {
                        continue;
                    };
                    for slot in 0..entry.placement.variants {
                        let key = cluster_key(layer.base_seed(), base, slot);
                        let place = clusters.add(key, base)?;
                        let cluster = &clusters.clusters[place];
                        for copy in layer
                            .copies()
                            .iter()
                            .filter(|c| c.entry == *name && c.variant == slot)
                        {
                            let root = Vec3::from(copy.transform.translation);
                            let ground_y = input.ground.height(params.area.world(root.xz()));
                            for member in &cluster.members {
                                let pose = copy.transform * member.transform();
                                let (scale, rotation, mut translation) =
                                    pose.to_scale_rotation_translation();
                                let at = params.area.world(translation.xz());
                                // Follow local relief without discarding the Ecotope's
                                // sink, tilt, or the member's scaled vertical offset.
                                translation.y += input.ground.height(at) - ground_y;
                                if !translation.y.is_finite() {
                                    continue;
                                }
                                instances.push(MushroomInstance {
                                    variant: cluster.first + member.variant,
                                    translation,
                                    rotation,
                                    scale: scale.x,
                                });
                            }
                        }
                    }
                }
            }
            Ok(Built {
                variants: clusters.variants,
                instances,
                placed: None,
                pieces: clusters.pieces,
                single: None,
            })
        }
        Input::Placed(layer) => {
            // Grow each variant that has copies. Every member of its cluster
            // is drawn at all of them.
            let mut grown = LayerClusters::new(gpu, known);
            let groups = placed_clusters(layer)
                .map(|(key, base, copies)| Ok((grown.add(key, base)?, copies)))
                .collect::<Result<Vec<_>, MushroomBuildError>>()?;
            let LayerClusters {
                variants,
                pieces,
                clusters,
                ..
            } = grown;
            let placed = layer.buffer().map(|buffer| BuiltCopies {
                source: PlacedBuffer {
                    compute: layer.compute().clone(),
                    buffer: buffer.clone(),
                },
                clusters,
                groups,
            });
            Ok(Built {
                variants,
                instances: Vec::new(),
                placed,
                pieces,
                single: None,
            })
        }
    }
}

/// The key of the cluster in slot `slot` of the pool of `base`, for base seed
/// `base_seed`.
fn cluster_key(base_seed: u32, base: &MushroomOptions, slot: u32) -> ClusterKey {
    let id = SpecimenId::new(base_seed, base.pool(), slot);
    (id, content_hash(&base.game_level))
}

/// Grows the clusters of one or more layers, each one once however many
/// entries show it.
struct LayerClusters<'a> {
    gpu: &'a Compute,
    /// Clusters that keep the meshes they have.
    known: &'a KnownClusters,
    /// The bodies of the clusters so far, and each one's specimen and piece.
    variants: Vec<BuiltVariant>,
    pieces: Vec<(SpecimenId, u32)>,
    /// The clusters so far, and the place of each among them.
    clusters: Vec<BuiltCluster>,
    places: HashMap<ClusterKey, usize>,
}

impl<'a> LayerClusters<'a> {
    fn new(gpu: &'a Compute, known: &'a KnownClusters) -> Self {
        Self {
            gpu,
            known,
            variants: Vec::new(),
            pieces: Vec::new(),
            clusters: Vec::new(),
            places: HashMap::new(),
        }
    }

    /// The place in `clusters` of the cluster `key`, grown from `base` if it
    /// is new.
    fn add(&mut self, key: ClusterKey, base: &MushroomOptions) -> Result<usize, OptionsError> {
        if let Some(&place) = self.places.get(&key) {
            return Ok(place);
        }

        // Add its bodies, growing them unless they are uploaded already.
        let first = self.variants.len();
        let members = match self.known.get(&key) {
            Some(grown) => {
                self.variants
                    .extend(grown.bodies.iter().map(|body| BuiltVariant {
                        key: body.key,
                        options: body.options.clone(),
                        meshes: BuiltMeshes::Uploaded(body.assets.clone()),
                        bounds: body.bounds,
                        diameter: body.diameter,
                    }));
                grown.members.clone()
            }
            None => {
                let mut options = base.clone();
                options.default_seed = key.0.seed();
                let mushroom = Mushroom::with_compute(self.gpu, options)?;
                for body in mushroom.bodies() {
                    self.variants.push(build_variant(body)?);
                }
                mushroom.members().to_vec()
            }
        };
        let bodies = self.variants.len() - first;
        self.pieces
            .extend((0..bodies as u32).map(|piece| (key.0, piece)));

        // Add the cluster.
        let place = self.clusters.len();
        self.clusters.push(BuiltCluster {
            key,
            first: first as u32,
            bodies,
            members,
        });
        self.places.insert(key, place);
        Ok(place)
    }
}

/// The specimen an instanced body belongs to, and its piece (its place among
/// the specimen's bodies): the body's pool for base seed `base_seed`, at the
/// slot below `slots` whose specimen seed grew it.
///
/// A body that no such slot grew (which an attachment never makes) gets slot
/// `u32::MAX`, past any real slot.
fn body_piece(body: BodyId, base_seed: u32, slots: u32) -> (SpecimenId, u32) {
    let slot = (0..slots)
        .find(|&slot| specimen_seed(base_seed, slot) == body.seed)
        .unwrap_or(u32::MAX);
    (SpecimenId::new(base_seed, body.pool, slot), body.index)
}

/// The details a mushroom made from `options` is drawn at: its game level
/// and lower mesh, with warts left out of the vertex colours, because the
/// material draws them.
fn drawn_lod(options: &MushroomOptions) -> Lod<MushroomDetail> {
    options.game_level.lod().map(|detail| MushroomDetail {
        paint_warts: false,
        ..detail
    })
}

/// Meshes `body` at its game level and its lower mesh, and converts the
/// meshes for Bevy.
fn build_variant(body: &MushroomBody) -> Result<BuiltVariant, OptionsError> {
    let options = body.options().clone();
    let lod = drawn_lod(&options);
    let levels = body.lod_meshes(&lod)?.map(|(_, mesh)| BuiltLevel {
        surfaces: (mesh.surfaces.triangle_count() > 0).then(|| mushroom_mesh(&mesh.surfaces)),
        double_sided: mesh.double_sided,
    });
    let bounds = sphere_around(
        levels
            .iter()
            .filter_map(|level| level.surfaces.as_ref().and_then(mesh_box)),
    );
    Ok(BuiltVariant {
        key: (body.id(), content_hash(&lod.game)),
        options,
        meshes: BuiltMeshes::New(Box::new(levels)),
        bounds,
        diameter: body.bounding_diameter(),
    })
}

fn instance_transform(instance: &MushroomInstance) -> Transform {
    Transform {
        translation: instance.translation,
        rotation: instance.rotation,
        scale: Vec3::splat(instance.scale),
    }
}

/// The box around `mesh`'s positions, or `None` if it has none.
fn mesh_box(mesh: &Mesh) -> Option<Aabb> {
    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return None;
    };
    let (min, max) = positions
        .iter()
        .map(|&p| Vec3::from(p))
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(min, max), p| {
            (min.min(p), max.max(p))
        });
    (min.x <= max.x).then(|| Aabb::from_min_max(min, max))
}

/// A sphere around every box in `boxes`, as a centre and radius; a point at
/// the origin if there are none.
fn sphere_around(boxes: impl Iterator<Item = Aabb>) -> (Vec3, f32) {
    let (min, max) = boxes.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(min, max), aabb| {
        (min.min(aabb.min().into()), max.max(aabb.max().into()))
    });
    if min.x > max.x {
        return (Vec3::ZERO, 0.0);
    }
    let center = (min + max) / 2.0;
    (center, (max - center).length())
}

/// Collects finished background builds: replaces each entity's parts with
/// the new ones, adds its [`GeneratedSpecimen`] if it has one, and triggers
/// [`MushroomFinished`]. A failed build is logged and leaves no parts.
#[expect(clippy::too_many_arguments, reason = "Bevy system parameters")]
pub(crate) fn finish_generation(
    mut commands: Commands,
    mut building: Query<(Entity, &mut Building, Option<&Children>)>,
    parts: Query<(), With<MushroomPart>>,
    mut cache: ResMut<MushroomCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MushroomMaterial>>,
    (asset_server, procedural, library): procgena_texture_bevy::Sources,
    settings: Res<SpawnSettings>,
    quality: Res<LodQuality>,
) {
    for (entity, mut b, kids) in &mut building {
        let Some(result) = block_on(poll_once(&mut b.task)) else {
            continue;
        };
        let input = b.input.clone();
        despawn_parts(&mut commands, kids, &parts);
        commands
            .entity(entity)
            .remove::<(Building, MushroomGenerating)>()
            .insert(Attempted(input.clone()));

        let mut built = match result {
            Ok(built) => built,
            Err(error) => {
                error!("procgena_mushroom_bevy: cannot build mushrooms: {error}");
                commands.entity(entity).remove::<Drawn>();
                commands.trigger(MushroomFinished {
                    entity,
                    result: Err(error),
                });
                continue;
            }
        };

        let textures = (
            &*asset_server,
            settings.textures.as_ref(),
            procedural.as_deref(),
            library.as_deref(),
        );
        let Some(single) = built.single.take() else {
            // An attachment draws through the shared instanced renderer, and
            // waits for each body's impostor when impostors are on.
            let game_levels: Vec<u64> = built.variants.iter().map(|v| v.key.1).collect();
            let mut uploads = (&mut *cache, &mut *meshes, &mut *materials, textures);
            let (attachment, painted) = attachment_draw(built, &mut uploads);
            let mut drawn = commands.entity(entity);
            drawn.remove::<(GeneratedSpecimen, SingleImpostor, BatchImpostors)>();
            if let Some(bake) = settings.impostor {
                drawn.insert(BatchImpostors::new(
                    &attachment.slots,
                    &game_levels,
                    &painted,
                    bake,
                    &settings,
                ));
            }
            drawn.insert(attachment);
            commands.trigger(MushroomFinished {
                entity,
                result: Ok(()),
            });
            continue;
        };

        // Add each variant to Bevy's assets, reusing identical variants that
        // other entities already added.
        let variants: Vec<Arc<VariantAssets>> = built
            .variants
            .into_iter()
            .map(|v| upload(v, &mut cache, &mut meshes, &mut materials, textures))
            .collect();

        // The textures painted on every member, for the impostor key. They
        // differ only if some member was uploaded before a texture was edited.
        let every: Vec<[u8; 8]> = variants.iter().map(|v| v.painted).collect();
        let painted = match every[..] {
            [first, ref others @ ..] if others.iter().all(|one| *one == first) => first,
            _ => content_hash(&every).to_le_bytes(),
        };

        // Spawn one child per member and mesh step. The whole mushroom or
        // cluster switches together, by its size on screen, so every member
        // shares the same bands. Until an impostor is drawn, the lower mesh
        // is drawn on until the cull.
        let chain = chain_ranges(single.diameter, quality.0);
        let mesh_ranges = mesh_ranges(&chain);
        for (i, instance) in built.instances.iter().enumerate() {
            let variant = &variants[instance.variant as usize];
            let transform = instance_transform(instance);
            for (step, level) in [Step::Game, Step::Lower].into_iter().zip(&variant.levels) {
                let Some((mesh, material)) = level else {
                    continue;
                };
                let mut part = commands.spawn((
                    MushroomPart { instance: i, step },
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    transform,
                    ChildOf(entity),
                ));
                if let Some(range) = bevy_range(&mesh_ranges[step.index()]) {
                    part.insert(range);
                }
            }
        }

        let mut drawn = commands.entity(entity);
        drawn
            .remove::<(InstanceBatch, BatchImpostors, SingleImpostor)>()
            .insert(GeneratedSpecimen(Arc::new(single.specimen)));
        if let Some(bake) = settings.impostor {
            // Each variant's placed members bake with that variant's
            // game-level material.
            let parts = single
                .bake_meshes
                .into_iter()
                .zip(&variants)
                .filter_map(|(mesh, variant)| {
                    let (_, material) = variant.levels[Step::Game.index()].as_ref()?;
                    Some((mesh?, material.clone()))
                })
                .collect();
            let (specimen, seed, game_level) = single.impostor;
            drawn.insert(SingleImpostor {
                key: impostor_key(
                    specimen,
                    seed,
                    BakedAs::Single,
                    game_level,
                    bake,
                    &settings,
                    painted,
                ),
                parts,
                ranges: chain,
            });
        }
        commands.trigger(MushroomFinished {
            entity,
            result: Ok(()),
        });
    }
}

/// The fade bands of each step of the shared [`DistanceChain`], by
/// [`Step::index`], for an object whose bounding diameter in the world is
/// `diameter`, seen through a [`ViewScale::DEFAULT`] camera at `quality`.
pub(crate) fn chain_ranges(diameter: f32, quality: Quality) -> [LodRange; 3] {
    let factor = DistanceChain::factor(diameter, ViewScale::DEFAULT);
    DistanceChain::DEFAULT.ranges(factor, quality)
}

/// The fade bands of the game-level and lower meshes with no impostor drawn:
/// as in `chain`, but the lower mesh is drawn on until the cull, where the
/// impostor would have ended.
pub(crate) fn mesh_ranges(chain: &[LodRange; 3]) -> [LodRange; 2] {
    let [game, lower, impostor] = chain.clone();
    let lower = LodRange {
        fade_in: lower.fade_in,
        fade_out: impostor.fade_out,
    };
    [game, lower]
}

/// Bevy's visibility range for a step drawn over `range`, or `None` for a
/// step drawn at every distance.
pub(crate) fn bevy_range(range: &LodRange) -> Option<VisibilityRange> {
    (!range.is_always()).then(|| visibility_range(range))
}

/// The asset server, and where to load textures from when they are wanted:
/// the texture queue and the library the textures are looked up in.
type TextureSource<'a> = (
    &'a AssetServer,
    Option<&'a TextureSize>,
    Option<&'a procgena_texture_bevy::TextureQueue>,
    Option<&'a procgena_texture_bevy::AssetLibrary>,
);

/// Builds the shared renderer's view of a built attachment or layer: a slot
/// per body, with its game-level and lower parts (uploading bodies that aren't
/// cached yet), and a copy per mushroom, or a group per member of each placed
/// cluster. Each copy switches steps by its size: the body's bounding diameter
/// times the copy's scale. Until a body's impostor is added, its lower mesh is
/// drawn until the cull. Also gives the fingerprint of the textures each slot
/// is painted with.
fn attachment_draw(
    built: Built,
    (cache, meshes, materials, textures): &mut (
        &mut MushroomCache,
        &mut Assets<Mesh>,
        &mut Assets<MushroomMaterial>,
        TextureSource,
    ),
) -> (InstanceBatch, Vec<[u8; 8]>) {
    let mut bodies = Vec::with_capacity(built.variants.len());
    let slots: Vec<InstancedSlot> = built
        .variants
        .into_iter()
        .zip(&built.pieces)
        .map(|(variant, &(specimen, piece))| {
            let (key, bounds, diameter) = (variant.key, variant.bounds, variant.diameter);
            let options = variant.options.clone();
            let assets = upload(variant, cache, meshes, materials, *textures);
            let parts = variant_parts(&assets);
            bodies.push(GrownBody {
                key,
                options,
                assets,
                bounds,
                diameter,
            });
            InstancedSlot {
                specimen,
                piece,
                chain: DistanceChain::DEFAULT,
                cull: true,
                impostor: false,
                parts,
                bounds,
            }
        })
        .collect();
    let painted = bodies.iter().map(|body| body.assets.painted).collect();
    let diameters: Vec<f32> = bodies.iter().map(|body| body.diameter).collect();
    let copies: InstancedCopies = match built.placed {
        Some(BuiltCopies {
            source,
            clusters,
            groups,
        }) => {
            // Every member draws all the copies of each group that shows its
            // cluster.
            let groups = groups
                .iter()
                .flat_map(|(place, copies)| {
                    let cluster = &clusters[*place];
                    cluster.members.iter().map(|member| {
                        let slot = cluster.first + member.variant;
                        PlacedGroup {
                            slot,
                            copies: copies.clone(),
                            copy_from_slot: member.transform(),
                            size: diameters[slot as usize] * member.scale,
                        }
                    })
                })
                .collect();

            // Keep the clusters for later builds.
            let mut bodies = bodies.into_iter();
            for cluster in clusters {
                let own = bodies.by_ref().take(cluster.bodies).collect();
                let grown = GrownCluster {
                    bodies: own,
                    members: cluster.members,
                };
                cache.clusters.insert(cluster.key, Arc::new(grown));
            }
            PlacedCopies {
                source,
                groups,
                hidden: Vec::new(),
            }
            .into()
        }
        None => built
            .instances
            .iter()
            .map(|instance| InstancedCopy {
                slot: instance.variant,
                transform: instance_transform(instance).compute_affine(),
                size: diameters[instance.variant as usize] * instance.scale,
                wind_phase: 0.0,
            })
            .collect(),
    };
    let batch = InstanceBatch {
        slots: slots.into(),
        copies,
    };
    (batch, painted)
}

/// Both mesh steps' parts of a variant for the shared renderer.
fn variant_parts(assets: &VariantAssets) -> Vec<InstancedPart> {
    let steps = [Step::Game, Step::Lower].into_iter().zip(&assets.levels);
    steps
        .flat_map(|(step, level)| step_parts(step, level.as_ref()))
        .collect()
}

/// One mesh step's parts for the shared renderer: its surfaces, or nothing
/// if the step has no triangles.
fn step_parts(
    step: Step,
    assets: Option<&(Handle<Mesh>, Handle<MushroomMaterial>)>,
) -> Vec<InstancedPart> {
    assets
        .into_iter()
        .map(|(mesh, material)| InstancedPart {
            step,
            mesh: PartMesh::Mesh(mesh.clone()),
            material: material.clone().untyped(),
        })
        .collect()
}

/// Adds a variant's meshes and materials to Bevy's assets and returns their
/// handles, or returns the cached handles for an identical variant.
/// Materials are shared by every variant with the same material settings.
///
/// `textures` is the asset server and, when textures are wanted, where to
/// load them from; the variant's cap and stem texture sets, if it names
/// them, are loaded once and then reused.
fn upload(
    variant: BuiltVariant,
    cache: &mut MushroomCache,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MushroomMaterial>,
    (asset_server, textures, procedural, library): TextureSource,
) -> Arc<VariantAssets> {
    if let Some(found) = cache.variants.get(&variant.key) {
        return found.clone();
    }
    let new = match variant.meshes {
        BuiltMeshes::New(levels) => *levels,
        BuiltMeshes::Uploaded(assets) => {
            cache.variants.insert(variant.key, assets.clone());
            return assets;
        }
    };

    // The cap and stem texture sets, if this mushroom names them and
    // textures are on.
    let m = &variant.options.material;
    let sources = (procedural, library, asset_server);
    let [cap, stem] = [&m.cap_texture, &m.stem_texture].map(|name| {
        let (set, size) = (name.as_deref()?, textures?.as_str());
        let images = |[color, normal, orh]: [_; 3]| TextureSet { color, normal, orh };
        let cache = &mut cache.texture_sets;
        Some(cache.get(sources, set, size, Layout::Orh, images))
    });

    let o = &variant.options;
    let material_key = material_hash(o);
    let painted = painted_fingerprint([o], library, textures.is_some());
    let own = [&cap, &stem].map(|t| t.as_ref().map(|t| t.fingerprint));
    let mut material = |double_sided: bool| {
        cache
            .materials
            .entry((material_key, own, double_sided))
            .or_insert_with(|| {
                materials.add(mushroom_material(
                    o,
                    double_sided,
                    cap.as_ref().map(|t| &t.images),
                    stem.as_ref().map(|t| &t.images),
                    library,
                ))
            })
            .clone()
    };
    let levels = new.map(|level| {
        level
            .surfaces
            .map(|mesh| (meshes.add(mesh), material(level.double_sided)))
    });
    let assets = Arc::new(VariantAssets { levels, painted });
    cache.variants.insert(variant.key, assets.clone());
    assets
}

/// Returns the content hash of every setting in `o` that a mushroom's
/// materials depend on: the material settings, the size, and the warts and
/// cap outline (for warts). Mushrooms with equal hashes share materials.
fn material_hash(o: &MushroomOptions) -> u64 {
    let mut h = ContentHasher::new();
    h.write(&o.material);
    h.write(&o.size);
    h.write(&o.warts);
    h.write(&o.cap.family);
    h.write(&o.cap.height);
    h.finish()
}

/// Entities whose mushrooms are drawn by an [`InstanceBatch`].
type DrawsBatch = Or<(
    With<MushroomAttachmentParams>,
    With<MushroomLayerParams>,
    With<MushroomPlacedParams>,
)>;

/// Entities whose next build has yet to start: they are new, or wait for
/// another entity's build.
type NotStarted = (
    Without<Building>,
    Or<(Without<Attempted>, With<MushroomGenerating>)>,
);

/// After parts are removed, forgets cached variants and materials that no
/// remaining part draws and no build uses, so Bevy can free them.
#[expect(clippy::too_many_arguments, reason = "Bevy system parameters")]
pub(crate) fn prune_cache(
    mut removed: RemovedComponents<MushroomPart>,
    mut removed_attachments: RemovedComponents<InstanceBatch>,
    mut removed_placed: RemovedComponents<MushroomPlacedParams>,
    mut ended: RemovedComponents<Building>,
    replaced: Query<(), (Changed<InstanceBatch>, DrawsBatch)>,
    parts: Query<&Mesh3d, With<MushroomPart>>,
    attachments: Query<&InstanceBatch, DrawsBatch>,
    (waiting, building): (Query<&MushroomPlacedParams, NotStarted>, Query<&Building>),
    mut cache: ResMut<MushroomCache>,
) {
    let removed = removed.read().count()
        + removed_attachments.read().count()
        + removed_placed.read().count()
        + ended.read().count();
    if removed == 0 && replaced.is_empty() {
        return;
    }

    // Keep variants that some part or attachment still draws or some build
    // uses, then the clusters and materials of those variants. A layer that
    // was just placed again is about to use those of the one it replaces.
    let about_to = waiting.iter().flat_map(|params| {
        placed_clusters(&params.layer).filter_map(|(key, ..)| cache.clusters.get(&key))
    });
    let used: HashSet<BodyKey> = building
        .iter()
        .flat_map(|building| building.known.values())
        .chain(about_to)
        .flat_map(|cluster| cluster.bodies.iter().map(|body| body.key))
        .collect();
    let instanced = attachments
        .iter()
        .flat_map(|attachment| attachment.slots.iter())
        .flat_map(|slot| slot.parts.iter())
        .filter_map(|part| match &part.mesh {
            PartMesh::Mesh(mesh) => Some(mesh.id()),
            PartMesh::External(_) => None,
        });
    let drawn: HashSet<AssetId<Mesh>> = parts.iter().map(|m| m.0.id()).chain(instanced).collect();
    cache.variants.retain(|key, v| {
        let mut meshes = v.levels.iter().flatten();
        used.contains(key) || meshes.any(|(mesh, _)| drawn.contains(&mesh.id()))
    });
    let MushroomCache {
        variants, clusters, ..
    } = &mut *cache;
    clusters.retain(|_, cluster| {
        let mut bodies = cluster.bodies.iter();
        bodies.all(|body| variants.contains_key(&body.key))
    });
    let used: HashSet<AssetId<MushroomMaterial>> = cache
        .variants
        .values()
        .flat_map(|v| v.levels.iter().flatten())
        .map(|(_, material)| material.id())
        .collect();
    cache.materials.retain(|_, m| used.contains(&m.id()));
}

#[cfg(test)]
mod tests {
    use std::ops::Range;
    use std::time::{Duration, Instant};

    use bevy::light::NotShadowCaster;
    use procgena_specimen::{Part, SurfaceMesh, tags};

    use super::*;
    use crate::default_mushroom_impostor;

    /// Results of every [`MushroomFinished`] event, in order.
    #[derive(Resource, Default)]
    struct Finished(Vec<Result<(), MushroomBuildError>>);

    /// A library of every kind an Ecotope names, with the built-in recipes
    /// of the assets folder.
    fn library() -> procgena_core::library::Library {
        static LIBRARY: std::sync::LazyLock<procgena_core::library::Library> =
            std::sync::LazyLock::new(|| {
                let mut library = procgena_core::library::Library::new();
                procgena_biome::register(&mut library);
                library
                    .load_assets(&procgena_core::library::assets_dir())
                    .expect("the assets folder reads");
                library
            });
        LIBRARY.clone()
    }

    /// The built-in mushroom recipe `key`.
    fn builtin(key: &str) -> Arc<MushroomRecipe> {
        library().resolve(key).unwrap()
    }

    /// An app running only the build systems, without rendering.
    fn app() -> App {
        app_with(AssetPlugin::default())
    }

    /// An app running only the build systems, reading assets with `assets`.
    fn app_with(assets: AssetPlugin) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, assets))
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<MushroomMaterial>()
            .init_resource::<Finished>()
            .add_observer(
                |event: On<MushroomFinished>, mut finished: ResMut<Finished>| {
                    finished.0.push(event.result.clone());
                },
            );
        // Impostors are on, but without the impostor plugin nothing bakes:
        // mushrooms keep waiting for theirs.
        crate::add_systems(&mut app, Some(default_mushroom_impostor()));
        app
    }

    /// Updates until `entity` has finished a build, or panics after 30 s.
    fn run_until_finished(app: &mut App, entity: Entity) {
        let deadline = Instant::now() + Duration::from_secs(30);
        app.update();
        while app.world().entity(entity).contains::<MushroomGenerating>()
            || app.world().entity(entity).contains::<Building>()
        {
            assert!(Instant::now() < deadline, "build did not finish");
            std::thread::sleep(Duration::from_millis(1));
            app.update();
        }
        app.update();
    }

    /// The parts under `entity`.
    fn parts(app: &mut App, entity: Entity) -> Vec<MushroomPart> {
        let mut query = app.world_mut().query::<(&MushroomPart, &ChildOf)>();
        query
            .iter(app.world())
            .filter(|(_, parent)| parent.parent() == entity)
            .map(|(part, _)| *part)
            .collect()
    }

    #[test]
    fn a_mushroom_gets_both_meshes_its_specimen_and_waits_for_its_impostor() {
        let mut app = app();
        let entity = app
            .world_mut()
            .spawn(MushroomParams::recipe(&builtin("fly_agaric")))
            .id();
        run_until_finished(&mut app, entity);

        let steps: Vec<Step> = parts(&mut app, entity).iter().map(|p| p.step).collect();
        assert_eq!(steps.len(), 2, "{steps:?}");
        assert!(steps.contains(&Step::Game) && steps.contains(&Step::Lower));
        assert!(app.world().entity(entity).contains::<GeneratedSpecimen>());
        assert_eq!(app.world().resource::<Finished>().0, vec![Ok(())]);

        // The impostor is baked from the game-level mesh, with its material.
        let waiting = app.world().entity(entity).get::<SingleImpostor>().unwrap();
        assert_eq!(waiting.parts.len(), 1);

        // Removing the request removes the parts, the specimen and the wait
        // for the impostor.
        app.world_mut()
            .entity_mut(entity)
            .remove::<MushroomParams>();
        app.update();
        assert!(self::parts(&mut app, entity).is_empty());
        assert!(!app.world().entity(entity).contains::<GeneratedSpecimen>());
        assert!(!app.world().entity(entity).contains::<SingleImpostor>());
    }

    #[test]
    fn without_impostors_nothing_waits_for_one() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<MushroomMaterial>();
        crate::add_systems(&mut app, None);
        let entity = app
            .world_mut()
            .spawn(MushroomParams::recipe(&builtin("button")))
            .id();
        run_until_finished(&mut app, entity);
        assert!(!parts(&mut app, entity).is_empty());
        assert!(!app.world().entity(entity).contains::<SingleImpostor>());
    }

    #[test]
    fn identical_mushrooms_share_meshes_and_rebuild_on_change() {
        let mut app = app();
        let a = app
            .world_mut()
            .spawn(MushroomParams::recipe(&builtin("button")))
            .id();
        let b = app
            .world_mut()
            .spawn(MushroomParams::recipe(&builtin("button")))
            .id();
        run_until_finished(&mut app, a);
        run_until_finished(&mut app, b);
        let meshes = |app: &mut App, e: Entity| {
            let mut q = app.world_mut().query::<(&Mesh3d, &ChildOf)>();
            let mut ids: Vec<_> = q
                .iter(app.world())
                .filter(|(_, p)| p.parent() == e)
                .map(|(m, _)| m.0.id())
                .collect();
            ids.sort();
            ids
        };
        assert_eq!(meshes(&mut app, a), meshes(&mut app, b));

        // New options rebuild.
        let mut options = builtin("button").mushroom.clone();
        options.default_seed = 9;
        *app.world_mut().get_mut::<MushroomParams>(a).unwrap() = MushroomParams::new(options);
        run_until_finished(&mut app, a);
        assert_ne!(meshes(&mut app, a), meshes(&mut app, b));
        assert_eq!(app.world().resource::<Finished>().0.len(), 3);
    }

    #[test]
    fn options_set_back_during_a_rebuild_are_drawn() {
        let mut app = app();
        let first = MushroomParams::recipe(&builtin("button"));
        let entity = app.world_mut().spawn(first.clone()).id();
        run_until_finished(&mut app, entity);

        // Set back while the other options are still being built.
        let mut options = builtin("button").mushroom.clone();
        options.default_seed = 9;
        app.world_mut()
            .entity_mut(entity)
            .insert(MushroomParams::new(options));
        app.world_mut()
            .run_system_cached(start_generation)
            .expect("the build starts");
        assert!(app.world().entity(entity).contains::<Building>());
        app.world_mut().entity_mut(entity).insert(first.clone());
        run_until_finished(&mut app, entity);
        let MushroomParams::Options(first) = first else {
            panic!("the recipe gives options");
        };
        let built = &app.world().get::<Attempted>(entity).unwrap().0;
        assert_eq!(*built, Input::Single(first));
    }

    #[test]
    fn recipe_files_load_on_their_base() {
        // Write a recipe file into a fresh asset folder.
        let dir = std::env::temp_dir().join(format!(
            "procgena_mushroom_bevy_assets_{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("pale.mushroom.yml"),
            "base: button\nmushroom:\n  default_seed: 9\n  material:\n    cap_centre: \"#c09060\"\n",
        )
        .unwrap();

        let mut app = app_with(AssetPlugin {
            file_path: dir.to_string_lossy().into_owned(),
            ..default()
        });
        let handle = app
            .world()
            .resource::<AssetServer>()
            .load::<MushroomRecipeAsset>("pale.mushroom.yml");
        let entity = app
            .world_mut()
            .spawn(MushroomParams::Asset(handle.clone()))
            .id();
        run_until_finished(&mut app, entity);
        std::fs::remove_dir_all(&dir).unwrap();

        // Settings the file leaves out keep the base recipe's values.
        let mut expected = builtin("button").mushroom.clone();
        expected.default_seed = 9;
        expected.material.cap_centre = "#c09060".into();
        let assets = app.world().resource::<Assets<MushroomRecipeAsset>>();
        let recipe = &assets.get(&handle).unwrap().0;
        assert_eq!(recipe.mushroom, expected);
        assert_eq!(recipe.key, "pale");
        assert!(!parts(&mut app, entity).is_empty());
        assert_eq!(app.world().resource::<Finished>().0, vec![Ok(())]);
    }

    #[test]
    fn invalid_options_finish_with_an_error() {
        let mut app = app();
        let options = MushroomOptions {
            size: 0.0,
            ..MushroomOptions::default()
        };
        let entity = app.world_mut().spawn(MushroomParams::new(options)).id();
        run_until_finished(&mut app, entity);
        assert!(parts(&mut app, entity).is_empty());
        assert!(matches!(
            app.world().resource::<Finished>().0[..],
            [Err(MushroomBuildError::Options(_))]
        ));
    }

    #[test]
    fn a_cluster_spawns_every_member() {
        let mut app = app();
        let mut options = builtin("button").mushroom.clone();
        options.cluster.stems = 4;
        let entity = app.world_mut().spawn(MushroomParams::new(options)).id();
        run_until_finished(&mut app, entity);
        let instances: HashSet<usize> =
            parts(&mut app, entity).iter().map(|p| p.instance).collect();
        assert!(instances.len() >= 3, "{instances:?}");
        assert!(app.world().entity(entity).contains::<GeneratedSpecimen>());

        // One impostor shows the whole cluster: it is baked from every
        // member's game-level mesh.
        let mut query = app
            .world_mut()
            .query::<(&MushroomPart, &Mesh3d, &ChildOf)>();
        let meshes = app.world().resource::<Assets<Mesh>>();
        let drawn: usize = query
            .iter(app.world())
            .filter(|(part, _, parent)| part.step == Step::Game && parent.parent() == entity)
            .map(|(_, mesh, _)| meshes.get(&mesh.0).unwrap().count_vertices())
            .sum();
        let waiting = app.world().entity(entity).get::<SingleImpostor>().unwrap();
        let baked: usize = waiting.parts.iter().map(|(m, _)| m.count_vertices()).sum();
        assert_eq!(baked, drawn);
    }

    /// A host entity with a ground specimen, at `scale`.
    fn host(app: &mut App, scale: Vec3) -> Entity {
        let part = Part::new([tags::GROUND], SurfaceMesh::ground(1.0, 4));
        app.world_mut()
            .spawn((
                GeneratedSpecimen(Arc::new(Specimen::single(vec![part]))),
                Transform::from_scale(scale),
            ))
            .id()
    }

    fn attachment() -> MushroomAttachmentParams {
        MushroomAttachmentParams {
            mushroom: Arc::new(builtin("porcini").mushroom.clone()),
            attachment: AttachmentOptions {
                density: 20.0,
                ..AttachmentOptions::default()
            },
        }
    }

    #[test]
    fn a_attachment_waits_for_its_host_and_grows_on_it() {
        let mut app = app();
        let orphan = app.world_mut().spawn(attachment()).id();
        app.update();
        assert!(app.world().entity(orphan).contains::<MushroomGenerating>());

        let host = host(&mut app, Vec3::ONE);
        let entity = app.world_mut().spawn((attachment(), ChildOf(host))).id();
        run_until_finished(&mut app, entity);
        assert!(!copies(&app, entity).is_empty());
        assert!(parts(&mut app, entity).is_empty(), "no entity per mushroom");
        assert_eq!(app.world().resource::<Finished>().0, vec![Ok(())]);

        // Every body is a slot with a real specimen id, drawing both of its
        // cached meshes.
        assert_draws_cached_variants(&app, entity);
        let drawn = app.world().entity(entity).get::<InstanceBatch>().unwrap();
        for slot in drawn.slots.iter() {
            assert!(
                slot.specimen.slot < u32::MAX,
                "a body with no specimen slot"
            );
            assert_eq!(slot.chain, DistanceChain::DEFAULT);
            assert!(!slot.impostor, "the game-level and lower meshes");
        }
        // Each body waits for its impostor.
        assert!(app.world().entity(entity).contains::<BatchImpostors>());

        // Losing the host's specimen removes the mushrooms.
        app.world_mut()
            .entity_mut(host)
            .remove::<GeneratedSpecimen>();
        app.update();
        assert!(copies(&app, entity).is_empty());
        assert!(app.world().entity(entity).contains::<MushroomGenerating>());
    }

    /// The copies `entity` draws through the shared renderer, if any.
    fn copies(app: &App, entity: Entity) -> Vec<InstancedCopy> {
        app.world()
            .entity(entity)
            .get::<InstanceBatch>()
            .map(|attachment| attachment.copies.listed().unwrap().to_vec())
            .unwrap_or_default()
    }

    /// Checks that each slot `entity` draws has both mesh steps of its own
    /// body, as the cache keeps them.
    fn assert_draws_cached_variants(app: &App, entity: Entity) {
        let cache = app.world().resource::<MushroomCache>();
        let slots = &app.world().get::<InstanceBatch>(entity).unwrap().slots;
        assert!(!slots.is_empty());
        for slot in slots.iter() {
            let seed = slot.specimen.seed();
            let mut own = cache.variants.iter().filter(|((body, _), _)| {
                (body.pool, body.seed, body.index) == (slot.specimen.pool, seed, slot.piece)
            });
            assert!(own.any(|(_, assets)| slot.parts == variant_parts(assets)));
            let steps: Vec<_> = slot.parts.iter().map(|part| part.step).collect();
            assert_eq!(steps, [Step::Game, Step::Lower]);
        }
    }

    /// A placed layer of enoki clusters and single chanterelles, of two
    /// variants each, at `sides` around each stem.
    fn placed_layer(sides: u32) -> procgena_biome::GpuPlacement {
        let recipe = format!(
            r"
ecotope:
  layers:
    fungi:
      algorithm: points
      priority: 250
      cell: 0.25
      entries:
        clusters:
          mushroom: {{ base: enoki, game_level: {{ stem_sides: {sides} }} }}
          density: 1
          variants: 2
          size: [0.8, 1.35]
        singles: {{ mushroom: chanterelle, density: 1, variants: 2 }}
"
        );
        let recipe = library().read::<procgena_biome::EcotopeRecipe>("fungi", &recipe);
        let area = PlacementArea::new(bevy::math::DVec2::new(3.0, -2.0), Vec2::splat(6.0));
        let input = PlacementInput::new(&procgena_core::FlatGround, area, 5);
        let ecotope = recipe.unwrap().ecotope;
        ecotope.place_on_gpu(&input, None).unwrap()
    }

    #[test]
    fn placed_clusters_draw_every_member_at_every_copy() {
        let mut app = app();
        let placed = placed_layer(12);
        let layer = Arc::new(placed.layers()[0].clone());
        let params = MushroomPlacedParams {
            layer: layer.clone(),
        };
        let entity = app.world_mut().spawn(params.clone()).id();
        run_until_finished(&mut app, entity);
        assert_eq!(app.world().resource::<Finished>().0, vec![Ok(())]);
        assert!(parts(&mut app, entity).is_empty(), "no entity per mushroom");
        assert_draws_cached_variants(&app, entity);

        // The layer's own buffer is drawn.
        let drawn = app.world().get::<InstanceBatch>(entity).unwrap();
        let InstancedCopies::Placed(copies) = &drawn.copies else {
            panic!("the mushrooms are listed on the CPU");
        };
        assert!(copies.source.compute.is_same(placed.compute()));
        assert_eq!(Some(&copies.source.buffer), layer.buffer());

        // Each variant's own cluster has a group for each of its members, over
        // all the variant's copies.
        let mut groups = copies.groups.iter();
        let mut largest = 0;
        for variant in layer.groups() {
            let entry = &layer.settings().entries[&variant.entry];
            let AssetOptions::Mushroom(base) = entry.asset.options() else {
                panic!("only mushrooms grow here");
            };
            let mut options = base.clone();
            options.default_seed = layer.specimen_seed(variant.variant);
            let grown = Mushroom::new(options).unwrap();
            largest = largest.max(grown.members().len());
            for member in grown.members() {
                let group = groups.next().expect("a group for every member");
                let body = &grown.bodies()[member.variant as usize];
                let slot = &drawn.slots[group.slot as usize];
                assert_eq!(slot.specimen.seed(), body.id().seed);
                assert_eq!(slot.piece, member.variant);
                assert_eq!(group.copies, variant.copies);
                assert_eq!(group.copy_from_slot, member.transform());
                assert_eq!(group.size, body.bounding_diameter() * member.scale);
            }
        }
        assert!(groups.next().is_none());
        assert!(largest > 1, "enoki grows in clusters");
        assert_eq!(layer.groups().count(), 4);

        // The same layer again is not rebuilt.
        app.world_mut().entity_mut(entity).insert(params);
        app.update();
        assert!(!app.world().entity(entity).contains::<Building>());
        assert_eq!(app.world().resource::<Finished>().0.len(), 1);

        // Without the component nothing is drawn.
        app.world_mut()
            .entity_mut(entity)
            .remove::<MushroomPlacedParams>();
        app.update();
        assert!(!app.world().entity(entity).contains::<InstanceBatch>());
    }

    /// Two layers of enoki clusters. Every entry names the same recipe, and
    /// three variants of it are asked for in all.
    fn shared_layers() -> Ecotope {
        let recipe = r"
ecotope:
  layers:
    upper:
      algorithm: points
      priority: 300
      cell: 0.25
      entries:
        many: { mushroom: enoki, density: 2, variants: 3 }
        few: { mushroom: enoki, density: 2, variants: 1 }
    lower:
      algorithm: points
      priority: 200
      cell: 0.25
      entries:
        small: { mushroom: enoki, density: 2, variants: 2, size: [0.4, 0.6] }
";
        let recipe = library().read::<procgena_biome::EcotopeRecipe>("fungi", recipe);
        recipe.unwrap().ecotope
    }

    /// Every body of the three enoki clusters of `base_seed`, by seed and
    /// place in its cluster, in order.
    fn three_clusters(base_seed: u32) -> Vec<(u32, u32)> {
        let enoki = library().resolve::<MushroomRecipe>("enoki").unwrap();
        let mut bodies: Vec<(u32, u32)> = (0..3)
            .flat_map(|slot| {
                let mut options = enoki.mushroom.clone();
                options.default_seed = specimen_seed(base_seed, slot);
                let grown = Mushroom::new(options).unwrap();
                let ids = grown.bodies().iter().map(|body| body.id());
                ids.map(|id| (id.seed, id.index)).collect::<Vec<_>>()
            })
            .collect();
        bodies.sort_unstable();
        bodies
    }

    /// The bodies `built` meshed or reused, as [`three_clusters`] lists them.
    fn built_bodies(built: &Built) -> Vec<(u32, u32)> {
        let ids = built.variants.iter().map(|variant| variant.key.0);
        let mut bodies: Vec<(u32, u32)> = ids.map(|id| (id.seed, id.index)).collect();
        bodies.sort_unstable();
        bodies
    }

    #[test]
    fn entries_that_share_a_recipe_grow_each_variant_once() {
        let gpu = Compute::headless().unwrap();
        let area = PlacementArea::new(bevy::math::DVec2::ZERO, Vec2::splat(6.0));
        let ground = Arc::new(procgena_core::FlatGround);

        // A placed layer.
        let input = PlacementInput::new(&procgena_core::FlatGround, area, 5);
        let placed = shared_layers().place_on_gpu(&input, None).unwrap();
        let layer = Arc::new(placed.layers()[0].clone());
        assert_eq!(layer.groups().count(), 6);
        let input = Input::Placed(layer);
        let built = build(&gpu, &input, &KnownClusters::new()).unwrap();
        assert_eq!(built_bodies(&built), three_clusters(0));

        // Every layer of an Ecotope on given ground, with the shapes of the
        // base seed it is given.
        for base_seed in [0, 7] {
            let input = Input::Ground(MushroomLayerParams {
                ecotope: shared_layers(),
                base_seed,
                ground: ground.clone(),
                area,
                mask: None,
            });
            let built = build(&gpu, &input, &KnownClusters::new()).unwrap();
            assert_eq!(built_bodies(&built), three_clusters(base_seed));
            assert_eq!(built.pieces.len(), built.variants.len());
            let slots = built.instances.iter().map(|instance| instance.variant);
            let shown: HashSet<u32> = slots.collect();
            assert_eq!(shown.len(), built.variants.len());
        }
    }

    #[test]
    fn layers_built_at_the_same_time_grow_each_variant_once() {
        let mut app = app();
        let area = PlacementArea::new(bevy::math::DVec2::ZERO, Vec2::splat(6.0));
        let input = PlacementInput::new(&procgena_core::FlatGround, area, 5);
        let placed = shared_layers().place_on_gpu(&input, None).unwrap();
        let layers: Vec<Entity> = placed
            .layers()
            .iter()
            .map(|layer| {
                let layer = Arc::new(layer.clone());
                app.world_mut().spawn(MushroomPlacedParams { layer }).id()
            })
            .collect();

        // No two builds grow the same variant.
        app.world_mut().run_system_cached(start_generation).unwrap();
        let mut grown = HashSet::new();
        for &entity in &layers {
            assert!(app.world().entity(entity).contains::<MushroomGenerating>());
            let Some(building) = app.world().get::<Building>(entity) else {
                continue;
            };
            let Input::Placed(layer) = &building.input else {
                panic!("only placed layers are drawn");
            };
            let new: HashSet<_> = placed_clusters(layer)
                .map(|(key, ..)| key)
                .filter(|key| !building.known.contains_key(key))
                .collect();
            for key in new {
                assert!(grown.insert(key), "{key:?} is grown twice");
            }
        }
        assert_eq!(grown.len(), 3);

        // Both are drawn in the end, with the same meshes.
        for &entity in &layers {
            run_until_finished(&mut app, entity);
            assert_draws_cached_variants(&app, entity);
        }
        assert_eq!(app.world().resource::<Finished>().0, vec![Ok(()); 2]);
        assert_eq!(app.world().resource::<MushroomCache>().clusters.len(), 3);
    }

    #[test]
    fn a_layer_waiting_for_another_starts_when_that_one_goes() {
        let mut app = app();
        let area = PlacementArea::new(bevy::math::DVec2::ZERO, Vec2::splat(6.0));
        let input = PlacementInput::new(&procgena_core::FlatGround, area, 5);
        let placed = shared_layers().place_on_gpu(&input, None).unwrap();
        let spawn = |app: &mut App, index: usize| {
            let layer = Arc::new(placed.layers()[index].clone());
            app.world_mut().spawn(MushroomPlacedParams { layer }).id()
        };
        let first = spawn(&mut app, 0);
        app.world_mut().run_system_cached(start_generation).unwrap();
        let second = spawn(&mut app, 1);
        app.world_mut().run_system_cached(start_generation).unwrap();
        assert!(!app.world().entity(second).contains::<Building>());

        // The first never finishes, so the second grows the clusters.
        app.world_mut().despawn(first);
        run_until_finished(&mut app, second);
        assert_draws_cached_variants(&app, second);
    }

    #[test]
    fn clusters_placed_again_keep_their_meshes_until_nothing_draws_them() {
        let mut app = app();
        let spawn = |app: &mut App| {
            let layer = Arc::new(placed_layer(12).layers()[0].clone());
            app.world_mut().spawn(MushroomPlacedParams { layer }).id()
        };
        // What an entity draws, all but the buffer its copies are in.
        let drawn = |app: &App, entity: Entity| {
            let batch = app.world().get::<InstanceBatch>(entity).unwrap();
            let InstancedCopies::Placed(copies) = &batch.copies else {
                panic!("the mushrooms are listed on the CPU");
            };
            let slots = batch.slots.iter();
            let slots: Vec<_> = slots
                .map(|slot| (slot.specimen, slot.piece, slot.parts.clone(), slot.bounds))
                .collect();
            (slots, copies.groups.clone())
        };
        let first = spawn(&mut app);
        run_until_finished(&mut app, first);
        let before = drawn(&app, first);

        // The old layer goes before the new one is built.
        let second = spawn(&mut app);
        app.world_mut().despawn(first);
        app.world_mut().run_system_cached(prune_cache).unwrap();
        app.world_mut().run_system_cached(start_generation).unwrap();

        // Its build grows nothing again.
        let building = app.world().get::<Building>(second).unwrap();
        assert_eq!(building.known.len(), 4);
        let gpu = Compute::headless().unwrap();
        let built = build(&gpu, &building.input, &building.known).unwrap();
        assert_eq!(built.variants.len(), before.0.len());
        let mut meshes = built.variants.iter().map(|variant| &variant.meshes);
        assert!(meshes.all(|meshes| matches!(meshes, BuiltMeshes::Uploaded(_))));

        // The same meshes are drawn.
        run_until_finished(&mut app, second);
        assert_eq!(drawn(&app, second), before);
        assert_draws_cached_variants(&app, second);

        // A running build alone keeps the clusters, until it is removed.
        let kept = |app: &mut App| {
            app.world_mut().run_system_cached(prune_cache).unwrap();
            let cache = app.world().resource::<MushroomCache>();
            (cache.variants.is_empty(), cache.clusters.len())
        };
        let third = spawn(&mut app);
        app.world_mut().run_system_cached(start_generation).unwrap();
        app.world_mut().despawn(second);
        assert_eq!(kept(&mut app), (false, 4));
        app.world_mut().despawn(third);
        assert_eq!(kept(&mut app), (true, 0));
    }

    #[test]
    fn an_edited_texture_is_made_again() {
        let mut app = app();
        procgena_texture_bevy::install(&mut app);
        app.world_mut().resource_mut::<SpawnSettings>().textures =
            Some(procgena_mushroom::TextureSize::Size512);

        // The fingerprint, cap material and cap images of a fly agaric with
        // `sides` around its cap, and its impostor's key.
        let draw = |app: &mut App, sides: u32| {
            let mut options = builtin("fly_agaric").mushroom.clone();
            options.material.cap_texture = Some("fly_agaric_cap".to_owned());
            options.game_level.cap_sides = sides;
            let level = content_hash(&drawn_lod(&options).game);
            let entity = app.world_mut().spawn(MushroomParams::new(options)).id();
            run_until_finished(app, entity);
            let cache = app.world().resource::<MushroomCache>();
            let mut variants = cache.variants.iter();
            let (_, assets) = variants.find(|((_, game), _)| *game == level).unwrap();
            let material = &assets.levels[0].as_ref().unwrap().1;
            let materials = app.world().resource::<Assets<MushroomMaterial>>();
            let drawn = &materials.get(material).unwrap().extension;
            let color = drawn.cap_color.as_ref().unwrap().id();
            let key = app.world().get::<SingleImpostor>(entity).unwrap().key;
            ((assets.painted, material.id(), color), key)
        };
        let (before, key) = draw(&mut app, 12);
        assert_eq!(draw(&mut app, 14).0, before, "the same texture is reused");

        // Another texture under the same name.
        let mut library = app
            .world_mut()
            .resource_mut::<procgena_core_bevy::AssetLibrary>();
        let mut edited = (**library).clone();
        let text = "name: Edited\ntexture:\n  pattern: cap\n  default_seed: 5\n";
        edited.add("texture", "fly_agaric_cap", text, None).unwrap();
        library.set(edited);
        let (after, _) = draw(&mut app, 16);
        assert_ne!(after.0, before.0);
        assert_ne!(after.1, before.1);
        assert_ne!(after.2, before.2);

        // A mushroom drawn with meshes from before the edit still wears the
        // old texture, and its impostor is keyed by that one.
        let (again, again_key) = draw(&mut app, 12);
        assert_eq!((again.0, again.1), (before.0, before.1));
        assert!(again_key == key);
    }

    #[test]
    fn a_new_game_level_draws_new_meshes() {
        let mut app = app();
        let mut draw = |sides| {
            let layer = Arc::new(placed_layer(sides).layers()[0].clone());
            let entity = app.world_mut().spawn(MushroomPlacedParams { layer }).id();
            run_until_finished(&mut app, entity);
            assert_draws_cached_variants(&app, entity);
            app.world()
                .get::<InstanceBatch>(entity)
                .unwrap()
                .slots
                .clone()
        };
        let (coarse, fine) = (draw(8), draw(12));
        assert_eq!(coarse.len(), fine.len());
        let clusters = library().resolve::<MushroomRecipe>("enoki").unwrap();
        let mut changed = 0;
        for (a, b) in coarse.iter().zip(fine.iter()) {
            assert_eq!((a.specimen, a.piece), (b.specimen, b.piece));
            let is_cluster = a.specimen.pool == clusters.mushroom.pool();
            assert_eq!(a.parts != b.parts, is_cluster);
            changed += u32::from(is_cluster);
        }
        assert!(changed > 0);
    }

    #[test]
    fn a_ground_layer_draws_each_member_at_its_ground_height() {
        let mut app = app();
        let ground: Arc<dyn Ground> =
            Arc::new(|p: bevy::math::DVec2| 0.3 * (p.x as f32 * 0.8).sin());
        let params = MushroomLayerParams {
            ecotope: library()
                .read::<procgena_biome::EcotopeRecipe>(
                    "fungi",
                    r"
ecotope:
  layers:
    fungi:
      algorithm: points
      priority: 250
      cell: 0.125
      entries:
        growth: { mushroom: button, density: 2, variants: 2, sink: 0.05 }
",
                )
                .unwrap()
                .ecotope,
            base_seed: 0,
            ground: ground.clone(),
            area: PlacementArea::new(bevy::math::DVec2::ZERO, Vec2::splat(4.0)),
            mask: None,
        };
        let entity = app.world_mut().spawn(params.clone()).id();
        run_until_finished(&mut app, entity);
        assert_eq!(app.world().resource::<Finished>().0, vec![Ok(())]);

        // Every copy retains the authored sink below its local ground and
        // switches steps by its body's bounding diameter at its scale.
        let copies = copies(&app, entity);
        assert!(!copies.is_empty());
        for copy in &copies {
            let t = Vec3::from(copy.transform.translation);
            let h = ground.height(bevy::math::DVec2::new(t.x.into(), t.z.into()));
            assert!(
                (t.y - h + 0.05).abs() < 0.001,
                "copy at {t} over ground {h}"
            );
            assert!(copy.size > 0.);
        }
        // The same ground and settings don't rebuild; a new ground does.
        app.update();
        assert_eq!(app.world().resource::<Finished>().0.len(), 1);
        app.world_mut()
            .entity_mut(entity)
            .insert(MushroomLayerParams {
                ground: Arc::new(procgena_core::FlatGround),
                ..params
            });
        run_until_finished(&mut app, entity);
        assert_eq!(app.world().resource::<Finished>().0.len(), 2);
    }

    #[test]
    fn a_stretched_host_is_rejected() {
        let mut app = app();
        let host = host(&mut app, Vec3::new(1.0, 2.0, 1.0));
        let entity = app.world_mut().spawn((attachment(), ChildOf(host))).id();
        run_until_finished(&mut app, entity);
        assert_eq!(
            app.world().resource::<Finished>().0,
            vec![Err(MushroomBuildError::NonUniformScale)]
        );
    }

    /// The fade-in and fade-out margins of `range`.
    fn margins(range: &VisibilityRange) -> (Range<f32>, Range<f32>) {
        (range.start_margin.clone(), range.end_margin.clone())
    }

    /// Each part under `entity` with its step, distance band and whether it
    /// casts shadows.
    fn ranges(app: &mut App, entity: Entity) -> Vec<(Step, VisibilityRange, bool)> {
        let mut query = app.world_mut().query::<(
            &MushroomPart,
            &VisibilityRange,
            Has<NotShadowCaster>,
            &ChildOf,
        )>();
        query
            .iter(app.world())
            .filter(|(.., parent)| parent.parent() == entity)
            .map(|(part, range, shadowless, _)| (part.step, range.clone(), !shadowless))
            .collect()
    }

    #[test]
    fn steps_follow_the_chain_and_the_lower_mesh_fades_out_at_the_cull() {
        let mut app = app();
        let options = builtin("porcini").mushroom.clone();
        let entity = app
            .world_mut()
            .spawn(MushroomParams::new(options.clone()))
            .id();
        run_until_finished(&mut app, entity);

        // Each mesh shows over its step's band for the mushroom's size on
        // screen, with the lower mesh drawn until the cull while no impostor
        // is drawn, and both cast shadows.
        let diameter = Mushroom::new(options).unwrap().bounding_diameter();
        let chain = chain_ranges(diameter, Quality::High);
        let expected = mesh_ranges(&chain);
        let parts = ranges(&mut app, entity);
        assert_eq!(parts.len(), 2);
        for (step, range, shadows) in &parts {
            let want = visibility_range(&expected[step.index()]);
            assert_eq!(margins(range), margins(&want), "{step:?}");
            assert!(!range.use_aabb);
            assert!(*shadows, "{step:?}");
        }
        assert_eq!(expected[1].fade_in, chain[1].fade_in);
        assert_eq!(expected[1].fade_out, chain[2].fade_out);

        // Once the impostor is drawn, the steps take the chain's own bands.
        let waiting = app.world().entity(entity).get::<SingleImpostor>().unwrap();
        assert_eq!(waiting.ranges, chain);
    }

    #[test]
    fn the_quality_setting_scales_every_band() {
        let mut app = app();
        app.insert_resource(LodQuality(Quality::Low));
        let options = builtin("porcini").mushroom.clone();
        let entity = app
            .world_mut()
            .spawn(MushroomParams::new(options.clone()))
            .id();
        run_until_finished(&mut app, entity);

        let diameter = Mushroom::new(options).unwrap().bounding_diameter();
        let expected = mesh_ranges(&chain_ranges(diameter, Quality::Low));
        for (step, range, _) in ranges(&mut app, entity) {
            let want = visibility_range(&expected[step.index()]);
            assert_eq!(margins(&range), margins(&want), "{step:?}");
        }
    }
}
