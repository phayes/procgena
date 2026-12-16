//! Compares impostors and lower meshes with the game mesh they stand in
//! for, to find out how close to the camera each can be used before it
//! shows.
//!
//! ```bash
//! cargo run -p procgena_biome_bevy --features gpu --example impostor_compare -- --pictures <folder>
//! ```
//!
//! The workspace's dev profile is already optimised; a full run of three
//! subjects takes about a minute on an Apple M1 Max.
//!
//! Every asset is drawn as its game mesh when large on screen, then as a
//! coarser lower mesh, then as an impostor: a picture of the game mesh baked
//! from a few dozen directions and drawn on a flat card (see
//! `procgena_core::chain`). This tool places one copy of each subject, draws
//! it from the same camera at each step in turn, and measures how much the
//! lower mesh and the impostor differ from the game mesh. It opens no
//! window, but needs a GPU.
//!
//! Stones here come from a GPU pool (`StonePool`), the way an Ecotope draws
//! them with the `gpu` feature. An Ecotope built without that feature builds
//! its rocks on the CPU instead, through different code.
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
//!   the golden angle, so they are unlikely to line up with the directions
//!   an impostor was baked from, and the impostor is usually seen between
//!   its baked views, as in a game. This is not checked against the baked
//!   directions.
//! - The picture is cleared to transparent black, with no ground, sky, fog,
//!   bloom, tone mapping or shadows; one fixed sun and ambient light light
//!   it, and nothing depends on time. The same build draws the same
//!   pictures. Flora builds its meshes in a slightly different triangle
//!   order each run, so its `brightness` and `colour` can change in the
//!   fourth decimal between runs; stones repeat exactly.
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
//! - `brightness`: the candidate's mean brightness over its covered area
//!   divided by the game mesh's. Below 1 it looks darker.
//! - `colour`: the mean colour difference where both cover a pixel, from 0
//!   (the same) to 1 (black against white).
//!
//! A `-` means the measure does not apply (see `metrics::Difference`).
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
//!   by side, from the first view run, over grey.
//!
//! The first run of a subject builds its specimen and bakes its impostor,
//! which can take a minute in a release build.

mod geometry;
mod metrics;
mod subjects;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use bevy::app::ScheduleRunnerPlugin;
use bevy::camera::{ClearColorConfig, RenderTarget};
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::render::view::{DebandDither, Msaa, Tonemapping};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use procgena_core::chain::Step;
use procgena_core_bevy::instanced::{InstanceBatch, InstancedSlot};
use procgena_flora_bevy::{FloraFailed, FloraGenerating};
use procgena_stone_bevy::StonePlugin;

use geometry::{Frame, VIEWS, View};
use subjects::Subject;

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
const COLUMNS: [&str; 14] = [
    "subject",
    "size",
    "view",
    "elevation",
    "azimuth",
    "candidate",
    "pixels",
    "distance",
    "cover",
    "overlap",
    "area",
    "edge_95",
    "brightness",
    "colour",
];

fn main() {
    let options = Options::parse(std::env::args().skip(1).collect());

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
        StonePlugin::default(),
        procgena_flora_bevy::FloraPlugin,
    ))
    .insert_resource(procgena_flora_bevy::FloraCardRoot(
        "tree/assets/textures".into(),
    ))
    .insert_resource(Forced(Step::Game))
    .insert_resource(Captured(None))
    .insert_resource(Run::new(options))
    .add_systems(Startup, setup)
    .add_systems(Update, drive)
    .add_systems(Last, force_step)
    .run();
}

/// What to run, from the command line.
struct Options {
    subjects: Vec<Subject>,
    sizes: Vec<f32>,
    views: Vec<usize>,
    pictures: Option<PathBuf>,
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
        };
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
                _ => panic!("unknown option {flag}; see the comment at the top of main.rs"),
            }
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
) {
    time.pause();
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
            illuminance: 12_000.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(30.0, 50.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(GlobalAmbientLight {
        brightness: 600.0,
        ..default()
    });
    println!("{}", COLUMNS.join("\t"));
}

/// A square picture of `pixels` per side for the camera to draw into.
fn target_image(pixels: u32) -> Image {
    Image::new_target_texture(pixels, pixels, TextureFormat::Rgba8UnormSrgb, None)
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
    /// The copy's size for choosing steps (`InstancedCopy::size`).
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
    },
    /// Taking the subject's pictures.
    Shooting(Box<Shooting>),
}

/// The pictures of one subject.
struct Shooting {
    subject: Subject,
    entity: Entity,
    copy: Placed,
    plan: Vec<Shot>,
    /// The shot being taken, as an index into `plan`.
    next: usize,
    /// Frames since the shot was set up.
    frames: u32,
    /// The pictures of the current size and view so far, by kind.
    pictures: Vec<Vec<u8>>,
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
            let entity = subject.spawn(world)?;
            Ok(Phase::Loading {
                subject,
                entity,
                since: Instant::now(),
            })
        }
        Phase::Loading {
            subject,
            entity,
            since,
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
                && read_copy(world)?.is_some_and(|(_, baked)| baked);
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
                });
            }
            let (copy, _) = read_copy(world)?.expect("ready");
            info!(
                "{}: ready after {:.1} s, {:.2} m across",
                subject.name,
                since.elapsed().as_secs_f32(),
                copy.size
            );
            Ok(Phase::Shooting(Box::new(Shooting {
                subject,
                entity,
                copy,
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
    }
}

/// The copy of the subject, and whether its impostor is baked, or `None`
/// while no batch draws it yet.
///
/// # Errors
///
/// Returns a message when more than one copy is drawn.
fn read_copy(world: &mut World) -> Result<Option<(Placed, bool)>, String> {
    let mut found = None;
    let mut count = 0;
    let mut batches = world.query::<(&InstanceBatch, &GlobalTransform)>();
    for (batch, transform) in batches.iter(world) {
        for copy in batch.copies.iter() {
            count += 1;
            let Some(slot) = batch.slots.get(copy.slot as usize) else {
                continue;
            };
            let placed = transform.affine() * copy.transform;
            let (centre, radius) = slot.bounds;
            let scale = placed.to_scale_rotation_translation().0.abs().max_element();
            // The slot's bounds are generous (stone pools use one bound for
            // every rock, centred on the rock's foot), so the copy's own
            // diameter limits the radius. A copy that still pokes out of
            // the picture fails `check_picture`.
            found = Some((
                Placed {
                    centre: placed.transform_point3(centre),
                    radius: (radius * scale).min(FRAME_RADIUS * copy.size),
                    size: copy.size,
                },
                slot.impostor,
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
    let data = image.data.ok_or("the picture has no pixels")?;
    if data.len() != (pixels * pixels * 4) as usize {
        return Err(format!(
            "a {pixels} x {pixels} picture came back with {} bytes",
            data.len()
        ));
    }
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
    world
        .entity_mut(camera)
        .insert((transform, projection, RenderTarget::Image(target.into())));
    Ok(())
}

/// Checks that a picture means what `metrics::Picture` expects: colours
/// premultiplied by coverage, and the copy wholly inside the picture.
fn check_picture(subject: Subject, shot: Shot, pixels: u32, rgba: &[u8]) -> Result<(), String> {
    let what = format!(
        "{} size {} view {} {:?}",
        subject.name, shot.size, shot.view, shot.kind
    );
    let n = pixels as usize;
    let mut covered = 0usize;
    let mut not_premultiplied = 0usize;
    let mut on_border = 0usize;
    for (i, px) in rgba.as_chunks::<4>().0.iter().enumerate() {
        let alpha = px[3];
        if alpha == 0 {
            if px[..3].iter().any(|&v| v > 1) {
                not_premultiplied += 1;
            }
            continue;
        }
        covered += 1;
        // A premultiplied colour channel never exceeds its alpha in linear
        // light; allow for rounding.
        let a = f32::from(alpha) / 255.0;
        if px[..3].iter().any(|&v| srgb_to_linear(v) > a + 2.0 / 255.0) {
            not_premultiplied += 1;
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
    if not_premultiplied * 1000 > covered {
        return Err(format!(
            "{what}: {not_premultiplied} of {covered} pixels are brighter than their coverage \
             allows, so the picture is not premultiplied"
        ));
    }
    Ok(())
}

/// Decodes an sRGB byte to linear light.
fn srgb_to_linear(v: u8) -> f32 {
    let v = f32::from(v) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Prints the rows of one size and view: each candidate against the game
/// mesh.
fn report(shooting: &Shooting, shot: Shot, pictures: &[Vec<u8>]) -> Result<(), String> {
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
        .map(|px| f64::from(px[3]) / 255.0)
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
            "{}\t{}\t{}\t{}\t{:.1}\t{}\t{}\t{:.2}\t{:.1}\t{:.4}\t{:.4}\t{}\t{}\t{}",
            shooting.subject.name,
            shot.size,
            shot.view,
            view.elevation,
            view.azimuth,
            kind.column().expect("a candidate"),
            pixels,
            distance,
            cover,
            d.overlap,
            d.area,
            optional(d.edge_95),
            optional(d.brightness),
            optional(d.colour),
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
    pictures: &[Vec<u8>],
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
                let a = f32::from(picture[from + 3]) / 255.0;
                for c in 0..3 {
                    let linear = srgb_to_linear(picture[from + c]) + GREY * (1.0 - a);
                    rgba[to + c] = encode(linear);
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
