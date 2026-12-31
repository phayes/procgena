//! Components that request dead wood, and the systems that build it on
//! background threads and draw it: a single piece as child entities for its
//! game-level mesh, its lower mesh and its impostor, and an Ecotope through
//! the shared instanced renderer.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use bevy::asset::UntypedHandle;
use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext};
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::NoAutoAabb;
use bevy::math::{Affine3A, DVec2};
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use bevy::transform::helper::TransformHelper;
use procgena_biome::{
    AssetOptions, Ecotope, EcotopePlacement, GpuLayer, Layer, PlacementArea, PlacementInput,
};
use procgena_core::chain::{DistanceChain, Step, ViewScale};
use procgena_core::{
    ChildKey, ContentHash, ContentHasher, LodRange, PoolId, Quality, SpecimenId, content_hash,
};
use procgena_core_bevy::instanced::{
    InstanceBatch, InstancedCopy, InstancedPart, InstancedSlot, InstancedStandardMaterial,
    PartMesh, PlacedBuffer, PlacedCopies, PlacedGroup,
};
use procgena_core_bevy::{LoaderLibrary, LodQuality, RenderCompute, visibility_range};
use procgena_deadwood::gpu::Compute;
use procgena_deadwood::{
    DeadwoodMesh, DeadwoodOptions, DeadwoodRecipe, FlatGround, Ground, HeightGrid, OptionsError,
    Piece, RestingPose, TextureSize, specimen_from_meshes,
};
use procgena_impostor_bevy::BakeSettings;
use procgena_specimen::{GeneratedSpecimen, Specimen, TagFilter};
use procgena_texture_bevy::{Layout, TextureCache};

use crate::impostor::{DeadwoodImpostorAssets, painted_fingerprint};
use crate::material::{
    BarkTextures, DeadwoodMaterial, EndTextures, deadwood_material, leaf_material,
};
use crate::mesh::{deadwood_mesh, ribbon_aabb, ribbon_mesh};

/// Asks for one piece of dead wood (a log, branch or stump) resting on the
/// ground at the entity's position.
///
/// Spawn it after adding [`DeadwoodPlugin`](crate::DeadwoodPlugin). The
/// piece is built in the background and appears as [`DeadwoodPart`]
/// children: its game-level mesh, its lower mesh and, once baked, its
/// impostor. Pieces with the same options share meshes and materials, so
/// many identical ones are cheap.
///
/// The piece lies on flat ground at the entity's `y`. Once the parts
/// appear, the entity also gets a [`DeadwoodPose`], whose
/// [`burial`](RestingPose::burial) says how far to lower the entity to sink
/// a decayed piece into the ground, and a [`GeneratedSpecimen`] describing
/// the piece, so other generators can grow on it (for example a
/// `procgena_clump_bevy` moss child). Changing the options rebuilds the
/// piece; removing this component removes the parts, the pose and the
/// specimen.
#[derive(Component, Debug, Clone, PartialEq)]
#[require(Transform, Visibility)]
pub enum DeadwoodParams {
    /// Options held in memory. [`DeadwoodParams::new`] wraps them for you.
    Options(Arc<DeadwoodOptions>),
    /// A recipe loaded from a `.deadwood.yml` file. The piece waits for the
    /// file to load, and rebuilds when the file changes if Bevy is watching
    /// asset files.
    Asset(Handle<DeadwoodRecipeAsset>),
}

impl DeadwoodParams {
    /// Asks for a piece made from `options`.
    pub fn new(options: DeadwoodOptions) -> Self {
        Self::Options(Arc::new(options))
    }

    /// Asks for a piece made from a recipe's settings.
    pub fn recipe(recipe: &DeadwoodRecipe) -> Self {
        Self::new(recipe.deadwood.clone())
    }
}

/// Spreads sticks and twigs over a rectangle of ground centred on the
/// entity.
///
/// The sticks are a few variants, each drawn many times. Once built, the
/// entity gets an [`InstanceBatch`] that draws every stick through the
/// shared instanced renderer, with no entity per stick. Where the sticks lie
/// comes from [`Ecotope::default_seed`].
#[derive(Component, Debug, Clone, PartialEq)]
#[require(Transform, Visibility)]
pub struct DeadwoodLayerParams {
    /// How many sticks, of what sizes and decay.
    pub ecotope: Ecotope,
    /// The project's base seed, which the shapes of the sticks come from.
    /// Use [`DEFAULT_BASE_SEED`](procgena_core::DEFAULT_BASE_SEED) if you
    /// have none.
    pub base_seed: u32,
    /// Width (X) and depth (Z) of the rectangle to cover, in metres. Both
    /// must be positive.
    pub size: Vec2,
    /// The ground the sticks lie on.
    pub ground: LayerGround,
}

/// Draws the dead wood of one layer that is already placed on the GPU, such as
/// an Ecotope's logs, relative to this entity.
///
/// Each of the layer's variants is meshed once, however many copies it
/// has, and every copy is drawn through the shared instanced renderer, as
/// for a [`DeadwoodLayerParams`]. The placed layer carries the specimen seeds.
/// Its other kinds of entry are left out. The entity's [`InstanceBatch`] has
/// no list of the copies.
#[derive(Component, Debug, Clone)]
#[require(Transform, Visibility)]
pub struct DeadwoodPlacedParams {
    /// The placed copies and their variants. They must be on the renderer's
    /// GPU device, or they aren't drawn.
    pub layer: Arc<GpuLayer>,
}

/// The ground a [`DeadwoodLayerParams`] lays its sticks on.
#[derive(Debug, Clone, PartialEq)]
pub enum LayerGround {
    /// Flat ground at the entity's `y`.
    Flat,
    /// The surface of the entity's parent, which must have a
    /// [`GeneratedSpecimen`], such as terrain from another procgena
    /// generator.
    ///
    /// Spawn the ecotope as a child of that host and leave its own
    /// transform at its default. The ground is the highest surface of the
    /// specimen's first level that `filter` matches, read in the host's own
    /// coordinates with its Y as up, sampled every `cell` metres; sticks
    /// are left out where it has no surface. Lengths stay in world metres
    /// however the host is scaled, but a host stretched differently along
    /// different axes is rejected with
    /// [`DeadwoodBuildError::NonUniformScale`].
    ///
    /// The ecotope waits until the host has its specimen, and rebuilds when
    /// the specimen, the host's scale or these settings change. If the host
    /// loses its specimen, the sticks are removed.
    Host {
        /// Which parts of the host's specimen count as ground.
        filter: TagFilter,
        /// Spacing of the ground samples in metres. Must be positive.
        cell: f32,
    },
}

/// A dead wood recipe loaded from a `.deadwood.yml` file for
/// [`DeadwoodParams::Asset`].
///
/// The file can name another recipe as its `base` and give only what
/// differs. It is read through the app's
/// [`AssetLibrary`](procgena_core_bevy::AssetLibrary), so the base may be a
/// built-in recipe or one of the library's project recipes. Its key is the
/// file name without `.deadwood.yml`. Files with unknown or out-of-range
/// settings, or a base the library doesn't have, fail to load.
#[derive(Asset, TypePath, Debug, Clone, PartialEq)]
pub struct DeadwoodRecipeAsset(pub DeadwoodRecipe);

/// Marks a child entity that draws one step of a single piece's drawing
/// chain. The plugin spawns and removes these; don't add them yourself.
/// Ecotopes draw their sticks through an [`InstanceBatch`] instead.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeadwoodPart {
    /// Which piece: 0 for a single piece, or the stick's number in a
    /// ecotope.
    pub instance: usize,
    /// The step of the drawing chain the part belongs to.
    pub step: Step,
    /// What the part draws.
    pub kind: DeadwoodPartKind,
}

/// What one [`DeadwoodPart`] draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeadwoodPartKind {
    /// Round stems, with a [`DeadwoodMaterial`].
    Wood,
    /// Thin stems drawn as flat strips that turn toward the camera, with a
    /// [`DeadwoodMaterial`].
    Ribbon,
    /// Shoots, ferns and shelf fungi growing on the wood, with the material
    /// from [`leaf_material`](crate::leaf_material).
    Leaves,
    /// The piece's impostor: a quad showing the baked game-level mesh, which
    /// casts no shadows.
    Impostor,
}

/// Where a single piece came to rest, added to a [`DeadwoodParams`] entity
/// with its parts. See [`RestingPose`].
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct DeadwoodPose(pub RestingPose);

/// Present while a piece or ecotope is being prepared, including while it
/// waits for its options file or its host.
#[derive(Component, Debug, Default)]
pub struct DeadwoodGenerating;

/// Event triggered on a piece or ecotope entity when a build ends,
/// successfully or not.
///
/// Observe it on the entity, or globally, to react when dead wood appears.
/// On success, the new [`DeadwoodPart`] children have been queued with the
/// same commands, so they exist once this frame's commands have run.
#[derive(EntityEvent, Debug, Clone, PartialEq)]
pub struct DeadwoodFinished {
    /// The entity that was built.
    pub entity: Entity,
    /// `Ok` when the parts were spawned, or why the build failed.
    pub result: Result<(), DeadwoodBuildError>,
}

/// Why a piece or ecotope could not be built.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum DeadwoodBuildError {
    /// A setting is out of range.
    Options(OptionsError),
    /// The ecotope's settings are out of range or ask for too many sticks.
    Placement(String),
    /// No part of the ecotope host's specimen matched the ground filter.
    NoGround,
    /// [`LayerGround::Host`]'s `cell` is not positive.
    BadCell,
    /// The ecotope's host is scaled differently along different axes.
    NonUniformScale,
}

impl fmt::Display for DeadwoodBuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeadwoodBuildError::Options(e) => write!(f, "{e}"),
            DeadwoodBuildError::Placement(e) => write!(f, "{e}"),
            DeadwoodBuildError::NoGround => {
                write!(f, "no part of the ecotope's host matches its ground filter")
            }
            DeadwoodBuildError::BadCell => {
                write!(f, "the ecotope's ground cell size must be positive")
            }
            DeadwoodBuildError::NonUniformScale => {
                write!(f, "the ecotope's host has a non-uniform scale")
            }
        }
    }
}

impl std::error::Error for DeadwoodBuildError {}

impl From<OptionsError> for DeadwoodBuildError {
    fn from(e: OptionsError) -> Self {
        DeadwoodBuildError::Options(e)
    }
}

/// Reads and checks dead wood recipe files with the `.deadwood.yml`
/// extension, through the app's recipe library, which finds the recipe a
/// file names as its `base`.
#[derive(Debug, TypePath)]
pub(crate) struct DeadwoodRecipeLoader {
    /// The app's library, as it is when a load starts.
    pub(crate) library: LoaderLibrary,
}

impl AssetLoader for DeadwoodRecipeLoader {
    type Asset = DeadwoodRecipeAsset;
    type Settings = ();
    type Error = BevyError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        context: &mut LoadContext<'_>,
    ) -> Result<DeadwoodRecipeAsset, BevyError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let file_name = context
            .path()
            .path()
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let key = file_name.strip_suffix(".deadwood.yml").unwrap_or(file_name);
        let recipe = self
            .library
            .get()
            .read::<DeadwoodRecipe>(key, std::str::from_utf8(&bytes)?)?;
        Ok(DeadwoodRecipeAsset(recipe))
    }

    fn extensions(&self) -> &[&str] {
        &["deadwood.yml"]
    }
}

/// How bark and end grain are painted.
#[derive(Debug, Clone)]
pub(crate) struct TextureSettings {
    pub size: TextureSize,
}

/// The plugin's settings, for the build systems.
#[derive(Resource, Debug, Clone, Default)]
pub(crate) struct SpawnSettings {
    /// How surfaces are painted, or `None` to draw plain colours.
    pub textures: Option<TextureSettings>,
    /// How impostors are baked, or `None` to draw no impostors.
    pub impostor: Option<BakeSettings>,
}

// --------------------------------------------------------------------------
// Build inputs and results

/// Everything a build depends on. When an entity's input differs from its
/// last one, it is rebuilt.
#[derive(Debug, Clone)]
enum Input {
    /// One piece.
    Single(Arc<DeadwoodOptions>),
    /// A stick ecotope on flat ground, and the size of its area.
    FlatLayer {
        ecotope: Ecotope,
        base_seed: u32,
        size: Vec2,
    },
    /// Sticks already placed on the GPU.
    Placed(Arc<GpuLayer>),
    /// A stick ecotope over a host's specimen, with the host's (uniform)
    /// world scale.
    HostLayer {
        ecotope: Ecotope,
        base_seed: u32,
        size: Vec2,
        filter: TagFilter,
        cell: f32,
        host: Arc<Specimen>,
        scale: f32,
    },
}

// Host specimens can be large, so they are compared by identity (the same
// shared copy) rather than by content.
impl PartialEq for Input {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Input::Single(a), Input::Single(b)) => a == b,
            (
                Input::FlatLayer {
                    ecotope: a,
                    base_seed: m,
                    size: x,
                },
                Input::FlatLayer {
                    ecotope: b,
                    base_seed: n,
                    size: y,
                },
            ) => a == b && m == n && x == y,
            (Input::Placed(a), Input::Placed(b)) => Arc::ptr_eq(a, b),
            (
                Input::HostLayer {
                    ecotope: a,
                    base_seed: m,
                    size: x,
                    filter: f,
                    cell: c,
                    host: h,
                    scale: s,
                },
                Input::HostLayer {
                    ecotope: b,
                    base_seed: n,
                    size: y,
                    filter: g,
                    cell: d,
                    host: i,
                    scale: t,
                },
            ) => a == b && m == n && x == y && f == g && c == d && Arc::ptr_eq(h, i) && s == t,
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
    task: Task<Result<Built, DeadwoodBuildError>>,
    /// The variants it needs that were uploaded already, which the cache
    /// keeps meanwhile.
    known: Arc<KnownVariants>,
    /// The variants of a placed layer that it is meshing. Other placed
    /// layers that need them wait until it ends.
    meshing: HashSet<VariantKey>,
}

/// Uploaded variants, for a build to use instead of meshing them again.
type KnownVariants = HashMap<VariantKey, Arc<VariantAssets>>;

/// The input of the entity's last finished build, successful or not, so it
/// isn't built again until the input changes.
#[derive(Component)]
pub(crate) struct Attempted(Input);

/// The variants a built piece or ecotope draws, by slot (one for a single
/// piece), so their impostors can be added once baked.
#[derive(Component, Debug, Clone)]
pub(crate) struct DrawnVariants(pub(crate) Vec<VariantKey>);

/// On a single piece once its impostor part is spawned.
#[derive(Component, Debug, Default)]
pub(crate) struct DeadwoodImpostorShown;

/// What an entity draws once built, removed with its parts.
type DrawState = (InstanceBatch, DrawnVariants, DeadwoodImpostorShown);

/// What a background build produces, before anything is handed to Bevy's
/// asset storage.
struct Built {
    /// The different pieces to draw.
    variants: Vec<BuiltVariant>,
    /// Where to draw copies of them, relative to the requesting entity.
    instances: Vec<(u32, Transform)>,
    /// Copies on the GPU, drawn instead of `instances`.
    placed: Option<BuiltCopies>,
    /// A single piece's specimen and resting pose; `None` for ecotopes.
    single: Option<(Specimen, RestingPose)>,
    /// An Ecotope's specimen id for each variant; empty for a single piece.
    specimens: Vec<SpecimenId>,
}

/// Copies that are already on the GPU.
struct BuiltCopies {
    /// The buffer that holds them.
    source: PlacedBuffer,
    /// The variant and the indices in the buffer of each group.
    groups: Vec<(u32, Range<u32>)>,
}

/// Names one built piece at one game level. Variants with the same key
/// share uploaded meshes and their impostor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct VariantKey {
    /// The pool of the piece's options.
    pub(crate) pool: PoolId,
    /// The seed the piece was shaped from.
    pub(crate) seed: u32,
    /// The content hash of the piece's game level, which the options' pool
    /// leaves out.
    pub(crate) game_level: u64,
}

impl VariantKey {
    /// The key of the piece built from `options`.
    pub(crate) fn of(options: &DeadwoodOptions) -> Self {
        Self {
            pool: options.pool_id(),
            seed: options.default_seed,
            game_level: content_hash(&options.game_level),
        }
    }
}

/// One variant's meshes: its game-level mesh, then its lower mesh.
struct BuiltVariant {
    /// Which piece and game level these meshes are.
    key: VariantKey,
    /// The variant's options.
    options: DeadwoodOptions,
    /// Its meshes.
    meshes: BuiltMeshes,
    /// A sphere around both meshes, as a centre and radius, for culling.
    bounds: (Vec3, f32),
    /// The diameter of the sphere around the game-level mesh: the piece's
    /// size on screen for the drawing chain.
    size: f32,
}

/// The meshes of a [`BuiltVariant`].
enum BuiltMeshes {
    /// New ones: one entry per mesh step, game level first.
    New(Vec<BuiltLevel>),
    /// Those uploaded for an earlier build.
    Uploaded(Arc<VariantAssets>),
}

/// One mesh step's meshes.
struct BuiltLevel {
    /// The round stems, or `None` if the level has none.
    surfaces: Option<Mesh>,
    /// Thin stems as flat strips, and their bounds.
    ribbon: Option<(Mesh, Aabb)>,
    /// What grows on the wood, or `None` if nothing does.
    leaves: Option<Mesh>,
}

/// One variant's meshes and materials, after adding them to Bevy's assets.
pub(crate) struct VariantAssets {
    /// The diameter of the sphere around the game-level mesh, which scales
    /// the drawing chain's distances.
    pub(crate) size: f32,
    /// A sphere around both meshes, as a centre and radius, for culling.
    bounds: (Vec3, f32),
    /// One entry per mesh step, game level first.
    pub(crate) levels: Vec<LevelAssets>,
    /// The fingerprint of the bark and end-grain textures painted on it, as
    /// the library held them when it was uploaded; `None` when it is drawn
    /// without textures.
    pub(crate) textures: Option<[u8; 8]>,
}

/// One mesh step's mesh and material handles.
pub(crate) struct LevelAssets {
    /// The round stems and their material.
    pub(crate) surfaces: Option<(Handle<Mesh>, Handle<DeadwoodMaterial>)>,
    /// Flat strips, their material and their bounds.
    pub(crate) ribbon: Option<(Handle<Mesh>, Handle<DeadwoodMaterial>, Aabb)>,
    /// What grows on the wood, and its material.
    pub(crate) leaves: Option<(Handle<Mesh>, Handle<InstancedStandardMaterial>)>,
}

/// Names a material: the hash of the options that affect it (see
/// [`material_hash`]), the fingerprints of its bark and end-grain textures
/// (`None` for one it doesn't draw), and whether it is for strips.
type MaterialKey = (u64, [Option<[u8; 8]>; 2], bool);

/// Uploaded variants and materials, shared by every entity that needs the
/// same ones.
#[derive(Resource, Default)]
pub(crate) struct DeadwoodCache {
    /// Variants by [`BuiltVariant::key`].
    pub(crate) variants: HashMap<VariantKey, Arc<VariantAssets>>,
    /// Each variant's impostor, once baked.
    pub(crate) impostors: HashMap<VariantKey, DeadwoodImpostorAssets>,
    materials: HashMap<MaterialKey, Handle<DeadwoodMaterial>>,
    bark_textures: TextureCache<BarkTextures>,
    end_textures: TextureCache<EndTextures>,
    /// The material every piece's leaves share, once a piece has needed it.
    leaf_material: Option<Handle<InstancedStandardMaterial>>,
}

// --------------------------------------------------------------------------
// Systems

/// Removes the parts, markers, pose and specimen of entities whose piece or
/// ecotope component was removed.
pub(crate) fn remove_deadwood(
    mut commands: Commands,
    mut singles: RemovedComponents<DeadwoodParams>,
    mut ecotopes: RemovedComponents<DeadwoodLayerParams>,
    mut placed: RemovedComponents<DeadwoodPlacedParams>,
    children: Query<&Children>,
    parts: Query<(), With<DeadwoodPart>>,
) {
    let removed: Vec<Entity> = singles
        .read()
        .chain(ecotopes.read())
        .chain(placed.read())
        .collect();
    for entity in removed {
        despawn_parts(&mut commands, children.get(entity).ok(), &parts);
        if let Ok(mut entity) = commands.get_entity(entity) {
            entity.remove::<(
                DeadwoodGenerating,
                Building,
                Attempted,
                GeneratedSpecimen,
                DeadwoodPose,
                DrawState,
            )>();
        }
    }
}

/// Despawns the [`DeadwoodPart`]s among `kids`, leaving other children
/// alone.
fn despawn_parts(
    commands: &mut Commands,
    kids: Option<&Children>,
    parts: &Query<(), With<DeadwoodPart>>,
) {
    for &child in kids.into_iter().flatten() {
        if parts.contains(child) {
            commands.entity(child).despawn();
        }
    }
}

/// What an entity with a piece or ecotope component needs this frame.
enum Wanted {
    /// Nothing yet: its options file or its host's specimen isn't available.
    Wait,
    /// The input can't be built, for this reason.
    Fail(Input, DeadwoodBuildError),
    /// The input to build.
    Build(Input),
}

/// Starts a background build for every entity whose input differs from its
/// running or last finished build, and marks entities that are waiting. A
/// placed layer waits while another one meshes a variant it needs, so that
/// no variant is meshed twice.
#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "Bevy system parameters"
)]
pub(crate) fn start_generation(
    compute: Option<Res<RenderCompute>>,
    mut commands: Commands,
    singles: Query<(Entity, &DeadwoodParams)>,
    ecotopes: Query<(Entity, &DeadwoodLayerParams, Option<&ChildOf>)>,
    placed: Query<(Entity, &DeadwoodPlacedParams)>,
    state: Query<(
        Option<&Building>,
        Option<&Attempted>,
        Option<&Children>,
        Has<DeadwoodGenerating>,
    )>,
    running: Query<(Entity, &Building)>,
    hosts: Query<&GeneratedSpecimen>,
    transforms: TransformHelper,
    (assets, cache): (Res<Assets<DeadwoodRecipeAsset>>, Res<DeadwoodCache>),
    parts: Query<(), With<DeadwoodPart>>,
) {
    // Work out what each entity needs.
    let mut wanted: Vec<(Entity, Wanted)> = Vec::new();
    for (entity, params) in &singles {
        let options = match params {
            DeadwoodParams::Options(o) => Some(o.clone()),
            DeadwoodParams::Asset(handle) => {
                assets.get(handle).map(|a| Arc::new(a.0.deadwood.clone()))
            }
        };
        wanted.push((
            entity,
            options.map_or(Wanted::Wait, |o| Wanted::Build(Input::Single(o))),
        ));
    }
    for (entity, params) in &placed {
        let input = Input::Placed(params.layer.clone());
        wanted.push((entity, Wanted::Build(input)));
    }
    for (entity, params, parent) in &ecotopes {
        let (filter, cell) = match &params.ground {
            LayerGround::Flat => {
                let input = Input::FlatLayer {
                    ecotope: params.ecotope.clone(),
                    base_seed: params.base_seed,
                    size: params.size,
                };
                wanted.push((entity, Wanted::Build(input)));
                continue;
            }
            LayerGround::Host { filter, cell } => (filter, *cell),
        };

        // Wait for the host's specimen. Work out the host's world scale from
        // its parents, because Bevy may not have updated it yet this frame.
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
        let (scale, _, _) = transform.to_scale_rotation_translation();
        let input = Input::HostLayer {
            ecotope: params.ecotope.clone(),
            base_seed: params.base_seed,
            size: params.size,
            filter: filter.clone(),
            cell,
            host: specimen.0.clone(),
            scale: scale.x,
        };
        let tolerance = scale.abs().max_element() * 1e-4;
        let uniform = scale.x > 0.0
            && (scale.x - scale.y).abs() <= tolerance
            && (scale.x - scale.z).abs() <= tolerance;
        wanted.push((
            entity,
            if !uniform {
                Wanted::Fail(input, DeadwoodBuildError::NonUniformScale)
            } else if !(cell > 0.0 && cell.is_finite()) {
                Wanted::Fail(input, DeadwoodBuildError::BadCell)
            } else {
                Wanted::Build(input)
            },
        ));
    }

    // The builds that are meshing each variant now.
    let mut meshing: HashMap<VariantKey, Entity> = running
        .iter()
        .flat_map(|(entity, building)| building.meshing.iter().map(move |key| (*key, entity)))
        .collect();

    // Act on each entity whose input changed.
    for (entity, want) in wanted {
        let Ok((building, attempted, kids, generating)) = state.get(entity) else {
            continue;
        };
        let input = match want {
            Wanted::Wait => {
                // If the host lost its specimen, remove the sticks laid on it.
                if building.is_some() || attempted.is_some() {
                    despawn_parts(&mut commands, kids, &parts);
                    commands.entity(entity).remove::<(
                        Building,
                        Attempted,
                        GeneratedSpecimen,
                        DeadwoodPose,
                        DrawState,
                    )>();
                }
                if !generating {
                    commands.entity(entity).insert(DeadwoodGenerating);
                }
                continue;
            }
            Wanted::Fail(input, _) | Wanted::Build(input)
                if is_current(&input, building, attempted) =>
            {
                // It may have been waiting for another input until now.
                if building.is_none() && generating {
                    commands.entity(entity).remove::<DeadwoodGenerating>();
                }
                continue;
            }
            Wanted::Fail(input, error) => {
                despawn_parts(&mut commands, kids, &parts);
                commands
                    .entity(entity)
                    .remove::<(
                        Building,
                        DeadwoodGenerating,
                        GeneratedSpecimen,
                        DeadwoodPose,
                        DrawState,
                    )>()
                    .insert(Attempted(input));
                commands.trigger(DeadwoodFinished {
                    entity,
                    result: Err(error),
                });
                continue;
            }
            Wanted::Build(input) => input,
        };
        // Placing a layer again gives new copies of mostly the same variants.
        let mut known = KnownVariants::new();
        let mut missing = HashSet::new();
        if let Input::Placed(layer) = &input {
            for key in placed_keys(layer) {
                if let Some(uploaded) = cache.variants.get(&key) {
                    known.insert(key, uploaded.clone());
                } else {
                    missing.insert(key);
                }
            }
        }

        // Wait while another layer meshes a variant that this one needs.
        meshing.retain(|_, by| *by != entity);
        if missing.iter().any(|key| meshing.contains_key(key)) {
            commands
                .entity(entity)
                .remove::<Building>()
                .insert(DeadwoodGenerating);
            continue;
        }
        meshing.extend(missing.iter().map(|key| (*key, entity)));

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
            meshing: missing,
        };
        commands
            .entity(entity)
            .remove::<(GeneratedSpecimen, DeadwoodPose)>()
            .insert((DeadwoodGenerating, building));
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

/// Ground read from a host's specimen in the host's units, given in world
/// metres by multiplying by the host's scale.
struct ScaledGround {
    /// The ground in the host's units.
    grid: HeightGrid,
    /// The host's world scale.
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

/// Builds the meshes and copy transforms for `input`, except the meshes of
/// `known` variants. Runs on a background thread.
fn build(gpu: &Compute, input: &Input, known: &KnownVariants) -> Result<Built, DeadwoodBuildError> {
    match input {
        Input::Single(options) => {
            let piece = Piece::with_compute(gpu, (**options).clone())?;
            let (variant, meshes) = build_variant(&piece)?;
            let specimen = specimen_from_meshes(&meshes);
            Ok(Built {
                variants: vec![variant],
                instances: vec![(0, Transform::IDENTITY)],
                placed: None,
                single: Some((specimen, *piece.pose())),
                specimens: Vec::new(),
            })
        }
        Input::FlatLayer {
            ecotope,
            base_seed,
            size,
        } => ecotope_sticks(gpu, ecotope, *base_seed, *size, &FlatGround, 1.0),
        Input::Placed(layer) => {
            let mut variants = LayerVariants::new(gpu, known);
            let slots = variants.add(layer.settings(), layer.base_seed())?;

            // Each group of copies draws one variant, straight from the
            // layer's buffer.
            let groups = layer.groups().filter_map(|group| {
                let slots = slots.get(&group.entry)?;
                Some((slots[group.variant as usize], group.copies))
            });
            let placed = layer.buffer().map(|buffer| BuiltCopies {
                source: PlacedBuffer {
                    compute: layer.compute().clone(),
                    buffer: buffer.clone(),
                },
                groups: groups.collect(),
            });
            Ok(Built {
                placed,
                ..variants.built
            })
        }
        Input::HostLayer {
            ecotope,
            base_seed,
            size,
            filter,
            cell,
            host,
            scale,
        } => {
            // Sample the host's surface in its own units, then work in
            // world metres; the parts are scaled back down to the host's
            // units at the end.
            let grid = host
                .height_grid_with_compute(gpu, 0, filter, cell / scale)
                .map_err(OptionsError::Gpu)?
                .ok_or(DeadwoodBuildError::NoGround)?;
            let ground = ScaledGround {
                grid,
                scale: *scale,
            };
            ecotope_sticks(gpu, ecotope, *base_seed, *size, &ground, *scale)
        }
    }
}

/// Places deadwood over a `size` rectangle of `ground` (in world metres)
/// centred on the entity, seeded by the ecotope's default seed, and builds
/// every variant for base seed `base_seed`. Each stick's transform is
/// divided by `scale`, the parent's world scale, so it comes out in world
/// metres.
fn ecotope_sticks(
    gpu: &Compute,
    ecotope: &Ecotope,
    base_seed: u32,
    size: Vec2,
    ground: &dyn Ground,
    scale: f32,
) -> Result<Built, DeadwoodBuildError> {
    let area = PlacementArea::new(DVec2::ZERO, size);
    let input = PlacementInput::new(ground, area, ecotope.default_seed).with_base_seed(base_seed);
    let placed = ecotope
        .place(&input)
        .map_err(DeadwoodBuildError::Placement)?;
    listed_sticks(gpu, &placed, scale)
}

/// Every variant of `layer`'s dead wood in slot order: its entry, its specimen
/// for base seed `base_seed`, and its options.
fn layer_variants(
    layer: &Layer,
    base_seed: u32,
) -> impl Iterator<Item = (&ChildKey, SpecimenId, DeadwoodOptions)> {
    let entries = layer.entries.iter().filter_map(|(key, entry)| {
        let AssetOptions::Deadwood(base) = entry.asset.options() else {
            return None;
        };
        Some((key, base, entry.placement.variants))
    });
    entries.flat_map(move |(key, base, variants)| {
        (0..variants).map(move |slot| {
            let id = SpecimenId::new(base_seed, base.pool_id(), slot);
            let mut options = base.clone();
            options.default_seed = id.seed();
            (key, id, options)
        })
    })
}

/// The key of every variant of a placed layer's dead wood.
fn placed_keys(layer: &GpuLayer) -> impl Iterator<Item = VariantKey> {
    let variants = layer_variants(layer.settings(), layer.base_seed());
    variants.map(|(_, _, options)| VariantKey::of(&options))
}

/// The slot that each variant of a layer's entries is drawn from: for each
/// entry, one slot per variant, in order.
type EntrySlots = HashMap<ChildKey, Vec<u32>>;

/// Builds the variants of one or more layers, each one once however many
/// entries show it.
struct LayerVariants<'a> {
    gpu: &'a Compute,
    /// Variants that keep the meshes they have.
    known: &'a KnownVariants,
    /// The variants so far, without copies.
    built: Built,
    /// The slot of each variant in `built`.
    slots: HashMap<VariantKey, u32>,
}

impl<'a> LayerVariants<'a> {
    fn new(gpu: &'a Compute, known: &'a KnownVariants) -> Self {
        Self {
            gpu,
            known,
            built: Built {
                variants: Vec::new(),
                instances: Vec::new(),
                placed: None,
                single: None,
                specimens: Vec::new(),
            },
            slots: HashMap::new(),
        }
    }

    /// Builds the variants of `layer`'s dead wood, for base seed
    /// `base_seed`, that aren't built yet, and says where all of them are.
    fn add(&mut self, layer: &Layer, base_seed: u32) -> Result<EntrySlots, DeadwoodBuildError> {
        let mut entries = EntrySlots::new();
        for (entry, id, options) in layer_variants(layer, base_seed) {
            let slot = self.slot(id, options)?;
            entries.entry(entry.clone()).or_default().push(slot);
        }
        Ok(entries)
    }

    /// The slot of the variant `id` with `options`, built if it is new.
    fn slot(&mut self, id: SpecimenId, options: DeadwoodOptions) -> Result<u32, OptionsError> {
        let key = VariantKey::of(&options);
        if let Some(&slot) = self.slots.get(&key) {
            return Ok(slot);
        }

        // Mesh it, unless its meshes are uploaded already.
        let variant = match self.known.get(&key) {
            Some(uploaded) => BuiltVariant {
                key,
                options,
                bounds: uploaded.bounds,
                size: uploaded.size,
                meshes: BuiltMeshes::Uploaded(uploaded.clone()),
            },
            None => build_variant(&Piece::with_compute(self.gpu, options)?)?.0,
        };

        // Give it the next slot.
        let slot = self.built.variants.len() as u32;
        self.built.variants.push(variant);
        self.built.specimens.push(id);
        self.slots.insert(key, slot);
        Ok(slot)
    }
}

/// Builds the dead wood of every layer of `placed`. Each transform is divided
/// by `scale`.
fn listed_sticks(
    gpu: &Compute,
    placed: &EcotopePlacement,
    scale: f32,
) -> Result<Built, DeadwoodBuildError> {
    let known = KnownVariants::new();
    let mut variants = LayerVariants::new(gpu, &known);
    let mut instances = Vec::new();
    let shrink = Mat4::from_scale(Vec3::splat(1.0 / scale));
    for layer in placed.layers() {
        let slots = variants.add(&layer.settings, layer.base_seed())?;
        for copy in layer.copies() {
            if let Some(slots) = slots.get(&copy.entry) {
                instances.push((
                    slots[copy.variant as usize],
                    Transform::from_matrix(shrink * Mat4::from(copy.transform)),
                ));
            }
        }
    }
    Ok(Built {
        instances,
        ..variants.built
    })
}

/// Meshes `piece` at its game level and lower mesh (see
/// [`Piece::lod_meshes`]) and converts the meshes for Bevy. Also returns
/// the core meshes, for building the piece's specimen.
type VariantMeshes = (BuiltVariant, [(Step, DeadwoodMesh); 2]);
fn build_variant(piece: &Piece) -> Result<VariantMeshes, OptionsError> {
    let options = piece.options().clone();
    let lod = piece.lod();
    let [(a, game), (b, lower)] = lod.meshes();
    let meshes = [
        (a, piece.try_mesh_with_detail(game)?),
        (b, piece.try_mesh_with_detail(lower)?),
    ];
    let levels: Vec<BuiltLevel> = meshes
        .iter()
        .map(|(_, mesh)| BuiltLevel {
            surfaces: (mesh.surfaces.triangle_count() > 0).then(|| deadwood_mesh(&mesh.surfaces)),
            ribbon: mesh
                .ribbons
                .as_ref()
                .filter(|r| r.strip.triangle_count() > 0)
                .map(|r| (ribbon_mesh(r), ribbon_aabb(r))),
            leaves: mesh.leaves.as_ref().map(deadwood_mesh),
        })
        .collect();
    let bounds = sphere_around(levels.iter().flat_map(|level| {
        let boxes = [&level.surfaces, &level.leaves].map(|m| m.as_ref().and_then(mesh_box));
        boxes
            .into_iter()
            .flatten()
            .chain(level.ribbon.as_ref().map(|(_, aabb)| *aabb))
    }));
    let (_, game_radius) = meshes[0].1.bounding_sphere();
    Ok((
        BuiltVariant {
            key: VariantKey::of(&options),
            options,
            meshes: BuiltMeshes::New(levels),
            bounds,
            size: 2.0 * game_radius,
        },
        meshes,
    ))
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
/// the new ones, adds a single piece's [`GeneratedSpecimen`] and
/// [`DeadwoodPose`], and triggers [`DeadwoodFinished`]. A failed build
/// is logged and leaves no parts.
#[expect(clippy::too_many_arguments, reason = "Bevy system parameters")]
pub(crate) fn finish_generation(
    mut commands: Commands,
    mut building: Query<(Entity, &mut Building, Option<&Children>)>,
    parts: Query<(), With<DeadwoodPart>>,
    mut cache: ResMut<DeadwoodCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<DeadwoodMaterial>>,
    mut standard: ResMut<Assets<InstancedStandardMaterial>>,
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
            .remove::<(Building, DeadwoodGenerating)>()
            .insert(Attempted(input));

        let built = match result {
            Ok(built) => built,
            Err(error) => {
                error!("procgena_deadwood_bevy: cannot build dead wood: {error}");
                commands.trigger(DeadwoodFinished {
                    entity,
                    result: Err(error),
                });
                continue;
            }
        };

        // An Ecotope draws through the shared instanced renderer.
        let textures = (
            &*asset_server,
            settings.textures.as_ref(),
            procedural.as_deref(),
            library.as_deref(),
        );
        let keys: Vec<VariantKey> = built.variants.iter().map(|v| v.key).collect();
        commands
            .entity(entity)
            .remove::<DeadwoodImpostorShown>()
            .insert(DrawnVariants(keys));
        if built.single.is_none() {
            let materials = (&mut *materials, &mut *standard);
            let mut uploads = (&mut *cache, &mut *meshes, materials, textures);
            let ecotope = ecotope_draw(built, &mut uploads);
            commands.entity(entity).insert(ecotope);
            commands.trigger(DeadwoodFinished {
                entity,
                result: Ok(()),
            });
            continue;
        }
        commands.entity(entity).remove::<InstanceBatch>();

        // Add each variant to Bevy's assets, reusing identical variants that
        // other entities already added.
        let variants: Vec<Arc<VariantAssets>> = built
            .variants
            .into_iter()
            .map(|v| {
                let materials = (&mut *materials, &mut *standard);
                upload(v, &mut cache, &mut meshes, materials, textures)
            })
            .collect();

        // Spawn one child per mesh step and kind of part (round stems,
        // strips, leaves), each shown only within its own distance
        // band, scaled by the piece's size and the quality setting. Until
        // the piece's impostor is baked, the lower mesh is drawn until the
        // cull; `show_impostors` then adds the impostor.
        for (i, (v, transform)) in built.instances.iter().enumerate() {
            let variant = &variants[*v as usize];
            let ranges = chain_ranges_without_impostor(variant.size, quality.0);
            for ((step, level), range) in Step::ALL.into_iter().zip(&variant.levels).zip(ranges) {
                let range = visibility_range(&range);
                if let Some((mesh, material)) = &level.surfaces {
                    commands.spawn((
                        DeadwoodPart {
                            instance: i,
                            step,
                            kind: DeadwoodPartKind::Wood,
                        },
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(material.clone()),
                        *transform,
                        range.clone(),
                        ChildOf(entity),
                    ));
                }
                if let Some((mesh, material, aabb)) = &level.ribbon {
                    commands.spawn((
                        DeadwoodPart {
                            instance: i,
                            step,
                            kind: DeadwoodPartKind::Ribbon,
                        },
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(material.clone()),
                        *transform,
                        range.clone(),
                        *aabb,
                        NoAutoAabb,
                        ChildOf(entity),
                    ));
                }
                if let Some((mesh, material)) = &level.leaves {
                    commands.spawn((
                        DeadwoodPart {
                            instance: i,
                            step,
                            kind: DeadwoodPartKind::Leaves,
                        },
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(material.clone()),
                        *transform,
                        range.clone(),
                        ChildOf(entity),
                    ));
                }
            }
        }
        if let Some((specimen, pose)) = built.single {
            commands
                .entity(entity)
                .insert((GeneratedSpecimen(Arc::new(specimen)), DeadwoodPose(pose)));
        }
        commands.trigger(DeadwoodFinished {
            entity,
            result: Ok(()),
        });
    }
}

/// The material assets [`upload`] adds to: dead wood, and leaves.
type MaterialAssets<'a> = (
    &'a mut Assets<DeadwoodMaterial>,
    &'a mut Assets<InstancedStandardMaterial>,
);

/// The asset server, and where to load textures from when they are wanted:
/// the texture queue and the library the textures are looked up in.
type TextureSource<'a> = (
    &'a AssetServer,
    Option<&'a TextureSettings>,
    Option<&'a procgena_texture_bevy::TextureQueue>,
    Option<&'a procgena_texture_bevy::AssetLibrary>,
);

/// Builds the shared renderer's view of a built ecotope: a slot per
/// variant, with its meshes (uploading variants that aren't cached yet) and
/// its impostor once baked, and a copy per stick, sized by its variant's
/// bounding diameter.
fn ecotope_draw(
    built: Built,
    (cache, meshes, materials, textures): &mut (
        &mut DeadwoodCache,
        &mut Assets<Mesh>,
        MaterialAssets,
        TextureSource,
    ),
) -> InstanceBatch {
    let mut sizes = Vec::with_capacity(built.variants.len());
    let slots: Vec<InstancedSlot> = built
        .variants
        .into_iter()
        .zip(&built.specimens)
        .map(|(variant, &specimen)| {
            let key = variant.key;
            let bounds = variant.bounds;
            sizes.push(variant.size);
            // The slot must draw the cached variant's own meshes: pruning
            // drops variants whose meshes aren't drawn, and their impostors.
            let materials = (&mut *materials.0, &mut *materials.1);
            let assets = upload(variant, cache, meshes, materials, *textures);
            let steps = Step::ALL.into_iter().zip(&assets.levels);
            let parts = steps
                .flat_map(|(step, assets)| step_parts(step, assets))
                .collect();
            let slot = InstancedSlot {
                specimen,
                piece: 0,
                chain: DistanceChain::DEFAULT,
                cull: true,
                impostor: false,
                parts,
                bounds,
            };
            match cache.impostors.get(&key) {
                Some(impostor) => with_impostor(slot, impostor),
                None => slot,
            }
        })
        .collect();
    let copies = match built.placed {
        Some(BuiltCopies { source, groups }) => {
            let groups = groups.into_iter().map(|(slot, copies)| PlacedGroup {
                slot,
                copies,
                copy_from_slot: Affine3A::IDENTITY,
                size: sizes[slot as usize],
            });
            PlacedCopies {
                source,
                groups: groups.collect(),
                hidden: Vec::new(),
            }
            .into()
        }
        None => built
            .instances
            .iter()
            .map(|(v, transform)| InstancedCopy {
                slot: *v,
                transform: transform.compute_affine(),
                size: sizes[*v as usize] * transform.scale.abs().max_element(),
                wind_phase: 0.0,
            })
            .collect(),
    };
    InstanceBatch {
        slots: slots.into(),
        copies,
    }
}

/// One mesh step's parts for the shared renderer: round stems, strips and
/// leaves, whichever the step has.
fn step_parts(step: Step, assets: &LevelAssets) -> Vec<InstancedPart> {
    let part = |mesh: &Handle<Mesh>, material: UntypedHandle| InstancedPart {
        step,
        mesh: PartMesh::Mesh(mesh.clone()),
        material,
    };
    let mut parts = Vec::new();
    if let Some((mesh, material)) = &assets.surfaces {
        parts.push(part(mesh, material.clone().untyped()));
    }
    if let Some((mesh, material, _)) = &assets.ribbon {
        parts.push(part(mesh, material.clone().untyped()));
    }
    if let Some((mesh, material)) = &assets.leaves {
        parts.push(part(mesh, material.clone().untyped()));
    }
    parts
}

/// `slot` drawing `impostor` as its last step: the impostor's quad becomes
/// one more part, and the lower mesh now ends where the impostor takes
/// over. A slot that already draws an impostor is returned as it is.
pub(crate) fn with_impostor(
    mut slot: InstancedSlot,
    impostor: &DeadwoodImpostorAssets,
) -> InstancedSlot {
    if slot.impostor {
        return slot;
    }
    slot.parts.push(InstancedPart {
        step: Step::Impostor,
        mesh: PartMesh::Mesh(impostor.quad.clone()),
        material: impostor.material.clone().untyped(),
    });
    slot.impostor = true;
    slot
}

/// Each step's fade bands, by [`Step::index`], for a piece whose game-level
/// mesh has a bounding sphere `size` metres across, seen through a
/// [`ViewScale::DEFAULT`] camera at `quality`.
pub(crate) fn chain_ranges(size: f32, quality: Quality) -> [LodRange; 3] {
    let factor = DistanceChain::factor(size, ViewScale::DEFAULT);
    DistanceChain::DEFAULT.ranges(factor, quality)
}

/// The fade bands of the two mesh steps of a piece drawn without an
/// impostor: like [`chain_ranges`], but the lower mesh is drawn on until
/// the cull, where the impostor would have ended.
fn chain_ranges_without_impostor(size: f32, quality: Quality) -> [LodRange; 2] {
    let [game, lower, impostor] = chain_ranges(size, quality);
    let lower = LodRange {
        fade_in: lower.fade_in,
        fade_out: impostor.fade_out,
    };
    [game, lower]
}

/// Adds a variant's meshes and materials to Bevy's assets and returns their
/// handles, or returns the cached handles for an identical variant.
/// Materials are shared by every variant whose options give the same
/// material.
///
/// `textures` is the asset server and, when textures are wanted, where to
/// load them from; the variant's bark and end-grain sets, if it names them,
/// are loaded once and then reused.
fn upload(
    variant: BuiltVariant,
    cache: &mut DeadwoodCache,
    meshes: &mut Assets<Mesh>,
    (materials, standard): MaterialAssets,
    (asset_server, textures, procedural, library): TextureSource,
) -> Arc<VariantAssets> {
    if let Some(found) = cache.variants.get(&variant.key) {
        return found.clone();
    }
    let new = match variant.meshes {
        BuiltMeshes::New(levels) => levels,
        BuiltMeshes::Uploaded(assets) => {
            cache.variants.insert(variant.key, assets.clone());
            return assets;
        }
    };

    // When textures are enabled, look up the images this piece uses for
    // its bark and cut ends. Each lookup refreshes the images if the
    // corresponding texture recipe has changed.
    let o = &variant.options;
    let sources = (procedural, library, asset_server);
    let size = textures.map(|t| t.size.as_str());
    let bark = o.material.bark_texture.as_deref().zip(size);
    let bark = bark.map(|(set, size)| {
        let cache = &mut cache.bark_textures;
        cache.get(
            sources,
            set,
            size,
            Layout::Orm,
            |[color, normal, roughness]| BarkTextures {
                color,
                normal,
                roughness,
            },
        )
    });
    let end = o.material.end_texture.as_deref().zip(size);
    let end = end.map(|(set, size)| {
        let cache = &mut cache.end_textures;
        cache.get(sources, set, size, Layout::Orm, |[color, normal, _]| {
            EndTextures {
                color,
                normal,
                average: procgena_texture_bevy::base_color(library, set),
            }
        })
    });

    // Everything `deadwood_material` reads from the options, and the bark and
    // end-grain textures painted on it, as the library holds them now.
    let material_key = material_hash(o);
    let painted = textures.map(|_| painted_fingerprint(o, library));
    let own = [
        bark.as_ref().map(|t| t.fingerprint),
        end.as_ref().map(|t| t.fingerprint),
    ];
    let bark = bark.as_ref().map(|t| &t.images);
    let end = end.as_ref().map(|t| &t.images);
    let mut material = |ribbon: bool| {
        cache
            .materials
            .entry((material_key, own, ribbon))
            .or_insert_with(|| materials.add(deadwood_material(o, bark, end, ribbon)))
            .clone()
    };
    let mut leaf = || {
        cache
            .leaf_material
            .get_or_insert_with(|| standard.add(leaf_material()))
            .clone()
    };
    let levels: Vec<LevelAssets> = new
        .into_iter()
        .map(|level| LevelAssets {
            surfaces: level.surfaces.map(|m| (meshes.add(m), material(false))),
            ribbon: level
                .ribbon
                .map(|(m, aabb)| (meshes.add(m), material(true), aabb)),
            leaves: level.leaves.map(|m| (meshes.add(m), leaf())),
        })
        .collect();
    let assets = Arc::new(VariantAssets {
        size: variant.size,
        bounds: variant.bounds,
        levels,
        textures: painted,
    });
    cache.variants.insert(variant.key, assets.clone());
    assets
}

/// Returns a hash of everything [`deadwood_material`] reads from `o`: the
/// material settings, decay, diameter and seed.
fn material_hash(o: &DeadwoodOptions) -> u64 {
    let mut h = ContentHasher::new();
    o.material.content_hash(&mut h);
    h.write_f32(o.decay);
    h.write_f32(o.diameter);
    h.write_u32(o.default_seed);
    h.finish()
}

/// Entities that draw many pieces through an [`InstanceBatch`].
type DrawsLayer = Or<(With<DeadwoodLayerParams>, With<DeadwoodPlacedParams>)>;

/// Entities whose next build has yet to start: they are new, or wait for
/// another entity's build.
type NotStarted = (
    Without<Building>,
    Or<(Without<Attempted>, With<DeadwoodGenerating>)>,
);

/// After parts or ecotopes are removed or replaced, forgets cached variants
/// and materials that no remaining part or ecotope draws and no build uses, so
/// Bevy can free them.
#[expect(clippy::too_many_arguments, reason = "Bevy system parameters")]
pub(crate) fn prune_cache(
    mut removed: RemovedComponents<DeadwoodPart>,
    mut removed_ecotopes: RemovedComponents<InstanceBatch>,
    mut removed_placed: RemovedComponents<DeadwoodPlacedParams>,
    mut ended: RemovedComponents<Building>,
    replaced: Query<(), (Changed<InstanceBatch>, DrawsLayer)>,
    parts: Query<&Mesh3d, With<DeadwoodPart>>,
    ecotopes: Query<&InstanceBatch, DrawsLayer>,
    (waiting, building): (Query<&DeadwoodPlacedParams, NotStarted>, Query<&Building>),
    mut cache: ResMut<DeadwoodCache>,
) {
    let removed = removed.read().count()
        + removed_ecotopes.read().count()
        + removed_placed.read().count()
        + ended.read().count();
    if removed == 0 && replaced.is_empty() {
        return;
    }

    // Keep variants that some part or ecotope still draws or some build uses,
    // then the materials those variants use. A layer that was just placed
    // again is about to use those of the one it replaces.
    let used: HashSet<VariantKey> = building
        .iter()
        .flat_map(|building| building.known.keys().copied())
        .chain(waiting.iter().flat_map(|params| placed_keys(&params.layer)))
        .collect();
    let instanced = ecotopes
        .iter()
        .flat_map(|ecotope| ecotope.slots.iter())
        .flat_map(|slot| slot.parts.iter())
        .filter_map(|part| match &part.mesh {
            PartMesh::Mesh(mesh) => Some(mesh.id()),
            PartMesh::External(_) => None,
        });
    let drawn: HashSet<AssetId<Mesh>> = parts.iter().map(|m| m.0.id()).chain(instanced).collect();
    cache.variants.retain(|key, v| {
        used.contains(key)
            || v.levels.iter().any(|l| {
                l.surfaces
                    .iter()
                    .map(|(m, _)| m.id())
                    .chain(l.ribbon.iter().map(|(m, _, _)| m.id()))
                    .chain(l.leaves.iter().map(|(m, _)| m.id()))
                    .any(|id| drawn.contains(&id))
            })
    });
    let DeadwoodCache {
        variants,
        impostors,
        ..
    } = &mut *cache;
    impostors.retain(|key, _| variants.contains_key(key));
    let used: HashSet<AssetId<DeadwoodMaterial>> = cache
        .variants
        .values()
        .flat_map(|v| v.levels.iter())
        .flat_map(|l| {
            l.surfaces
                .iter()
                .map(|(_, m)| m.id())
                .chain(l.ribbon.iter().map(|(_, m, _)| m.id()))
        })
        .collect();
    cache.materials.retain(|_, m| used.contains(&m.id()));
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use bevy::camera::visibility::VisibilityRange;
    use bevy::light::NotShadowCaster;
    use procgena_core_bevy::instanced::InstancedCopies;
    use procgena_specimen::{Part, SurfaceMesh, tags};

    use super::*;

    /// Results of every [`DeadwoodFinished`] event, in order.
    #[derive(Resource, Default)]
    struct Finished(Vec<Result<(), DeadwoodBuildError>>);

    /// The built-in dead wood recipe `key`, from the assets folder.
    fn builtin(key: &str) -> Arc<DeadwoodRecipe> {
        crate::test_library::recipe(key)
    }

    /// An app running only the build systems, without rendering.
    fn app() -> App {
        app_with(AssetPlugin::default())
    }

    /// An app running only the build systems, without rendering, that
    /// loads files with `assets`.
    fn app_with(assets: AssetPlugin) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, assets))
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<DeadwoodMaterial>()
            .init_asset::<InstancedStandardMaterial>()
            .init_resource::<Finished>()
            .add_observer(
                |event: On<DeadwoodFinished>, mut finished: ResMut<Finished>| {
                    finished.0.push(event.result.clone());
                },
            );
        crate::add_systems(&mut app);
        app
    }

    /// Updates until `entity` has finished a build, or panics after 60 s.
    fn run_until_finished(app: &mut App, entity: Entity) {
        let deadline = Instant::now() + Duration::from_secs(60);
        app.update();
        while app.world().entity(entity).contains::<DeadwoodGenerating>()
            || app.world().entity(entity).contains::<Building>()
        {
            assert!(Instant::now() < deadline, "build did not finish");
            std::thread::sleep(Duration::from_millis(1));
            app.update();
        }
        app.update();
    }

    /// The parts under `entity`.
    fn parts(app: &mut App, entity: Entity) -> Vec<DeadwoodPart> {
        let mut query = app.world_mut().query::<(&DeadwoodPart, &ChildOf)>();
        query
            .iter(app.world())
            .filter(|(_, parent)| parent.parent() == entity)
            .map(|(part, _)| *part)
            .collect()
    }

    #[test]
    fn a_log_gets_both_meshes_its_specimen_and_pose() {
        let mut app = app();
        let entity = app
            .world_mut()
            .spawn(DeadwoodParams::recipe(&builtin("rotten_log")))
            .id();
        run_until_finished(&mut app, entity);

        // Round stems at the game level and the lower mesh. Without a
        // renderer no impostor is baked, so the lower mesh is drawn until
        // the cull.
        let parts = parts(&mut app, entity);
        let mut steps: Vec<Step> = parts
            .iter()
            .filter(|p| p.kind == DeadwoodPartKind::Wood)
            .map(|p| p.step)
            .collect();
        steps.sort_by_key(|step| step.index());
        assert_eq!(steps, [Step::Game, Step::Lower]);
        let mut query = app
            .world_mut()
            .query::<(&DeadwoodPart, &ChildOf, &VisibilityRange)>();
        let lower = query
            .iter(app.world())
            .find(|(part, parent, _)| parent.parent() == entity && part.step == Step::Lower)
            .map(|(_, _, range)| range.clone())
            .unwrap();
        assert!(lower.end_margin.end > lower.start_margin.end * 10.0);
        assert!(app.world().entity(entity).contains::<GeneratedSpecimen>());
        let pose = app.world().get::<DeadwoodPose>(entity).unwrap();
        assert!(pose.0.burial > 0.0, "a rotten log suggests burial");
        assert_eq!(app.world().resource::<Finished>().0, vec![Ok(())]);

        // Removing the request removes the parts, specimen and pose.
        app.world_mut()
            .entity_mut(entity)
            .remove::<DeadwoodParams>();
        app.update();
        assert!(self::parts(&mut app, entity).is_empty());
        assert!(!app.world().entity(entity).contains::<GeneratedSpecimen>());
        assert!(!app.world().entity(entity).contains::<DeadwoodPose>());
    }

    #[test]
    fn textured_pieces_get_bark_and_end_grain_but_strips_do_not() {
        let mut app = app();
        procgena_texture_bevy::install(&mut app);
        app.world_mut().resource_mut::<SpawnSettings>().textures = Some(TextureSettings {
            size: TextureSize::Size1k,
        });
        // A branch, which has strips at a distance. Its default options
        // name a bark and an end-grain set.
        let entity = app
            .world_mut()
            .spawn(DeadwoodParams::recipe(&builtin("dead_branch")))
            .id();
        run_until_finished(&mut app, entity);

        let mut query = app
            .world_mut()
            .query::<(&DeadwoodPart, &MeshMaterial3d<DeadwoodMaterial>)>();
        let found: Vec<(DeadwoodPart, Handle<DeadwoodMaterial>)> = query
            .iter(app.world())
            .map(|(part, material)| (*part, material.0.clone()))
            .collect();
        let materials = app.world().resource::<Assets<DeadwoodMaterial>>();
        let ribbon = |p: &DeadwoodPart| p.kind == DeadwoodPartKind::Ribbon;
        assert!(found.iter().any(|(p, _)| ribbon(p)) && found.iter().any(|(p, _)| !ribbon(p)));
        for (part, handle) in found {
            let extension = &materials.get(&handle).unwrap().extension;
            let expected = !ribbon(&part);
            assert_eq!(extension.bark_color.is_some(), expected, "{part:?}");
            assert_eq!(extension.end_color.is_some(), expected, "{part:?}");
            assert_eq!(extension.surface.end_textured == 1, expected, "{part:?}");
        }
    }

    #[test]
    fn a_branch_gets_flat_strips() {
        let mut app = app();
        let entity = app
            .world_mut()
            .spawn(DeadwoodParams::recipe(&builtin("dead_branch")))
            .id();
        run_until_finished(&mut app, entity);
        let parts = parts(&mut app, entity);
        assert!(
            parts.iter().any(|p| p.kind == DeadwoodPartKind::Ribbon),
            "{parts:?}"
        );
        assert!(
            parts
                .iter()
                .any(|p| p.kind == DeadwoodPartKind::Wood && p.step == Step::Game)
        );
    }

    #[test]
    fn leaves_are_solid_and_thin_out_with_distance() {
        // Leaves are drawn with painted wood and with plain colours alike.
        for painted in [false, true] {
            let mut app = app();
            procgena_texture_bevy::install(&mut app);
            app.world_mut().resource_mut::<SpawnSettings>().textures =
                painted.then_some(TextureSettings {
                    size: TextureSize::Size1k,
                });
            let entity = app
                .world_mut()
                .spawn(DeadwoodParams::recipe(&builtin("seedling_log")))
                .id();
            run_until_finished(&mut app, entity);

            // Both meshes have leaves, fewer or plainer from far away.
            let mut query = app.world_mut().query::<(
                &DeadwoodPart,
                &Mesh3d,
                &MeshMaterial3d<InstancedStandardMaterial>,
                &ChildOf,
            )>();
            let mut leaves: Vec<_> = query
                .iter(app.world())
                .filter(|(p, _, _, parent)| {
                    parent.parent() == entity && p.kind == DeadwoodPartKind::Leaves
                })
                .map(|(p, mesh, m, _)| (p.step, mesh.0.clone(), m.0.clone()))
                .collect();
            leaves.sort_by_key(|(step, ..)| step.index());
            let steps: Vec<Step> = leaves.iter().map(|(step, ..)| *step).collect();
            assert_eq!(steps, [Step::Game, Step::Lower]);
            let meshes = app.world().resource::<Assets<Mesh>>();
            let [near, far] =
                [0, 1].map(|i| meshes.get(&leaves[i].1).unwrap().indices().unwrap().len());
            assert!(near > far, "{near} indices near, {far} far");

            // They share one material, which is opaque and needs no picture.
            assert_eq!(leaves[0].2, leaves[1].2);
            let materials = app.world().resource::<Assets<InstancedStandardMaterial>>();
            let material = &materials.get(&leaves[0].2).unwrap().base;
            assert!(material.base_color_texture.is_none());
            assert_eq!(material.alpha_mode, AlphaMode::Opaque);
            assert!(material.double_sided);
        }
    }

    #[test]
    fn identical_pieces_share_meshes_and_rebuild_on_change() {
        let mut app = app();
        let a = app
            .world_mut()
            .spawn(DeadwoodParams::recipe(&builtin("stick")))
            .id();
        let b = app
            .world_mut()
            .spawn(DeadwoodParams::recipe(&builtin("stick")))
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
        let mut options = builtin("stick").deadwood.clone();
        options.default_seed = 9;
        *app.world_mut().get_mut::<DeadwoodParams>(a).unwrap() = DeadwoodParams::new(options);
        run_until_finished(&mut app, a);
        assert_ne!(meshes(&mut app, a), meshes(&mut app, b));
        assert_eq!(app.world().resource::<Finished>().0.len(), 3);
    }

    #[test]
    fn recipe_files_load_over_their_base() {
        // Write a partial recipe file into a fresh asset folder.
        let dir = std::env::temp_dir().join(format!(
            "procgena_deadwood_bevy_assets_{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("short.deadwood.yml"),
            "base: stick\ndeadwood:\n  default_seed: 9\n  bark:\n    cracks: 0.8\n",
        )
        .unwrap();

        let mut app = app_with(AssetPlugin {
            file_path: dir.to_string_lossy().into_owned(),
            ..default()
        });
        let handle = app
            .world()
            .resource::<AssetServer>()
            .load::<DeadwoodRecipeAsset>("short.deadwood.yml");
        let entity = app
            .world_mut()
            .spawn(DeadwoodParams::Asset(handle.clone()))
            .id();
        run_until_finished(&mut app, entity);
        std::fs::remove_dir_all(&dir).unwrap();

        // Settings the file leaves out keep the base's values.
        let mut expected = builtin("stick").deadwood.clone();
        expected.default_seed = 9;
        expected.bark.cracks = 0.8;
        let assets = app.world().resource::<Assets<DeadwoodRecipeAsset>>();
        let recipe = &assets.get(&handle).unwrap().0;
        assert_eq!(recipe.deadwood, expected);
        assert_eq!(recipe.key, "short");
        assert!(!parts(&mut app, entity).is_empty());
        assert_eq!(app.world().resource::<Finished>().0, vec![Ok(())]);
    }

    #[test]
    fn invalid_options_finish_with_an_error() {
        let mut app = app();
        let options = DeadwoodOptions {
            length: 0.0,
            ..DeadwoodOptions::default()
        };
        let entity = app.world_mut().spawn(DeadwoodParams::new(options)).id();
        run_until_finished(&mut app, entity);
        assert!(parts(&mut app, entity).is_empty());
        assert!(matches!(
            app.world().resource::<Finished>().0[..],
            [Err(DeadwoodBuildError::Options(_))]
        ));
    }

    /// The copies `entity` draws through the shared renderer, if any.
    fn copies(app: &App, entity: Entity) -> Vec<InstancedCopy> {
        app.world()
            .entity(entity)
            .get::<InstanceBatch>()
            .map(|ecotope| ecotope.copies.listed().unwrap().to_vec())
            .unwrap_or_default()
    }

    /// Checks that each slot `entity` draws has both mesh steps of its
    /// variant, as the cache keeps them for baking its impostor.
    fn assert_draws_cached_variants(app: &App, entity: Entity) {
        let entity = app.world().entity(entity);
        let slots = &entity.get::<InstanceBatch>().unwrap().slots;
        let keys = &entity.get::<DrawnVariants>().unwrap().0;
        let cache = app.world().resource::<DeadwoodCache>();
        assert_eq!(slots.len(), keys.len());
        for (slot, key) in slots.iter().zip(keys) {
            let levels = &cache.variants[key].levels;
            assert_eq!(levels.len(), 2);
            let steps = [Step::Game, Step::Lower].into_iter().zip(levels);
            let parts: Vec<_> = steps.flat_map(|(s, l)| step_parts(s, l)).collect();
            assert_eq!(slot.parts, parts);
        }
    }

    #[test]
    fn a_redrawn_ecotope_draws_its_own_meshes() {
        let mut app = app();
        let layer = DeadwoodLayerParams {
            ecotope: crate::test_library::ecotope("kindling"),
            base_seed: 0,
            size: Vec2::splat(3.0),
            ground: LayerGround::Flat,
        };
        let first = app.world_mut().spawn(layer.clone()).id();
        run_until_finished(&mut app, first);

        // The same layer again, just after the first one is gone.
        app.world_mut().despawn(first);
        app.update();
        let again = app.world_mut().spawn(layer.clone()).id();
        run_until_finished(&mut app, again);
        app.update();
        assert_draws_cached_variants(&app, again);

        // Another game level keeps the specimens but not their meshes.
        let mut finer = layer;
        for entry in finer
            .ecotope
            .layers
            .values_mut()
            .flat_map(|l| l.entries.values_mut())
        {
            let mut settings = entry.asset.settings();
            settings["game_level"]["sides"] = 5.into();
            entry.asset = procgena_biome::Asset::new(entry.asset.kind(), settings).unwrap();
        }
        let finer = app.world_mut().spawn(finer).id();
        run_until_finished(&mut app, finer);
        app.update();
        assert_draws_cached_variants(&app, finer);
        let slots = |entity| &app.world().get::<InstanceBatch>(entity).unwrap().slots;
        for (a, b) in slots(again).iter().zip(slots(finer).iter()) {
            assert_eq!(a.specimen, b.specimen);
            assert_ne!(a.parts, b.parts);
        }
    }

    #[test]
    fn a_flat_ecotope_draws_every_stick() {
        let mut app = app();
        let ecotope = crate::test_library::ecotope("kindling");
        let entity = app
            .world_mut()
            .spawn(DeadwoodLayerParams {
                ecotope: ecotope.clone(),
                base_seed: 0,
                size: Vec2::splat(6.0),
                ground: LayerGround::Flat,
            })
            .id();
        run_until_finished(&mut app, entity);
        assert!((10..=54 * 2).contains(&copies(&app, entity).len()));
        assert!(parts(&mut app, entity).is_empty(), "no entity per stick");
        assert!(!app.world().entity(entity).contains::<GeneratedSpecimen>());

        // Every variant is a slot drawing the chain's two meshes (no
        // impostor is baked without a renderer), which are cached. Each copy
        // is sized by its variant's bounding sphere.
        let drawn = app.world().entity(entity).get::<InstanceBatch>().unwrap();
        assert_eq!(drawn.slots.len(), 6);
        assert_draws_cached_variants(&app, entity);
        for slot in drawn.slots.iter() {
            assert!(slot.parts.iter().any(|p| p.step == Step::Game));
            assert!(slot.bounds.1 > 0.0);
            assert_eq!(slot.chain, DistanceChain::DEFAULT);
            assert!(!slot.impostor);
        }
        let mut unscaled = HashMap::new();
        for copy in drawn.copies.listed().unwrap() {
            let bounds = drawn.slots[copy.slot as usize].bounds.1;
            let (scale, _, _) = copy.transform.to_scale_rotation_translation();
            let size = copy.size / scale.max_element();
            assert!(size > 0.0 && size <= 2.0 * bounds * 1.001, "{copy:?}");

            // Copies of one variant differ only by their scale.
            let first = *unscaled.entry(copy.slot).or_insert(size);
            assert!((size - first).abs() < 1e-3 * first, "{copy:?}");
        }
    }

    #[test]
    fn placed_sticks_mesh_each_variant_once_and_draw_every_copy() {
        // Logs placed elsewhere, as an Ecotope places them.
        let mut app = app();
        let ecotope = crate::test_library::ecotope("fallen_logs");
        let area = PlacementArea::new(DVec2::ZERO, Vec2::splat(30.0));
        let input = PlacementInput::new(&FlatGround, area, 11);
        let placed = ecotope.place_on_gpu(&input, None).unwrap();
        let sticks = placed.read().unwrap();
        let wood = &sticks.layers()[0];
        assert!(wood.copies().len() > 4);
        let layer = Arc::new(placed.layers()[0].clone());
        let entity = app
            .world_mut()
            .spawn(DeadwoodPlacedParams {
                layer: layer.clone(),
            })
            .id();
        run_until_finished(&mut app, entity);

        // One slot per variant, the layer's own buffer with every log in the
        // group of its variant, and no entity per log.
        assert!(parts(&mut app, entity).is_empty());
        let drawn = app.world().entity(entity).get::<InstanceBatch>().unwrap();
        assert_eq!(drawn.slots.len(), 4);
        let pool = builtin("windthrow_log").deadwood.pool_id();
        for (v, slot) in drawn.slots.iter().enumerate() {
            assert_eq!(
                slot.specimen,
                SpecimenId::new(wood.base_seed(), pool, v as u32)
            );
            assert!(slot.parts.iter().any(|p| p.step == Step::Game));
        }
        let InstancedCopies::Placed(copies) = &drawn.copies else {
            panic!("the logs are listed on the CPU");
        };
        assert!(copies.source.compute.is_same(placed.compute()));
        assert_eq!(Some(&copies.source.buffer), layer.buffer());
        let mut next = 0;
        for group in &copies.groups {
            assert_eq!(group.copies.start, next);
            next = group.copies.end;
            let logs = wood.copies().iter().filter(|log| log.variant == group.slot);
            assert_eq!(group.copies.len(), logs.count());
            assert_eq!(group.copy_from_slot, Affine3A::IDENTITY);
            let bounds = drawn.slots[group.slot as usize].bounds.1;
            assert!(group.size > 0.0 && group.size <= 2.0 * bounds * 1.001);
        }
        assert_eq!(next as usize, wood.copies().len());

        // The same placement again is not rebuilt.
        app.world_mut()
            .entity_mut(entity)
            .insert(DeadwoodPlacedParams { layer });
        app.update();
        assert!(!app.world().entity(entity).contains::<Building>());
        assert_eq!(app.world().resource::<Finished>().0, vec![Ok(())]);
    }

    #[test]
    fn sticks_placed_again_keep_their_meshes_until_nothing_draws_them() {
        let mut app = app();
        let ecotope = crate::test_library::ecotope("fallen_logs");
        let area = PlacementArea::new(DVec2::ZERO, Vec2::splat(30.0));
        let spawn = |app: &mut App, height: f32| {
            let ground = move |_: DVec2| height;
            let input = PlacementInput::new(&ground, area, 11);
            let placed = ecotope.place_on_gpu(&input, None).unwrap();
            let layer = Arc::new(placed.layers()[0].clone());
            app.world_mut().spawn(DeadwoodPlacedParams { layer }).id()
        };
        let slots = |app: &App, entity: Entity| {
            let batch = app.world().get::<InstanceBatch>(entity).unwrap();
            let slots = batch.slots.iter();
            slots
                .map(|slot| (slot.specimen, slot.parts.clone(), slot.bounds))
                .collect::<Vec<_>>()
        };
        let first = spawn(&mut app, 0.0);
        run_until_finished(&mut app, first);
        let before = slots(&app, first);
        let variants = &app.world().resource::<DeadwoodCache>().variants;
        let key = *variants.keys().next().unwrap();
        app.world_mut()
            .resource_mut::<DeadwoodCache>()
            .impostors
            .insert(key, fake_impostor());

        // The old layer goes before the new one is built.
        let second = spawn(&mut app, 1.0);
        app.world_mut().despawn(first);
        app.world_mut().run_system_cached(prune_cache).unwrap();
        app.world_mut().run_system_cached(start_generation).unwrap();

        // Its build meshes nothing again.
        let building = app.world().get::<Building>(second).unwrap();
        assert_eq!(building.known.len(), before.len());
        let gpu = Compute::headless().unwrap();
        let built = build(&gpu, &building.input, &building.known).unwrap();
        let mut meshes = built.variants.iter().map(|variant| &variant.meshes);
        assert!(meshes.all(|meshes| matches!(meshes, BuiltMeshes::Uploaded(_))));

        // The same meshes are drawn, with the impostor there was.
        run_until_finished(&mut app, second);
        let cache = app.world().resource::<DeadwoodCache>();
        assert!(cache.impostors.contains_key(&key));
        let after = slots(&app, second);
        assert_eq!(after.len(), before.len());
        for (new, old) in after.iter().zip(&before) {
            assert_eq!((new.0, new.2), (old.0, old.2));
            assert!(old.1.iter().all(|part| new.1.contains(part)));
        }

        // A running build alone keeps the variants, until it is removed.
        let kept = |app: &mut App| {
            app.world_mut().run_system_cached(prune_cache).unwrap();
            let cache = app.world().resource::<DeadwoodCache>();
            (cache.variants.len(), cache.impostors.len())
        };
        let third = spawn(&mut app, 2.0);
        app.world_mut().run_system_cached(start_generation).unwrap();
        app.world_mut().despawn(second);
        assert_eq!(kept(&mut app), (before.len(), 1));
        app.world_mut().despawn(third);
        assert_eq!(kept(&mut app), (0, 0));
    }

    #[test]
    fn edited_textures_are_made_again() {
        let mut app = app();
        procgena_texture_bevy::install(&mut app);
        app.world_mut().resource_mut::<SpawnSettings>().textures = Some(TextureSettings {
            size: TextureSize::Size512,
        });

        // The fingerprint, material, and bark and end-grain images of a log
        // with `sides` around it.
        const BARK: &str = "lichen_flecked_grey_bark";
        const END: &str = "checked_end_grain";
        let draw = |app: &mut App, sides: u32| {
            let mut options = builtin("rotten_log").deadwood.clone();
            options.material.bark_texture = Some(BARK.to_owned());
            options.material.end_texture = Some(END.to_owned());
            options.game_level.sides = sides;
            let key = VariantKey::of(&options);
            let entity = app.world_mut().spawn(DeadwoodParams::new(options)).id();
            run_until_finished(app, entity);
            let cache = app.world().resource::<DeadwoodCache>();
            let assets = &cache.variants[&key];
            let material = &assets.levels[0].surfaces.as_ref().unwrap().1;
            let materials = app.world().resource::<Assets<DeadwoodMaterial>>();
            let drawn = &materials.get(material).unwrap().extension;
            let bark = drawn.bark_color.as_ref().unwrap().id();
            let end = drawn.end_color.as_ref().unwrap().id();
            (assets.textures.unwrap(), material.id(), bark, end)
        };
        let before = draw(&mut app, 12);
        assert_eq!(draw(&mut app, 14), before, "the same textures are reused");

        // Another bark under the same name.
        let mut library = app
            .world_mut()
            .resource_mut::<procgena_core_bevy::AssetLibrary>();
        let mut edited = (**library).clone();
        let text = "name: Edited\ntexture:\n  pattern: bark\n  default_seed: 5\n";
        edited.add("texture", BARK, text, None).unwrap();
        library.set(edited);
        let after = draw(&mut app, 16);
        assert_ne!(after.0, before.0);
        assert_ne!(after.1, before.1);
        assert_ne!(after.2, before.2);
        assert_eq!(after.3, before.3, "the end grain wasn't edited");

        // The two built-in textures trade settings, which their fingerprint
        // together doesn't show.
        let mut library = app
            .world_mut()
            .resource_mut::<procgena_core_bevy::AssetLibrary>();
        let mut swapped = (**library).clone();
        for (name, other) in [(BARK, END), (END, BARK)] {
            let other = format!("builtin:{other}");
            let settings = library.settings("texture", &other).unwrap();
            let text = format!("texture: {settings}\n");
            swapped.add("texture", name, &text, None).unwrap();
        }
        library.set(swapped);
        let last = draw(&mut app, 18);
        assert_eq!(last.0, before.0);
        assert_ne!(last.1, before.1);
        assert!(last.2 != before.2 && last.3 != before.3);
    }

    /// Two layers of sticks. Every entry names the same recipe, and three
    /// variants of it are asked for in all.
    fn shared_layers() -> Ecotope {
        let recipe = r"
ecotope:
  layers:
    upper:
      algorithm: points
      priority: 300
      cell: 0.5
      entries:
        long: { deadwood: stick, density: 1, variants: 1 }
        short: { deadwood: stick, density: 1, variants: 3, size: [0.4, 0.6] }
    lower:
      algorithm: points
      priority: 200
      cell: 0.5
      entries:
        sticks: { deadwood: stick, density: 1, variants: 2 }
";
        let library = crate::test_library::library();
        let recipe = library.read::<procgena_biome::EcotopeRecipe>("sticks", recipe);
        recipe.unwrap().ecotope
    }

    /// The seeds of three variants, in slot order, for base seed
    /// `base_seed`.
    fn three_seeds(base_seed: u32) -> Vec<u32> {
        let seeds = (0..3).map(|slot| procgena_core::specimen_seed(base_seed, slot));
        seeds.collect()
    }

    #[test]
    fn entries_that_share_a_recipe_mesh_each_variant_once() {
        let gpu = Compute::headless().unwrap();
        let area = PlacementArea::new(DVec2::ZERO, Vec2::splat(6.0));
        let input = PlacementInput::new(&FlatGround, area, 5);
        let placed = shared_layers().place_on_gpu(&input, None).unwrap();
        let seeds = |built: &Built| -> Vec<u32> {
            let variants = built.variants.iter();
            variants.map(|variant| variant.key.seed).collect()
        };

        // A placed layer, where each group still draws its own variant.
        let layer = Arc::new(placed.layers()[0].clone());
        let input = Input::Placed(layer.clone());
        let built = build(&gpu, &input, &KnownVariants::new()).unwrap();
        assert_eq!(seeds(&built), three_seeds(0));
        assert_eq!(built.specimens.len(), 3);
        let expected: Vec<_> = layer.groups().map(|g| (g.variant, g.copies)).collect();
        assert_eq!(built.placed.unwrap().groups, expected);

        // Every layer of an Ecotope drawn from a list of its copies, with
        // the shapes of the base seed it is given.
        let ecotope = shared_layers();
        let input = PlacementInput::new(&FlatGround, area, ecotope.default_seed);
        let placed = ecotope.place(&input).unwrap();
        let copies = placed.layers().iter().flat_map(|layer| layer.copies());
        let shown: Vec<u32> = copies.map(|copy| copy.variant).collect();
        assert!(shown.contains(&2));
        for base_seed in [0, 7] {
            let input = Input::FlatLayer {
                ecotope: ecotope.clone(),
                base_seed,
                size: area.size,
            };
            let built = build(&gpu, &input, &KnownVariants::new()).unwrap();
            assert_eq!(seeds(&built), three_seeds(base_seed));
            let slots: Vec<u32> = built.instances.iter().map(|(slot, _)| *slot).collect();
            assert_eq!(slots, shown);
        }
    }

    #[test]
    fn layers_built_at_the_same_time_mesh_each_variant_once() {
        let mut app = app();
        let area = PlacementArea::new(DVec2::ZERO, Vec2::splat(6.0));
        let input = PlacementInput::new(&FlatGround, area, 5);
        let placed = shared_layers().place_on_gpu(&input, None).unwrap();
        let layers: Vec<Entity> = placed
            .layers()
            .iter()
            .map(|layer| {
                let layer = Arc::new(layer.clone());
                app.world_mut().spawn(DeadwoodPlacedParams { layer }).id()
            })
            .collect();

        // No two builds mesh the same variant.
        app.world_mut().run_system_cached(start_generation).unwrap();
        let mut meshed = HashSet::new();
        for &entity in &layers {
            assert!(app.world().entity(entity).contains::<DeadwoodGenerating>());
            let Some(building) = app.world().get::<Building>(entity) else {
                continue;
            };
            let Input::Placed(layer) = &building.input else {
                panic!("only placed layers are drawn");
            };
            let new: HashSet<_> = placed_keys(layer)
                .filter(|key| !building.known.contains_key(key))
                .collect();
            for key in new {
                assert!(meshed.insert(key), "{key:?} is meshed twice");
            }
        }
        assert_eq!(meshed.len(), 3);

        // Both are drawn in the end, with the same meshes.
        for &entity in &layers {
            run_until_finished(&mut app, entity);
            assert_draws_cached_variants(&app, entity);
        }
        assert_eq!(app.world().resource::<Finished>().0, vec![Ok(()); 2]);
        assert_eq!(app.world().resource::<DeadwoodCache>().variants.len(), 3);
    }

    #[test]
    fn a_layer_waiting_for_another_starts_when_that_one_goes() {
        let mut app = app();
        let area = PlacementArea::new(DVec2::ZERO, Vec2::splat(6.0));
        let input = PlacementInput::new(&FlatGround, area, 5);
        let placed = shared_layers().place_on_gpu(&input, None).unwrap();
        let spawn = |app: &mut App, index: usize| {
            let layer = Arc::new(placed.layers()[index].clone());
            app.world_mut().spawn(DeadwoodPlacedParams { layer }).id()
        };
        let first = spawn(&mut app, 0);
        app.world_mut().run_system_cached(start_generation).unwrap();
        let second = spawn(&mut app, 1);
        app.world_mut().run_system_cached(start_generation).unwrap();
        assert!(!app.world().entity(second).contains::<Building>());

        // The first never finishes, so the second meshes the variants.
        app.world_mut().despawn(first);
        run_until_finished(&mut app, second);
        assert_draws_cached_variants(&app, second);
    }

    #[test]
    fn a_waiting_layer_keeps_only_its_own_variants() {
        let mut app = app();
        let log = DeadwoodParams::recipe(&builtin("rotten_log"));
        let entity = app.world_mut().spawn(log).id();
        run_until_finished(&mut app, entity);
        assert_eq!(app.world().resource::<DeadwoodCache>().variants.len(), 1);

        // Another layer comes as the log goes.
        let ecotope = crate::test_library::ecotope("fallen_logs");
        let area = PlacementArea::new(DVec2::ZERO, Vec2::splat(30.0));
        let input = PlacementInput::new(&FlatGround, area, 11);
        let placed = ecotope.place_on_gpu(&input, None).unwrap();
        let layer = Arc::new(placed.layers()[0].clone());
        app.world_mut().spawn(DeadwoodPlacedParams { layer });
        app.world_mut().despawn(entity);
        app.world_mut().run_system_cached(prune_cache).unwrap();
        assert!(app.world().resource::<DeadwoodCache>().variants.is_empty());
    }

    /// A host entity with a ground specimen, at `scale`.
    fn host(app: &mut App, scale: Vec3) -> Entity {
        let part = Part::new([tags::GROUND], SurfaceMesh::ground(4.0, 8));
        app.world_mut()
            .spawn((
                GeneratedSpecimen(Arc::new(Specimen::single(vec![part]))),
                Transform::from_scale(scale),
            ))
            .id()
    }

    /// Kindling over a 2 m square, laid on its parent's ground.
    fn host_ecotope(filter: TagFilter) -> DeadwoodLayerParams {
        DeadwoodLayerParams {
            ecotope: crate::test_library::ecotope("kindling"),
            base_seed: 0,
            size: Vec2::splat(2.0),
            ground: LayerGround::Host { filter, cell: 0.1 },
        }
    }

    #[test]
    fn a_host_ecotope_waits_for_its_host_and_lies_on_it() {
        let mut app = app();
        let ground = TagFilter::any_of([tags::GROUND]);
        let orphan = app.world_mut().spawn(host_ecotope(ground.clone())).id();
        app.update();
        assert!(app.world().entity(orphan).contains::<DeadwoodGenerating>());

        let host = host(&mut app, Vec3::splat(2.0));
        let mut layer = host_ecotope(ground);
        // Fix the authored scale so this isolates compensation for the host.
        for entry in layer
            .ecotope
            .layers
            .values_mut()
            .flat_map(|l| l.entries.values_mut())
        {
            entry.placement.size = [1.2, 1.2];
        }
        let entity = app.world_mut().spawn((layer, ChildOf(host))).id();
        run_until_finished(&mut app, entity);
        assert!(!copies(&app, entity).is_empty());
        assert_eq!(app.world().resource::<Finished>().0, vec![Ok(())]);

        // The host doubles the local scale. A 1.2 m unit must be 0.6 locally.
        for copy in copies(&app, entity) {
            let (scale, _, _) = copy.transform.to_scale_rotation_translation();
            assert!((scale - Vec3::splat(0.6)).abs().max_element() < 1e-4);
        }

        // Their sizes leave out the host's scale, which the renderer applies.
        let batch = app.world().get::<InstanceBatch>(entity).unwrap();
        let keys = &app.world().get::<DrawnVariants>(entity).unwrap().0;
        let cache = app.world().resource::<DeadwoodCache>();
        for copy in batch.copies.listed().unwrap() {
            let size = cache.variants[&keys[copy.slot as usize]].size;
            assert!((copy.size - 0.6 * size).abs() < 1e-3 * size);
        }

        // Losing the host's specimen removes the sticks.
        app.world_mut()
            .entity_mut(host)
            .remove::<GeneratedSpecimen>();
        app.update();
        assert!(copies(&app, entity).is_empty());
        assert!(app.world().entity(entity).contains::<DeadwoodGenerating>());
    }

    #[test]
    fn host_ecotope_errors() {
        // A stretched host.
        let mut app = app();
        let host = host(&mut app, Vec3::new(1.0, 2.0, 1.0));
        let ground = TagFilter::any_of([tags::GROUND]);
        app.world_mut().spawn((host_ecotope(ground), ChildOf(host)));
        let rock = TagFilter::any_of([tags::ROCK]);
        let entity = app
            .world_mut()
            .spawn((host_ecotope(rock), ChildOf(host)))
            .id();
        run_until_finished(&mut app, entity);
        let mut results = app.world().resource::<Finished>().0.clone();
        results.sort_by_key(|r| format!("{r:?}"));
        assert_eq!(
            results,
            vec![
                Err(DeadwoodBuildError::NonUniformScale),
                Err(DeadwoodBuildError::NonUniformScale),
            ]
        );

        // A host whose specimen has no matching ground.
        let mut app = self::app();
        let host = self::host(&mut app, Vec3::ONE);
        let rock = TagFilter::any_of([tags::ROCK]);
        let entity = app
            .world_mut()
            .spawn((host_ecotope(rock), ChildOf(host)))
            .id();
        run_until_finished(&mut app, entity);
        assert_eq!(
            app.world().resource::<Finished>().0,
            vec![Err(DeadwoodBuildError::NoGround)]
        );
    }

    #[test]
    fn steps_hand_over_by_size_on_screen() {
        let chain = DistanceChain::DEFAULT;
        // How much of the screen's height a piece `size` metres across
        // covers `distance` metres away.
        let on_screen = |size: f32, distance: f32| size * ViewScale::DEFAULT.get() / distance;
        let middle = |r: &std::ops::Range<f32>| (r.start + r.end) / 2.0;
        let close = |a: f32, b: f32| (a - b).abs() <= b * 1e-4;
        let size = 3.0;
        let [game, lower, impostor] = chain_ranges(size, Quality::High);
        assert_eq!(game.fade_in, 0.0..0.0);
        assert_eq!(game.fade_out, lower.fade_in);
        assert_eq!(lower.fade_out, impostor.fade_in);
        assert!(close(
            on_screen(size, middle(&lower.fade_in)),
            chain.lower_below
        ));
        assert!(close(
            on_screen(size, middle(&impostor.fade_in)),
            chain.impostor_below
        ));
        assert!(close(
            on_screen(size, middle(&impostor.fade_out)),
            chain.cull_below
        ));

        // A piece twice as large switches twice as far away, and lower
        // quality switches sooner.
        let large = chain_ranges(2.0 * size, Quality::High);
        assert!(close(large[1].fade_in.end, 2.0 * lower.fade_in.end));
        let low = chain_ranges(size, Quality::Low);
        assert!(low[1].fade_in.end < lower.fade_in.end);

        // Without an impostor, the lower mesh lasts until the cull.
        let [_, without] = chain_ranges_without_impostor(size, Quality::High);
        assert_eq!(without.fade_in, lower.fade_in);
        assert_eq!(without.fade_out, impostor.fade_out);
    }

    /// A stand-in for a baked impostor, for testing what is drawn once one
    /// is ready.
    fn fake_impostor() -> crate::impostor::DeadwoodImpostorAssets {
        crate::impostor::DeadwoodImpostorAssets {
            impostor: procgena_impostor_bevy::Impostor {
                albedo: Handle::default(),
                normal: Handle::default(),
                depth: None,
                material: None,
                normals: procgena_impostor_bevy::Normals::Unit,
                frames: 8,
                coverage: procgena_impostor_bevy::ViewCoverage::default(),
                center: Vec3::ZERO,
                radius: 1.0,
            },
            quad: Handle::default(),
            material: Handle::default(),
        }
    }

    /// Marks every variant `entity` draws as having a baked impostor.
    fn bake_every_variant(app: &mut App, entity: Entity) {
        let keys = app.world().get::<DrawnVariants>(entity).unwrap().0.clone();
        let mut cache = app.world_mut().resource_mut::<DeadwoodCache>();
        for key in keys {
            cache.impostors.insert(key, fake_impostor());
        }
    }

    #[test]
    fn a_piece_draws_its_impostor_once_baked() {
        let mut app = app();
        app.insert_resource(procgena_impostor_bevy::ImpostorQuad(Handle::default()))
            .add_systems(
                Update,
                crate::impostor::show_impostors.after(finish_generation),
            );
        let entity = app
            .world_mut()
            .spawn(DeadwoodParams::recipe(&builtin("windthrow_log")))
            .id();
        run_until_finished(&mut app, entity);
        assert!(
            !parts(&mut app, entity)
                .iter()
                .any(|p| p.step == Step::Impostor)
        );

        bake_every_variant(&mut app, entity);
        app.update();
        let mut query = app.world_mut().query::<(
            &DeadwoodPart,
            &ChildOf,
            &VisibilityRange,
            Has<NotShadowCaster>,
        )>();
        let found: Vec<(DeadwoodPart, VisibilityRange, bool)> = query
            .iter(app.world())
            .filter(|(_, parent, ..)| parent.parent() == entity)
            .map(|(part, _, range, no_shadow)| (*part, range.clone(), no_shadow))
            .collect();
        let (_, impostor, no_shadow) = found
            .iter()
            .find(|(part, ..)| part.kind == DeadwoodPartKind::Impostor)
            .expect("an impostor part");
        assert!(no_shadow, "impostors cast no shadows");
        // The lower mesh now fades out where the impostor fades in, and
        // the meshes still cast shadows.
        for (part, range, no_shadow) in &found {
            if part.step == Step::Lower {
                assert_eq!(range.end_margin, impostor.start_margin);
            }
            if part.step != Step::Impostor {
                assert!(!no_shadow, "{part:?}");
            }
        }
        // Only one impostor, however long the app runs.
        app.update();
        let impostors = parts(&mut app, entity)
            .iter()
            .filter(|p| p.kind == DeadwoodPartKind::Impostor)
            .count();
        assert_eq!(impostors, 1);
    }

    #[test]
    fn ecotope_slots_take_their_impostors_once_baked() {
        let mut app = app();
        app.add_systems(
            Update,
            crate::impostor::show_ecotope_impostors.after(finish_generation),
        );
        let entity = app
            .world_mut()
            .spawn(DeadwoodLayerParams {
                ecotope: crate::test_library::ecotope("kindling"),
                base_seed: 0,
                size: Vec2::splat(4.0),
                ground: LayerGround::Flat,
            })
            .id();
        run_until_finished(&mut app, entity);
        let slots = |app: &App| {
            app.world()
                .get::<InstanceBatch>(entity)
                .unwrap()
                .slots
                .clone()
        };
        for slot in slots(&app).iter() {
            assert!(!slot.impostor);
            assert!(slot.parts.iter().all(|p| p.step.is_mesh()));
        }

        bake_every_variant(&mut app, entity);
        app.update();
        for slot in slots(&app).iter() {
            slot.chain.validate().unwrap();
            assert!(slot.impostor);
            let impostors = slot.parts.iter().filter(|p| p.step == Step::Impostor);
            assert_eq!(impostors.count(), 1);
        }
    }
}
