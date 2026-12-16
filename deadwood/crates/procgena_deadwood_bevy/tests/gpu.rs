//! Renders dead wood at every step of the drawing chain (game level, lower
//! mesh and impostor) on a real GPU and checks that every shader pipeline
//! compiles.
//!
//! Needs a GPU, so it is ignored by default. Run it with:
//!
//! ```bash
//! cargo test -p procgena_deadwood_bevy --test gpu -- --include-ignored
//! ```
//!
//! Bark and end-grain textures are used when `deadwood/assets/textures`
//! holds them (`uv run --project tools textures download deadwood`).

use std::time::{Duration, Instant};

use bevy::app::{PluginsState, TerminalCtrlCHandlerPlugin};
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
use bevy::render::render_resource::{CachedPipelineState, PipelineCache, TextureFormat};
use bevy::tasks::tick_global_task_pools_on_main_thread;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use procgena_biome::EcotopePreset;
use procgena_core::Quality;
use procgena_core::chain::{DistanceChain, Step, ViewScale};
use procgena_core_bevy::instanced::InstanceBatch;
use procgena_deadwood::{DeadwoodPreset, Piece};
use procgena_deadwood_bevy::{
    DeadwoodGenerating, DeadwoodLayerParams, DeadwoodParams, DeadwoodPart, DeadwoodPartKind,
    DeadwoodPlugin, LayerGround,
};

/// The longest the test waits for pieces and shaders before failing.
const LIMIT: Duration = Duration::from_secs(180);

/// Frames with no pipeline compiling that count as finished.
const SETTLED_FRAMES: u32 = 10;

/// The repository's dead wood assets, which hold the textures.
const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../deadwood/assets");

/// An app that renders into an image instead of a window.
fn headless_app() -> App {
    let textured = [
        "textures/bark/bark_brown_02-1k-color-bc7.ktx2",
        "textures/end/TreeEnd003-1k-color-bc7.ktx2",
        "textures/end/TreeEnd005-1k-color-bc7.ktx2",
    ]
    .iter()
    .all(|file| std::path::Path::new(ASSETS).join(file).exists());
    let mut app = App::new();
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
        DeadwoodPlugin {
            texture_root: textured.then(|| "textures".to_owned()),
            ..DeadwoodPlugin::default()
        },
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
    let options = DeadwoodPreset::dead_branch().deadwood.clone();
    let (_, radius) = Piece::new(options.clone())
        .expect("the preset is valid")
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
        DeadwoodParams::preset(DeadwoodPreset::hollow_log()),
        Transform::from_xyz(1.0, 0.0, -1.0),
    ));
    app.world_mut().spawn(DeadwoodLayerParams {
        ecotope: EcotopePreset::kindling().ecotope.clone(),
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
