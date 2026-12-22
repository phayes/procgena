//! These GPU tests check that the shaders compile for each level of detail,
//! from the full mesh to the impostor used at a distance. They also compare the
//! average colours of a limb and its impostor with freshly painted, saved and
//! damaged texture files.
//!
//! The tests are ignored by default. The colour comparison needs a GPU that
//! supports BC7 texture compression. Run both tests with
//!
//! ```bash
//! cargo test -p procgena_deadwood_bevy --test gpu -- --include-ignored
//! ```

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bevy::app::{PluginsState, TerminalCtrlCHandlerPlugin};
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::gpu_readback::{Readback, ReadbackComplete};
use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
use bevy::render::render_resource::{
    CachedPipelineState, PipelineCache, TextureFormat, TextureUsages,
};
use bevy::tasks::{IoTaskPool, tick_global_task_pools_on_main_thread};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use procgena_biome::EcotopeRecipe;
use procgena_core::Quality;
use procgena_core::chain::{DistanceChain, Step, ViewScale};
use procgena_core_bevy::AssetLibrary;
use procgena_core_bevy::instanced::InstanceBatch;
use procgena_deadwood::{DeadwoodRecipe, Piece, TextureSize};
use procgena_deadwood_bevy::{
    DeadwoodGenerating, DeadwoodLayerParams, DeadwoodParams, DeadwoodPart, DeadwoodPartKind,
    DeadwoodPlugin, LayerGround,
};
use procgena_impostor_bevy::Impostors;

/// The longest the test waits for pieces and shaders before failing.
const LIMIT: Duration = Duration::from_secs(180);

/// Frames with no pipeline compiling that count as finished.
const SETTLED_FRAMES: u32 = 10;

/// The workspace's assets folder, which holds the authored cards once
/// `uv run --project tools textures download tree --only cards` has run.
const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets");

/// An app that renders into an image instead of a window.
fn headless_app() -> App {
    headless_app_with(App::new(), DeadwoodPlugin::default())
}

/// Configures `app` to render dead wood directly into an image without opening
/// a window.
fn headless_app_with(mut app: App, plugin: DeadwoodPlugin) -> App {
    app.add_plugins((
        DefaultPlugins
            .build()
            .disable::<PipelinedRenderingPlugin>()
            .disable::<TerminalCtrlCHandlerPlugin>()
            .disable::<WinitPlugin>()
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .set(AssetPlugin {
                file_path: ASSETS.to_owned(),
                ..default()
            }),
        plugin,
    ));

    // The renderer starts in the background; wait for it.
    while app.plugins_state() == PluginsState::Adding {
        tick_global_task_pools_on_main_thread();
    }
    app.finish();
    app.cleanup();
    app
}

/// Spawns a camera drawing into an image, a shadow-casting light, a stick
/// ecotope, and copies of a branch with strips at distances that fall in
/// each step of its drawing chain.
fn spawn_scene(app: &mut App) {
    let image = Image::new_target_texture(320, 240, TextureFormat::Rgba8UnormSrgb, None);
    let image = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.world_mut().spawn((
        Camera3d::default(),
        RenderTarget::Image(image.into()),
        Transform::from_xyz(0.0, 0.5, 1.5).looking_at(Vec3::new(0.0, 0.0, -5.0), Vec3::Y),
    ));
    app.world_mut().spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(1.0, 3.0, 1.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // A dead branch has bark, a sawn and a snapped end, and side twigs that
    // become strips; one copy per step of the drawing chain, midway between
    // its fades.
    let mut library = procgena_core::library::Library::new();
    procgena_biome::register(&mut library);
    library
        .load_assets(&procgena_core::library::assets_dir())
        .unwrap();
    let builtin = |key: &str| library.resolve::<DeadwoodRecipe>(key).unwrap();
    let options = builtin("dead_branch").deadwood.clone();
    let (_, radius) = Piece::new(options.clone())
        .expect("the recipe is valid")
        .mesh()
        .bounding_sphere();
    let factor = DistanceChain::factor(radius * 2.0, ViewScale::DEFAULT);
    for range in DistanceChain::DEFAULT.ranges(factor, Quality::High) {
        let z = -(range.fade_in.end + range.fade_out.start) * 0.5;
        app.world_mut().spawn((
            DeadwoodParams::new(options.clone()),
            Transform::from_xyz(0.0, 0.0, z + 1.5),
        ));
    }

    // A hollow log near the camera, and kindling around it.
    app.world_mut().spawn((
        DeadwoodParams::recipe(&builtin("hollow_log")),
        Transform::from_xyz(1.0, 0.0, -1.0),
    ));
    app.world_mut().spawn(DeadwoodLayerParams {
        ecotope: library
            .resolve::<EcotopeRecipe>("kindling")
            .unwrap()
            .ecotope
            .clone(),
        size: Vec2::splat(3.0),
        ground: LayerGround::Flat,
    });
}

/// Runs frames until every piece is built, an impostor is drawn, and no
/// pipeline has compiled for a while.
fn run_until_settled(app: &mut App) {
    let deadline = Instant::now() + LIMIT;
    let mut settled = 0;
    while settled < SETTLED_FRAMES {
        assert!(
            Instant::now() < deadline,
            "dead wood or shaders did not finish"
        );
        app.update();
        let world = app.world_mut();
        let building = world
            .query_filtered::<(), With<DeadwoodGenerating>>()
            .iter(world)
            .next()
            .is_some();
        let impostor_drawn = world
            .query::<&DeadwoodPart>()
            .iter(world)
            .any(|part| part.kind == DeadwoodPartKind::Impostor);
        let cache = app.sub_app(RenderApp).world().resource::<PipelineCache>();
        let compiling = cache.waiting_pipelines().next().is_some();
        settled = if building || !impostor_drawn || compiling {
            0
        } else {
            settled + 1
        };
    }
}

#[test]
#[ignore = "needs a GPU"]
fn every_step_compiles_its_shaders() {
    let mut app = headless_app();
    spawn_scene(&mut app);
    run_until_settled(&mut app);

    // Every step, including the strips, was spawned.
    let world = app.world_mut();
    let parts: Vec<DeadwoodPart> = world
        .query::<&DeadwoodPart>()
        .iter(world)
        .copied()
        .collect();
    for step in Step::ALL {
        assert!(
            parts.iter().any(|p| p.step == step),
            "no part at step {}",
            step.name()
        );
    }
    assert!(
        parts.iter().any(|p| p.kind == DeadwoodPartKind::Ribbon),
        "no strips"
    );

    // The ecotope draws through the shared instanced renderer.
    let ecotopes = world.query::<&InstanceBatch>().iter(world).count();
    assert_eq!(ecotopes, 1, "the ecotope has no instanced copies");

    // No pipeline failed: a shader error shows up here.
    let cache = app.sub_app(RenderApp).world().resource::<PipelineCache>();
    let errors: Vec<String> = cache
        .pipelines()
        .filter_map(|p| match &p.state {
            CachedPipelineState::Err(e) => Some(e.to_string()),
            _ => None,
        })
        .collect();
    assert!(
        errors.is_empty(),
        "pipelines failed:\n{}",
        errors.join("\n")
    );
}

/// Copies all files and subfolders from `from` into `to`.
fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// Creates a temporary copy of the built-in recipes so the test starts with no
/// saved textures or impostors.
fn assets_folder() -> PathBuf {
    let root = std::env::temp_dir().join(format!("procgena_deadwood_gpu_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let assets = Path::new(ASSETS);
    copy_folder(&assets.join("recipes"), &root.join("recipes"));
    std::fs::copy(assets.join("procgena.yml"), root.join("procgena.yml")).unwrap();
    root
}

/// Counts saved map files in `assets`. Each texture has three maps.
fn saved_textures(assets: &Path) -> usize {
    std::fs::read_dir(assets.join("derived/textures")).map_or(0, |files| {
        files
            .filter(|file| {
                let path = file.as_ref().unwrap().path();
                path.extension().is_some_and(|e| e == "ktx2")
            })
            .count()
    })
}

/// Reads a square image from the GPU and averages the sRGB colour of its fully
/// opaque pixels. `size` is the width in pixels.
fn average_colour(app: &mut App, image: Handle<Image>, size: u32) -> [f32; 3] {
    #[derive(Resource, Default)]
    struct Read(Option<Vec<u8>>);
    app.insert_resource(Read::default());
    app.world_mut().spawn(Readback::texture(image)).observe(
        |event: On<ReadbackComplete>, mut read: ResMut<Read>, mut commands: Commands| {
            read.0.get_or_insert_with(|| event.data.clone());
            commands.entity(event.entity).try_despawn();
        },
    );
    let deadline = Instant::now() + LIMIT;
    let data = loop {
        app.update();
        if let Some(data) = app.world_mut().resource_mut::<Read>().0.take() {
            break data;
        }
        assert!(Instant::now() < deadline, "the picture was never read back");
    };

    // Skip the padding the GPU adds to align rows to 256 bytes.
    let row = size as usize * 4;
    let opaque: Vec<&[u8]> = data
        .chunks(row.next_multiple_of(256))
        .flat_map(|padded| padded[..row].chunks(4))
        .filter(|texel| texel[3] == 255)
        .collect();
    assert!(opaque.len() > 200, "only {} texels drawn", opaque.len());
    [0, 1, 2]
        .map(|c| opaque.iter().map(|texel| f32::from(texel[c])).sum::<f32>() / opaque.len() as f32)
}

/// Simulates a slow disk by keeping the file loading threads busy for `time`.
fn hold_up_reads(time: Duration) {
    let pool = IoTaskPool::get();
    for _ in 0..pool.thread_num() {
        pool.spawn(async move { std::thread::sleep(time) }).detach();
    }
}

/// Renders a fallen limb in a fresh app using `assets` and delays file reads by
/// `delay`. Returns the average colours of the close-up view and the image
/// containing all views of its impostor, in that order.
fn limb_colours(assets: &Path, delay: Duration) -> [[f32; 3]; 2] {
    const SIZE: u32 = 256;
    let mut library = procgena_core::library::Library::new();
    procgena_biome::register(&mut library);
    library.load_assets(assets).unwrap();
    let limb = library.resolve::<DeadwoodRecipe>("fallen_limb").unwrap();
    let mut app = App::new();
    app.insert_resource(AssetLibrary::new(library));
    let mut app = headless_app_with(
        app,
        DeadwoodPlugin {
            texture_size: TextureSize::Size512,
            ..default()
        },
    );

    // Draw the full mesh under white ambient light against a transparent
    // background so only the limb contributes to the average.
    let mut image = Image::new_target_texture(SIZE, SIZE, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.insert_resource(GlobalAmbientLight {
        brightness: 1000.0,
        ..default()
    });
    app.world_mut().spawn((
        Camera3d::default(),
        Camera {
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
        RenderTarget::Image(target.clone().into()),
        Msaa::Off,
        Transform::from_xyz(0.0, 2.0, 2.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    for _ in 0..SETTLED_FRAMES {
        app.update();
    }
    app.world_mut().spawn(DeadwoodParams::recipe(&limb));
    hold_up_reads(delay);

    // Keep rendering through the simulated delay so the textures have time to
    // load before we measure the colours.
    let start = Instant::now();
    while start.elapsed() < delay * 2 {
        app.update();
    }
    run_until_settled(&mut app);
    let drawn = average_colour(&mut app, target, SIZE);
    let impostors = app.world().resource::<Impostors>();
    let key = impostors.keys().next().expect("the limb's impostor");
    let atlas = impostors.get(key).unwrap().albedo.clone();
    let baked = average_colour(&mut app, atlas, key.bake().atlas_size());

    // Wait for three map files per distinct texture before the next run.
    let textures: HashSet<&str> = limb.deadwood.texture_names().into_iter().collect();
    let deadline = Instant::now() + LIMIT;
    while saved_textures(assets) < 3 * textures.len() {
        assert!(Instant::now() < deadline, "the textures were never saved");
        app.update();
    }
    [drawn, baked]
}

#[test]
#[ignore = "needs a GPU that can sample BC7"]
fn a_piece_looks_the_same_with_its_textures_painted_or_read() {
    let assets = assets_folder();

    // Paint and save the textures on the first run. Delay reads on the second
    // run to catch any attempt to draw or bake the limb with blank textures.
    assert_eq!(saved_textures(&assets), 0);
    let painted = limb_colours(&assets, Duration::ZERO);
    let read = limb_colours(&assets, Duration::from_secs(3));

    // Damage the saved files to check that repainting restores the colours.
    for file in std::fs::read_dir(assets.join("derived/textures")).unwrap() {
        std::fs::write(file.unwrap().path(), "damaged").unwrap();
    }
    let damaged = limb_colours(&assets, Duration::from_secs(3));
    std::fs::remove_dir_all(&assets).unwrap();
    eprintln!("drawn and baked: {painted:.0?} painted, {read:.0?} read, {damaged:.0?} damaged");

    for (what, painted, read) in [
        ("limb", painted[0], read[0]),
        ("impostor", painted[1], read[1]),
        ("limb with damaged textures", painted[0], damaged[0]),
        ("impostor with damaged textures", painted[1], damaged[1]),
    ] {
        for (a, b) in painted.iter().zip(read) {
            assert!(
                (a - b).abs() < 2.0,
                "the {what}'s average colour is {painted:?} painted and {read:?} read"
            );
        }
    }
}
