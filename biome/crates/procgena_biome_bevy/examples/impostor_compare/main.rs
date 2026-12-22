//! Compares impostors and lower meshes with the game mesh they stand in
//! for, to find out how close to the camera each can be used before it
//! shows.
//!
//! ```bash
//! cargo run -p procgena_biome_bevy --features gpu --example impostor_compare -- --pictures <folder>
//! ```
//!
//! The workspace's dev profile is already optimised; a full run of all
//! five subjects takes about two minutes on an Apple M1 Max.
//!
//! Every asset is drawn as its game mesh when large on screen, then as a
//! coarser lower mesh, then as an impostor: a picture of the game mesh baked
//! from a few dozen directions and drawn on a flat card (see
//! `procgena_core::chain`). This tool places one copy of each subject, draws
//! it from the same camera at each step in turn, and measures how much the
//! lower mesh and the impostor differ from the game mesh. It opens no
//! window, but needs a GPU.
//!
//! Every subject is drawn through the shared instanced renderer, which is
//! how the tool holds a copy at one step:
//!
//! - Stones come from a GPU pool (`StonePool`), the way an Ecotope draws
//!   them with the `gpu` feature. An Ecotope built without that feature
//!   builds its rocks on the CPU instead, through different code.
//! - Dead wood and mushrooms are placed by a one-entry Ecotope whose seed
//!   gives exactly one copy, near the World origin
//!   (`DeadwoodLayerParams`, `MushroomLayerParams`). An Ecotope drawn by
//!   `procgena_biome_bevy` today draws each mushroom copy as a single piece
//!   with an entity per step instead, which bakes its impostor separately.
//!
//! # What is drawn
//!
//! - **Size**: the copy's bounding-sphere diameter as a share of the height
//!   of a 1440-pixel screen with a 45 degree view, the same measure the
//!   drawing chain switches steps by. The camera stands at the distance that
//!   gives this size, and draws into a square picture just large enough for
//!   the copy, at the same pixels per degree as that screen. So both the
//!   perspective and the pixel size are those of a real 1440p game.
//! - **View**: one of twelve fixed directions, from a little below the
//!   horizon to nearly overhead (`geometry::VIEWS`). Their azimuths step by
//!   the golden angle, apart from three views moved to keep clear of baked
//!   views. Each keeps at least 4 degrees from every direction its
//!   subject's impostor was baked from, in the copy's own coordinates, as
//!   this tool places it (a test checks this), so the impostor is seen
//!   between its baked views, as in a game. The `baked` column gives the
//!   angle, and standard error warns if a copy is ever placed so that a
//!   view comes closer.
//! - The picture is cleared to transparent black, with no ground, sky, fog,
//!   bloom, tone mapping or shadows; one fixed sun and ambient light light
//!   it (see `--sun` and `--ambient`), and nothing depends on time. It is
//!   drawn with 4× multisampling into a linear floating-point picture, so
//!   brightly lit surfaces keep values above 1 instead of being cut off at
//!   white. The same build draws the same pictures. Flora builds its meshes in a slightly different triangle
//!   order each run, so its `brightness` and `colour` can change in the
//!   fourth decimal between runs; the other subjects repeat exactly.
//! - Stones are framed around their foot (where their pool's bounds are
//!   centred), so they sit in the upper half of their picture, and
//!   `distance` is measured to that point.
//!
//! # Output
//!
//! One tab-separated row per subject, size, view and candidate goes to
//! standard output, after a header line. Progress and problems go to
//! standard error. The columns:
//!
//! - `subject`: the recipe's name.
//! - `size`: the size on screen, as above.
//! - `view`, `elevation`, `azimuth`: the view's number and its direction in
//!   degrees.
//! - `baked`: the angle in degrees between the view and the nearest
//!   direction the subject's impostor was baked from. The closer to 0, the
//!   better the impostor can look from this view.
//! - `candidate`: what is compared with the game mesh:
//!   - `noise_floor`: the game mesh again, with the camera moved sideways
//!     by half a pixel. Thin leaves and twigs change a lot between two such
//!     pictures, so this row shows how much difference means nothing. Judge
//!     the other rows against it.
//!   - `lower`: the lower mesh.
//!   - `impostor`: the impostor.
//! - `pixels`: the side of the square picture.
//! - `distance`: from the camera to the copy's centre, in metres.
//! - `cover`: how many pixels the game mesh covers, counting partly
//!   covered pixels by their share.
//! - `overlap`: how well the silhouettes match: the area both cover divided
//!   by the area either covers. 1 is a perfect match.
//! - `area`: the candidate's covered area divided by the game mesh's. Below
//!   1 the candidate looks thinner, above 1 fuller.
//! - `edge_95`: how far apart the outlines are, in pixels: 95% of the
//!   outline of each picture lies within this distance of the other's.
//! - `brightness`: `candidate_brightness` divided by `mesh_brightness`.
//!   Below 1 the candidate looks darker.
//! - `colour`: how different the colours are where both pictures cover a
//!   pixel: the mean difference between the two linear colours, averaged
//!   over red, green and blue, divided by `mesh_brightness`. 0 means the
//!   same colours; 0.1 means they differ on average by a tenth of how
//!   bright the game mesh is. It has no upper limit.
//! - `mesh_brightness`, `candidate_brightness`: the mean linear luminance
//!   of the game mesh and of the candidate, each over its own covered area,
//!   in the picture's linear units (1 is what an 8-bit picture shows as
//!   white). They show which of the two changes when `brightness` does.
//!
//! Every brightness and colour figure comes from linear values that are
//! never cut off, so changing every light by the same factor scales
//! `mesh_brightness` and `candidate_brightness` by it and leaves
//! `brightness` and `colour` as they are. Coverage, `overlap`, `area` and
//! `edge_95` read alpha at 8-bit precision, so they measure as they did
//! when the picture was 8-bit. A `-` means the measure does not apply (see
//! `metrics::Difference`).
//!
//! # Options
//!
//! - `--subject <name>[,<name>...]`: only these recipes (see
//!   `subjects::subjects`); all by default.
//! - `--size <share>[,<share>...]`: only these sizes; by default 0.02, 0.04,
//!   0.08, 0.12, 0.18, 0.25, 0.35, 0.5 and 0.6.
//! - `--view <n>[,<n>...]`: only these views, numbered from 0; all twelve
//!   by default.
//! - `--pictures <folder>`: also save `<subject>_<size>.png` for each
//!   subject and size: the game mesh, the lower mesh and the impostor side
//!   by side, from the first view run, over grey. They are ordinary 8-bit
//!   pictures, so surfaces brighter than white show as white.
//! - `--sun <lux>`: the sun's illuminance; 12000 by default.
//! - `--ambient <brightness>`: the ambient light's brightness, as Bevy's
//!   `GlobalAmbientLight` takes it; 600 by default.
//! - `--cache <folder>`: save baked impostors in `folder`, created if
//!   missing, and on later runs with the same folder load them from there
//!   instead of baking them. Without it nothing is saved, and every
//!   impostor is baked afresh. It covers stones, dead wood and mushrooms;
//!   trees have their own baker and are always baked. Standard error says
//!   for each subject whether its impostor was baked or loaded. To
//!   check that a saved impostor draws as a fresh one does, run once
//!   without `--cache`, then twice with a new folder, and compare the last
//!   run's rows with the first's; the middle run bakes, so it matches the
//!   first.
//!
//! The first run of a subject builds its specimen and bakes its impostor,
//! which takes a few seconds.
//!
//! # Timing (`--time`)
//!
//! ```bash
//! cargo run -p procgena_biome_bevy --features gpu --example impostor_compare -- --time --subject tg_english_oak
//! ```
//!
//! With `--time`, the tool answers a different question: at a given size on
//! screen, does drawing a subject as an impostor cost the GPU less than
//! drawing it as its lower mesh, or as its game mesh? It draws many copies of
//! one subject, all at one step and all at about the same size on screen,
//! into a 2560×1440 picture, and times the GPU's work on each frame. It then
//! does the same for the other steps, with the same number of copies, and
//! for the other sizes and layouts. Before anything else it times an empty
//! frame: the same camera with no copies.
//!
//! The frames are drawn as in a game, with 4× multisampling into an 8-bit
//! sRGB picture and no depth prepass, but with **no shadows**, ground, sky
//! or post-processing. The times are only those of drawing, including the
//! renderer's culling pass; the CPU's work is not counted. Use a release-like
//! build (the dev profile is optimised) and close other programs that use
//! the GPU.
//!
//! Run at least twice and compare each row. On a quiet Apple M1 Max, with
//! no builds or other GPU programs running, repeated runs of the same rows
//! agreed within 1%, and `gap_ms` lay within 2% of `gpu_ms`. But from time
//! to time something else slows the GPU for a few seconds, and a row
//! measured then comes out 5 to 40% higher. A full run takes about 11
//! minutes, so a few rows of each run are usually hit; builds in the same
//! checkout make it much more likely. A row is hit when its `gpu_ms` and
//! `gap_ms` disagree by more than 10% at a heavy load, but more often only
//! the other run tells. Take each row from the runs that agree, and rerun
//! the rows that don't with `--subject`, `--size` and `--layout`. Light
//! loads, of a few milliseconds, are hit more often and by more, since the
//! GPU then idles between frames. `gpu_p95_ms` varies more than the
//! median everywhere.
//!
//! The GPU time is taken with two timestamps per frame, both in the
//! frame's own submission: one before all of the frame's work and one
//! after it, in a render pass on the camera's picture so that it cannot
//! finish before the drawing does. Bevy's
//! `RenderDiagnosticsPlugin` gives no GPU times on a Mac: wgpu reports
//! neither timestamps inside passes nor inside command encoders for an
//! Apple M1 Max, and the plugin needs one of them.
//!
//! Each measurement warms up for 20 frames and then times `--frames` frames
//! twice: first waiting for each frame to finish before starting the next,
//! so that frames don't overlap, and then letting frames run freely, as a
//! game would.
//!
//! ## Columns
//!
//! - `subject`, `size`: as above.
//! - `layout`: `spread` (a grid with gaps, so few copies hide others) or
//!   `dense` (a tight grid at slightly different depths, like a stand of
//!   trees, so most copies are partly hidden). A dense grid keeps its
//!   spacing at every size and is cut down to 1024 copies in the middle of
//!   the screen, so how many copies stand behind each pixel depends on the
//!   size. Compare dense rows with the other steps at the same size, not
//!   with other sizes.
//! - `step`: `game`, `lower`, `impostor`, or `empty` for the empty frame.
//! - `copies`: how many copies are drawn. It is the same for every step of a
//!   size and layout. The layout chooses it, up to 1024, unless `--copies`
//!   sets it.
//! - `spacing`: the distance between neighbouring copies on screen, in
//!   pixels.
//! - `distance`: from the camera to the copies, in metres.
//! - `triangles`: the triangles drawn per frame: one copy's triangles times
//!   `copies`.
//! - `mesh_mib`, `texture_mib`: the memory of the step's meshes and of the
//!   textures its materials use, in MiB, counting what is allocated on the
//!   GPU, whatever part of it this subject uses. A mesh or texture used by
//!   more than one step is counted in each; `shares` names the other steps
//!   that share some of it. A `?` means a material's textures could not be
//!   read, which standard error explains.
//! - `gpu_ms`, `gpu_p95_ms`: the median and 95th percentile of the GPU time
//!   per frame, in milliseconds, with frames waited for. **This is the main
//!   result.**
//! - `net_ms`: `gpu_ms` less the empty frame's: the cost of the copies
//!   alone.
//! - `gap_ms`: the median time between the ends of consecutive frames when
//!   they run freely. When the GPU is the slowest part, it is the GPU's time
//!   per frame as a game would see it, and checks `gpu_ms`: it is usually
//!   a few percent more, since frames that run freely take a little longer
//!   on the GPU than frames waited for. When the CPU is slower, as for the
//!   empty frame and light loads, `gap_ms` is the CPU's time per frame
//!   instead, and says nothing about the GPU.
//! - `wall_ms`: the median time per frame on the clock, frames waited for,
//!   CPU work included.
//! - `frames`: how many frames were timed.
//!
//! ## Options
//!
//! - `--subject`, `--size`: as above. The sizes default to 0.04, 0.08,
//!   0.18, 0.35 and 0.5.
//! - `--layout spread|dense[,...]`: only these layouts; both by default.
//! - `--copies <n>`: draw exactly `n` copies in each layout, in the middle
//!   of the screen. When the screen can't hold that many at the layout's
//!   spacing, the grid is tightened until it can, so a spread layout then
//!   overlaps. Doubling `n` roughly doubles `net_ms`, except for very many
//!   triangles: oak game meshes took 3.7 times as long for 1024 copies (40
//!   million triangles) as for 512.
//! - `--frames <n>`: frames timed each way; 60 by default.

mod geometry;
mod gpu_timer;
mod metrics;
mod subjects;
mod timing;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bevy::app::ScheduleRunnerPlugin;
use bevy::camera::{ClearColorConfig, Hdr, RenderTarget};
use bevy::math::Mat3A;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::render::view::{DebandDither, Msaa, Tonemapping};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use procgena_core::chain::Step;
use procgena_core_bevy::instanced::{InstanceBatch, InstancedSlot, largest_scale};
use procgena_deadwood_bevy::DeadwoodPlugin;
use procgena_flora_bevy::{FloraFailed, FloraGenerating};
use procgena_impostor_bevy::{ImpostorPlugin, ImpostorSettings, ImpostorWrites};
use procgena_mushroom_bevy::MushroomPlugin;
use procgena_stone_bevy::StonePlugin;

use geometry::{Frame, VIEWS, View};
use subjects::Subject;
use timing::{Layout, TimeOptions, Timed, Timing};

/// The default sizes on screen, as shares of the screen's height.
const SIZES: [f32; 9] = [0.02, 0.04, 0.08, 0.12, 0.18, 0.25, 0.35, 0.5, 0.6];

/// How long a subject may take to build and bake before the run fails.
const LOAD_TIMEOUT: Duration = Duration::from_secs(600);

/// Frames drawn after the camera or step changes before a picture is taken.
const SETTLE_FRAMES: u32 = 4;

/// Frames drawn for each step before the first picture of a subject, so
/// every shader and pipeline it needs is ready.
const WARM_UP_FRAMES: u32 = 30;

/// The largest radius framed around a copy's centre, as a share of its
/// size (its bounding-sphere diameter).
const FRAME_RADIUS: f32 = 0.75;

/// The column names of the output, in order.
const COLUMNS: [&str; 17] = [
    "subject",
    "size",
    "view",
    "elevation",
    "azimuth",
    "baked",
    "candidate",
    "pixels",
    "distance",
    "cover",
    "overlap",
    "area",
    "edge_95",
    "brightness",
    "colour",
    "mesh_brightness",
    "candidate_brightness",
];

fn main() {
    let options = Options::parse(std::env::args().skip(1).collect());
    let timed = options.time.is_some();
    let columns: &[&str] = if timed { &timing::COLUMNS } else { &COLUMNS };
    println!("{}", columns.join("\t"));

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
            .set(RenderPlugin {
                synchronous_pipeline_compilation: true,
                ..default()
            })
            .disable::<WinitPlugin>(),
        ScheduleRunnerPlugin::run_loop(Duration::ZERO),
        // Added before the asset plugins, which then use it instead of
        // adding their own with no cache.
        ImpostorPlugin {
            settings: ImpostorSettings {
                cache_dir: options.cache.clone(),
                ..default()
            },
        },
        StonePlugin::default(),
        procgena_flora_bevy::FloraPlugin,
        DeadwoodPlugin {
            card_root: "assets/textures".into(),
            ..default()
        },
        MushroomPlugin::default(),
    ))
    .insert_resource(procgena_flora_bevy::FloraCardRoot("assets/textures".into()))
    .insert_resource(Forced(Step::Game))
    .insert_resource(Captured(None))
    .insert_resource(Run::new(options))
    .add_systems(Startup, setup)
    .add_systems(Update, drive)
    .add_systems(Last, force_step);
    // Register these materials so the comparison can find their textures, wait
    // for them to load and count them in the `--time` report.
    app.register_asset_reflect::<procgena_core_bevy::instanced::InstancedStandardMaterial>()
        .register_asset_reflect::<procgena_stone_bevy::StoneMaterial>()
        .register_asset_reflect::<procgena_deadwood_bevy::DeadwoodMaterial>()
        .register_asset_reflect::<procgena_mushroom_bevy::MushroomMaterial>()
        .register_asset_reflect::<procgena_impostor_bevy::ImpostorMaterial>();
    if timed {
        app.add_plugins(gpu_timer::GpuTimerPlugin);
    }
    app.run();
}

/// What to run, from the command line.
struct Options {
    subjects: Vec<Subject>,
    sizes: Vec<f32>,
    views: Vec<usize>,
    pictures: Option<PathBuf>,
    /// With `--cache`, the folder impostors are saved to and loaded from.
    cache: Option<PathBuf>,
    lights: Lights,
    /// With `--time`, what to time instead of comparing pictures.
    time: Option<TimeOptions>,
}

impl Options {
    /// Reads the options described in the module comment. Panics with a
    /// message on a bad option.
    fn parse(args: Vec<String>) -> Self {
        let mut options = Self {
            subjects: subjects::subjects(),
            sizes: SIZES.to_vec(),
            views: (0..VIEWS.len()).collect(),
            pictures: None,
            cache: None,
            lights: Lights::DEFAULT,
            time: None,
        };
        let mut time = TimeOptions {
            layouts: Layout::ALL.to_vec(),
            copies: None,
            frames: 60,
        };
        let (mut timed, mut sized) = (false, false);
        let mut args = args.into_iter();
        while let Some(flag) = args.next() {
            let mut value = || {
                args.next()
                    .unwrap_or_else(|| panic!("{flag} needs a value"))
            };
            match flag.as_str() {
                "--subject" => {
                    let names = value();
                    let all = subjects::subjects();
                    options.subjects = names
                        .split(',')
                        .map(|name| {
                            *all.iter()
                                .find(|s| s.name == name)
                                .unwrap_or_else(|| panic!("no subject called {name:?}"))
                        })
                        .collect();
                }
                "--size" => {
                    sized = true;
                    options.sizes = list(&value(), "--size");
                    assert!(
                        options.sizes.iter().all(|&s| s > 0.0 && s < 1.0),
                        "--size needs shares between 0 and 1"
                    );
                }
                "--view" => {
                    options.views = list(&value(), "--view");
                    assert!(
                        options.views.iter().all(|&v| v < VIEWS.len()),
                        "--view needs numbers below {}",
                        VIEWS.len()
                    );
                }
                "--pictures" => options.pictures = Some(value().into()),
                "--cache" => options.cache = Some(value().into()),
                "--sun" => {
                    options.lights.sun = list(&value(), "--sun")[0];
                    assert!(options.lights.sun >= 0.0, "--sun can't be negative");
                }
                "--ambient" => {
                    options.lights.ambient = list(&value(), "--ambient")[0];
                    assert!(options.lights.ambient >= 0.0, "--ambient can't be negative");
                }
                "--time" => timed = true,
                "--layout" => {
                    time.layouts = value()
                        .split(',')
                        .map(|name| {
                            Layout::named(name)
                                .unwrap_or_else(|| panic!("no layout called {name:?}"))
                        })
                        .collect();
                }
                "--copies" => {
                    let copies: usize = list(&value(), "--copies")[0];
                    assert!(copies > 0, "--copies needs at least 1");
                    time.copies = Some(copies);
                }
                "--frames" => {
                    time.frames = list(&value(), "--frames")[0];
                    assert!(time.frames >= 2, "--frames needs at least 2");
                }
                _ => panic!("unknown option {flag}; see the comment at the top of main.rs"),
            }
        }
        if timed {
            if !sized {
                options.sizes = timing::SIZES.to_vec();
            }
            options.time = Some(time);
        }
        options
    }
}

/// Parses a comma-separated list for `flag`.
fn list<T: std::str::FromStr>(text: &str, flag: &str) -> Vec<T> {
    text.split(',')
        .map(|v| {
            v.parse()
                .unwrap_or_else(|_| panic!("{flag}: {v:?} is not a number"))
        })
        .collect()
}

/// The step every copy is held at, by [`force_step`].
#[derive(Resource)]
struct Forced(Step);

/// The last picture taken, until [`drive`] takes it.
#[derive(Resource)]
struct Captured(Option<Image>);

/// The camera that takes every picture.
#[derive(Component)]
struct Lens;

/// Spawns the camera and the light, and stops the clock so nothing drawn
/// depends on time.
fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut time: ResMut<Time<Virtual>>,
    run: Res<Run>,
) {
    time.pause();
    let lights = run.options.lights;
    let image = images.add(target_image(16));
    commands.spawn((
        Lens,
        Camera3d::default(),
        Camera {
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
        RenderTarget::Image(image.into()),
        Tonemapping::None,
        DebandDither::Disabled,
        Msaa::Sample4,
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: lights.sun,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(30.0, 50.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(GlobalAmbientLight {
        brightness: lights.ambient,
        ..default()
    });
}

/// How brightly the pictures are lit.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lights {
    /// The sun's illuminance, in lux.
    sun: f32,
    /// The ambient light's brightness, in Bevy's units for
    /// `GlobalAmbientLight::brightness`.
    ambient: f32,
}

impl Lights {
    /// The lights used unless the options say otherwise.
    const DEFAULT: Self = Self {
        sun: 12_000.0,
        ambient: 600.0,
    };
}

/// A square picture of `pixels` per side for the camera to draw into: linear
/// floating point, so bright surfaces keep values above 1.
fn target_image(pixels: u32) -> Image {
    Image::new_target_texture(pixels, pixels, TextureFormat::Rgba16Float, None)
}

/// Holds every slot of every batch at the [`Forced`] step, writing only
/// when a chain differs, so batches the asset plugins replace (when a bake
/// finishes, or a stone's size is measured) are held again at once.
fn force_step(forced: Res<Forced>, mut batches: Query<&mut InstanceBatch>) {
    let chain = geometry::forced_chain(forced.0);
    for mut batch in &mut batches {
        if batch.slots.iter().all(|slot| slot.chain == chain) {
            continue;
        }
        let slots: Vec<InstancedSlot> = batch
            .slots
            .iter()
            .map(|slot| InstancedSlot {
                chain,
                ..slot.clone()
            })
            .collect();
        batch.slots = slots.into();
    }
}

/// One picture in a subject's plan.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shot {
    size: f32,
    view: usize,
    kind: ShotKind,
    /// Whether the picture only warms up the pipelines and is thrown away.
    warm_up: bool,
}

/// What a [`Shot`] draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShotKind {
    /// The game mesh: the reference every other picture is compared with.
    Game,
    /// The game mesh, with the camera moved sideways by half a pixel.
    Shifted,
    Lower,
    Impostor,
}

impl ShotKind {
    /// Every kind, in the order the pictures of one size and view are
    /// taken; the reference comes first.
    const ALL: [Self; 4] = [Self::Game, Self::Shifted, Self::Lower, Self::Impostor];

    /// The step the copy is drawn at.
    fn step(self) -> Step {
        match self {
            Self::Game | Self::Shifted => Step::Game,
            Self::Lower => Step::Lower,
            Self::Impostor => Step::Impostor,
        }
    }

    /// The `candidate` column for this kind, or `None` for the reference.
    fn column(self) -> Option<&'static str> {
        match self {
            Self::Game => None,
            Self::Shifted => Some("noise_floor"),
            Self::Lower => Some("lower"),
            Self::Impostor => Some("impostor"),
        }
    }
}

/// Where the copy is and how large, read from its batch.
#[derive(Clone, Copy, Debug)]
struct Placed {
    /// The centre the camera looks at, in World space.
    centre: Vec3,
    /// A radius around `centre` that holds the whole copy, in metres.
    radius: f32,
    /// The copy's size for choosing steps, in World metres, its Batch's scale
    /// included.
    size: f32,
}

/// Where the run is.
#[derive(Resource)]
struct Run {
    options: Options,
    /// The next subject to run, as an index into `options.subjects`.
    next_subject: usize,
    phase: Phase,
    /// How many runs ended with an error.
    failed: bool,
}

enum Phase {
    /// About to spawn the next subject, or to exit when none is left.
    Start,
    /// Waiting for the subject's specimen and impostor.
    Loading {
        subject: Subject,
        entity: Entity,
        since: Instant,
        /// With `--cache`, the files in the cache folder when the subject
        /// was spawned.
        cached_before: Option<BTreeSet<PathBuf>>,
    },
    /// Taking the subject's pictures.
    Shooting(Box<Shooting>),
    /// Timing the subject's steps, with `--time`.
    Timing(Box<Timing>),
}

/// The pictures of one subject.
struct Shooting {
    subject: Subject,
    entity: Entity,
    copy: Placed,
    /// Each view's angle from the nearest baked impostor view, in degrees,
    /// by view number; `None` when the subject has no impostor settings.
    clearances: Vec<Option<f32>>,
    plan: Vec<Shot>,
    /// The shot being taken, as an index into `plan`.
    next: usize,
    /// Frames since the shot was set up.
    frames: u32,
    /// The pictures of the current size and view so far, by kind.
    pictures: Vec<Vec<f32>>,
    /// The frame of the current size.
    frame: Frame,
    /// The current picture's target, replaced when the size changes.
    target: Option<(u32, Handle<Image>)>,
    started: Instant,
}

impl Run {
    fn new(options: Options) -> Self {
        Self {
            options,
            next_subject: 0,
            phase: Phase::Start,
            failed: false,
        }
    }

    /// Every shot for one subject: a warm-up of each step, then the four
    /// pictures of each size and view.
    fn plan(&self) -> Vec<Shot> {
        let first = Shot {
            size: self.options.sizes[0],
            view: self.options.views[0],
            kind: ShotKind::Game,
            warm_up: true,
        };
        let mut plan: Vec<Shot> = ShotKind::ALL
            .into_iter()
            .map(|kind| Shot { kind, ..first })
            .collect();
        for &size in &self.options.sizes {
            for &view in &self.options.views {
                for kind in ShotKind::ALL {
                    plan.push(Shot {
                        size,
                        view,
                        kind,
                        warm_up: false,
                    });
                }
            }
        }
        plan
    }
}

/// Runs the subjects one after another: spawns each, waits for it, takes
/// its pictures and prints its rows, then exits.
fn drive(world: &mut World) {
    let mut run = world.remove_resource::<Run>().expect("the run");
    let phase = std::mem::replace(&mut run.phase, Phase::Start);
    run.phase = match step(world, &mut run, phase) {
        Ok(phase) => phase,
        Err(message) => {
            error!("{message}");
            run.failed = true;
            world.write_message(AppExit::error());
            Phase::Start
        }
    };
    world.insert_resource(run);
}

/// Every file under `folder`, or none if it doesn't exist yet.
fn cache_files(folder: &Path) -> BTreeSet<PathBuf> {
    let mut files = BTreeSet::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else {
                files.insert(path);
            }
        }
    }
    files
}

/// Says on standard error whether `subject`'s impostor was baked or loaded
/// from the cache, judged by whether its bake added files to the cache
/// folder listed in `cached_before`.
fn report_cache(subject: Subject, options: &Options, cached_before: Option<&BTreeSet<PathBuf>>) {
    let name = subject.name;
    if subject.kind == "flora" {
        if options.cache.is_some() {
            info!("{name}: Flora bakes its own impostor, without --cache");
        }
        return;
    }
    let (Some(folder), Some(before)) = (&options.cache, cached_before) else {
        info!("{name}: impostor baked (no --cache)");
        return;
    };
    let added = cache_files(folder).difference(before).count();
    if added == 0 {
        info!("{name}: impostor loaded from {}", folder.display());
    } else {
        info!(
            "{name}: impostor baked, and saved to {} ({added} files)",
            folder.display()
        );
    }
}

/// Advances the run by one frame from `phase`, returning the next phase.
fn step(world: &mut World, run: &mut Run, phase: Phase) -> Result<Phase, String> {
    match phase {
        Phase::Start => {
            let Some(&subject) = run.options.subjects.get(run.next_subject) else {
                world.write_message(if run.failed {
                    AppExit::error()
                } else {
                    AppExit::Success
                });
                return Ok(Phase::Start);
            };
            run.next_subject += 1;
            info!("{}: building and baking", subject.name);
            let cached_before = run.options.cache.as_deref().map(cache_files);
            let entity = subject.spawn(world)?;
            Ok(Phase::Loading {
                subject,
                entity,
                since: Instant::now(),
                cached_before,
            })
        }
        Phase::Loading {
            subject,
            entity,
            since,
            cached_before,
        } => {
            if let Some(failed) = world.query::<&FloraFailed>().iter(world).next() {
                return Err(format!(
                    "{}: flora generation failed: {}",
                    subject.name, failed.0
                ));
            }
            let ready = world
                .query::<&FloraGenerating>()
                .iter(world)
                .next()
                .is_none()
                && read_slot(world)?
                    .is_some_and(|(_, slot, _)| slot.impostor && timing::textures_loaded(world, &slot))
                // With a cache, wait until every bake is saved, so the files
                // show whether this subject's impostor was baked.
                && (cached_before.is_none() || world.resource::<ImpostorWrites>().pending() == 0);
            if !ready {
                if since.elapsed() > LOAD_TIMEOUT {
                    return Err(format!(
                        "{}: the impostor was not baked within {} seconds",
                        subject.name,
                        LOAD_TIMEOUT.as_secs()
                    ));
                }
                return Ok(Phase::Loading {
                    subject,
                    entity,
                    since,
                    cached_before,
                });
            }
            report_cache(subject, &run.options, cached_before.as_ref());
            let (copy, slot, linear) = read_slot(world)?.expect("ready");
            info!(
                "{}: ready after {:.1} s, {:.2} m across",
                subject.name,
                since.elapsed().as_secs_f32(),
                copy.size
            );
            if let Some(time) = &run.options.time {
                return Ok(Phase::Timing(Box::new(Timing::new(
                    subject,
                    entity,
                    copy,
                    slot,
                    linear,
                    &run.options.sizes,
                    time,
                ))));
            }
            // How far each view is from the impostor's baked views, seen in
            // the copy's own coordinates, since placement may turn it.
            let to_copy = linear.inverse();
            let clearances: Vec<Option<f32>> = VIEWS
                .iter()
                .map(|view| {
                    let settings = subject.bake_settings()?;
                    let direction = Vec3::from(to_copy * Vec3A::from(view.direction()));
                    Some(geometry::baked_clearance(direction, &settings))
                })
                .collect();
            for &v in &run.options.views {
                if let Some(c) = clearances[v].filter(|&c| c < geometry::MIN_BAKED_CLEARANCE) {
                    warn!(
                        "{} view {v} is {c:.1} degrees from a baked impostor view",
                        subject.name
                    );
                }
            }
            Ok(Phase::Shooting(Box::new(Shooting {
                subject,
                entity,
                copy,
                clearances,
                plan: run.plan(),
                next: 0,
                frames: 0,
                pictures: Vec::new(),
                frame: Frame {
                    pixels: 0,
                    fov: 0.0,
                },
                target: None,
                started: Instant::now(),
            })))
        }
        Phase::Shooting(mut shooting) => {
            if shoot(world, run, &mut shooting)? {
                info!(
                    "{}: done in {:.1} s",
                    shooting.subject.name,
                    shooting.started.elapsed().as_secs_f32()
                );
                world.despawn(shooting.entity);
                return Ok(Phase::Start);
            }
            Ok(Phase::Shooting(shooting))
        }
        Phase::Timing(mut timing) => {
            let time = run.options.time.as_ref().expect("timing options");
            if timing.advance(world, time)? {
                info!(
                    "{}: timed in {:.1} s",
                    timing.subject.name,
                    timing.started.elapsed().as_secs_f32()
                );
                world.despawn(timing.entity);
                return Ok(Phase::Start);
            }
            Ok(Phase::Timing(timing))
        }
    }
}

/// The copy of the subject, and whether its impostor is baked, or `None`
/// while no batch draws it yet.
///
/// # Errors
///
/// Returns a message when more than one copy is drawn.
fn read_copy(world: &mut World) -> Result<Option<(Placed, bool)>, String> {
    Ok(read_slot(world)?.map(|(placed, slot, _)| (placed, slot.impostor)))
}

/// The copy of the subject, the slot that draws it, and the rotation and
/// scale it is placed with (in World space), or `None` while no batch draws
/// it yet. Batches of [`Timed`] copies are left out.
///
/// # Errors
///
/// Returns a message when more than one copy is drawn.
fn read_slot(world: &mut World) -> Result<Option<(Placed, InstancedSlot, Mat3A)>, String> {
    let mut found = None;
    let mut count = 0;
    let mut batches = world.query_filtered::<(&InstanceBatch, &GlobalTransform), Without<Timed>>();
    for (batch, transform) in batches.iter(world) {
        let copies = batch.copies.listed();
        for copy in copies.ok_or("the subject's copies are only on the GPU")? {
            count += 1;
            let Some(slot) = batch.slots.get(copy.slot as usize) else {
                continue;
            };
            let placed = transform.affine() * copy.transform;
            let (centre, radius) = slot.bounds;
            let scale = placed.to_scale_rotation_translation().0.abs().max_element();
            let size = copy.size * largest_scale(&transform.affine());
            // The slot's bounds are generous (stone pools use one bound for
            // every rock, centred on the rock's foot), so the copy's own
            // diameter limits the radius. A copy that still pokes out of
            // the picture fails `check_picture`.
            found = Some((
                Placed {
                    centre: placed.transform_point3(centre),
                    radius: (radius * scale).min(FRAME_RADIUS * size),
                    size,
                },
                slot.clone(),
                placed.matrix3,
            ));
        }
    }
    if count > 1 {
        return Err(format!("expected one copy, found {count}"));
    }
    Ok(found)
}

/// Takes the next picture of `shooting`, one frame at a time. Returns true
/// when every picture is taken.
fn shoot(world: &mut World, run: &Run, shooting: &mut Shooting) -> Result<bool, String> {
    let Some(&shot) = shooting.plan.get(shooting.next) else {
        return Ok(true);
    };

    // Set up the camera and step on the shot's first frame.
    if shooting.frames == 0 {
        set_up(world, shooting, shot)?;
    }
    shooting.frames += 1;
    let settle = if shot.warm_up {
        WARM_UP_FRAMES
    } else {
        SETTLE_FRAMES
    };
    if shooting.frames < settle {
        return Ok(false);
    }
    if shooting.frames == settle {
        let target = shooting.target.as_ref().expect("a target").1.clone();
        world.spawn(Screenshot::image(target)).observe(
            |captured: On<ScreenshotCaptured>, mut slot: ResMut<Captured>| {
                slot.0 = Some(captured.image.clone());
            },
        );
        return Ok(false);
    }
    let Some(image) = world.resource_mut::<Captured>().0.take() else {
        return Ok(false);
    };

    // Keep the picture, and once a size and view has all four, compare.
    shooting.frames = 0;
    shooting.next += 1;
    if shot.warm_up {
        return Ok(false);
    }
    let pixels = shooting.frame.pixels;
    let data = linear_pixels(&image, pixels)?;
    check_picture(shooting.subject, shot, pixels, &data)?;
    shooting.pictures.push(data);
    if shot.kind == ShotKind::Impostor {
        let pictures = std::mem::take(&mut shooting.pictures);
        report(shooting, shot, &pictures)?;
        if let Some(folder) = &run.options.pictures
            && shot.view == run.options.views[0]
        {
            save_pictures(folder, shooting.subject, shot.size, pixels, &pictures)?;
        }
    }
    Ok(false)
}

/// Points the camera for `shot` and holds the copy at its step.
fn set_up(world: &mut World, shooting: &mut Shooting, shot: Shot) -> Result<(), String> {
    world.resource_mut::<Forced>().0 = shot.kind.step();

    // The copy's size can change once the GPU measures it, so read it again.
    if let Some((copy, _)) = read_copy(world)? {
        shooting.copy = copy;
    }
    let copy = shooting.copy;
    let distance = geometry::distance_for(copy.size, shot.size);
    shooting.frame = geometry::frame(distance, copy.radius).ok_or_else(|| {
        format!(
            "{}: at size {} the camera is inside the copy",
            shooting.subject.name, shot.size
        )
    })?;
    let pixels = shooting.frame.pixels;

    // A new target when the picture's size changes.
    if shooting.target.as_ref().is_none_or(|(p, _)| *p != pixels) {
        let handle = world
            .resource_mut::<Assets<Image>>()
            .add(target_image(pixels));
        shooting.target = Some((pixels, handle));
    }
    let target = shooting.target.as_ref().expect("a target").1.clone();

    // The camera, moved sideways by half a pixel for the noise floor.
    let view: View = VIEWS[shot.view];
    let eye = copy.centre + view.direction() * distance;
    let mut transform = Transform::from_translation(eye).looking_at(copy.centre, Vec3::Y);
    if shot.kind == ShotKind::Shifted {
        transform.translation += transform.right() * geometry::half_pixel(distance);
    }
    let projection = Projection::Perspective(PerspectiveProjection {
        fov: shooting.frame.fov,
        aspect_ratio: 1.0,
        near: (distance - 2.0 * copy.radius).max(distance * 0.01),
        far: distance + 2.0 * copy.radius,
        ..default()
    });
    let camera = world
        .query_filtered::<Entity, With<Lens>>()
        .single(world)
        .expect("one camera");
    // `Hdr` keeps the drawing in floating point up to the target; without
    // it, Bevy draws into an 8-bit texture first and clips at 1.
    world.entity_mut(camera).insert((
        transform,
        projection,
        RenderTarget::Image(target.into()),
        Hdr,
    ));
    Ok(())
}

/// The pixels of a captured `Rgba16Float` picture `pixels` square, as
/// linear premultiplied RGBA values, row by row.
fn linear_pixels(image: &Image, pixels: u32) -> Result<Vec<f32>, String> {
    let size = image.texture_descriptor.size;
    if (size.width, size.height) != (pixels, pixels) {
        return Err(format!(
            "a {pixels} x {pixels} picture came back {} x {}",
            size.width, size.height
        ));
    }
    let mut rgba = Vec::with_capacity((pixels * pixels * 4) as usize);
    for y in 0..pixels {
        for x in 0..pixels {
            let colour = image
                .get_color_at(x, y)
                .map_err(|e| format!("reading the picture: {e}"))?
                .to_linear();
            rgba.extend([colour.red, colour.green, colour.blue, colour.alpha]);
        }
    }
    Ok(rgba)
}

/// Checks that a picture means what `metrics::Picture` expects: colours
/// premultiplied by coverage, and the copy wholly inside the picture.
fn check_picture(subject: Subject, shot: Shot, pixels: u32, rgba: &[f32]) -> Result<(), String> {
    let what = format!(
        "{} size {} view {} {:?}",
        subject.name, shot.size, shot.view, shot.kind
    );
    let n = pixels as usize;
    let mut covered = 0usize;
    let mut coloured_but_empty = 0usize;
    let mut on_border = 0usize;
    // Luminance of fully covered pixels, and of partly covered ones with
    // their coverage divided out.
    let (mut full, mut partial) = (Vec::new(), Vec::new());
    for (i, px) in rgba.as_chunks::<4>().0.iter().enumerate() {
        let alpha = metrics::alpha_255(px[3]);
        if alpha == 0 {
            if px[..3].iter().any(|&v| v > 1.0 / 255.0) {
                coloured_but_empty += 1;
            }
            continue;
        }
        covered += 1;
        let luminance = 0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2];
        if alpha == 255 {
            full.push(luminance);
        } else {
            partial.push(luminance / px[3]);
        }
        let (x, y) = (i % n, i / n);
        if x == 0 || y == 0 || x + 1 == n || y + 1 == n {
            on_border += 1;
        }
    }
    if covered == 0 {
        return Err(format!("{what}: the picture is empty"));
    }
    if on_border > 0 {
        return Err(format!(
            "{what}: the copy reaches the picture's edge ({on_border} pixels), so it is cut off"
        ));
    }
    if coloured_but_empty * 1000 > covered {
        return Err(format!(
            "{what}: {coloured_but_empty} uncovered pixels have colour, so the picture was not \
             cleared to transparent black"
        ));
    }

    // Straight colours make partly covered pixels, once their coverage is
    // divided out, about twice as bright as fully covered ones; premultiplied
    // colours make them about as bright. Colours have no upper limit, so
    // this compares the two kinds of pixel rather than colour with alpha.
    // Lighting also makes them differ, so it only warns, and only on
    // pictures with enough of both kinds of pixel for the medians to mean
    // something (an impostor has only a pixel or two partly covered); a
    // wrongly set up target would warn on every picture.
    let median = |values: &mut Vec<f32>| {
        values.sort_by(f32::total_cmp);
        values[values.len() / 2]
    };
    if full.len() >= 100 && partial.len() >= 100 {
        let (full, partial) = (median(&mut full), median(&mut partial));
        if partial > 1.5 * full + 1.0 / 255.0 {
            warn!(
                "{what}: partly covered pixels are {:.2} times as bright as fully covered \
                 ones once their coverage is divided out; is the picture premultiplied?",
                partial / full
            );
        }
    }
    Ok(())
}

/// Prints the rows of one size and view: each candidate against the game
/// mesh.
fn report(shooting: &Shooting, shot: Shot, pictures: &[Vec<f32>]) -> Result<(), String> {
    let pixels = shooting.frame.pixels;
    let picture = |rgba| metrics::Picture {
        width: pixels,
        height: pixels,
        rgba,
    };
    let reference = picture(&pictures[0]);
    let cover: f64 = pictures[0]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|px| f64::from(metrics::alpha_255(px[3])) / 255.0)
        .sum();
    let view = VIEWS[shot.view];
    let distance = geometry::distance_for(shooting.copy.size, shot.size);
    for (kind, rgba) in ShotKind::ALL.into_iter().zip(pictures).skip(1) {
        let d = metrics::compare(&reference, &picture(rgba)).ok_or_else(|| {
            format!(
                "{} size {} view {}: no measure for {:?}",
                shooting.subject.name, shot.size, shot.view, kind
            )
        })?;
        let optional = |v: Option<f32>| v.map_or("-".to_owned(), |v| format!("{v:.4}"));
        println!(
            "{}\t{}\t{}\t{}\t{:.1}\t{}\t{}\t{}\t{:.2}\t{:.1}\t{:.4}\t{:.4}\t{}\t{}\t{}\t{:.4}\t{:.4}",
            shooting.subject.name,
            shot.size,
            shot.view,
            view.elevation,
            view.azimuth,
            shooting.clearances[shot.view].map_or("-".to_owned(), |c| format!("{c:.1}")),
            kind.column().expect("a candidate"),
            pixels,
            distance,
            cover,
            d.overlap,
            d.area,
            optional(d.edge_95),
            optional(d.brightness),
            optional(d.colour),
            d.reference_brightness,
            d.candidate_brightness,
        );
    }
    Ok(())
}

/// Saves the game mesh, the lower mesh and the impostor side by side over
/// grey, as `<subject>_<size>.png` in `folder`.
fn save_pictures(
    folder: &std::path::Path,
    subject: Subject,
    size: f32,
    pixels: u32,
    pictures: &[Vec<f32>],
) -> Result<(), String> {
    // Grey in linear light, and the sRGB encoding back from linear.
    const GREY: f32 = 0.18;
    let encode = |linear: f32| {
        let v = if linear <= 0.003_130_8 {
            linear * 12.92
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        };
        (v.clamp(0.0, 1.0) * 255.0).round() as u8
    };

    // Mesh, lower mesh and impostor; the noise floor picture is left out.
    let shown = [&pictures[0], &pictures[2], &pictures[3]];
    let n = pixels as usize;
    let width = n * shown.len();
    let mut rgba = vec![255u8; width * n * 4];
    for (column, picture) in shown.iter().enumerate() {
        for y in 0..n {
            for x in 0..n {
                let from = (y * n + x) * 4;
                let to = (y * width + column * n + x) * 4;
                let a = picture[from + 3];
                for c in 0..3 {
                    // Values above 1 clip, as on an ordinary screen.
                    rgba[to + c] = encode(picture[from + c] + GREY * (1.0 - a));
                }
            }
        }
    }

    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let path = folder.join(format!("{}_{size}.png", subject.name));
    let image = Image::new(
        bevy::render::render_resource::Extent3d {
            width: width as u32,
            height: pixels,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        default(),
    );
    image
        .try_into_dynamic()
        .map_err(|e| format!("{}: {e}", path.display()))?
        .save(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(())
}
