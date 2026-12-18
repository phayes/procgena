//! Bakes the impostors of the built-in Ecotopes into the assets folder,
//! so the viewers and games built from this workspace find them ready.
//!
//! ```bash
//! cargo run -p procgena_biome_bevy --example bake_impostors
//! cargo run -p procgena_biome_bevy --example bake_impostors -- --ecotope pine_forest_floor --prune
//! ```
//!
//! An impostor is a picture of an asset baked from many directions, drawn
//! in its place when it is small on screen. Baking one takes a moment, so
//! baked impostors are saved in `assets/derived/impostors/`. Which
//! impostors an Ecotope needs depends on how it is placed, so this example
//! places each built-in Ecotope in turn, the way the biome viewer does (its
//! own seed, a 40 metre square of rolling ground), waits until every
//! impostor it asks for is baked or read back and saved, and then moves to
//! the next. It opens no window, but needs a GPU.
//!
//! Options:
//!
//! - `--ecotope <key>`: bake only this built-in Ecotope; repeat it for
//!   several. All of them by default.
//! - `--size <metres>`: the side of the square each Ecotope is placed on,
//!   40 by default, as in the biome viewer.
//! - `--prune`: afterwards, delete every impostor in
//!   `assets/derived/impostors/` that this run didn't ask for. That
//!   includes impostors the other viewers baked for their own scenes; they
//!   bake them again the next time they run, since everything in the
//!   folder can be made again.
//!
//! Stones are drawn from GPU pools with the `gpu` feature and one by one
//! without it, and the two give different impostors: build with the
//! features the game uses.
//!
//! At the end it prints how long it took, how many impostors the Ecotopes
//! asked for, and how many files it wrote. It exits with an error if an
//! Ecotope can't be placed or doesn't finish within ten minutes.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use bevy::app::ScheduleRunnerPlugin;
use bevy::camera::RenderTarget;
use bevy::math::DVec2;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use procgena_biome::{Ecotope, EcotopeRecipe, PlacementArea};
use procgena_biome_bevy::{
    EcotopeFinished, EcotopeParams, EcotopePlacing, EcotopePlugin, GroundPatch, rolling_hills,
};
use procgena_core::derived::DerivedStore;
use procgena_core::library::{Library, assets_dir};
use procgena_core::recipe::Recipe;
use procgena_core::{Ground, HeightGrid};
use procgena_deadwood_bevy::{DeadwoodGenerating, DeadwoodPlugin};
use procgena_impostor_bevy::{
    BakedImpostor, IMPOSTORS_FOLDER, ImpostorPlugin, ImpostorRequest, ImpostorSettings,
    ImpostorWrites, Impostors,
};
use procgena_mushroom_bevy::{MushroomGenerating, MushroomPlugin};
use procgena_plant_bevy::PlantPlugins;
use procgena_stone_bevy::{StoneGenerating, StonePlugin};

/// Frames in a row with nothing left to build or bake before an Ecotope
/// counts as finished; requests can appear a few frames after building.
const QUIET_FRAMES: u32 = 30;

/// Longest an Ecotope may take before the run gives up.
const ECOTOPE_TIMEOUT: Duration = Duration::from_secs(600);

/// Spacing of the ground's height samples, in metres.
const GROUND_CELL: f64 = 0.5;

/// Extra ground beyond the patch on each side, in metres.
const GROUND_MARGIN: f64 = 4.0;

/// The Ecotopes to bake, and how far the run has got.
#[derive(Resource)]
struct Run {
    /// Each Ecotope's key, settings and seed, in order.
    ecotopes: Vec<(String, Ecotope, u32)>,
    /// The side of the square each is placed on.
    size: f32,
    /// Whether to delete the impostors this run didn't ask for.
    prune: bool,
    /// The next Ecotope to place.
    next: usize,
    /// The Ecotope being baked, when it started, and its quiet frames.
    current: Option<(Entity, Instant, u32)>,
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

    // The built-in Ecotopes, or those asked for.
    let mut library = Library::new();
    procgena_biome::register(&mut library);
    library
        .load_assets(&assets_dir())
        .expect("readable assets folder");
    let mut keys = values("--ecotope");
    if keys.is_empty() {
        keys = library
            .entries(EcotopeRecipe::KIND)
            .into_iter()
            .map(|entry| entry.key)
            .collect();
        keys.sort();
    }
    let ecotopes = keys
        .into_iter()
        .map(|key| {
            let recipe = library
                .resolve::<EcotopeRecipe>(&key)
                .unwrap_or_else(|e| panic!("no Ecotope recipe called {key:?}: {e}"));
            let seed = recipe.ecotope.default_seed;
            (key, recipe.ecotope.clone(), seed)
        })
        .collect();
    let size = values("--size")
        .first()
        .map_or(40.0, |s| s.parse().expect("--size needs a number"));

    // A windowless app with every asset plugin the biome viewer has, saving
    // impostors in the assets folder.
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
        settings: ImpostorSettings::default().cached_in_assets(&assets_dir()),
    });
    app.add_plugins((
        StonePlugin::default(),
        DeadwoodPlugin {
            card_root: "assets/textures".into(),
            ..default()
        },
        MushroomPlugin::default(),
        procgena_flora_bevy::FloraPlugin,
        PlantPlugins,
        EcotopePlugin,
    ))
    .insert_resource(procgena_flora_bevy::FloraCardRoot("assets/textures".into()))
    .insert_resource(Run {
        ecotopes,
        size,
        prune: args.iter().any(|a| a == "--prune"),
        next: 0,
        current: None,
        started: Instant::now(),
        started_at: SystemTime::now(),
    })
    .add_systems(Startup, setup)
    .add_systems(Update, drive)
    .run()
}

/// Spawns a camera drawing into an image, and a light.
fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, run: Res<Run>) {
    let image = Image::new_target_texture(640, 360, TextureFormat::Rgba8UnormSrgb, None);
    commands.spawn((
        Camera3d::default(),
        RenderTarget::Image(images.add(image).into()),
        Transform::from_xyz(0.0, run.size * 0.32, run.size * 0.62)
            .looking_at(Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(30.0, 50.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// Entities whose asset is still being built, or Ecotopes being placed.
type Building = Or<(
    With<EcotopePlacing>,
    With<procgena_flora_bevy::FloraGenerating>,
    With<StoneGenerating>,
    With<DeadwoodGenerating>,
    With<MushroomGenerating>,
)>;

/// Places each Ecotope in turn once the one before has finished, then
/// waits for the last impostors to be saved, prunes and exits.
#[expect(clippy::too_many_arguments, reason = "one Bevy system")]
fn drive(
    mut commands: Commands,
    mut run: ResMut<Run>,
    building: Query<(), Building>,
    baking: Query<(), (With<ImpostorRequest>, Without<BakedImpostor>)>,
    failed: Query<&procgena_flora_bevy::FloraFailed>,
    impostors: Res<Impostors>,
    writes: Res<ImpostorWrites>,
    mut exit: MessageWriter<AppExit>,
) {
    for failure in &failed {
        warn!("a Flora specimen failed to build: {}", failure.0);
    }
    let busy = !building.is_empty() || !baking.is_empty() || impostors.waiting() > 0;

    // The Ecotope being baked: wait until nothing is left, then remove it.
    if let Some((entity, started, quiet)) = run.current {
        if busy {
            run.current = Some((entity, started, 0));
            if started.elapsed() > ECOTOPE_TIMEOUT {
                let key = &run.ecotopes[run.next - 1].0;
                error!("{key} didn't finish within {ECOTOPE_TIMEOUT:?}");
                exit.write(AppExit::error());
            }
            return;
        }
        if quiet + 1 < QUIET_FRAMES {
            run.current = Some((entity, started, quiet + 1));
            return;
        }
        let key = &run.ecotopes[run.next - 1].0;
        info!(
            "{key}: done in {:.1} s, {} impostors so far",
            started.elapsed().as_secs_f32(),
            impostors.keys().count()
        );
        commands.entity(entity).despawn();
        run.current = None;
        return;
    }

    // The next Ecotope, over its own patch of ground.
    if let Some((key, ecotope, seed)) = run.ecotopes.get(run.next).cloned() {
        info!("{key}: placing");
        let half = f64::from(run.size) * 0.5 + GROUND_MARGIN;
        let ground: Arc<dyn Ground> = Arc::new(HeightGrid::from_fn(
            DVec2::splat(-half),
            DVec2::splat(half),
            GROUND_CELL,
            rolling_hills,
        ));
        let entity = commands
            .spawn(EcotopeParams {
                ecotope: Arc::new(ecotope),
                seed,
                ground,
                area: PlacementArea::new(DVec2::ZERO, Vec2::splat(run.size)),
                coverage: None,
                patch: Some(GroundPatch {
                    margin: GROUND_MARGIN,
                    cell: GROUND_CELL,
                }),
            })
            .observe(placement_failed)
            .id();
        run.next += 1;
        run.current = Some((entity, Instant::now(), 0));
        return;
    }

    // Every Ecotope is done: wait for the last impostors to be saved.
    if writes.pending() > 0 {
        return;
    }
    exit.write(finish(&run, &impostors));
}

/// Exits with an error if an Ecotope could not be placed.
fn placement_failed(finished: On<EcotopeFinished>, mut exit: MessageWriter<AppExit>) {
    if let Err(error) = &finished.result {
        error!("an Ecotope could not be placed: {error}");
        exit.write(AppExit::error());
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
    for (key, why) in impostors.failures() {
        warn!("impostor {key} failed: {why}");
    }

    // The files of impostors nobody asked for.
    let mut ok = true;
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
        "{} Ecotopes in {:.1} s: {} impostors, {} files written to {}",
        run.ecotopes.len(),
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
