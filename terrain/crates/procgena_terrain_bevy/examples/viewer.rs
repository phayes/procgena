//! Streams a world of terrain around a free camera.
//!
//! ```bash
//! cargo run -p procgena_terrain_bevy --example viewer
//! ```
//!
//! Move with the free camera: W, A, S and D to fly, E and Q for up and down,
//! and the mouse to look around while the right button is held (or after
//! pressing M). L tints chunks by level, B draws chunk borders, T draws
//! every chunk's triangle edges (the wireframe).
//!
//! Options:
//!
//! - `--recipe <key>`: the terrain every region gets (`plains`,
//!   `rolling_hills` or `mountains`); by default plains where the world
//!   stands low, hills higher up and mountains highest;
//! - `--seed <n>`: the world seed (default 1);
//! - `--eye x y z` and `--target x y z`: where the camera starts and what it
//!   looks at, with each `y` in metres above the ground there, or above
//!   the World's underlying elevation past the view distance. The camera
//!   stays put until every chunk around it is drawn;
//! - `--view <metres>`: the view distance (default 4000);
//! - `--cell-pixels <n>`: the largest a terrain cell is drawn, in pixels of
//!   a 720-pixel-high screen (default about 7); smaller is finer and
//!   draws more triangles;
//! - `--levels`, `--borders`, `--wireframe`: start with chunk levels
//!   tinted, chunk borders drawn, or the wireframe drawn;
//! - `--screenshot <file.png>`: save an image once every chunk is drawn,
//!   then exit;
//! - `--measure <frames>`: once every chunk is drawn, time this many frames
//!   and print, per chunk level, the chunks and triangles drawn and how
//!   wide one cell of the nearest and farthest chunk is on screen; then
//!   exit (after the screenshot, with `--screenshot`). A frame's time runs
//!   from when the CPU has finished rendering the frame before it to when
//!   it has finished rendering this one, including any wait for the GPU to
//!   finish earlier frames. Frames are not capped with `--headless`; in a
//!   window they are capped by vsync;
//! - `--fly <m/s>` (with `--measure`; also `--fly-seconds <s>`, default
//!   10): after measuring, fly straight ahead at the camera's height and
//!   print how long coarse ground stayed under and near the camera; then
//!   exit (with `--screenshot`, after an image taken at the end of the
//!   flight, still moving);
//! - `--tin-level <name>`: how closely the chunks' canonical meshes follow
//!   the ground (`dense`, `general`, `low_poly` or `very_low_poly`;
//!   default `general`), and `--tin-error <m>` how far open land may stray
//!   from it at level 0;
//! - `--headless`: with `--screenshot` or `--measure`, render a
//!   1280 × 720 image without opening a window;
//! - `--timeout <s>`: with `--headless` or `--screenshot`, exit with an
//!   error if the ground goes this many seconds without being fully drawn
//!   (default 900). A `--fly` flight doesn't count. With `--headless`, a
//!   GPU that stops responding at any time also ends the run with an error,
//!   10 seconds after this limit.

mod headless;

use std::sync::Arc;
use std::time::Duration;

use bevy::camera::RenderTarget;
use bevy::camera::primitives::Aabb;
use bevy::camera_controller::free_camera::{FreeCamera, FreeCameraPlugin};
use bevy::pbr::wireframe::{WireframeConfig, WireframePlugin};
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::render_resource::{TextureFormat, WgpuFeatures};
use bevy::render::settings::WgpuSettings;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use glam::DVec2;
use headless::{HeadlessPlugin, TimeLimit};
use procgena_terrain::tin::{GroundSurface, TinTolerance};
use procgena_terrain::{
    ChunkDetail, ChunkKey, ChunkLevels, Elevation, RegionId, TerrainRecipe, WorldTerrain,
    WorldTerrainOptions,
};
use procgena_terrain_bevy::{
    CanonicalGround, TerrainChunk, TerrainDebug, TerrainPlugin, TerrainProgress, TerrainStream,
    TerrainViewer,
};

/// Frames to wait after every chunk is drawn before a screenshot, so
/// shaders are ready.
const SETTLE_FRAMES: u32 = 30;

/// Where to save a screenshot, from `--screenshot <file.png>`.
#[derive(Resource)]
struct ScreenshotPath(Option<String>);

/// Timing and detail figures, from `--measure <frames>`.
#[derive(Resource)]
struct Measure {
    /// Frames to time.
    frames: usize,
    /// Each timed frame's length in seconds.
    times: Vec<f32>,
    /// Settled frames counted before timing starts.
    settled: u32,
    /// Whether the report is printed.
    done: bool,
}

/// A flight after `--measure`, from `--fly <m/s>`: the camera moves
/// straight ahead at a fixed height, and the report says how long coarse
/// ground stays near it.
#[derive(Resource)]
struct Fly {
    /// Metres a second.
    speed: f32,
    /// How long to fly, in seconds.
    seconds: f32,
    /// The chunk levels, to tell which drawn chunks are coarser than their
    /// distance wants.
    levels: ChunkLevels,
    /// Seconds flown so far.
    flown: f32,
    /// Seconds with coarse ground (or none) under the camera, in all and
    /// the longest stretch, and the current stretch.
    coarse_underfoot: f32,
    longest_coarse: f32,
    coarse_now: f32,
    /// Seconds since the drawn chunks last changed, and the longest such
    /// gap.
    since_change: f32,
    longest_unchanged: f32,
    /// Per frame: drawn chunks coarser than their distance wants.
    too_coarse: Vec<usize>,
}

/// The image the camera draws into with `--headless`.
#[derive(Resource)]
struct Offscreen(Handle<Image>);

/// The world to draw.
#[derive(Resource)]
struct Scene {
    world: Arc<WorldTerrain>,
    headless: bool,
}

/// Where the camera starts and what it looks at, with each `y` above the
/// ground there. Removed once the camera stands on the finished ground.
#[derive(Resource)]
struct Start {
    eye: Vec3,
    target: Vec3,
}

fn main() -> AppExit {
    let args: Vec<String> = std::env::args().collect();
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1).cloned())
    };
    let vector = |flag: &str| -> Option<Vec3> {
        let i = args.iter().position(|a| a == flag)?;
        let n: Vec<f32> = args[i + 1..i + 4]
            .iter()
            .map(|v| v.parse().expect("three numbers"))
            .collect();
        Some(Vec3::new(n[0], n[1], n[2]))
    };
    let has = |flag: &str| args.iter().any(|a| a == flag);

    // The world: one recipe everywhere, or a mix by elevation.
    let library = library();
    let builtin = |key: &str| {
        library
            .resolve::<TerrainRecipe>(key)
            .unwrap_or_else(|error| panic!("no terrain recipe called {key:?}: {error}"))
            .terrain
            .clone()
    };
    let recipe = value("--recipe").map(|key| builtin(&key));
    let [plains, hills, mountains] = ["plains", "rolling_hills", "mountains"].map(builtin);
    let widest = recipe
        .iter()
        .chain([&plains, &hills, &mountains])
        .map(|t| f64::from(t.edges.blend))
        .fold(0.0, f64::max);
    let source = move |_: RegionId, site: DVec2, elevation: &Elevation| {
        if let Some(options) = &recipe {
            return options.clone();
        }
        match elevation.height(site) {
            h if h < 0.0 => plains.clone(),
            h if h < 150.0 => hills.clone(),
            _ => mountains.clone(),
        }
    };
    let options = WorldTerrainOptions {
        seed: value("--seed").map_or(1, |s| s.parse().expect("--seed needs a number")),
        tin: tin_tolerance(value("--tin-level"), value("--tin-error")),
        max_blend: widest,
        ..WorldTerrainOptions::default()
    };
    let world = WorldTerrain::new(options, Arc::new(source)).expect("a valid world");
    let start = Start {
        eye: vector("--eye").unwrap_or(Vec3::new(0.0, 120.0, 0.0)),
        target: vector("--target").unwrap_or(Vec3::new(900.0, 0.0, -300.0)),
    };

    let view: f32 = value("--view").map_or(4000.0, |v| v.parse().expect("--view needs a number"));
    // The chunk levels: the usual detail, or cells of `--cell-pixels` on a
    // 720-pixel-high screen.
    let detail = value("--cell-pixels").map_or(ChunkDetail::DEFAULT, |v| ChunkDetail {
        cell_on_screen: v.parse::<f32>().expect("--cell-pixels needs a number") / 720.0,
        ..ChunkDetail::DEFAULT
    });
    let levels = detail.levels(view);
    let plugin = TerrainPlugin::detailed(detail, view).expect("--view needs a positive distance");
    let flight = value("--fly").map(|speed| Fly {
        speed: speed.parse().expect("--fly needs a speed in m/s"),
        seconds: value("--fly-seconds")
            .map_or(Some(10.0), |s| s.parse().ok())
            .filter(|s: &f32| s.is_finite() && *s > 0.0)
            .expect("--fly-seconds needs a number of seconds above zero"),
        levels,
        flown: 0.0,
        coarse_underfoot: 0.0,
        longest_coarse: 0.0,
        coarse_now: 0.0,
        since_change: 0.0,
        longest_unchanged: 0.0,
        too_coarse: Vec::new(),
    });
    assert!(
        flight.is_none() || has("--measure"),
        "--fly needs --measure <frames>"
    );

    // With `--headless`, run without a window, on a fixed 60 Hz loop, or
    // uncapped when measuring.
    let headless = has("--headless");
    let measuring = value("--measure").map(|n| Measure {
        frames: n.parse().expect("--measure needs a number of frames"),
        times: Vec::new(),
        settled: 0,
        done: false,
    });
    let picture = has("--screenshot").then(|| {
        value("--screenshot")
            .filter(|path| !path.starts_with("--"))
            .expect("--screenshot needs a file name")
    });
    assert!(
        !headless || picture.is_some() || measuring.is_some(),
        "--headless needs --screenshot <file.png> or --measure <frames>"
    );
    let frame = if measuring.is_some() {
        Duration::ZERO
    } else {
        Duration::from_secs_f64(1.0 / 60.0)
    };
    // Assets are read from the workspace. The wireframe needs the GPU to
    // draw lines.
    let defaults = DefaultPlugins
        .set(AssetPlugin {
            file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/../../..").to_owned(),
            ..default()
        })
        .set(RenderPlugin {
            render_creation: WgpuSettings {
                features: WgpuFeatures::POLYGON_MODE_LINE,
                ..default()
            }
            .into(),
            ..default()
        });
    let limit = TimeLimit::from_option(value("--timeout"));
    let mut app = App::new();
    if headless {
        limit.enforce();
        app.add_plugins((
            defaults
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .disable::<WinitPlugin>(),
            HeadlessPlugin { frame },
        ));
    } else {
        app.add_plugins((defaults, FreeCameraPlugin));
    }
    if let Some(measuring) = measuring {
        app.insert_resource(measuring);
    }
    if let Some(flight) = flight {
        app.insert_resource(flight);
    }
    if headless || picture.is_some() {
        app.insert_resource(limit).add_systems(Update, give_up);
    }
    app.add_plugins((plugin, WireframePlugin::default()))
        .insert_resource(WireframeConfig {
            global: has("--wireframe"),
            default_color: Color::srgb(0.1, 0.15, 0.1),
            ..default()
        })
        .insert_resource(ClearColor(Color::srgb(0.62, 0.72, 0.8)))
        .insert_resource(TerrainDebug {
            levels: has("--levels"),
            borders: has("--borders"),
        })
        .insert_resource(ScreenshotPath(picture))
        .insert_resource(Scene {
            world: Arc::new(world),
            headless,
        })
        .insert_resource(start)
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                stand_on_ground.run_if(resource_exists::<Start>),
                (toggle_debug, measure, fly, screenshot)
                    .chain()
                    .run_if(not(resource_exists::<Start>)),
            )
                .chain(),
        )
        .run()
}

/// The canonical meshes' tolerance from the options:
/// [`TinTolerance::GENERAL`], or the level named by `--tin-level <name>`,
/// with `--tin-error <m>` setting how far open land may stray.
///
/// # Panics
///
/// On an unknown level name, or an error that isn't at least 0.01 m, the
/// finest the ground is meshed to.
fn tin_tolerance(level: Option<String>, error: Option<String>) -> TinTolerance {
    let mut tolerance = level.map_or(TinTolerance::GENERAL, |name| {
        TinTolerance::named(&name)
            .expect("--tin-level needs dense, general, low_poly or very_low_poly")
    });
    if let Some(error) = error {
        tolerance.general.height = error.parse().expect("--tin-error needs metres");
    }
    assert!(
        tolerance.is_valid() && tolerance.general.height >= 0.01,
        "invalid TIN tolerance {tolerance:?}"
    );
    tolerance
}

/// Holds the camera at its start above the ground drawn so far, and lets go
/// once every chunk around it is drawn.
fn stand_on_ground(
    mut commands: Commands,
    start: Res<Start>,
    scene: Res<Scene>,
    stream: Query<(&TerrainProgress, Option<&CanonicalGround>)>,
    mut camera: Query<(Entity, &mut Transform), With<TerrainViewer>>,
    mut still: Local<u32>,
) {
    let (Ok((progress, ground)), Ok((camera, mut transform))) =
        (stream.single(), camera.single_mut())
    else {
        return;
    };

    // The drawn ground, or the World's underlying elevation where nothing is
    // drawn yet.
    let on_ground = |p: Vec3| {
        let at = DVec2::new(f64::from(p.x), f64::from(p.z));
        let drawn = ground.and_then(|g| g.tins.sample(at));
        let height = drawn.map_or_else(
            || scene.world.elevation().height(at),
            |sample| sample.height as f32,
        );
        p + Vec3::Y * height
    };
    let place = Transform::from_translation(on_ground(start.eye))
        .looking_at(on_ground(start.target), Vec3::Y);
    if *transform != place {
        *transform = place;
        *still = 0;
        return;
    }

    // Moving the camera can change which chunks are wanted, so let go only
    // once it has stayed put on finished ground for a few frames. The fly
    // controls take their direction from the camera when they are added.
    *still = if progress.settled { *still + 1 } else { 0 };
    if *still > 3 {
        commands.remove_resource::<Start>();
        commands.entity(camera).insert(FreeCamera {
            walk_speed: 60.0,
            run_speed: 400.0,
            ..default()
        });
    }
}

/// Exits with an error once the ground has gone longer than the
/// [`TimeLimit`] without being fully drawn. A flight draws new ground all the
/// way and ends by itself, so it doesn't count.
fn give_up(
    limit: Res<TimeLimit>,
    start: Option<Res<Start>>,
    measure: Option<Res<Measure>>,
    fly: Option<Res<Fly>>,
    progress: Query<&TerrainProgress>,
    mut exit: MessageWriter<AppExit>,
) {
    // Whether the ground is ready, or doesn't need to be.
    let drawn = !progress.is_empty() && progress.iter().all(|p| p.settled && p.drawn > 0);
    let flying = fly.is_some() && measure.is_some_and(|m| m.done);
    if flying || (drawn && start.is_none()) {
        limit.restart();
        return;
    }
    if !limit.passed() {
        return;
    }

    // How far it got.
    error!(
        "the ground wasn't fully drawn in {} seconds",
        limit.seconds()
    );
    for p in &progress {
        error!(
            "{} chunks drawn of {} wanted, {} still to build, {} failed",
            p.drawn, p.wanted, p.reading, p.failed
        );
    }
    exit.write(AppExit::error());
}

/// Spawns the terrain, the camera and the light.
fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    scene: Res<Scene>,
    start: Res<Start>,
) {
    commands.spawn(TerrainStream::world(scene.world.clone()));

    let mut camera = commands.spawn((
        Camera3d::default(),
        TerrainViewer,
        Projection::Perspective(PerspectiveProjection {
            far: 20_000.0,
            ..default()
        }),
        DistanceFog {
            color: Color::srgb(0.62, 0.72, 0.8),
            falloff: FogFalloff::from_visibility(9000.0),
            ..default()
        },
        Transform::from_translation(start.eye).looking_at(start.target, Vec3::Y),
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
            illuminance: 9000.0,
            ..default()
        },
        Transform::from_xyz(0.3, 1.0, 0.5).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(GlobalAmbientLight {
        brightness: 600.0,
        ..default()
    });
}

/// L toggles the level tint, B the chunk borders, T the wireframe.
fn toggle_debug(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mut debug: ResMut<TerrainDebug>,
    mut wireframe: ResMut<WireframeConfig>,
) {
    let Some(keys) = keys else { return };
    if keys.just_pressed(KeyCode::KeyL) {
        debug.levels = !debug.levels;
    }
    if keys.just_pressed(KeyCode::KeyB) {
        debug.borders = !debug.borders;
    }
    if keys.just_pressed(KeyCode::KeyT) {
        wireframe.global = !wireframe.global;
    }
}

/// One chunk level's figures in the `--measure` report.
#[derive(Default)]
struct LevelFigures {
    chunks: usize,
    triangles: usize,
    /// The nearest point of the nearest and of the farthest chunk, in
    /// metres from the camera.
    nearest: f32,
    farthest: f32,
}

/// With `--measure`, times frames once every chunk is drawn, then prints
/// the report, and exits unless a screenshot is still to be taken.
#[allow(clippy::too_many_arguments)]
fn measure(
    measure: Option<ResMut<Measure>>,
    path: Res<ScreenshotPath>,
    time: Res<Time<Real>>,
    progress: Query<&TerrainProgress>,
    chunks: Query<(&TerrainChunk, &Mesh3d, &GlobalTransform, &Aabb)>,
    meshes: Res<Assets<Mesh>>,
    camera: Query<(&GlobalTransform, &Projection, &Camera), With<TerrainViewer>>,
    fly: Option<Res<Fly>>,
    mut exit: MessageWriter<AppExit>,
) {
    let flying = fly.is_some();
    let Some(mut measure) = measure else { return };
    if measure.done {
        return;
    }

    // Wait until every chunk is drawn and shaders are ready; start again if
    // the terrain changes while timing.
    if progress.is_empty() || !progress.iter().all(|p| p.settled && p.drawn > 0) {
        measure.settled = 0;
        measure.times.clear();
        return;
    }
    if measure.settled < SETTLE_FRAMES {
        measure.settled += 1;
        return;
    }
    if measure.times.len() < measure.frames {
        measure.times.push(time.delta_secs());
        return;
    }

    // Chunks, triangles and distances per level.
    let Ok((eye, projection, view)) = camera.single() else {
        return;
    };
    let eye = eye.translation();
    let mut levels: std::collections::BTreeMap<u8, LevelFigures> = default();
    for (chunk, mesh, transform, aabb) in &chunks {
        let triangles = meshes
            .get(&mesh.0)
            .and_then(|m| m.indices())
            .map_or(0, |i| i.len() / 3);
        let centre = transform.transform_point(Vec3::from(aabb.center));
        let half = Vec3::from(aabb.half_extents);
        let distance = (eye - eye.clamp(centre - half, centre + half)).length();
        let row = levels.entry(chunk.key.level).or_insert(LevelFigures {
            nearest: f32::INFINITY,
            ..default()
        });
        row.chunks += 1;
        row.triangles += triangles;
        row.nearest = row.nearest.min(distance);
        row.farthest = row.farthest.max(distance);
    }

    // How wide one cell is on screen at distance `d`, facing the camera.
    let fov = match projection {
        Projection::Perspective(p) => p.fov,
        _ => panic!("--measure needs a perspective camera"),
    };
    let height = view.physical_viewport_size().map_or(720.0, |s| s.y as f32);
    let pixels = |cell: f64, d: f32| cell as f32 * height / (2.0 * d.max(1.0) * (fov / 2.0).tan());

    // The report.
    println!(
        "terrain measure: {height} px high, vertical fov {:.1}°",
        fov.to_degrees()
    );
    println!("level  cell m  chunks  triangles  nearest m  farthest m  px/cell near  px/cell far");
    let (mut chunks_all, mut triangles_all) = (0, 0);
    for (level, row) in &levels {
        let cell = ChunkKey::new(0, 0, *level).step();
        println!(
            "{level:>5}  {cell:>6}  {:>6}  {:>9}  {:>9.0}  {:>10.0}  {:>12.1}  {:>11.1}",
            row.chunks,
            row.triangles,
            row.nearest,
            row.farthest,
            pixels(cell, row.nearest),
            pixels(cell, row.farthest),
        );
        chunks_all += row.chunks;
        triangles_all += row.triangles;
    }
    println!("total  {chunks_all} chunks, {triangles_all} triangles");
    let mut times = measure.times.clone();
    times.sort_by(f32::total_cmp);
    let ms = |q: f32| 1000.0 * times[((times.len() - 1) as f32 * q).round() as usize];
    let mean = 1000.0 * times.iter().sum::<f32>() / times.len() as f32;
    println!(
        "frames {}: mean {mean:.2} ms, median {:.2} ms, p95 {:.2} ms, max {:.2} ms",
        times.len(),
        ms(0.5),
        ms(0.95),
        ms(1.0)
    );
    measure.done = true;
    if path.0.is_none() && !flying {
        exit.write(AppExit::Success);
    }
}

/// With `--fly`, once `--measure` is done, moves the camera straight ahead
/// each frame and keeps the flight's figures; prints them and exits when
/// the flight ends.
#[allow(clippy::too_many_arguments)]
fn fly(
    fly: Option<ResMut<Fly>>,
    measure: Option<Res<Measure>>,
    time: Res<Time<Real>>,
    mut camera: Query<&mut Transform, With<TerrainViewer>>,
    chunks: Query<(&TerrainChunk, &GlobalTransform, &Aabb)>,
    added: Query<(), Added<TerrainChunk>>,
    mut removed: RemovedComponents<TerrainChunk>,
    path: Res<ScreenshotPath>,
    mut exit: MessageWriter<AppExit>,
) {
    let shooting = path.0.is_some();
    let Some(mut fly) = fly else { return };
    if !measure.is_some_and(|m| m.done) || fly.flown >= fly.seconds {
        return;
    }
    let dt = time.delta_secs();
    let Ok(mut transform) = camera.single_mut() else {
        return;
    };

    // Move straight ahead, level.
    let ahead = (transform.forward().as_vec3() * Vec3::new(1.0, 0.0, 1.0)).normalize_or_zero();
    transform.translation += ahead * fly.speed * dt;
    fly.flown += dt;
    let eye = transform.translation;

    // Coarse ground under the camera: no chunk there, or one coarser than
    // level 0.
    let under = ChunkKey::containing(DVec2::new(f64::from(eye.x), f64::from(eye.z)), 0);
    let underfoot = chunks
        .iter()
        .map(|(c, _, _)| c.key)
        .find(|k| k.level == 0 && *k == under);
    if underfoot.is_none() {
        fly.coarse_underfoot += dt;
        fly.coarse_now += dt;
        fly.longest_coarse = fly.longest_coarse.max(fly.coarse_now);
    } else {
        fly.coarse_now = 0.0;
    }

    // Time since the drawn chunks last changed.
    let changed = !added.is_empty() || removed.read().count() > 0;
    fly.since_change = if changed { 0.0 } else { fly.since_change + dt };
    fly.longest_unchanged = fly.longest_unchanged.max(fly.since_change);

    // Drawn chunks coarser than their distance wants, measured as chunks
    // are chosen (across the ground, and the height above the chunk's
    // middle), allowing for the levels' hysteresis.
    let coarsest = |d: f64| {
        fly.levels
            .levels
            .iter()
            .rposition(|l| f64::from(l.start * (1.0 - l.hysteresis)) <= d)
            .unwrap_or(0)
    };
    let too_coarse = chunks
        .iter()
        .filter(|(chunk, transform, aabb)| {
            let middle = transform.transform_point(Vec3::from(aabb.center)).y;
            let across = chunk
                .key
                .distance_to(DVec2::new(f64::from(eye.x), f64::from(eye.z)));
            let d = across.hypot(f64::from(eye.y - middle));
            usize::from(chunk.key.level) > coarsest(d)
        })
        .count();
    fly.too_coarse.push(too_coarse);

    if fly.flown < fly.seconds {
        return;
    }

    // The report.
    let frames = fly.too_coarse.len();
    let mean = fly.too_coarse.iter().sum::<usize>() as f32 / frames as f32;
    let max = fly.too_coarse.iter().copied().max().unwrap_or(0);
    println!(
        "fly {} m/s for {:.1} s ({frames} frames, {:.0} m)",
        fly.speed,
        fly.flown,
        fly.speed * fly.flown
    );
    println!(
        "  coarse underfoot {:.1} s ({:.0}%), longest {:.2} s",
        fly.coarse_underfoot,
        100.0 * fly.coarse_underfoot / fly.flown,
        fly.longest_coarse
    );
    println!("  longest without a change {:.2} s", fly.longest_unchanged);
    println!("  chunks too coarse for their distance: mean {mean:.1}, max {max}");
    if !shooting {
        exit.write(AppExit::Success);
    }
}

/// With `--screenshot`, saves one image once every chunk is drawn (and
/// after `--measure` is done), or at the end of a `--fly` flight, still
/// moving; then exits.
fn screenshot(
    mut commands: Commands,
    path: Res<ScreenshotPath>,
    offscreen: Option<Res<Offscreen>>,
    measure: Option<Res<Measure>>,
    fly: Option<Res<Fly>>,
    progress: Query<&TerrainProgress>,
    mut settled: Local<u32>,
) {
    let Some(path) = &path.0 else { return };
    if measure.is_some_and(|m| !m.done) {
        return;
    }
    if let Some(fly) = fly {
        // At the end of the flight, once.
        if fly.flown < fly.seconds || *settled > 0 {
            return;
        }
        *settled = SETTLE_FRAMES;
    } else if !progress.iter().all(|p| p.settled && p.drawn > 0) || progress.is_empty() {
        *settled = 0;
        return;
    } else {
        *settled += 1;
        if *settled != SETTLE_FRAMES {
            return;
        }
    }
    let target = match offscreen {
        Some(offscreen) => Screenshot::image(offscreen.0.clone()),
        None => Screenshot::primary_window(),
    };
    let path = path.clone();
    commands.spawn(target).observe(
        move |shot: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
            exit.write(match save(&shot.image, &path) {
                Ok(()) => {
                    info!("screenshot saved to {path}");
                    AppExit::Success
                }
                Err(error) => {
                    error!("the screenshot couldn't be saved to {path}: {error}");
                    AppExit::error()
                }
            });
        },
    );
}

/// Saves `image` to the file `path`, without its alpha, in the format its
/// extension names.
///
/// # Errors
///
/// If the extension names no known image format, or the file can't be
/// written.
fn save(image: &Image, path: &str) -> Result<(), BevyError> {
    image.clone().try_into_dynamic()?.to_rgb8().save(path)?;
    Ok(())
}

/// A library of terrain with the built-in recipes of procgena's assets
/// folder.
///
/// # Panics
///
/// If the assets folder can't be read.
fn library() -> procgena_core::library::Library {
    let mut library = procgena_core::library::Library::new();
    library.register::<TerrainRecipe>();
    library
        .load_assets(&procgena_core::library::assets_dir())
        .expect("readable assets folder");
    library
}
