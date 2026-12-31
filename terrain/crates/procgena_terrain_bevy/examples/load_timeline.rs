//! Measures a fresh terrain load without opening a window. Terrain is loaded
//! in pieces called chunks; the timeline records how far loading has got in
//! every frame.
//!
//! Run from the Rust workspace, with an output directory as the first argument:
//!
//! ```bash
//! cargo run --release -p procgena_terrain_bevy --example load_timeline -- ./timeline
//! ```
//!
//! The example still uses Bevy's renderer, drawing to an in-memory image.
//! It reports when the first chunk is marked as drawn, when the first chunk at
//! the finest level is, and when loading settles. These milestones track
//! terrain state, not completed image rendering. Times start at entry to
//! `main`, including world creation.
//!
//! Options:
//! - `--recipe <key>` selects a terrain recipe; by default, terrain varies with
//!   elevation. `--seed <n>` sets the world seed (default: 1).
//! - `--eye x y z` and `--target x y z` set the camera position and look-at point.
//!   Their y values are heights above the World's underlying elevation.
//!   Defaults are `0 120 0` and `900 0 -300`, respectively.
//! - `--view <metres>` sets the view distance (default: 4000).
//! - `--timeout <s>` stops recording after this many seconds (default: 900),
//!   checked each frame. The summary and `frames.csv` are still written, and
//!   the process exits with an error. If the GPU has stopped responding, it
//!   exits 10 seconds later without writing them.
//!
//! Frames run as fast as the CPU and GPU can draw them, with at most two on
//! the GPU at once.
//!
//! The output directory is created if needed. Each run overwrites
//! `frames.csv`: one row per recorded frame, with elapsed seconds, frame
//! duration in milliseconds, and counts of drawn, refining (drawn by a
//! coarser chunk for now), wanted (to draw), building (to draw or within a
//! build radius) and reading chunks. It also records the finest drawn level
//! (`-1` if none) and the number of chunks at that level.
//!
//! A console summary accompanies the file: when the first chunk and the
//! first level-0 chunk were drawn, when loading settled, and triangles drawn.
//! Recording ends when loading settles with at least one drawn chunk, or when
//! the timeout is observed.

mod headless;

use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use glam::DVec2;
use headless::{HeadlessPlugin, TimeLimit};
use procgena_terrain::{
    ChunkDetail, Elevation, RegionId, TerrainRecipe, WorldTerrain, WorldTerrainOptions,
};
use procgena_terrain_bevy::{
    TerrainChunk, TerrainPlugin, TerrainProgress, TerrainStream, TerrainViewer,
};

/// Shared starting point for elapsed times, initialized at entry to `main`.
static START: OnceLock<Instant> = OnceLock::new();

/// Returns elapsed seconds since [`START`], initializing it if needed.
fn now() -> f64 {
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// Collected load measurements, output settings, and milestone times in seconds.
#[derive(Resource)]
struct Timeline {
    dir: String,
    frames: String,
    first_picture: Option<f64>,
    first_finest: Option<f64>,
    /// Number of recorded loading frames lasting more than 50 milliseconds.
    long_frames: usize,
    /// Combined duration of those long frames, in seconds.
    long_total: f64,
    /// Longest recorded frame duration, in seconds.
    longest_frame: f64,
}

/// Terrain stream and camera placement used to set up the scene.
#[derive(Resource)]
struct Scene {
    stream: Option<TerrainStream>,
    eye: Vec3,
    target: Vec3,
}

fn main() -> AppExit {
    START.get_or_init(Instant::now);
    let args: Vec<String> = std::env::args().collect();
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1).cloned())
    };
    let limit = TimeLimit::from_option(value("--timeout"));
    let vector = |flag: &str| -> Option<Vec3> {
        let i = args.iter().position(|a| a == flag)?;
        let n: Vec<f32> = args[i + 1..i + 4]
            .iter()
            .map(|v| v.parse().expect("three numbers"))
            .collect();
        Some(Vec3::new(n[0], n[1], n[2]))
    };
    let dir = args
        .get(1)
        .filter(|a| !a.starts_with("--"))
        .cloned()
        .expect("usage: load_timeline <dir> [options]");
    std::fs::create_dir_all(&dir).expect("an output folder");

    // Choose one recipe, or vary terrain with elevation as in the viewer example.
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
        recipe
            .clone()
            .unwrap_or_else(|| match elevation.height(site) {
                h if h < 0.0 => plains.clone(),
                h if h < 150.0 => hills.clone(),
                _ => mountains.clone(),
            })
    };
    let options = WorldTerrainOptions {
        seed: value("--seed").map_or(1, |s| s.parse().expect("--seed needs a number")),
        max_blend: widest,
        ..WorldTerrainOptions::default()
    };
    let world = WorldTerrain::new(options, Arc::new(source)).expect("a valid world");

    // The camera, above the World's underlying elevation.
    let raised = |p: Vec3| {
        let at = DVec2::new(f64::from(p.x), f64::from(p.z));
        p + Vec3::Y * world.elevation().height(at)
    };
    let eye = raised(vector("--eye").unwrap_or(Vec3::new(0.0, 120.0, 0.0)));
    let target = raised(vector("--target").unwrap_or(Vec3::new(900.0, 0.0, -300.0)));

    // Set the view distance. Terrain is read on its own single thread.
    let view: f32 = value("--view").map_or(4000.0, |v| v.parse().expect("--view needs a number"));
    let plugin = TerrainPlugin::detailed(ChunkDetail::DEFAULT, view).expect("a view distance");
    let defaults = DefaultPlugins
        .set(WindowPlugin {
            primary_window: None,
            exit_condition: ExitCondition::DontExit,
            ..default()
        })
        .disable::<WinitPlugin>();

    App::new()
        .add_plugins((
            defaults,
            HeadlessPlugin {
                frame: Duration::ZERO,
                limit: limit.clone(),
            },
        ))
        .add_plugins(plugin)
        .insert_resource(limit)
        .insert_resource(Scene {
            stream: Some(TerrainStream::world(Arc::new(world))),
            eye,
            target,
        })
        .insert_resource(Timeline {
            dir,
            frames: "t,frame_ms,drawn,refining,wanted,building,reading,finest_level,finest\n"
                .to_owned(),
            first_picture: None,
            first_finest: None,
            long_frames: 0,
            long_total: 0.0,
            longest_frame: 0.0,
        })
        .add_systems(Startup, setup)
        .add_systems(Update, record)
        .run()
}

/// Starts terrain streaming and sets up a lit camera rendering to a 1280×720
/// in-memory image. No window is opened and the image is not saved.
fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut scene: ResMut<Scene>) {
    commands.spawn(scene.stream.take().expect("set up once"));
    let image = Image::new_target_texture(1280, 720, TextureFormat::Rgba8UnormSrgb, None);
    let handle = images.add(image);
    commands.spawn((
        Camera3d::default(),
        TerrainViewer,
        Projection::Perspective(PerspectiveProjection {
            far: 20_000.0,
            ..default()
        }),
        RenderTarget::Image(handle.into()),
        Transform::from_translation(scene.eye).looking_at(scene.target, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(0.3, 1.0, 0.5).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// Records frame progress and first-reached milestones. Saves the measurements
/// and exits when loading settles with drawn chunks, or with an error when the
/// timeout is observed.
fn record(
    mut timeline: ResMut<Timeline>,
    limit: Res<TimeLimit>,
    time: Res<Time<Real>>,
    progress: Query<&TerrainProgress>,
    chunks: Query<(&TerrainChunk, &Mesh3d)>,
    meshes: Res<Assets<Mesh>>,
    mut exit: MessageWriter<AppExit>,
) {
    let t = now();
    let Ok(progress) = progress.single() else {
        return;
    };
    let frame = f64::from(time.delta_secs());

    // The most detailed level drawn now (the smallest level number), and
    // how many chunks are drawn at it.
    let finest_level = chunks.iter().map(|(c, _)| c.key.level).min();
    let finest = chunks
        .iter()
        .filter(|(c, _)| Some(c.key.level) == finest_level)
        .count();

    // Append one CSV row, then update the console progress and milestone times.
    let row = format!(
        "{t:.3},{:.2},{},{},{},{},{},{},{finest}\n",
        frame * 1000.0,
        progress.drawn,
        progress.refining,
        progress.wanted,
        progress.building,
        progress.reading,
        finest_level.map_or(-1, i32::from),
    );
    timeline.frames.push_str(&row);
    if (t / 5.0).floor() != ((t - frame) / 5.0).floor() {
        println!(
            "{t:.0} s: drawn {}, refining {}, reading {}",
            progress.drawn, progress.refining, progress.reading
        );
    }
    if frame > 0.05 {
        timeline.long_frames += 1;
        timeline.long_total += frame;
    }
    timeline.longest_frame = timeline.longest_frame.max(frame);
    if timeline.first_picture.is_none() && progress.drawn > 0 {
        timeline.first_picture = Some(t);
        println!("first picture at {t:.2} s ({} chunks)", progress.drawn);
    }
    if timeline.first_finest.is_none() && finest_level == Some(0) {
        timeline.first_finest = Some(t);
        println!("level 0 first drawn at {t:.2} s ({finest} chunks)");
    }
    let timed_out = limit.passed();
    if !(progress.settled && progress.drawn > 0 || timed_out) {
        return;
    }

    // The report.
    if timed_out {
        println!("timed out at {t:.2} s");
    } else {
        println!("settled at {t:.2} s ({} chunks)", progress.drawn);
    }
    println!(
        "chunks: {} drawn, {} built (drawn or within a build radius), {} failed",
        progress.drawn, progress.building, progress.failed
    );

    // Triangles drawn, skirts included, by chunk level.
    let mut triangles: std::collections::BTreeMap<u8, (usize, usize)> = Default::default();
    for (chunk, mesh) in &chunks {
        let count = meshes
            .get(&mesh.0)
            .and_then(Mesh::indices)
            .map_or(0, |indices| indices.len() / 3);
        let level = triangles.entry(chunk.key.level).or_default();
        level.0 += 1;
        level.1 += count;
    }
    let total: usize = triangles.values().map(|(_, t)| t).sum();
    print!("triangles drawn: {total}");
    for (level, (chunks, count)) in &triangles {
        print!(", L{level} {count} in {chunks}");
    }
    println!();
    println!(
        "frames over 50 ms before settling: {} ({:.2} s); longest {:.0} ms",
        timeline.long_frames,
        timeline.long_total,
        timeline.longest_frame * 1000.0
    );
    std::fs::write(format!("{}/frames.csv", timeline.dir), &timeline.frames)
        .expect("a writable output folder");
    if timed_out {
        error!("the ground didn't finish loading in {} s", limit.seconds());
        exit.write(AppExit::error());
    } else {
        exit.write(AppExit::Success);
    }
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
