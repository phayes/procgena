//! Bakes the impostors of the built-in recipes into the assets folder, so
//! the viewers and games built from this workspace find them ready.
//!
//! ```bash
//! cargo run -p procgena_biome_bevy --example bake_impostors
//! cargo run -p procgena_biome_bevy --example bake_impostors -- --recipe stone/boulder --prune
//! ```
//!
//! An impostor is a picture of an asset baked from many directions, drawn
//! in its place when it is small on screen. Baking one takes a moment, so
//! baked impostors are saved in `assets/derived/impostors/`. An impostor
//! belongs to a recipe and the seed it is built from, so this example
//! builds every built-in stone, dead wood and mushroom recipe once at its
//! own `default_seed`, waits until each impostor is baked (or read back)
//! and saved, and exits. A copy placed in a World grows from another seed,
//! so it has an impostor of its own, baked when it is first drawn. The
//! example opens no window, but needs a GPU.
//!
//! Options:
//!
//! - `--recipe <kind>/<key>`, such as `--recipe deadwood/fallen_log`: bake
//!   only this recipe; repeat it for several. Every built-in recipe of
//!   every kind by default.
//! - `--prune`: afterwards, delete every impostor in
//!   `assets/derived/impostors/` that this run didn't ask for. That
//!   includes impostors the viewers baked for their own scenes and seeds;
//!   they bake them again the next time they run, since everything in the
//!   folder can be made again.
//!
//! Saving compresses each impostor to BC7, which takes several seconds;
//! this example compresses as many at once as the machine has cores.
//!
//! At the end it prints how long it took, how many impostors were asked
//! for, and how many files were written. It exits with an error if a
//! recipe can't be read or built, or a batch doesn't finish within ten
//! minutes.

use std::collections::HashSet;
use std::time::{Duration, Instant, SystemTime};

use bevy::app::ScheduleRunnerPlugin;
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use procgena_biome::{Asset, AssetOptions};
use procgena_core::derived::DerivedStore;
use procgena_core::library::{Library, assets_dir, link};
use procgena_deadwood_bevy::{
    DeadwoodFinished, DeadwoodGenerating, DeadwoodParams, DeadwoodPlugin,
};
use procgena_impostor_bevy::{
    BakedImpostor, IMPOSTORS_FOLDER, ImpostorPlugin, ImpostorRequest, ImpostorSettings,
    ImpostorWrites, Impostors,
};
use procgena_mushroom_bevy::{
    MushroomFinished, MushroomGenerating, MushroomParams, MushroomPlugin,
};
use procgena_stone_bevy::{StoneFinished, StoneGenerating, StoneParams, StonePlugin};

/// The recipe kinds baked: every kind with an impostor whose Bevy crate
/// builds a recipe at its own seed.
const KINDS: [&str; 3] = ["stone", "deadwood", "mushroom"];

/// Frames in a row with nothing left to build or bake before a batch
/// counts as finished; requests can appear a few frames after building.
const QUIET_FRAMES: u32 = 30;

/// Longest a batch may take before the run gives up.
const BATCH_TIMEOUT: Duration = Duration::from_secs(600);

/// Most recipes built at once.
const BATCH_SIZE: usize = 16;

/// Space between the recipes of a batch, in metres.
const SPACING: f32 = 20.0;

/// One built-in recipe to bake: its kind, its key and its settings.
struct Subject {
    kind: &'static str,
    key: String,
    options: AssetOptions,
}

/// The recipes to bake, and how far the run has got.
#[derive(Resource)]
struct Run {
    /// Every recipe, in order.
    subjects: Vec<Subject>,
    /// Whether to delete the impostors this run didn't ask for.
    prune: bool,
    /// The first recipe of the next batch.
    next: usize,
    /// The batch being baked, when it started, and its quiet frames.
    current: Option<(Vec<Entity>, Instant, u32)>,
    /// Whether a recipe failed to build.
    failed: bool,
    /// When the run started.
    started: Instant,
    /// When the run started, by the file system's clock.
    started_at: SystemTime,
}

fn main() -> AppExit {
    let args: Vec<String> = std::env::args().collect();
    let values = |flag: &str| -> Vec<String> {
        args.iter()
            .enumerate()
            .filter(|(_, a)| *a == flag)
            .filter_map(|(i, _)| args.get(i + 1).cloned())
            .collect()
    };

    // The built-in recipes of every kind baked, or those asked for.
    let mut library = Library::new();
    procgena_biome::register(&mut library);
    library
        .load_assets(&assets_dir())
        .expect("readable assets folder");
    let picked = values("--recipe");
    let names: Vec<(&'static str, String)> = if picked.is_empty() {
        KINDS
            .into_iter()
            .flat_map(|kind| {
                let mut keys: Vec<String> = library
                    .entries(kind)
                    .into_iter()
                    .map(|entry| entry.key)
                    .collect();
                keys.sort();
                keys.into_iter().map(move |key| (kind, key))
            })
            .collect()
    } else {
        picked
            .iter()
            .map(|name| {
                let (kind, key) = name
                    .split_once('/')
                    .unwrap_or_else(|| panic!("--recipe needs <kind>/<key>, not {name:?}"));
                let kind = KINDS
                    .into_iter()
                    .find(|k| *k == kind)
                    .unwrap_or_else(|| panic!("no recipe kind {kind:?}; use one of {KINDS:?}"));
                (kind, key.to_owned())
            })
            .collect()
    };
    let subjects = names
        .into_iter()
        .map(|(kind, key)| {
            let options = read(&library, kind, &key)
                .unwrap_or_else(|error| panic!("{kind}/{key} can't be read: {error}"));
            Subject { kind, key, options }
        })
        .collect();

    // A windowless app with every asset plugin, saving impostors in the
    // assets folder and compressing them on every core.
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins
            .set(AssetPlugin {
                file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/../../..").to_owned(),
                ..default()
            })
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .disable::<WinitPlugin>(),
        ScheduleRunnerPlugin::run_loop(Duration::from_secs_f64(1.0 / 60.0)),
    ));
    app.add_plugins(ImpostorPlugin {
        settings: ImpostorSettings {
            saves_at_once: cores,
            ..ImpostorSettings::default().cached_in_assets(&assets_dir())
        },
    });
    app.add_plugins((
        StonePlugin::default(),
        DeadwoodPlugin {
            card_root: "assets/textures".into(),
            ..default()
        },
        MushroomPlugin::default(),
    ))
    .insert_resource(Run {
        subjects,
        prune: args.iter().any(|a| a == "--prune"),
        next: 0,
        current: None,
        failed: false,
        started: Instant::now(),
        started_at: SystemTime::now(),
    })
    .add_systems(Startup, setup)
    .add_systems(Update, drive)
    .add_observer(|finished: On<StoneFinished>, mut run: ResMut<Run>| {
        if let Err(error) = &finished.result {
            error!("a rock could not be built: {error}");
            run.failed = true;
        }
    })
    .add_observer(|finished: On<DeadwoodFinished>, mut run: ResMut<Run>| {
        if let Err(error) = &finished.result {
            error!("a dead wood piece could not be built: {error}");
            run.failed = true;
        }
    })
    .add_observer(|finished: On<MushroomFinished>, mut run: ResMut<Run>| {
        if let Err(error) = &finished.result {
            error!("a mushroom could not be built: {error}");
            run.failed = true;
        }
    })
    .run()
}

/// The settings of the recipe of kind `kind` called `key` in `library`.
fn read(library: &Library, kind: &str, key: &str) -> Result<AssetOptions, String> {
    let settings = library.settings(kind, key).map_err(|e| e.to_string())?;
    let asset = Asset::new(kind, link(key.into(), settings))?;
    Ok(asset.options().clone())
}

/// Spawns a camera drawing into an image, and a light.
fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let image = Image::new_target_texture(640, 360, TextureFormat::Rgba8UnormSrgb, None);
    commands.spawn((
        Camera3d::default(),
        RenderTarget::Image(images.add(image).into()),
        Transform::from_xyz(0.0, 20.0, 60.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(30.0, 50.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// Entities whose asset is still being built.
type Building = Or<(
    With<StoneGenerating>,
    With<DeadwoodGenerating>,
    With<MushroomGenerating>,
)>;

/// Builds the recipes a batch at a time, each batch once the one before
/// has finished, then waits for the last impostors to be saved, prunes and
/// exits.
fn drive(
    mut commands: Commands,
    mut run: ResMut<Run>,
    building: Query<(), Building>,
    baking: Query<(), (With<ImpostorRequest>, Without<BakedImpostor>)>,
    impostors: Res<Impostors>,
    writes: Res<ImpostorWrites>,
    mut exit: MessageWriter<AppExit>,
) {
    if run.failed {
        exit.write(AppExit::error());
        return;
    }
    let busy = !building.is_empty() || !baking.is_empty() || impostors.waiting() > 0;

    // The batch being baked: wait until nothing is left, then remove it.
    if let Some((entities, started, quiet)) = run.current.take() {
        if busy {
            if started.elapsed() > BATCH_TIMEOUT {
                error!("a batch didn't finish within {BATCH_TIMEOUT:?}");
                exit.write(AppExit::error());
            }
            run.current = Some((entities, started, 0));
            return;
        }
        if quiet + 1 < QUIET_FRAMES {
            run.current = Some((entities, started, quiet + 1));
            return;
        }
        info!(
            "{} of {} recipes done, {} impostors so far, {:.1} s",
            run.next,
            run.subjects.len(),
            impostors.keys().count(),
            run.started.elapsed().as_secs_f32()
        );
        for entity in entities {
            commands.entity(entity).despawn();
        }
        return;
    }

    // The next batch, in a row.
    if run.next < run.subjects.len() {
        let end = (run.next + BATCH_SIZE).min(run.subjects.len());
        let entities = (run.next..end)
            .map(|i| {
                let at = Transform::from_xyz((i - run.next) as f32 * SPACING, 0.0, 0.0);
                spawn(&mut commands, &run.subjects[i], at)
            })
            .collect();
        run.next = end;
        run.current = Some((entities, Instant::now(), 0));
        return;
    }

    // Every recipe is done: wait for the last impostors to be saved.
    if writes.pending() > 0 {
        return;
    }
    exit.write(finish(&run, &impostors));
}

/// Spawns `subject` at `at`, built at its recipe's own seed.
///
/// # Panics
///
/// If `subject` is of a kind not in [`KINDS`].
fn spawn(commands: &mut Commands, subject: &Subject, at: Transform) -> Entity {
    info!("{}/{}", subject.kind, subject.key);
    match &subject.options {
        AssetOptions::Stone(o) => commands.spawn((StoneParams::new(o.clone()), at)).id(),
        AssetOptions::Deadwood(o) => commands.spawn((DeadwoodParams::new(o.clone()), at)).id(),
        AssetOptions::Mushroom(o) => commands.spawn((MushroomParams::new(o.clone()), at)).id(),
        _ => panic!("{} is not a kind this example bakes", subject.kind),
    }
}

/// Prints what the run did, prunes the impostors it didn't ask for if
/// asked to, and returns how the app should exit.
fn finish(run: &Run, impostors: &Impostors) -> AppExit {
    let store = DerivedStore::builtin(&assets_dir());
    let asked: HashSet<String> = impostors.keys().map(|key| key.to_string()).collect();
    let in_folder = |folder: &str| folder == IMPOSTORS_FOLDER;

    // Files written since the run started.
    let written = store
        .list()
        .into_iter()
        .filter(|file| in_folder(&file.folder))
        .filter(|file| {
            std::fs::metadata(&file.path)
                .and_then(|m| m.modified())
                .is_ok_and(|time| time >= run.started_at)
        })
        .count();
    let mut ok = true;
    for (key, why) in impostors.failures() {
        error!("impostor {key} failed: {why}");
        ok = false;
    }

    // The files of impostors nobody asked for.
    if run.prune {
        match store.prune(|file| !in_folder(&file.folder) || asked.contains(&file.name)) {
            Ok(pruned) => println!(
                "pruned {} files, {} bytes, from {}",
                pruned.files,
                pruned.bytes,
                store.root().join(IMPOSTORS_FOLDER).display()
            ),
            Err(error) => {
                eprintln!("pruning failed: {error}");
                ok = false;
            }
        }
    }
    println!(
        "{} recipes in {:.1} s: {} impostors, {} files written to {}",
        run.subjects.len(),
        run.started.elapsed().as_secs_f32(),
        asked.len(),
        written,
        store.root().join(IMPOSTORS_FOLDER).display()
    );
    if ok {
        AppExit::Success
    } else {
        AppExit::error()
    }
}
