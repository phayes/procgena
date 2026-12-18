//! Baking impostors: drawing an object from every view of the atlas, once,
//! and keeping the result by key.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use bevy::asset::{LoadState, UntypedAssetId};
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::{NoAutoAabb, RenderLayers};
use bevy::camera::{Hdr, RenderTarget, ScalingMode};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::ecs::system::EntityCommands;
use bevy::image::CompressedImageFormatSupport;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::VertexAttributeValues;
use bevy::pbr::SpecializedMaterialPipelineCache;
use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::render_resource::TextureFormat;
use bevy::render::renderer::RenderDevice;
use bevy::render::sync_world::MainEntity;
use bevy::render::view::RetainedViewEntity;
use bevy::render::{Extract, RenderApp};
use procgena_impostor_bake::{BakeConfig, COLOUR_FORMAT, DETAIL_FORMAT, MATERIAL_FORMAT, Normals};

use crate::ImpostorSettings;
use crate::cache::{self, DiskReads, ImpostorWrites};
use crate::finish::{self, FinishReport, FinishReports, ToFinish};
use crate::key::ImpostorKey;
use crate::material::{
    BakeOutput, ImpostorExtension, ImpostorMaterial, ImpostorUniform, impostor_base,
};
use procgena_impostor_bake::{ViewCoverage, view_basis, view_direction};

/// One mesh of an object to bake, with the materials its bake copies draw
/// with: one drawing base colour, one drawing normals (see
/// [`BakeOutput`]), and, for impostors with a material texture, one drawing
/// the material (see [`BakePart::with_material`]).
#[derive(Clone)]
pub struct BakePart {
    mesh: Handle<Mesh>,
    insert_material: InsertMaterial,
    /// Inserts the copy drawing the material, if the part has one.
    insert_material_copy: Option<InsertCopy>,
}

/// Inserts a part's bake material for an output on one of its copies.
type InsertMaterial = Arc<dyn Fn(&mut EntityCommands, BakeOutput) + Send + Sync>;

/// Inserts one bake material on a copy.
type InsertCopy = Arc<dyn Fn(&mut EntityCommands) + Send + Sync>;

impl BakePart {
    /// A part drawing `mesh`, in the object's own coordinates, with
    /// `albedo` in the colour atlas and `normal` in the normal atlas. Both
    /// materials must be bake copies, such as
    /// [`bake_standard`](crate::bake_standard) makes.
    pub fn new<M: Material>(mesh: Handle<Mesh>, albedo: Handle<M>, normal: Handle<M>) -> Self {
        Self {
            mesh,
            insert_material: Arc::new(move |entity, output| {
                match output {
                    BakeOutput::Albedo => entity.insert(MeshMaterial3d(albedo.clone())),
                    BakeOutput::Normal => entity.insert(MeshMaterial3d(normal.clone())),
                    BakeOutput::None => entity,
                };
            }),
            insert_material_copy: None,
        }
    }

    /// This part, also drawing `material` into the material texture of
    /// impostors whose bake settings ask for one
    /// ([`BakeSettings::material`](crate::BakeSettings::material)).
    ///
    /// `material` must write roughness, reflectance, metallic and occlusion
    /// into red, green, blue and alpha, each 0 to 1, unlit, in its forward
    /// pass. Every part of a request for such an impostor needs one.
    pub fn with_material<M: Material>(self, material: Handle<M>) -> Self {
        Self {
            insert_material_copy: Some(Arc::new(move |entity| {
                entity.insert(MeshMaterial3d(material.clone()));
            })),
            ..self
        }
    }

    /// Whether the part draws a material copy.
    pub(crate) fn has_material(&self) -> bool {
        self.insert_material_copy.is_some()
    }
}

impl fmt::Debug for BakePart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BakePart")
            .field("mesh", &self.mesh)
            .finish_non_exhaustive()
    }
}

/// Asks for the impostor of an object. Spawn it on an entity of your own.
///
/// If an impostor with the same key is already baked, the entity gets it
/// at once. Otherwise it is baked in the background once every part's mesh
/// and every asset in `wait_for` has loaded, without stopping the app. Then
/// the entity gets a [`BakedImpostor`], and [`ImpostorReady`] is triggered
/// on it. The impostor is also kept in [`Impostors`], so later requests with
/// the same key get it at once, even after this entity is gone.
#[derive(Component, Clone, Debug)]
pub struct ImpostorRequest {
    /// Names the impostor; see [`ImpostorKey`].
    pub key: ImpostorKey,
    /// The object's meshes, in its own coordinates, and their bake materials.
    pub parts: Vec<BakePart>,
    /// Assets the bake waits for, such as the textures the bake materials
    /// use, so it doesn't capture them half-loaded.
    pub wait_for: Vec<UntypedAssetId>,
}

/// A baked impostor: its two atlases and the bounds they were drawn over.
/// Its material texture, if it has one, is bound by its shared material in
/// [`Impostors`].
///
/// Both atlases have every mip level, and a freshly baked impostor's
/// pixels exist only on the GPU. Don't change their [`Image`] assets, not
/// even through `Assets::get_mut`: Bevy would replace them with blank
/// textures.
#[derive(Clone, Debug, PartialEq)]
pub struct Impostor {
    /// Base colour and coverage of every view. Texels the object doesn't
    /// cover have alpha 0 and the nearest covered texel's colour.
    pub albedo: Handle<Image>,
    /// Normals and depth of every view. Normals are in the object's own
    /// coordinates, encoded as `n * 0.5 + 0.5`, so every view stores them
    /// alike. Alpha is the surface's depth across the bounding sphere,
    /// towards that view's viewer: 0 at the sphere's far side, 0.5 at its
    /// centre, 1 at its near side. Texels the object doesn't cover hold the
    /// nearest covered texel's values, so filtering never pulls in
    /// background.
    pub normal: Handle<Image>,
    /// Views along each side of the atlases.
    pub frames: u32,
    /// The viewer elevations the views cover.
    pub coverage: ViewCoverage,
    /// Centre of the object's bounding sphere, in its own coordinates.
    pub center: Vec3,
    /// Radius of the bounding sphere.
    pub radius: f32,
}

impl Impostor {
    /// A material drawing this impostor, with `base`'s lighting settings and
    /// colour tint. Start from [`ImpostorMaterial`]'s usual base with
    /// [`Impostor::material`].
    ///
    /// The material has no material texture, and lights the impostor as
    /// baked with [`Normals::Unit`]. For one baked under a key with a
    /// material texture or [`Normals::Averaged`], set the extension's
    /// [`material`](ImpostorExtension::material) and
    /// [`normals`](ImpostorExtension::normals) to match, or take the
    /// material from [`Impostors::material`], which does.
    pub fn material_with(&self, base: StandardMaterial) -> ImpostorMaterial {
        ImpostorMaterial {
            base,
            extension: ImpostorExtension {
                params: ImpostorUniform {
                    center: self.center,
                    radius: self.radius,
                    frames: self.frames,
                    lowest_elevation: self.coverage.lowest_elevation_deg(),
                },
                albedo: self.albedo.clone(),
                normal: self.normal.clone(),
                material: None,
                normals: Normals::Unit,
            },
        }
    }

    /// A material drawing this impostor: untinted, alpha-tested, rough, and
    /// lit as baked with [`Normals::Unit`] (see [`Impostor::material_with`]).
    pub fn material(&self) -> ImpostorMaterial {
        self.material_with(impostor_base())
    }

    /// Bounds covering the impostor's quad from every view, in the object's
    /// coordinates. Insert them with `NoAutoAabb` on the entity drawing it,
    /// since the quad mesh itself is only a placeholder.
    pub fn aabb(&self) -> Aabb {
        Aabb::from_min_max(
            self.center - Vec3::splat(self.radius),
            self.center + Vec3::splat(self.radius),
        )
    }

    /// The components that draw this impostor on an entity: the shared
    /// quad, `material`, and the impostor's bounds.
    pub fn bundle(&self, quad: &ImpostorQuad, material: Handle<ImpostorMaterial>) -> impl Bundle {
        (
            Mesh3d(quad.0.clone()),
            MeshMaterial3d(material),
            self.aabb(),
            NoAutoAabb,
        )
    }
}

/// The quad mesh every impostor is drawn with. Its corners are placed by the
/// impostor's shaders.
#[derive(Resource, Clone, Debug)]
pub struct ImpostorQuad(pub Handle<Mesh>);

/// On a request's entity once its impostor is ready.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct BakedImpostor(pub Impostor);

/// Triggered on a request's entity when its impostor is ready.
#[derive(EntityEvent, Clone, Debug, PartialEq)]
pub struct ImpostorReady {
    /// The request's entity.
    pub entity: Entity,
    /// The impostor's key.
    pub key: ImpostorKey,
}

/// Every impostor baked or read from disk so far, by key, each with a
/// shared material that draws it.
///
/// Assets ask for their impostors through [`Impostors::request`], which
/// bakes each key once however many assets ask for it.
#[derive(Resource, Default, Debug)]
pub struct Impostors {
    kept: HashMap<ImpostorKey, KeptImpostor>,
    /// Keys asked for through [`Impostors::request`].
    requested: HashSet<ImpostorKey>,
}

/// An impostor in [`Impostors`], with its shared material.
#[derive(Debug)]
struct KeptImpostor {
    impostor: Impostor,
    material: Handle<ImpostorMaterial>,
}

/// On request entities spawned by [`Impostors::request`], which are
/// despawned once answered.
#[derive(Component)]
pub(crate) struct SharedRequest;

impl Impostors {
    /// The impostor baked for `key`, if any.
    pub fn get(&self, key: ImpostorKey) -> Option<&Impostor> {
        self.kept.get(&key).map(|kept| &kept.impostor)
    }

    /// The untinted material ([`Impostor::material`]) drawing the impostor
    /// baked for `key`, shared by everything that draws it; `None` until
    /// it is baked.
    pub fn material(&self, key: ImpostorKey) -> Option<&Handle<ImpostorMaterial>> {
        self.kept.get(&key).map(|kept| &kept.material)
    }

    /// The impostor for `key` once it is baked. Until then, starts its bake
    /// the first time `key` is asked for, with the request `make` returns,
    /// and returns `None`; `make` isn't called again for that key, so call
    /// this every frame until the impostor arrives.
    ///
    /// `make` must return a request for `key`. Its entity is the plugin's
    /// own: [`ImpostorReady`] is triggered on it when the bake is done, and
    /// it is then despawned.
    pub fn request(
        &mut self,
        commands: &mut Commands,
        key: ImpostorKey,
        make: impl FnOnce() -> ImpostorRequest,
    ) -> Option<&Impostor> {
        if !self.kept.contains_key(&key) && self.requested.insert(key) {
            let request = make();
            debug_assert_eq!(request.key, key, "the request is for another key");
            commands.spawn((request, SharedRequest));
        }
        self.get(key)
    }

    /// Keeps `impostor` under `key`, with a new shared material that draws
    /// it with `material_texture` if it has one, and lights it as `key`
    /// stores its normals.
    pub(crate) fn keep(
        &mut self,
        key: ImpostorKey,
        impostor: Impostor,
        material_texture: Option<Handle<Image>>,
        materials: &mut Assets<ImpostorMaterial>,
    ) {
        let mut drawn = impostor.material();
        drawn.extension.material = material_texture;
        drawn.extension.normals = key.bake().normals;
        let material = materials.add(drawn);
        self.kept.insert(key, KeptImpostor { impostor, material });
    }
}

/// A bake in progress.
struct ActiveBake {
    request: Entity,
    key: ImpostorKey,
    /// The pair of render layers it draws on, as a slot number.
    slot: usize,
    /// The bake copies and cameras, despawned when it ends.
    entities: Vec<Entity>,
    /// The albedo and normal cameras, then the material's if it has one.
    cameras: Vec<Entity>,
    /// The first level the cameras draw: colour, then normals and depth.
    first: [Handle<Image>; 2],
    /// The material's drawn first level and own texture, if it has one.
    material: Option<[Handle<Image>; 2]>,
    /// Frames drawn since every copy's pipeline was built.
    frames: u32,
    /// `None` while drawing; once drawn for long enough, whether its
    /// textures are read back to be saved after they are finished.
    read_back: Option<bool>,
    /// The impostor, whose textures the GPU finishes into.
    impostor: Impostor,
}

/// On the temporary 3D cameras a bake spawns, which draw its atlases.
///
/// While impostors bake, the app has more than one [`Camera3d`]. Add
/// `Without<ImpostorBakeCamera>` to queries meant for your own camera, such
/// as `Single<&Transform, With<Camera3d>>`, which otherwise fail to match
/// or move the bake cameras too.
#[derive(Component)]
pub struct ImpostorBakeCamera {
    copies: Vec<Entity>,
}

/// The bake cameras whose copies all had their pipelines built in the
/// render world's latest frame, so whose atlas is being drawn.
///
/// Shared by the app and its render world. `None` without a render world,
/// where nothing is drawn and every bake counts as drawing at once.
#[derive(Resource, Clone, Default)]
pub(crate) struct BakeReadiness(Option<Arc<Mutex<HashSet<Entity>>>>);

impl BakeReadiness {
    /// Readiness shared with `app`'s render world, if it has one.
    pub(crate) fn for_app(app: &App) -> Self {
        Self(app.get_sub_app(RenderApp).map(|_| Arc::default()))
    }

    /// Whether every one of `cameras` is drawing its atlas.
    fn drawing(&self, cameras: &[Entity]) -> bool {
        let Some(shared) = &self.0 else {
            return true;
        };
        let ready = shared.lock().unwrap_or_else(PoisonError::into_inner);
        cameras.iter().all(|camera| ready.contains(camera))
    }
}

/// The render world's copy of every bake camera and its copies.
#[derive(Resource, Default)]
pub(crate) struct ExtractedBakeCameras(Vec<(Entity, Vec<Entity>)>);

/// Copies every bake camera and its copies into the render world.
pub(crate) fn extract_bake_cameras(
    mut extracted: ResMut<ExtractedBakeCameras>,
    cameras: Extract<Query<(Entity, &ImpostorBakeCamera)>>,
) {
    extracted.0.clear();
    extracted.0.extend(
        cameras
            .iter()
            .map(|(camera, bake)| (camera, bake.copies.clone())),
    );
}

/// Records which bake cameras have a built pipeline for every one of their
/// copies this frame. A copy whose material, textures or mesh aren't ready
/// yet has none.
pub(crate) fn check_bake_pipelines(
    extracted: Res<ExtractedBakeCameras>,
    readiness: Res<BakeReadiness>,
    specialized: Option<Res<SpecializedMaterialPipelineCache>>,
    pipelines: Res<PipelineCache>,
) {
    let (Some(shared), Some(specialized)) = (&readiness.0, specialized) else {
        return;
    };
    let ready = extracted
        .0
        .iter()
        .filter(|(camera, copies)| {
            let view = RetainedViewEntity::new(MainEntity::from(*camera), None, 0);
            specialized.get(&view).is_some_and(|built| {
                copies.iter().all(|copy| {
                    built
                        .get(&MainEntity::from(*copy))
                        .is_some_and(|id| pipelines.get_render_pipeline(*id).is_some())
                })
            })
        })
        .map(|(camera, _)| *camera)
        .collect();
    *shared.lock().unwrap_or_else(PoisonError::into_inner) = ready;
}

/// The bakes in progress, and which layer slots they hold.
#[derive(Resource, Default)]
pub(crate) struct ActiveBakes {
    bakes: Vec<ActiveBake>,
    /// Keys that can't be baked on this device, which aren't tried again.
    failed: HashSet<ImpostorKey>,
}

impl ActiveBakes {
    /// The bakes that have drawn for long enough, for the render world to
    /// finish.
    pub(crate) fn to_finish(&self) -> impl Iterator<Item = ToFinish> + '_ {
        self.bakes.iter().filter_map(|bake| {
            Some(ToFinish {
                key: bake.key,
                config: finish::bake_config(bake.key.bake()),
                first: bake.first.each_ref().map(Handle::id),
                destination: [bake.impostor.albedo.id(), bake.impostor.normal.id()],
                material: bake
                    .material
                    .as_ref()
                    .map(|textures| textures.each_ref().map(Handle::id)),
                read_back: bake.read_back?,
            })
        })
    }

    /// The finishing configuration of every bake in progress.
    pub(crate) fn configs(&self) -> impl Iterator<Item = BakeConfig> + '_ {
        self.bakes
            .iter()
            .map(|bake| finish::bake_config(bake.key.bake()))
    }

    /// Takes the bake of `key` out, if it is in progress.
    fn remove(&mut self, key: ImpostorKey) -> Option<ActiveBake> {
        let index = self.bakes.iter().position(|bake| bake.key == key)?;
        Some(self.bakes.remove(index))
    }
}

/// Starts baking requests that are ready, up to the settings' limit at a
/// time, and answers requests whose impostor is already baked. A request
/// whose bake the GPU can't do is logged once and left unanswered.
#[expect(clippy::too_many_arguments, reason = "one Bevy system")]
pub(crate) fn start_bakes(
    mut commands: Commands,
    settings: Res<ImpostorSettings>,
    requests: Query<(Entity, &ImpostorRequest, Has<SharedRequest>), Without<BakedImpostor>>,
    impostors: Res<Impostors>,
    mut active: ResMut<ActiveBakes>,
    mut reads: ResMut<DiskReads>,
    meshes: Res<Assets<Mesh>>,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    formats: Option<Res<CompressedImageFormatSupport>>,
    device: Option<Res<RenderDevice>>,
) {
    let bc7 = cache::supports_bc7(formats.as_deref());
    for (entity, request, shared) in &requests {
        // Already baked or read from disk: answer at once. The plugin's own
        // requests have no one left to tell.
        if let Some(impostor) = impostors.get(request.key) {
            commands
                .entity(entity)
                .insert(BakedImpostor(impostor.clone()));
            commands.trigger(ImpostorReady {
                entity,
                key: request.key,
            });
            if shared {
                commands.entity(entity).despawn();
            }
            continue;
        }

        // Look on disk first: the shipped folder, then the cache folder.
        if reads.wait_for(request.key, &settings, bc7) {
            continue;
        }

        // Baking or being finished, for this request or another with the
        // same key, or known not to bake on this device.
        if active.failed.contains(&request.key)
            || active
                .bakes
                .iter()
                .any(|b| b.request == entity || b.key == request.key)
        {
            continue;
        }
        if request.key.bake().material && !request.parts.iter().all(BakePart::has_material) {
            error!(
                "procgena_impostor: cannot bake impostor {}: its key asks for a material \
                 texture, but a part has no material copy (see BakePart::with_material)",
                request.key
            );
            active.failed.insert(request.key);
            continue;
        }
        if let Some(device) = &device
            && let Err(error) = finish::bake_config(request.key.bake()).validate(&device.limits())
        {
            error!(
                "procgena_impostor: cannot bake impostor {}: {error}",
                request.key
            );
            active.failed.insert(request.key);
            continue;
        }
        let Some(slot) = (0..settings.concurrent_bakes)
            .find(|slot| active.bakes.iter().all(|b| b.slot != *slot))
        else {
            break;
        };

        // Wait for the meshes and the assets the request names.
        let loaded = request
            .wait_for
            .iter()
            .all(|id| match server.get_load_state(*id) {
                None | Some(LoadState::Loaded | LoadState::Failed(_)) => true,
                Some(_) => false,
            });
        let Some((center, radius)) = loaded
            .then(|| bounding_sphere(&request.parts, &meshes))
            .flatten()
        else {
            continue;
        };

        let bake = spawn_bake(
            &mut commands,
            entity,
            request,
            slot,
            center,
            radius,
            &mut images,
        );
        active.bakes.push(bake);
    }
}

/// Ends bakes that have drawn for long enough.
///
/// On a GPU, the render world is asked to finish each one; once it has,
/// the bake's copies and cameras are removed, the impostor is kept, and
/// [`start_bakes`] answers its requests. With a
/// [`cache_dir`](ImpostorSettings::cache_dir), its textures are then read
/// back and saved. Without a render world, nothing draws, so the impostor
/// is kept at once.
#[expect(clippy::too_many_arguments, reason = "one Bevy system")]
pub(crate) fn finish_bakes(
    mut commands: Commands,
    settings: Res<ImpostorSettings>,
    readiness: Res<BakeReadiness>,
    reports: Option<Res<FinishReports>>,
    mut active: ResMut<ActiveBakes>,
    mut impostors: ResMut<Impostors>,
    mut writes: ResMut<ImpostorWrites>,
    mut materials: ResMut<Assets<ImpostorMaterial>>,
    formats: Option<Res<CompressedImageFormatSupport>>,
) {
    // Count only frames drawn with every pipeline built.
    for bake in &mut active.bakes {
        if bake.read_back.is_none() && readiness.drawing(&bake.cameras) {
            bake.frames += 1;
        }
    }

    // Without a render world, keep settled bakes at once.
    let Some(reports) = reports else {
        let (done, waiting): (Vec<_>, Vec<_>) = active
            .bakes
            .drain(..)
            .partition(|bake| bake.frames >= settings.settle_frames);
        active.bakes = waiting;
        for bake in done {
            for entity in bake.entities {
                commands.entity(entity).despawn();
            }
            let material = bake.material.map(|[_, finished]| finished);
            impostors.keep(bake.key, bake.impostor, material, &mut materials);
        }
        return;
    };

    // Ask the render world to finish bakes that have drawn long enough.
    for bake in &mut active.bakes {
        if bake.read_back.is_none() && bake.frames >= settings.settle_frames {
            bake.read_back = Some(settings.cache_dir.is_some());
        }
    }

    // Act on what the render world reports. A bake's copies and cameras,
    // and so its drawn first level, stay until its finishing is submitted.
    for report in reports.take() {
        match report {
            FinishReport::Finished(key) => {
                let Some(bake) = active.remove(key) else {
                    continue;
                };
                for entity in bake.entities {
                    commands.entity(entity).despawn();
                }
                if bake.read_back == Some(true) {
                    writes.expect(key, &bake.impostor);
                }
                let material = bake.material.map(|[_, finished]| finished);
                impostors.keep(key, bake.impostor, material, &mut materials);
            }
            FinishReport::Failed(key, error) => {
                error!("procgena_impostor: cannot finish impostor {key}: {error}");
                if let Some(bake) = active.remove(key) {
                    for entity in bake.entities {
                        commands.entity(entity).despawn();
                    }
                }
                active.failed.insert(key);
            }
            FinishReport::Read(key, read) => {
                let bc7 = settings.save_as_bc7 && cache::supports_bc7(formats.as_deref());
                writes.save(settings.cache_dir.as_deref(), key, read, bc7);
            }
        }
    }
}

/// The centre and radius of a sphere around every vertex of `parts`, or
/// `None` while a mesh hasn't loaded.
fn bounding_sphere(parts: &[BakePart], meshes: &Assets<Mesh>) -> Option<(Vec3, f32)> {
    let mut points = Vec::new();
    for part in parts {
        let mesh = meshes.get(&part.mesh)?;
        if let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        {
            points.extend(positions.iter().map(|p| Vec3::from_array(*p)));
        }
    }
    let (min, max) = points
        .iter()
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(min, max), p| {
            (min.min(*p), max.max(*p))
        });
    if points.is_empty() {
        return Some((Vec3::ZERO, 1e-3));
    }
    let center = (min + max) / 2.0;
    let radius = points
        .iter()
        .map(|p| p.distance(center))
        .fold(1e-3f32, f32::max);
    Some((center, radius))
}

/// How far the bake cameras' depth range reaches past the bounding sphere on
/// each side, as a share of its radius. `bake_output.wesl` holds the same
/// value.
const DEPTH_MARGIN: f32 = 1.0 / 256.0;

/// First render layer of the bake slots; slot `n` draws on layers
/// `BAKE_LAYERS + 3n` (colour), `BAKE_LAYERS + 3n + 1` (normals) and
/// `BAKE_LAYERS + 3n + 2` (material).
const BAKE_LAYERS: usize = 24;

/// A texture a bake draws the first level of, each with its own camera.
#[derive(Clone, Copy, PartialEq)]
enum Drawn {
    Albedo,
    Normal,
    Material,
}

impl Drawn {
    /// The texture's format: colour is stored as sRGB, the others linearly.
    fn format(self) -> TextureFormat {
        match self {
            Self::Albedo => COLOUR_FORMAT,
            Self::Normal => DETAIL_FORMAT,
            Self::Material => MATERIAL_FORMAT,
        }
    }

    /// Inserts `part`'s bake material for this texture on `copy`.
    fn insert(self, part: &BakePart, copy: &mut EntityCommands) {
        match self {
            Self::Albedo => (part.insert_material)(copy, BakeOutput::Albedo),
            Self::Normal => (part.insert_material)(copy, BakeOutput::Normal),
            Self::Material => {
                if let Some(insert) = &part.insert_material_copy {
                    insert(copy);
                }
            }
        }
    }
}

/// Spawns one copy of every part per view and drawn texture, each turned
/// so a camera looking down -Z sees it from that view and moved into the
/// view's atlas cell, and one camera per texture drawing the first level of
/// its whole atlas: colour, normals and depth, and the material when the
/// key's bake settings ask for one. Returns the bake of `request`, made by
/// the entity `entity`, with the impostor whose textures the GPU finishes
/// into.
fn spawn_bake(
    commands: &mut Commands,
    entity: Entity,
    request: &ImpostorRequest,
    slot: usize,
    center: Vec3,
    radius: f32,
    images: &mut Assets<Image>,
) -> ActiveBake {
    let bake = request.key.bake();
    let frames = bake.frames;
    let cell = 2.0 * radius;
    let side = frames as f32 * cell;
    let views: Vec<Transform> = (0..frames * frames)
        .map(|index| {
            let cell_index = UVec2::new(index % frames, index / frames);
            let basis = view_basis(view_direction(cell_index, frames, bake.coverage));
            let cell_center = Vec3::new(
                (cell_index.x as f32 + 0.5) * cell - side / 2.0,
                side / 2.0 - (cell_index.y as f32 + 0.5) * cell,
                0.0,
            );
            Transform::from_translation(cell_center)
                * Transform::from_rotation(Quat::from_mat3(&basis).inverse())
                * Transform::from_translation(-center)
        })
        .collect();

    let atlas_size = bake.atlas_size();
    let mut drawn = vec![Drawn::Albedo, Drawn::Normal];
    if bake.material {
        drawn.push(Drawn::Material);
    }
    let mut entities = Vec::new();
    let mut cameras = Vec::new();
    let mut atlases = Vec::new();
    for (index, output) in drawn.into_iter().enumerate() {
        let layer = RenderLayers::layer(BAKE_LAYERS + 3 * slot + index);

        // Every view's copy of every part.
        let mut copies = Vec::new();
        for part in &request.parts {
            for transform in &views {
                let mut copy = commands.spawn((
                    Mesh3d(part.mesh.clone()),
                    *transform,
                    layer.clone(),
                    NotShadowCaster,
                    NotShadowReceiver,
                ));
                output.insert(part, &mut copy);
                copies.push(copy.id());
            }
        }
        entities.extend(&copies);

        // The first level of the atlas, and the camera drawing it.
        let image = images.add(Image::new_target_texture(
            atlas_size,
            atlas_size,
            output.format(),
            None,
        ));
        let camera = commands.spawn((
            Camera3d::default(),
            Camera {
                order: -1000 - (3 * slot + index) as isize,
                clear_color: ClearColorConfig::Custom(Color::NONE),
                ..default()
            },
            RenderTarget::Image(image.clone().into()),
            Projection::Orthographic(OrthographicProjection {
                scaling_mode: ScalingMode::Fixed {
                    width: side,
                    height: side,
                },
                // The bounding sphere's depth, with a little room so that
                // rounding never clips its nearest and farthest points. The
                // bake shader turns this range back into the sphere's.
                near: radius * (1.0 - DEPTH_MARGIN),
                far: radius * (3.0 + DEPTH_MARGIN),
                ..OrthographicProjection::default_3d()
            }),
            Transform::from_xyz(0.0, 0.0, 2.0 * radius).looking_to(Vec3::NEG_Z, Vec3::Y),
            Hdr,
            Tonemapping::None,
            DebandDither::Disabled,
            Msaa::Off,
            layer,
            ImpostorBakeCamera { copies },
        ));
        entities.push(camera.id());
        cameras.push(camera.id());
        atlases.push(image);
    }

    // The impostor's own textures, with every level.
    let config = finish::bake_config(bake);
    let [albedo, normal] = finish::destination_images(&config);
    let impostor = Impostor {
        albedo: images.add(albedo),
        normal: images.add(normal),
        frames,
        coverage: bake.coverage,
        center,
        radius,
    };
    let material = atlases
        .get(2)
        .cloned()
        .zip(finish::material_image(&config).map(|finished| images.add(finished)));
    ActiveBake {
        request: entity,
        key: request.key,
        slot,
        entities,
        cameras,
        first: [atlases[0].clone(), atlases[1].clone()],
        material: material.map(|(first, finished)| [first, finished]),
        frames: 0,
        read_back: None,
        impostor,
    }
}
