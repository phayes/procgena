//! Impostors for generated objects: an object drawn from many directions
//! into two atlases (colour, and normals with depth), and optionally a
//! material texture (roughness, reflectance, metallic and occlusion; see
//! [`BakeSettings::material`]), then drawn far away as one quad that blends
//! the three views nearest the camera, lit by the scene. Each texel is drawn
//! at the depth of the surface it shows, so impostors meet the ground and
//! cast shadows like the object would.
//!
//! Add [`ImpostorPlugin`], then spawn an [`ImpostorRequest`] naming the
//! object's meshes and bake materials. The impostor is baked in the
//! background; when it is ready the request's entity gets a
//! [`BakedImpostor`] and [`ImpostorReady`] is triggered on it. Draw it with
//! [`Impostor::bundle`] and [`Impostor::material`].
//!
//! Each impostor is named by an [`ImpostorKey`]: the
//! [`SpecimenId`](procgena_core::SpecimenId) of what is baked, plus its
//! [`BakeSettings`]. An asset that draws its specimens with an impostor as
//! the last step of their chain asks for them through
//! [`Impostors::request`], which bakes each key once and keeps it with a
//! shared material.
//!
//! Bake materials draw base colour, normals or the material (see
//! [`BakeOutput`]) instead of lit colour. [`bake_standard`] makes them from
//! a [`StandardMaterial`]; a generator with its own material extension
//! calls [`use_bake_shader`] from its `specialize` instead, keeping its
//! vertex shader. A generator whose own fragment shader draws its bake
//! copies writes the normal atlas with `baked_normal`, and the material
//! texture with `baked_material`, both from
//! `procgena_impostor_bevy::shaders::bake_output`, so every impostor stores them
//! the same way.
//!
//! An object that exists only in GPU buffers, which Bevy's cameras can't
//! draw, asks with [`Impostors::request_drawn`] instead, and draws the
//! first level of its atlases itself in the render world, through
//! [`FirstLevelsToDraw`]. Its impostor is then finished, kept and saved
//! like any other.
//!
//! Impostors are lit by every light Bevy lights a [`StandardMaterial`]
//! with, through the crate's own shader. A texel stands for every surface
//! it covers, and by default ([`Normals::Averaged`]) the normal atlas keeps
//! how far those surfaces' normals agree, so far-off foliage and rough
//! shapes are lit as the spread of surfaces they are rather than as one
//! smooth one. A bake with [`Normals::Unit`] in its [`BakeSettings`] is lit
//! exactly as Bevy would light that smooth surface.
//!
//! Each bake declares which viewer elevations it covers, as a
//! [`ViewCoverage`] in its [`BakeSettings`]: every direction by default.
//! Objects never seen from far below, such as trees on hillsides, declare a
//! lowest elevation instead, so the atlas spends its views only where
//! viewers can be.
//!
//! Impostors show a fixed set of views, so use them only far away. The
//! built-in [`ImpostorMaterial`] doesn't move with its object's animation,
//! such as wind; a material of your own can move the whole quad (see below).
//!
//! # Drawing impostors with your own transform
//!
//! A host asset that draws attached objects, such as fruit on a tree, can
//! draw their impostors with a [`MaterialExtension`](bevy::pbr::MaterialExtension)
//! of its own, which composes each copy's transform itself and can move the
//! whole quad, for example with the host's wind:
//!
//! - Bind the impostor exactly as [`ImpostorExtension`] does: an
//!   [`ImpostorUniform`] at binding 100, the albedo atlas at 101, its
//!   sampler at 102, the normal atlas at 103, the material texture at 110
//!   when the impostor has one (the `material` field of [`Impostor`]), and
//!   the depth texture at 111 when it has one (its `depth` field). Your own
//!   bindings follow.
//! - An impostor loaded from disk always has a depth texture, and its
//!   normal atlas holds no depth. Bind it at 111 and push `IMPOSTOR_DEPTH`
//!   to the fragment shader's definitions in your `specialize`, or the
//!   impostor is drawn at the wrong depth and casts wrong shadows. A fresh
//!   bake has none, and keeps its depth in the normal atlas.
//! - Use [`IMPOSTOR_SHADER`] as the fragment shader and
//!   [`IMPOSTOR_PREPASS_SHADER`] as the prepass fragment shader, and push
//!   the same definitions to both from your `specialize`. The fragment
//!   shader lights the impostor as baked with [`Normals::Unit`]; for one
//!   baked with [`Normals::Averaged`], push `AVERAGED_NORMALS`. For one
//!   with a material texture bound at 110, push `IMPOSTOR_MATERIAL`.
//! - In your vertex shader, import `impostor` from
//!   `procgena_impostor_bevy::shaders::common`, and return
//!   `impostor_vertex(impostor, corner, world_from_local, local_from_world,
//!   world_offset, record)` from `procgena_impostor_bevy::shaders::vertex` (in
//!   the prepass, `impostor_prepass_vertex` from
//!   `procgena_impostor_bevy::shaders::vertex_prepass`). `corner` is the
//!   [`ImpostorQuad`] vertex's position; `world_offset` moves the whole
//!   quad in world units; `record` is the mesh record whose flags the
//!   fragment uses. Set the visibility-range dither yourself.
//!
//! Add [`ImpostorPlugin`] so these shader libraries are loaded.
//!
//! Each bake briefly spawns its own 3D cameras, marked
//! [`ImpostorBakeCamera`]; leave them out of queries for your own camera.

mod bake;
mod batch;
mod cache;
mod drawn;
mod files;
mod finish;
mod frame;
mod key;
#[cfg(test)]
mod layout_tests;
mod material;

use std::path::PathBuf;

use bevy::asset::{embedded_asset, load_internal_asset, uuid_handle};
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::ScheduleSystem;
use bevy::pbr::MaterialPlugin;
use bevy::prelude::*;
use bevy::render::{ExtractSchedule, Render, RenderApp, RenderSystems};
use bevy::shader::{Shader, load_shader_library};

pub use cache::ImpostorWrites;

pub use bake::{
    BakePart, BakedImpostor, Impostor, ImpostorBakeCamera, ImpostorQuad, ImpostorReady,
    ImpostorRequest, Impostors,
};
pub use batch::{ImpostorBatch, ImpostorBatchFinished, ImpostorBatchProgress};
pub use drawn::{FirstLevelToDraw, FirstLevelsToDraw};
pub use files::{FileFingerprint, FileFingerprints};
pub use frame::{MAX_FRAME_SIZE, MIN_FRAME_SIZE, REFERENCE_SCREEN_HEIGHT, frame_size_for};
pub use key::{BakeSettings, ImpostorKey, LevelCoverage, shader_fingerprint};
pub use material::{
    BAKE_SHADER, BakeExtension, BakeKey, BakeOutput, BakeStandardMaterial, IMPOSTOR_PREPASS_SHADER,
    IMPOSTOR_SHADER, ImpostorExtension, ImpostorMaterial, ImpostorPipelineKey, ImpostorUniform,
    bake_standard, use_bake_shader,
};
pub use procgena_impostor::{Normals, ViewCoverage, view_basis, view_cell, view_direction};

/// How impostors are baked and stored. Each impostor's view count and size
/// come from its key's [`BakeSettings`].
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct ImpostorSettings {
    /// Most bakes in progress at once.
    pub concurrent_bakes: usize,
    /// Frames a bake keeps drawing once every part's pipeline is built and
    /// its textures are loaded, before its picture is kept. At least 1.
    pub settle_frames: u32,
    /// A folder baked impostors are saved to and read back from on later
    /// runs, created if missing. `None` keeps impostors in memory only.
    ///
    /// Each impostor is saved as KTX2 files, compressed in the background
    /// after its bake, as BC7 with its depth as BC4, or as exact pixels
    /// (see `save_as_bc7`). A file of either kind is read whenever the GPU
    /// can sample it; BC files are not used on a GPU without them, and
    /// those impostors are baked again.
    pub cache_dir: Option<PathBuf>,
    /// A read-only folder of impostors shipped with the game, looked in
    /// before `cache_dir`. Fill it by baking into a `cache_dir` ahead of
    /// time, waiting for [`ImpostorWrites::pending`] to reach 0, and
    /// shipping that folder's files.
    pub shipped_dir: Option<PathBuf>,
    /// Whether impostors are saved as BC7, with depth as BC4, where the GPU
    /// can sample them. An impostor loaded again from them takes a little
    /// over a quarter of the GPU memory it does as exact pixels, and draws within a
    /// few steps of colour of the fresh bake, but each takes several
    /// seconds to compress. `true` by default; `false` saves exact pixels,
    /// as on a GPU without BC7.
    pub save_as_bc7: bool,
    /// Most impostors compressed and saved at once, each on one of Bevy's
    /// compute threads at a time. 1 by default, which leaves the other
    /// threads to the game; raise it to the number of cores to bake many
    /// impostors ahead of time faster. Below 1 counts as 1.
    pub saves_at_once: usize,
    /// Frames an impostor asked for with [`Impostors::request_drawn`] waits
    /// for its caller to draw its first level and for its sphere to be read
    /// back, counted from when its textures are made. If it isn't ready by
    /// then, it fails, as [`Impostors::failure`] reports.
    pub caller_draw_frames: u32,
}

impl ImpostorSettings {
    /// These settings, saving impostors to and reading them from the
    /// impostors folder of the built-in assets folder `assets`:
    /// `<assets>/derived/impostors`. Pass
    /// [`assets_dir`](procgena_core::library::assets_dir) for the workspace's
    /// assets. The folder is shared with other programs and may be pruned
    /// by the asset build tools.
    #[must_use]
    pub fn cached_in_assets(mut self, assets: &std::path::Path) -> Self {
        self.cache_dir = Some(impostors_folder(assets));
        self
    }
}

/// The folder that baked impostors of the built-in assets folder `assets`
/// are saved in: `<assets>/derived/impostors`.
#[must_use]
pub fn impostors_folder(assets: &std::path::Path) -> PathBuf {
    procgena_core::derived::DerivedStore::builtin(assets)
        .root()
        .join(IMPOSTORS_FOLDER)
}

/// The name of the folder of a [`DerivedStore`] that holds baked
/// impostors.
///
/// [`DerivedStore`]: procgena_core::derived::DerivedStore
pub const IMPOSTORS_FOLDER: &str = "impostors";

impl Default for ImpostorSettings {
    fn default() -> Self {
        Self {
            concurrent_bakes: 2,
            settle_frames: 3,
            cache_dir: None,
            shipped_dir: None,
            save_as_bc7: true,
            saves_at_once: 1,
            caller_draw_frames: 600,
        }
    }
}

/// The shader libraries whose source is the engine-free baker's, each as
/// its handle, the path that gives its import path (`layout.wesl` is
/// imported as `procgena_impostor_bevy::shaders::layout`), and its source.
const BAKER_SHADERS: [(Handle<Shader>, &str, &str); 5] = [
    (
        uuid_handle!("1273ea72-a742-4043-b360-518e26c381fb"),
        "embedded://procgena_impostor_bevy/shaders/layout.wesl",
        procgena_impostor::shaders::LAYOUT,
    ),
    (
        uuid_handle!("9e1a8bf2-50b3-4f47-b755-74174ec0d54a"),
        "embedded://procgena_impostor_bevy/shaders/place.wesl",
        procgena_impostor::shaders::PLACE,
    ),
    (
        uuid_handle!("257f4056-49a2-42e3-abbf-b563a5fa553b"),
        "embedded://procgena_impostor_bevy/shaders/surface.wesl",
        procgena_impostor::shaders::SURFACE,
    ),
    (
        uuid_handle!("b3f0d6a2-7c41-4e9a-8d25-1a6e9f40c7b3"),
        "embedded://procgena_impostor_bevy/shaders/lighting.wesl",
        procgena_impostor::shaders::LIGHTING,
    ),
    (
        uuid_handle!("6d2c8e51-0f3a-4b7e-9c14-58a7e2d0b9f6"),
        "embedded://procgena_impostor_bevy/shaders/drawing.wesl",
        procgena_impostor::shaders::DRAWING,
    ),
];

/// Bakes [`ImpostorRequest`]s and draws [`ImpostorMaterial`]s. Add it after
/// Bevy's default plugins.
#[derive(Debug, Clone, Default)]
pub struct ImpostorPlugin {
    /// How impostors are baked.
    pub settings: ImpostorSettings,
}

impl Plugin for ImpostorPlugin {
    fn build(&self, app: &mut App) {
        // The layout, placement, surface, lighting and drawing maths have one WESL source,
        // the engine-free baker's; they keep this crate's import paths for
        // the shaders that use them.
        let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
        for (handle, path, source) in BAKER_SHADERS {
            shaders
                .insert(handle.id(), Shader::from_wesl(source, path))
                .expect("assets with a UUID always insert");
        }
        load_shader_library!(app, "shaders/camera.wesl");
        load_shader_library!(app, "shaders/vertex.wesl");
        load_shader_library!(app, "shaders/vertex_prepass.wesl");
        load_shader_library!(app, "shaders/common.wesl");
        load_shader_library!(app, "shaders/bake_output.wesl");
        load_shader_library!(app, "shaders/lit.wesl");
        embedded_asset!(app, "shaders/impostor.wesl");
        embedded_asset!(app, "shaders/impostor_prepass.wesl");
        load_internal_asset!(app, BAKE_SHADER, "shaders/bake.wesl", Shader::from_wesl);

        // The quad every impostor is drawn with: corners at ±1, placed by
        // the shaders.
        let quad = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Rectangle::new(2.0, 2.0));

        app.add_plugins((
            MaterialPlugin::<ImpostorMaterial>::default(),
            MaterialPlugin::<BakeStandardMaterial>::default(),
        ))
        .insert_resource(self.settings.clone())
        .insert_resource(ImpostorQuad(quad))
        .init_resource::<Impostors>()
        .init_resource::<FileFingerprints>()
        .init_resource::<bake::ActiveBakes>()
        .init_resource::<cache::DiskReads>()
        .init_resource::<ImpostorWrites>()
        .add_systems(Update, systems());

        // The render world reports when each bake's pipelines are built,
        // and finishes each bake once it has drawn for long enough.
        let readiness = bake::BakeReadiness::for_app(app);
        app.insert_resource(readiness.clone());
        let reports = finish::FinishReports::default();
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .insert_resource(readiness)
                .insert_resource(reports.clone())
                .init_resource::<bake::ExtractedBakeCameras>()
                .init_resource::<finish::GpuFinishes>()
                .init_resource::<FirstLevelsToDraw>()
                .add_systems(
                    ExtractSchedule,
                    (bake::extract_bake_cameras, finish::extract_finishes),
                )
                .add_systems(
                    Render,
                    (bake::check_bake_pipelines, finish::finish_on_gpu)
                        .in_set(RenderSystems::Cleanup),
                );
            app.insert_resource(reports);
        }
    }
}

/// The plugin's systems, in order.
fn systems() -> impl IntoScheduleConfigs<ScheduleSystem, ()> {
    (
        batch::start_batches,
        cache::finish_reads,
        bake::finish_bakes,
        bake::start_bakes,
        batch::track_batches,
        cache::finish_writes,
    )
        .chain()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every [`ImpostorReady`] and [`ImpostorBatchFinished`], in order.
    #[derive(Resource, Default)]
    struct Seen {
        ready: Vec<(Entity, ImpostorKey)>,
        finished: Vec<Entity>,
    }

    /// The plugin's bake and batch systems without rendering: bakes spawn
    /// their copies and cameras as plain entities.
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .init_asset::<BakeStandardMaterial>()
            .init_asset::<ImpostorMaterial>()
            .insert_resource(ImpostorSettings {
                settle_frames: 3,
                ..default()
            })
            .init_resource::<Impostors>()
            .init_resource::<bake::ActiveBakes>()
            .init_resource::<bake::BakeReadiness>()
            .init_resource::<cache::DiskReads>()
            .init_resource::<ImpostorWrites>()
            .init_resource::<Seen>()
            .add_systems(Update, systems())
            .add_observer(|event: On<ImpostorReady>, mut seen: ResMut<Seen>| {
                seen.ready.push((event.entity, event.key));
            })
            .add_observer(|event: On<ImpostorBatchFinished>, mut seen: ResMut<Seen>| {
                seen.finished.push(event.entity);
            });
        app
    }

    /// A request for a unit cube's impostor under test key `id`.
    fn request(app: &mut App, id: u32) -> ImpostorRequest {
        cube_request(app, ImpostorKey::test(id))
    }

    /// A request for a unit cube's impostor under `key`.
    fn cube_request(app: &mut App, key: ImpostorKey) -> ImpostorRequest {
        let world = app.world_mut();
        let mesh = world.resource_mut::<Assets<Mesh>>().add(Cuboid::default());
        let mut materials = world.resource_mut::<Assets<BakeStandardMaterial>>();
        let base = StandardMaterial::default();
        let part = BakePart::new(mesh, |output| materials.add(bake_standard(&base, output)));
        ImpostorRequest {
            key,
            parts: vec![part],
            wait_for: Vec::new(),
        }
    }

    fn cameras(app: &mut App) -> usize {
        app.world_mut()
            .query_filtered::<(), With<Camera3d>>()
            .iter(app.world())
            .count()
    }

    #[test]
    fn a_request_is_baked_once_and_kept_for_later_requests() {
        let mut app = app();
        let first = request(&mut app, 1);
        let key = first.key;
        let entity = app.world_mut().spawn(first).id();

        // The bake draws for its settle frames, then cleans up.
        app.update();
        assert_eq!(cameras(&mut app), 2, "one camera per atlas");
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(cameras(&mut app), 0);
        let baked = app.world().get::<BakedImpostor>(entity).unwrap().0.clone();
        assert_eq!(baked.frames, 8);
        // A unit cube's corners are √3/2 from its centre.
        assert!((baked.radius - 3f32.sqrt() / 2.0).abs() < 1e-4);
        assert_eq!(app.world().resource::<Seen>().ready, vec![(entity, key)]);

        // The same key later is answered in the next frame, without a bake.
        let again = request(&mut app, 1);
        let second = app.world_mut().spawn(again).id();
        app.update();
        assert_eq!(cameras(&mut app), 0);
        assert_eq!(app.world().get::<BakedImpostor>(second).unwrap().0, baked);
    }

    #[test]
    fn a_bake_waits_for_the_textures_it_names_even_if_one_fails() {
        for fails in [false, true] {
            // Keep the texture loading until the test signals success or
            // failure.
            let mut app = app();
            let (tell, told) = std::sync::mpsc::channel::<()>();
            let server = app.world().resource::<AssetServer>().clone();
            let texture: Handle<Image> = server.add_async(async move {
                told.recv().unwrap();
                if fails {
                    Err(std::io::Error::other("unreadable"))
                } else {
                    Ok(Image::default())
                }
            });

            let mut request = request(&mut app, 1);
            request.wait_for = vec![texture.id().untyped()];
            let entity = app.world_mut().spawn(request).id();
            for _ in 0..10 {
                app.update();
                assert_eq!(cameras(&mut app), 0, "baked before its texture loaded");
            }

            tell.send(()).unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while app.world().get::<BakedImpostor>(entity).is_none() {
                assert!(std::time::Instant::now() < deadline, "never baked");
                app.update();
            }
        }
    }

    /// Asks for `key` through [`Impostors::request`], as an asset does each
    /// frame, and returns whether it is ready and how often `make` ran.
    fn ask(app: &mut App, key: ImpostorKey, made: &mut usize) -> bool {
        let request = cube_request(app, key);
        let world = app.world_mut();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let ready = world.resource_scope(|world, mut impostors: Mut<Impostors>| {
            let mut commands = Commands::new(&mut queue, world);
            impostors
                .request(&mut commands, key, || {
                    *made += 1;
                    request
                })
                .is_some()
        });
        queue.apply(world);
        ready
    }

    #[test]
    fn assets_asking_for_one_key_share_one_bake_and_material() {
        let mut app = app();
        // A tree and a rock: two kinds of specimen, two bake sizes.
        let pool = |kind| {
            procgena_core::PoolId::new(
                procgena_core::GeneratorKind::from_key(kind),
                procgena_core::OptionsHash(5),
            )
        };
        let tree =
            ImpostorKey::specimen(pool("tree.generator.kind"), 1, BakeSettings::default(), &[]);
        let rock = ImpostorKey::specimen(
            pool("stone.generator.kind"),
            1,
            BakeSettings::new(4, 64),
            &[],
        );

        // Every asset asks every frame; each key is requested once.
        let (mut tree_made, mut rock_made) = (0, 0);
        let mut frames = 0;
        while !(ask(&mut app, tree, &mut tree_made) && ask(&mut app, rock, &mut rock_made)) {
            app.update();
            frames += 1;
            assert!(frames < 20, "the impostors never arrived");
        }
        assert_eq!((tree_made, rock_made), (1, 1));

        // Each is baked with its own settings, and has one shared material.
        let impostors = app.world().resource::<Impostors>();
        assert_eq!(impostors.get(tree).unwrap().frames, 8);
        assert_eq!(impostors.get(rock).unwrap().frames, 4);
        assert_ne!(impostors.material(tree), impostors.material(rock));
        let ready: Vec<_> = app.world().resource::<Seen>().ready.clone();
        assert_eq!(ready.len(), 2);

        // The plugin's own request entities are gone once answered.
        app.update();
        let left = app
            .world_mut()
            .query_filtered::<(), With<ImpostorRequest>>()
            .iter(app.world())
            .count();
        assert_eq!(left, 0);
    }

    #[test]
    fn a_material_is_baked_only_when_the_key_asks_for_one() {
        let mut app = app();
        let pool = procgena_core::PoolId::new(
            procgena_core::GeneratorKind::from_key("impostor.test.material"),
            procgena_core::OptionsHash(0),
        );
        let key = |seed: u32| {
            ImpostorKey::specimen(pool, seed, BakeSettings::default().with_material(), &[])
        };

        // A third camera draws the material, and the impostor and its
        // material bind the finished material texture at half the atlas
        // size.
        let asked = cube_request(&mut app, key(1));
        let asked_key = asked.key;
        let entity = app.world_mut().spawn(asked).id();
        app.update();
        assert_eq!(cameras(&mut app), 3, "one camera per texture");
        for _ in 0..3 {
            app.update();
        }
        assert!(app.world().get::<BakedImpostor>(entity).is_some());
        let impostors = app.world().resource::<Impostors>();
        let handle = impostors.material(asked_key).unwrap();
        let drawn = app
            .world()
            .resource::<Assets<ImpostorMaterial>>()
            .get(handle);
        let texture = drawn.unwrap().extension.material.clone().unwrap();
        assert!(ImpostorPipelineKey::from(&drawn.unwrap().extension).material);
        let image = app
            .world()
            .resource::<Assets<Image>>()
            .get(&texture)
            .unwrap();
        let atlas = BakeSettings::default().atlas_size();
        assert_eq!(image.width(), atlas / 2);
        assert_eq!(
            image.texture_descriptor.format,
            procgena_impostor::MATERIAL_FORMAT
        );

        // Impostors without a material bind none.
        let plain = request(&mut app, 30);
        let plain_key = plain.key;
        app.world_mut().spawn(plain);
        for _ in 0..5 {
            app.update();
        }
        let impostors = app.world().resource::<Impostors>();
        let handle = impostors.material(plain_key).unwrap();
        let drawn = app
            .world()
            .resource::<Assets<ImpostorMaterial>>()
            .get(handle);
        assert!(drawn.unwrap().extension.material.is_none());
    }

    #[test]
    fn stored_impostors_are_used_instead_of_baking_shipped_first() {
        let shipped = std::env::temp_dir().join(format!("pi_shipped_{}", std::process::id()));
        let cached = std::env::temp_dir().join(format!("pi_cached_{}", std::process::id()));
        let mut app = app();
        let in_both = request(&mut app, 10);
        let in_cache = request(&mut app, 11);
        let stored = |radius: f32| procgena_impostor::saved::StoredImpostor {
            frames: 2,
            size: 4,
            center: Vec3::ZERO,
            radius,
            levels: procgena_impostor::saved::MipChains {
                albedo: vec![vec![255; 64]],
                normal: vec![vec![128; 64]],
                depth: Vec::new(),
                material: Vec::new(),
            }
            .split_depth(),
        };
        // As exact RGBA: this app has no GPU, so no BC7.
        cache::write(&shipped, in_both.key, &stored(1.0), false).unwrap();
        cache::write(&cached, in_both.key, &stored(2.0), false).unwrap();
        cache::write(&cached, in_cache.key, &stored(3.0), false).unwrap();
        {
            let mut settings = app.world_mut().resource_mut::<ImpostorSettings>();
            settings.shipped_dir = Some(shipped.clone());
            settings.cache_dir = Some(cached.clone());
        }
        let both = app.world_mut().spawn(in_both).id();
        let cache_only = app.world_mut().spawn(in_cache).id();

        // Read in the background, without any bake.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.world().get::<BakedImpostor>(cache_only).is_none() {
            assert!(
                std::time::Instant::now() < deadline,
                "the stored impostors never arrived"
            );
            app.update();
            assert_eq!(cameras(&mut app), 0, "a stored impostor was baked");
        }
        app.update();
        let radius = |app: &App, e| app.world().get::<BakedImpostor>(e).unwrap().0.radius;
        assert_eq!(radius(&app, both), 1.0, "the shipped folder comes first");
        assert_eq!(radius(&app, cache_only), 3.0);

        // A key in neither folder is baked.
        let missing = request(&mut app, 12);
        app.world_mut().spawn(missing);
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(cameras(&mut app), 2);
        let _ = std::fs::remove_dir_all(shipped);
        let _ = std::fs::remove_dir_all(cached);
    }

    #[test]
    fn a_batch_reports_progress_and_finishes_once() {
        let mut app = app();
        // Three impostors, more than the two bakes allowed at once.
        let requests = (1..=3).map(|id| request(&mut app, id)).collect();
        let batch = app.world_mut().spawn(ImpostorBatch::new(requests)).id();
        app.update();
        let progress = |app: &App| *app.world().get::<ImpostorBatchProgress>(batch).unwrap();
        assert_eq!(progress(&app), ImpostorBatchProgress { done: 0, total: 3 });
        assert!(cameras(&mut app) <= 4, "at most two bakes at once");

        for _ in 0..20 {
            app.update();
        }
        assert_eq!(progress(&app), ImpostorBatchProgress { done: 3, total: 3 });
        assert_eq!(progress(&app).fraction(), 1.0);
        assert_eq!(app.world().resource::<Seen>().finished, vec![batch]);
        assert_eq!(app.world().resource::<Seen>().ready.len(), 3);

        // An empty batch finishes at once.
        let empty = app.world_mut().spawn(ImpostorBatch::new(Vec::new())).id();
        app.update();
        app.update();
        assert_eq!(app.world().resource::<Seen>().finished, vec![batch, empty]);
    }

    #[test]
    fn a_caller_drawn_request_fails_without_a_render_world() {
        let mut app = app();
        let key = ImpostorKey::test(9);
        let mut impostors = app.world_mut().resource_mut::<Impostors>();
        assert!(impostors.request_drawn(key, 1.0).is_none());
        app.update();
        let impostors = app.world().resource::<Impostors>();
        assert!(impostors.get(key).is_none());
        let failure = impostors.failure(key).expect("the request fails");
        assert!(failure.contains("render world"), "{failure}");
    }
}
