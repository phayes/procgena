//! Shows every dead wood recipe laid out on the ground, with kindling and
//! twig litter instanced behind them.
//!
//! ```bash
//! cargo run -p procgena_deadwood_bevy --example viewer
//! ```
//!
//! Move with the free camera: W, A, S and D to fly, E and Q for up and down,
//! and the mouse to look around while the right button is held (or after
//! pressing M). Move away to watch pieces switch to their lower mesh and
//! then to their impostor.
//!
//! Options:
//!
//! - `--recipe <name>`: show only one recipe, such as `hollow_log`, with
//!   the camera framed on it;
//! - `--ecotope <kindling|twig_litter|fallen_logs>`: show only that
//!   ecotope;
//! - `--closeup`: start close to what the camera looks at;
//! - `--distance <metres>`: start this far from what the camera looks at;
//! - `--orbit <degrees>`: start the camera turned around what it looks at;
//! - `--no-impostors`: draw each piece's lower mesh until it is culled
//!   instead of switching to its impostor;
//! - `--no-textures`: draw the wood in plain colours.
//! - `--screenshot <file.png>`: save an image once everything has been
//!   generated, then exit;
//! - `--headless`: with `--screenshot`, render a 1280 × 720 image without
//!   opening a window.
//!
//! The GPU paints the textures by default.

use std::sync::Arc;
use std::time::Duration;

use bevy::app::ScheduleRunnerPlugin;
use bevy::camera::RenderTarget;
use bevy::camera_controller::free_camera::{FreeCamera, FreeCameraPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use procgena_biome::{Ecotope, EcotopeRecipe};
use procgena_core::library::{Library, assets_dir};
use procgena_core_bevy::instanced::InstanceBatch;
use procgena_deadwood::{DeadwoodRecipe, PieceKind};
use procgena_deadwood_bevy::{
    DeadwoodGenerating, DeadwoodLayerParams, DeadwoodParams, DeadwoodPart, DeadwoodPlugin,
    LayerGround,
};

/// Frames to wait after generation finishes before a screenshot, so meshes,
/// textures and shaders are ready.
const SETTLE_FRAMES: u32 = 90;

/// Gap between pieces in the recipe layout, in metres.
const SPACING: f32 = 1.2;

/// The built-in recipes in the layout, in the order each row lays them out.
const RECIPES: [&str; 16] = [
    "fresh_cut_log",
    "windthrow_log",
    "mossy_log",
    "hollow_log",
    "rotten_log",
    "birch_log",
    "fallen_limb",
    "dead_branch",
    "stick",
    "twig",
    "felled_stump",
    "notched_stump",
    "snapped_stump",
    "rotten_stump",
    "sprouting_stump",
    "seedling_log",
];

/// A library of dead wood and the Ecotopes that place it, with the
/// built-in recipes of the assets folder.
///
/// # Panics
///
/// If the assets folder can't be read.
fn library() -> Library {
    let mut library = Library::new();
    procgena_biome::register(&mut library);
    library
        .load_assets(&assets_dir())
        .expect("readable assets folder");
    library
}

/// The Ecotope of `library`'s recipe `key`.
///
/// # Panics
///
/// If `library` has no Ecotope `key`.
fn ecotope(library: &Library, key: &str) -> Ecotope {
    library
        .resolve::<EcotopeRecipe>(key)
        .unwrap_or_else(|error| panic!("no Ecotope called {key:?}: {error}"))
        .ecotope
        .clone()
}

/// Seconds to wait for every piece before a screenshot gives up.
const SCREENSHOT_TIMEOUT: f32 = 180.0;

/// Where to save a screenshot, from `--screenshot <file.png>`.
#[derive(Resource)]
struct ScreenshotPath(Option<String>);

/// The image the camera draws into with `--headless`.
#[derive(Resource)]
struct Offscreen(Handle<Image>);

/// What to show and where the camera starts, from the command line.
#[derive(Resource)]
struct Scene {
    /// The one recipe to show, from `--recipe`, or `None` for all.
    recipe: Option<Arc<DeadwoodRecipe>>,
    /// Angle around the target in degrees, from `--orbit`.
    orbit: f32,
    /// The one ecotope to show, from `--ecotope`, and the width of its
    /// square of ground in metres, or `None`.
    ecotope: Option<(procgena_biome::Ecotope, f32)>,
    /// True to start close to the target, from `--closeup`.
    closeup: bool,
    /// Camera distance from the target, from `--distance`, replacing the
    /// layout's own.
    distance: Option<f32>,
    /// True to draw into an image instead of a window, from `--headless`.
    headless: bool,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1).cloned())
    };
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let library = library();
    let recipe = value("--recipe").map(|name| {
        library
            .resolve::<DeadwoodRecipe>(&name)
            .unwrap_or_else(|error| panic!("no recipe called {name:?}: {error}"))
    });

    let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets");
    let plugin_defaults = DeadwoodPlugin::default();
    let plugin = DeadwoodPlugin {
        impostor: plugin_defaults.impostor.filter(|_| !has("--no-impostors")),
        textures: !has("--no-textures"),
        ..plugin_defaults
    };
    // With `--headless`, run without a window on a fixed 60 Hz loop.
    let headless = has("--headless");
    assert!(
        !headless || has("--screenshot"),
        "--headless needs --screenshot <file.png>"
    );
    let defaults = DefaultPlugins.set(AssetPlugin {
        file_path: assets.to_owned(),
        ..default()
    });
    let mut app = App::new();
    if headless {
        app.add_plugins((
            defaults
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .disable::<WinitPlugin>(),
            ScheduleRunnerPlugin::run_loop(Duration::from_secs_f64(1.0 / 60.0)),
        ));
    } else {
        app.add_plugins((defaults, FreeCameraPlugin));
    }
    // Baked impostors are kept in the assets folder for the next run.
    app.add_plugins(procgena_impostor_bevy::ImpostorPlugin {
        settings: procgena_impostor_bevy::ImpostorSettings::default()
            .cached_in_assets(&procgena_core::library::assets_dir()),
    });
    app.add_plugins(plugin)
        .insert_resource(ClearColor(Color::srgb(0.62, 0.72, 0.8)))
        .insert_resource(ScreenshotPath(value("--screenshot")))
        .insert_resource(Scene {
            recipe,
            orbit: value("--orbit").and_then(|v| v.parse().ok()).unwrap_or(0.0),
            ecotope: value("--ecotope").map(|name| match name.as_str() {
                "kindling" => (ecotope(&library, "kindling"), 6.0),
                "twig_litter" => (ecotope(&library, "twig_litter"), 4.0),
                "fallen_logs" => (ecotope(&library, "fallen_logs"), 20.0),
                _ => panic!("no ecotope called {name:?}"),
            }),
            closeup: has("--closeup"),
            distance: value("--distance").map(|v| v.parse().expect("--distance needs a number")),
            headless,
        })
        .add_systems(Startup, setup)
        .add_systems(Update, screenshot)
        .run();
}

/// Entities that draw dead wood: a single piece's parts, or an Ecotope.
type Drawn = Or<(With<DeadwoodPart>, With<InstanceBatch>)>;

/// With `--screenshot`, saves one image once every piece has been built
/// and drawn for a moment, then exits. Exits with an error if nothing is
/// built within [`SCREENSHOT_TIMEOUT`].
#[expect(clippy::too_many_arguments, reason = "one Bevy system")]
fn screenshot(
    mut commands: Commands,
    path: Res<ScreenshotPath>,
    offscreen: Option<Res<Offscreen>>,
    time: Res<Time>,
    generating: Query<(), With<DeadwoodGenerating>>,
    parts: Query<(), Drawn>,
    mut settled: Local<u32>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = &path.0 else { return };
    if !generating.is_empty() || parts.is_empty() {
        *settled = 0;
        if time.elapsed_secs() > SCREENSHOT_TIMEOUT {
            error!("screenshot failed: nothing built after {SCREENSHOT_TIMEOUT} seconds");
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

/// Spawns the camera, light, ground, pieces and ecotopes.
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    scene: Res<Scene>,
) {
    // The pieces: one recipe at the origin, or every recipe in rows of
    // logs, branches and stumps.
    // Each layout gives the point to look at, the direction from it to the
    // camera, and the camera's distance.
    let (target, direction, distance) = if let Some((ecotope, size)) = &scene.ecotope {
        // One ecotope around the origin.
        commands.spawn(DeadwoodLayerParams {
            ecotope: ecotope.clone(),
            base_seed: procgena_core::DEFAULT_BASE_SEED,
            size: Vec2::splat(*size),
            ground: LayerGround::Flat,
        });
        let distance = if scene.closeup { 1.0 } else { *size };
        (Vec3::ZERO, Vec3::new(0.0, 0.45, 1.0), distance)
    } else if let Some(recipe) = &scene.recipe {
        commands.spawn(DeadwoodParams::recipe(recipe));
        let o = &recipe.deadwood;
        let (d, l) = (o.diameter, o.length);
        match (o.kind == PieceKind::Stump, scene.closeup) {
            // Stumps: from above, to see the top.
            (true, closeup) => (
                Vec3::Y * l * 0.8,
                Vec3::new(0.0, 1.0, 0.8),
                d.max(l) * if closeup { 1.6 } else { 3.0 },
            ),
            // Logs and branches lie along X; up close, look at the +X end.
            (false, true) => (
                Vec3::new(l * 0.5, d * 0.5, 0.0),
                Vec3::new(1.0, 0.6, 0.5),
                (d * 3.0).max(0.3),
            ),
            (false, false) => (Vec3::Y * d * 0.5, Vec3::new(0.0, 0.45, 1.0), l * 1.2),
        }
    } else {
        let library = library();
        // Logs and branches lie roughly along X, so they go in columns, one
        // behind the other; stumps go in a row in front.
        for (kind, start, step) in [
            (
                PieceKind::Log,
                Vec3::new(-2.5, 0.0, 0.0),
                Vec3::Z * -SPACING,
            ),
            (PieceKind::Branch, Vec3::new(2.5, 0.0, 0.0), Vec3::Z * -1.8),
            (
                PieceKind::Stump,
                Vec3::new(-1.8, 0.0, 2.0),
                Vec3::X * SPACING,
            ),
        ] {
            let recipes = RECIPES
                .into_iter()
                .map(|key| library.resolve::<DeadwoodRecipe>(key).unwrap())
                .filter(|p| p.deadwood.kind == kind);
            for (i, recipe) in recipes.enumerate() {
                commands.spawn((
                    DeadwoodParams::recipe(&recipe),
                    Transform::from_translation(start + step * i as f32),
                ));
            }
        }

        // Kindling and twig litter behind the pieces.
        commands.spawn((
            DeadwoodLayerParams {
                ecotope: ecotope(&library, "kindling"),
                base_seed: procgena_core::DEFAULT_BASE_SEED,
                size: Vec2::splat(6.0),
                ground: LayerGround::Flat,
            },
            Transform::from_xyz(-3.0, 0.0, -11.0),
        ));
        commands.spawn((
            DeadwoodLayerParams {
                ecotope: ecotope(&library, "twig_litter"),
                base_seed: procgena_core::DEFAULT_BASE_SEED,
                size: Vec2::splat(4.0),
                ground: LayerGround::Flat,
            },
            Transform::from_xyz(3.0, 0.0, -11.0),
        ));
        let distance = if scene.closeup { 5.0 } else { 12.0 };
        (
            Vec3::new(0.0, 0.2, -2.5),
            Vec3::new(0.0, 0.45, 1.0),
            distance,
        )
    };

    // Camera looking at the pieces, turned around them by `--orbit`.
    let offset = direction.normalize() * scene.distance.unwrap_or(distance);
    let eye = target + Quat::from_rotation_y(scene.orbit.to_radians()) * offset;
    let mut camera = commands.spawn((
        Camera3d::default(),
        FreeCamera::default(),
        Transform::from_translation(eye).looking_at(target, Vec3::Y),
    ));
    if scene.headless {
        let image = Image::new_target_texture(1280, 720, TextureFormat::Rgba8UnormSrgb, None);
        let handle = images.add(image);
        camera.insert(RenderTarget::Image(handle.clone().into()));
        commands.insert_resource(Offscreen(handle));
    }
    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            illuminance: 2500.0,
            ..default()
        },
        Transform::from_xyz(3.0, 5.0, 2.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(GlobalAmbientLight {
        brightness: 150.0,
        ..default()
    });

    // A forest-floor brown ground plane, just below the pieces.
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(60.0, 60.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.24, 0.2, 0.14),
            perceptual_roughness: 1.0,
            ..default()
        })),
        Transform::from_xyz(0.0, -0.002, -8.0),
    ));
}
