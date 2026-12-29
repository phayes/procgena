//! Compare LODlets presets across a whole biome. The benchmark reports median
//! CPU and GPU timings in milliseconds for each view. To save a picture of each
//! variant, set `LODLETS_IMAGES` to an existing folder.
//!
//! ```sh
//! PROCGENA_PROJECT=~/Documents/procgena/default \
//! PROCGENA_BIOME=mountains_updated \
//! LODLETS_VIEWS="far:zoom=1;near:zoom=64,pitch=0.2" \
//! LODLETS_VARIANTS="max;low;big:voxel_size=3,voxel_switch=2" \
//! LODLETS_IMAGES=folder \
//! cargo test --release -p procgena --bins -- \
//!     --ignored --nocapture compare_settings
//! ```
//!
//! Separate views and variants with semicolons. Give each a name and optionally
//! append numeric settings, as in `near:zoom=64,pitch=0.2`. Use `high`,
//! `medium` or `low` as the variant name, optionally followed by `+` and a
//! label, to start from that preset. Other names use Max. Add `empty=1` to
//! measure the terrain alone.
use super::*;
use crate::preview::{
    Preview, lodlets,
    render::{Pick, Quality},
    terrain,
};
use ::lodlets::ViewQuality;
use lodlets_wgpu::draw::FrameSettings;
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

fn setting(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_owned())
}

/// Reads a name and optional comma-separated settings after a colon. Panics if
/// a non-empty setting lacks `=` or its value is not a number.
fn parse(text: &str) -> (&str, Vec<(&str, f32)>) {
    let (name, rest) = text.split_once(':').unwrap_or((text, ""));
    let pairs = rest.split(',').filter(|own| !own.is_empty()).map(|own| {
        let (key, value) = own.split_once('=').expect("key=value");
        (key.trim(), value.trim().parse().expect("a number"))
    });
    (name.trim(), pairs.collect())
}

/// Applies overrides to the preset named before the first `+`. Names other than
/// `high`, `medium` and `low` select Max. Panics on malformed or unknown
/// settings.
fn tuned(text: &str) -> FrameSettings {
    let (name, pairs) = parse(text);
    let mut quality = match name.split('+').next().unwrap() {
        "low" => ViewQuality::LOW,
        "medium" => ViewQuality::MEDIUM,
        "high" => ViewQuality::HIGH,
        _ => ViewQuality::MAX,
    };
    let mut settings = FrameSettings {
        quality,
        sharpness: 0.,
        skip_hidden: true,
        paint: false,
        store_shadows: false,
        crowds: true,
        voxel_passes: Some(1),
        list_bytes: 64 << 20,
    };
    for (key, value) in pairs {
        match key {
            "voxel_switch" => quality.voxel_switch = value,
            "far_switch" => quality.far_switch = value,
            "triangle_error" => quality.triangle_error = value,
            "voxel_size" => quality.voxel_size = value,
            "fade_out" => quality.fade_out = value,
            "shadow_triangle_error" => quality.shadow_triangle_error = value,
            "shadow_voxel_size" => quality.shadow_voxel_size = value,
            "skip_hidden" => settings.skip_hidden = value > 0.,
            "passes" => settings.voxel_passes = Some(value as usize),
            "crowds" => settings.crowds = value > 0.,
            "empty" => (),
            "shadow_switch" => quality.shadow_switch = value,
            "paint" => settings.paint = value > 0.,
            _ => panic!("unknown setting {key}"),
        }
    }
    settings.quality = quality.checked();
    settings
}

fn view_of(pairs: &[(&str, f32)]) -> View {
    let mut view = View {
        pitch: 0.6,
        quality: Quality::Max,
        grid: false,
        ..Default::default()
    };
    for &(key, value) in pairs {
        match key {
            "zoom" => view.zoom = value,
            "pitch" => view.pitch = value,
            "yaw" => view.yaw = value,
            "x" => view.pan[0] = value,
            "y" => view.pan[1] = value,
            _ => panic!("unknown view setting {key}"),
        }
    }
    view
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

#[test]
#[ignore = "a benchmark that requires a GPU and full regional placement"]
fn compare_settings() {
    let folder = std::env::var_os("LODLETS_IMAGES").map(PathBuf::from);
    let views = setting("LODLETS_VIEWS", "z4:zoom=4;z16:zoom=16;z64:zoom=64");
    let variants = setting("LODLETS_VARIANTS", "max;high;medium;low");
    let variants: Vec<&str> = variants.split(';').collect();
    let frames: usize = setting("LODLETS_FRAMES", "15").parse().unwrap();
    let rounds: usize = setting("LODLETS_ROUNDS", "2").parse().unwrap();
    let name = setting("PROCGENA_BIOME", "pine_glade");
    let root = std::env::var_os("PROCGENA_PROJECT").map(PathBuf::from);
    let mut library = crate::studio::StudioLibrary::open(root.as_deref());
    let kind = crate::recipes::BIOME;
    let spec = library.open_key(kind, &name, root.is_none());
    let subject = Subject::alone(spec.current.clone());

    // Populate the region and wait for the models to load before timing frames.
    let start = Instant::now();
    let biomes = subject.biomes().unwrap();
    let region = Region::new(&biomes).unwrap();
    let tiles = Arc::new(Tiles::populate(&biomes, &region, &AtomicBool::new(false)).unwrap());
    let survey = Survey::sample(region.clone(), &biomes, Window::default(), false).unwrap();
    let survey = Arc::new(survey);
    let (d, q) = lodlets::tests::device();
    let mut stage = Stage::new(&d);
    stage.maps.set_library(library.core());
    let generator = Arc::new(Generator::new(&d));
    let mut viewer = lodlets::Viewer::new(&d, &q, generator.clone());
    let upload = |stage: &mut Stage, survey, previous| {
        let data = Prepared::regional(&biomes, survey, false, Some(tiles.clone())).unwrap();
        let mut encoder = d.create_command_encoder(&Default::default());
        let upload = Upload {
            device: &d,
            queue: &q,
            stage,
            encoder: &mut encoder,
            generator: &generator,
        };
        let scene = Scene::upload(upload, &subject, previous, data).unwrap();
        q.submit([encoder.finish()]);
        scene
    };
    let overview = upload(&mut stage, survey.clone(), None);
    eprintln!("placed after {:.1?}", start.elapsed());
    overview
        .request_models(&mut viewer.models, library.core())
        .unwrap();
    let mut loaded = false;
    while overview.bakes().0 > 0 || overview.measuring() || stage.maps.waiting() {
        d.poll(PollType::Poll).unwrap();
        let (fresh, error) = stage.maps.poll(&d, &q);
        assert_eq!(error, None);
        loaded |= fresh;
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(overview.bakes().1, Vec::<&str>::new());
    if loaded {
        let mut encoder = d.create_command_encoder(&Default::default());
        overview.refresh_bakes(&d, &q, &mut encoder, &mut stage, None);
        q.submit([encoder.finish()]);
    }
    eprintln!("models ready after {:.1?}", start.elapsed());

    let size = [1920, 1080];
    viewer.resize(&d, size);
    viewer.timer = Some(lodlets::timer::Timer::new(&d, &q));
    let output = crate::preview::tests::readable_output(&d, size);
    let colour = output.create_view(&Default::default());
    let id = bevy::render::render_resource::Texture::from(output.clone()).id();
    let mut ground = terrain::Stage::new(&d, &q).unwrap();
    let mut preview = Preview::new(&mut Default::default(), &mut Default::default());
    for text in views.split(';') {
        let (label, pairs) = parse(text);
        let view = view_of(&pairs);
        preview.view = view;
        let window = region.window(view, size);
        let fine = (window != Window::default()).then(|| {
            let survey = survey.clone().refine(&biomes, window).unwrap();
            upload(&mut stage, survey, Some(&overview))
        });
        let close = fine.as_ref().unwrap_or(&overview);
        let survey = close.survey().unwrap();
        d.poll(PollType::wait_indefinitely()).unwrap();
        loop {
            let land = (&region, Some(survey.eye(view)));
            ground
                .prepare_biome(&d, &q, &preview, land, size, id)
                .unwrap();
            d.poll(PollType::Poll).unwrap();
            if !ground.active() {
                break;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        let panorama = |view| Panorama {
            region: &overview,
            close,
            eye: survey.eye(view),
        };
        let objects = panorama(view).objects();
        viewer.show(&objects);
        let eye = survey.eye(view);
        eprintln!(
            "\n== {label}: {} objects, eye at {:.0?}, {:.0} m from its focus",
            objects.len(),
            eye.at,
            eye.distance()
        );

        // Report milliseconds per stage. `whole GPU` measures elapsed time from
        // submission until the CPU finishes reading the timestamps.
        let mut draw = |viewer: &mut lodlets::Viewer, view: View| {
            let all = panorama(view);
            let mut encoder = d.create_command_encoder(&Default::default());
            let batches = all.batches(&d, &mut encoder, view, size, None);
            let frame = all.frame(&d, &q, view, ground.scene());
            let pick = None::<Pick>;
            let gpu = (&d, &q);
            stage
                .draw_scene(
                    gpu,
                    &mut encoder,
                    &batches,
                    viewer,
                    &colour,
                    view,
                    pick,
                    frame,
                )
                .unwrap();
            let timer = viewer.timer.as_ref().unwrap();
            timer.finish(&mut encoder);
            q.submit([encoder.finish()]);
            let start = Instant::now();
            let mut steps = timer.read(&d);
            steps.push(("whole GPU", start.elapsed().as_secs_f64() * 1e3));
            let cpu: Duration = viewer.stages.iter().map(|own| own.1).sum();
            steps.push(("CPU prepare", cpu.as_secs_f64() * 1e3));
            let own = viewer.stages.iter();
            steps.extend(own.map(|&(name, time)| (name, time.as_secs_f64() * 1e3)));
            steps
        };

        // Reverse the order every other round so the same variant does not
        // always run first.
        let mut times = vec![BTreeMap::<&'static str, Vec<f64>>::new(); variants.len()];
        for round in 0..rounds {
            let mut order: Vec<usize> = (0..variants.len()).collect();
            if round % 2 == 1 {
                order.reverse();
            }
            for i in order {
                viewer.tuning = Some(tuned(variants[i]));
                let pairs = parse(variants[i]).1;
                let empty = pairs
                    .iter()
                    .any(|&(key, value)| key == "empty" && value > 0.);
                viewer.show(if empty { &[] } else { &objects });
                viewer.recast = false;
                viewer.refresh();
                let start = Instant::now();
                while start.elapsed().as_secs() < 20 {
                    draw(&mut viewer, view);
                    if viewer.settled() {
                        break;
                    }
                }
                if let Some(folder) = folder.as_ref().filter(|_| round == 0) {
                    let name = parse(variants[i]).0;
                    let path = folder.join(format!("{label}_{name}.png"));
                    lodlets::tests::read(&d, &q, &output).save(path).unwrap();
                }
                viewer.recast = true;
                for frame in 0..frames + 2 {
                    let steps = draw(&mut viewer, view);
                    if frame < 2 {
                        continue;
                    }
                    for (step, time) in steps {
                        times[i].entry(step).or_default().push(time);
                    }
                }
                if round == 0 {
                    let drawn = viewer.drawn().unwrap_or_default();
                    eprintln!(
                        "{label} {}: {:.2} M triangles, {:?} meshlets, voxels {:?}, {:?}",
                        variants[i],
                        drawn.meshlets.triangles as f64 * 1e-6,
                        drawn.meshlets.drawn,
                        drawn.voxels,
                        viewer.counts(),
                    );
                }
            }
        }
        viewer.recast = false;
        let names: std::collections::BTreeSet<_> =
            times.iter().flat_map(|own| own.keys().copied()).collect();
        for (variant, own) in variants.iter().zip(times) {
            eprint!("{label} | {variant}");
            for name in &names {
                let value = own.get(name).map_or(0., |own| median(own.clone()));
                eprint!(" | {name} {value:.2}");
            }
            eprintln!();
        }
    }
}
