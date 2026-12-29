//! Shows single fruits and vegetables on the ground: whole ones at the
//! back, and the same ones cut in front of them.
//!
//! ```bash
//! cargo run -p procgena_fruit_bevy --example viewer
//! ```
//!
//! Move with the free camera: W, A, S and D to fly, E and Q for up and down,
//! and the mouse to look around while the right button is held.
//!
//! Options:
//!
//! - `--recipe <name>`: show only one piece, such as `apple_fruit`, whole
//!   and cut;
//! - `--cut <half|across|wedge|slice>`: how to cut the pieces in front,
//!   instead of a cut that suits each;
//! - `--screenshot <file.png>`: save an image once everything has been
//!   built, then exit;
//! - `--headless`: with `--screenshot`, render a 1600 × 900 image without
//!   opening a window.

use std::time::Duration;

use bevy::app::ScheduleRunnerPlugin;
use bevy::camera::RenderTarget;
use bevy::camera_controller::free_camera::{FreeCamera, FreeCameraPlugin};
use bevy::light::CascadeShadowConfigBuilder;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use procgena_core_bevy::AssetLibrary;
use procgena_fruit::{CutKind, ProduceRecipe};
use procgena_fruit_bevy::{FruitPlugin, ProduceFinished, ProduceParams, ProducePart};

/// The pieces shown without `--recipe`, and how each is cut.
const PIECES: [(&str, CutKind); 8] = [
    ("apple_fruit", CutKind::Half),
    ("avocado_fruit", CutKind::Half),
    ("orange_fruit", CutKind::Across),
    ("tomato_fruit", CutKind::Across),
    ("kiwi_fruit", CutKind::Slice),
    ("lemon_fruit", CutKind::Wedge),
    ("pomegranate_fruit", CutKind::Half),
    ("strawberry_fruit", CutKind::Half),
];

/// Frames to wait after the pieces are built before a screenshot, so
/// textures and shaders are ready.
const SETTLE_FRAMES: u32 = 90;

/// Seconds to wait for the pieces before a screenshot gives up.
const SCREENSHOT_TIMEOUT: f32 = 180.0;

/// What to show, from the command line.
#[derive(Resource)]
struct Scene {
    pieces: Vec<(String, CutKind)>,
    /// Where to save a screenshot, from `--screenshot`.
    screenshot: Option<String>,
    headless: bool,
}

/// The image the camera draws into with `--headless`.
#[derive(Resource)]
struct Offscreen(Handle<Image>);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let value = |flag: &str| {
        let at = args.iter().position(|a| a == flag)?;
        args.get(at + 1).cloned()
    };
    let cut = value("--cut").map(|name| match name.as_str() {
        "half" => CutKind::Half,
        "across" => CutKind::Across,
        "wedge" => CutKind::Wedge,
        "slice" => CutKind::Slice,
        _ => panic!("no cut called {name:?}"),
    });
    let recipe = value("--recipe");
    let pieces = match recipe {
        Some(recipe) => vec![(recipe, cut.unwrap_or(CutKind::Half))],
        None => PIECES
            .map(|(key, usual)| (key.to_owned(), cut.unwrap_or(usual)))
            .to_vec(),
    };
    let scene = Scene {
        pieces,
        screenshot: value("--screenshot"),
        headless: has("--headless"),
    };
    assert!(
        !scene.headless || scene.screenshot.is_some(),
        "--headless needs --screenshot <file.png>"
    );

    // With `--headless`, run without a window on a fixed 60 Hz loop.
    let mut app = App::new();
    if scene.headless {
        app.add_plugins((
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .disable::<WinitPlugin>(),
            ScheduleRunnerPlugin::run_loop(Duration::from_secs_f64(1.0 / 60.0)),
        ));
    } else {
        app.add_plugins((DefaultPlugins, FreeCameraPlugin));
    }
    app.add_plugins(FruitPlugin)
        .insert_resource(ClearColor(Color::srgb(0.62, 0.72, 0.8)))
        .insert_resource(scene)
        .add_observer(|event: On<ProduceFinished>| {
            if let Err(error) = &event.result {
                error!("{error}");
            }
        })
        .add_systems(Startup, setup)
        .add_systems(Update, screenshot)
        .run();
}

/// How far back the camera must be to see `columns` columns, each `gap`
/// metres wide.
fn view_distance(gap: f32, columns: usize) -> f32 {
    gap * (columns as f32 * 0.5 + 2.5)
}

/// Spawns the pieces, the ground, the lights and the camera.
fn setup(
    mut commands: Commands,
    library: Res<AssetLibrary>,
    scene: Res<Scene>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    // A column for each piece, as wide as the tallest one needs.
    let recipes: Vec<_> = scene
        .pieces
        .iter()
        .map(|(key, cut)| {
            let recipe = library
                .resolve::<ProduceRecipe>(key)
                .unwrap_or_else(|error| panic!("no piece called {key:?}: {error}"));
            (recipe, *cut)
        })
        .collect();
    let tallest = recipes
        .iter()
        .map(|(recipe, _)| recipe.produce.height)
        .fold(0.0, f32::max);
    let gap = tallest * 1.25;
    let middle = (recipes.len() - 1) as f32 / 2.0;
    for (column, (recipe, cut)) in recipes.iter().enumerate() {
        let x = (column as f32 - middle) * gap;
        let whole = recipe.produce.clone();
        let mut opened = whole.clone();
        opened.cut.kind = *cut;
        for (options, z) in [(whole, -gap / 2.0), (opened, gap / 2.0)] {
            commands.spawn((ProduceParams::new(options), Transform::from_xyz(x, 0.0, z)));
        }
    }

    // A pale table under them, a sun, and a softer light from the side.
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(200.0 * gap, 200.0 * gap))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.55, 0.53, 0.5),
            perceptual_roughness: 0.95,
            ..default()
        })),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 7_000.0,
            shadow_maps_enabled: true,
            shadow_depth_bias: 0.002,
            ..default()
        },
        // Sharp shadows around objects a few centimetres across.
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            minimum_distance: 0.005,
            maximum_distance: view_distance(gap, recipes.len()) * 1.6,
            ..default()
        }
        .build(),
        Transform::from_xyz(-1.0, 1.6, 1.2).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 1_800.0,
            ..default()
        },
        Transform::from_xyz(1.5, 1.0, 1.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Back far enough to see every column.
    let distance = view_distance(gap, recipes.len());
    let mut camera = commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            near: 0.005,
            ..default()
        }),
        Transform::from_translation(Vec3::new(0.0, 0.7, 1.0).normalize() * distance)
            .looking_at(Vec3::Y * tallest * 0.3, Vec3::Y),
    ));
    if scene.headless {
        let image = Image::new_target_texture(1600, 900, TextureFormat::Rgba8UnormSrgb, None);
        let image = images.add(image);
        camera.insert(RenderTarget::Image(image.clone().into()));
        commands.insert_resource(Offscreen(image));
    } else {
        camera.insert(FreeCamera::default());
    }
}

/// With `--screenshot`, saves one image once every piece has been built and
/// drawn for a moment, then exits.
fn screenshot(
    mut commands: Commands,
    scene: Res<Scene>,
    offscreen: Option<Res<Offscreen>>,
    time: Res<Time<Real>>,
    parts: Query<(), With<ProducePart>>,
    mut settled: Local<u32>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = &scene.screenshot else {
        return;
    };
    // Two pieces for each recipe, with two levels each.
    if parts.iter().count() < scene.pieces.len() * 4 {
        if time.elapsed_secs() > SCREENSHOT_TIMEOUT {
            error!("screenshot failed: pieces missing after {SCREENSHOT_TIMEOUT} seconds");
            exit.write(AppExit::error());
        }
        return;
    }
    *settled += 1;
    if *settled != SETTLE_FRAMES {
        return;
    }

    // Save the image, then exit once it is written.
    let target = match offscreen {
        Some(offscreen) => Screenshot::image(offscreen.0.clone()),
        None => Screenshot::primary_window(),
    };
    commands
        .spawn(target)
        .observe(save_to_disk(path.clone()))
        .observe(
            |_: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
                exit.write(AppExit::Success);
            },
        );
}
