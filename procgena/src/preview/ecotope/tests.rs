//! Exercise Studio's complete tiled placement with a real project recipe.
//! Choose a tree near the middle for repeatable, matched cameras.
use super::*;
use crate::preview::{
    Preview, lodlets,
    render::{self, AssetLod, Pick, Target},
    terrain,
};
use futures_lite::future::block_on;
use glam::{DVec2, DVec3, Vec3};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

/// Checks chunk ownership and bounds in a regional scene and returns the indexed instance
/// count. Wait for all mesh measurements to succeed before calling.
fn check_chunks(scene: &Scene) -> usize {
    // Each point instance must belong to exactly one chunk. The ranges must cover the
    // whole transform buffer for each point group and leave cover groups out.
    let mut shares = vec![Vec::new(); scene.groups.len()];
    for chunk in scene.chunks().iter() {
        for run in chunk.runs {
            shares[run.group as usize].push(run.instances());
        }
    }
    for (group, mut runs) in scene.groups.iter().zip(shares) {
        if matches!(group.variant.far, Far::Cover(_)) {
            assert!(runs.is_empty());
            continue;
        }
        runs.sort_by_key(|run| run.start);
        let mut next = 0;
        for run in runs {
            assert_eq!(run.start, next);
            next = run.end;
        }
        assert!(next > 0 && group.placements.is_empty());
        assert_eq!(next, group.transforms.count() as usize);
    }

    // Check that each submitted chunk has bounds and count its instances.
    let mut held = 0;
    for chunk in scene.chunks().iter() {
        assert!(scene.chunk_bounds(&chunk).is_some(), "{}", chunk.key);
        held += chunk.submitted as usize;
    }
    held
}

/// Draws the ground and plants on both sides of a border between two Biomes,
/// from the side and from above. Set `PROCGENA_BORDER_IMAGES` to an existing
/// folder to save the pictures as PNGs. `PROCGENA_BORDER_PAIRS` picks the
/// pairs, as in `pine_glade:rock_garden,plains:pine_glade`.
#[test]
#[ignore = "requires a GPU and full regional placement"]
fn plants_of_both_biomes_are_drawn_at_a_border() {
    let folder = std::env::var_os("PROCGENA_BORDER_IMAGES").map(PathBuf::from);
    let pairs = std::env::var("PROCGENA_BORDER_PAIRS")
        .unwrap_or_else(|_| "pine_glade:rock_garden,rock_garden:pine_glade".into());
    let gpu = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(gpu.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&d);
    let mut library = crate::studio::StudioLibrary::open(None);

    for pair in pairs.split(',') {
        // Place both Biomes over the centre region and its surroundings.
        let (inside, outside) = pair.split_once(':').unwrap();
        let mut open = |name: &str| {
            let kind = crate::recipes::BIOME;
            library.open_key(kind, name, true).current.clone()
        };
        let subject = Subject {
            spec: open(inside),
            around: Some(open(outside)),
            warp: Default::default(),
            host: Default::default(),
        };
        let biomes = subject.biomes().unwrap();
        let region = Region::new(&biomes).unwrap();
        let tiles = Arc::new(Tiles::populate(&biomes, &region, &AtomicBool::new(false)).unwrap());
        let survey = Survey::sample(region.clone(), &biomes, Window::default(), false).unwrap();
        let survey = Arc::new(survey);

        // Colour the entire region by cover ownership.
        if let Some(folder) = &folder {
            let (side, name) = (survey.side(), format!("{inside}_in_{outside}_owners.png"));
            let pixels = survey.paint_biomes();
            let colour = image::ExtendedColorType::Rgba8;
            let bytes = pixels.as_flattened();
            image::save_buffer(folder.join(name), bytes, side, side, colour).unwrap();
        }

        // Follow a ray from the world origin until it enters the region's
        // cover and then crosses its border.
        let on_line = |x: f64| DVec2::new(x, 0.);
        let within = |x| region.ground.cover_region_at(on_line(x)).unwrap() == region.key;
        let mut near = 0.;
        while !within(near) {
            near += 10.;
            assert!(near < region.span, "{pair}: no cover");
        }
        let mut far = near + 10.;
        while within(far) {
            (near, far) = (far, far + 10.);
            assert!(far < region.span, "{pair}: no border");
        }
        while far - near > 1. {
            let middle = 0.5 * (near + far);
            if within(middle) {
                near = middle;
            } else {
                far = middle;
            }
        }
        let border = on_line(near);
        let height = f64::from(region.height(border) - region.origin);
        let at = border - region.centre;
        let focus = (DVec3::new(at.x, height, at.y) / region.span).as_vec3();

        let mut stage = Stage::new(&d);
        stage.maps.set_library(library.core());
        let mut ground = terrain::Stage::new(&d, &q).unwrap();
        let mut preview = Preview::new(&mut Default::default(), &mut Default::default());
        let size = [1280, 960];
        let target = Target::new(&d, size);
        let output = crate::preview::tests::readable_output(&d, size);
        let id = bevy::render::render_resource::Texture::from(output.clone()).id();
        for (label, metres, pitch) in [("side", 160., 0.5), ("above", 160., 1.45)] {
            let mut view = View {
                zoom: 1.44 * region.span as f32 / metres,
                pitch,
                ..Default::default()
            };
            view.centre_on(focus);
            preview.view = view;

            // Upload what this view shows, with its textures.
            let window = region.window(view, size);
            let survey = survey.clone().refine(&biomes, window).unwrap();
            let data = Prepared::regional(&biomes, survey, false, Some(tiles.clone())).unwrap();
            let mut encoder = d.create_command_encoder(&Default::default());
            let upload = Upload {
                device: &d,
                queue: &q,
                stage: &mut stage,
                encoder: &mut encoder,
                generator: &generator,
            };
            let scene = Scene::upload(upload, &subject, None, data).unwrap();
            q.submit([encoder.finish()]);
            d.poll(PollType::wait_indefinitely()).unwrap();
            let deadline = Instant::now() + Duration::from_secs(90);
            while stage.maps.waiting() {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(20));
                assert_eq!(stage.maps.poll(&d, &q).1, None);
            }
            let mut encoder = d.create_command_encoder(&Default::default());
            scene.refresh_bakes(&d, &q, &mut encoder, &mut stage, None);
            q.submit([encoder.finish()]);
            loop {
                ground
                    .prepare_biome(&d, &q, &preview, (&region, None), size, id)
                    .unwrap();
                d.poll(PollType::Poll).unwrap();
                if !ground.active() {
                    break;
                }
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(4));
            }

            // Draws the plants, without those of the centre Biome or those of
            // its neighbours if asked, and reads the picture back.
            let mut draw = |hidden: Option<bool>| {
                let mut encoder = d.create_command_encoder(&Default::default());
                let mut batches = scene.batches(&d, &mut encoder, view, size);
                batches.retain(|b| {
                    let label = &scene.labels[b.pick_id as usize - 1];
                    hidden != Some(label.starts_with("Neighbour: "))
                });
                stage.draw_batches(
                    &q,
                    &d,
                    &mut encoder,
                    &batches,
                    &target,
                    &output.create_view(&Default::default()),
                    view,
                    None,
                    scene.frame(&d, &q, view, ground.scene()),
                );
                let row = size[0] * 4;
                let pixels = d.create_buffer(&BufferDescriptor {
                    label: None,
                    size: u64::from(row * size[1]),
                    usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                let copy = TexelCopyBufferInfo {
                    buffer: &pixels,
                    layout: TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(row),
                        rows_per_image: None,
                    },
                };
                encoder.copy_texture_to_buffer(output.as_image_copy(), copy, output.size());
                q.submit([encoder.finish()]);
                pixels.map_async(MapMode::Read, .., |r| r.unwrap());
                d.poll(PollType::wait_indefinitely()).unwrap();
                pixels.get_mapped_range(..).unwrap().to_vec()
            };

            // Plants of both Biomes can be seen: hiding either changes the
            // picture, and drawing the same again doesn't.
            let picture = draw(None);
            let differs = |other: &[u8]| {
                let (a, b) = (picture.as_chunks::<4>().0, other.as_chunks::<4>().0);
                a.iter().zip(b).filter(|(a, b)| a != b).count()
            };
            let seen = [None, Some(false), Some(true)].map(|hidden| differs(&draw(hidden)));
            eprintln!("{pair} {label}: pixels that differ {seen:?}");
            if let Some(folder) = &folder {
                let name = format!("{inside}_in_{outside}_{label}.png");
                let colour = image::ExtendedColorType::Rgba8;
                image::save_buffer(folder.join(name), &picture, size[0], size[1], colour).unwrap();
            }
            assert_eq!(seen[0], 0, "{pair} {label}");
            assert!(seen[1] > 100 && seen[2] > 100, "{pair} {label}: {seen:?}");
        }
    }
}

/// Times what the render thread does to show a new view whose specimens are
/// already grown, then what it does for each frame.
#[test]
#[ignore = "times how long new views of a Biome take to publish"]
fn measure_publishing() {
    let gpu = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(gpu.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&d);
    let mut library = crate::studio::StudioLibrary::open(None);
    for name in ["pine_glade", "rock_garden"] {
        let kind = crate::recipes::BIOME;
        let subject = Subject::alone(library.open_key(kind, name, true).current.clone());
        let biomes = subject.biomes().unwrap();
        let region = Region::new(&biomes).unwrap();
        let tiles = Arc::new(Tiles::populate(&biomes, &region, &AtomicBool::new(false)).unwrap());
        let mut stage = Stage::new(&d);
        stage.maps.set_library(library.core());
        let size = [1600, 900];
        let mut previous: Option<Scene> = None;
        for zoom in [1., 24., 96., 192.] {
            let view = View {
                zoom,
                pitch: 60f32.to_radians(),
                ..Default::default()
            };
            let window = region.window(view, size);
            let survey = Survey::sample(region.clone(), &biomes, window, false).unwrap();
            let survey = Arc::new(survey);
            let (mut uploads, mut frames) = (Vec::new(), Vec::new());
            for _ in 0..11 {
                let data = Prepared::regional(&biomes, survey.clone(), false, Some(tiles.clone()))
                    .unwrap();

                // Publish the scene as Studio does, reusing its specimens.
                let start = Instant::now();
                let mut encoder = d.create_command_encoder(&Default::default());
                let upload = Upload {
                    device: &d,
                    queue: &q,
                    stage: &mut stage,
                    encoder: &mut encoder,
                    generator: &generator,
                };
                let scene = Scene::upload(upload, &subject, previous.as_ref(), data).unwrap();
                q.submit([encoder.finish()]);
                uploads.push(start.elapsed());
                d.poll(PollType::wait_indefinitely()).unwrap();

                // Choose what one frame draws.
                let start = Instant::now();
                let mut encoder = d.create_command_encoder(&Default::default());
                drop(scene.batches(&d, &mut encoder, view, size));
                q.submit([encoder.finish()]);
                frames.push(start.elapsed());
                d.poll(PollType::wait_indefinitely()).unwrap();
                previous = Some(scene);
            }
            // The first runs grow specimens and prepare memory.
            let [upload, frame] = [uploads, frames].map(|mut times| {
                times.drain(..2);
                times.sort();
                (times[4], times[8])
            });
            eprintln!(
                "{name} {zoom}×: publish {:.2?} (slowest {:.2?}), choose detail {:.2?}",
                upload.0, upload.1, frame.0
            );
        }
    }
}

/// Draws a whole Biome as Studio does, checks clicks, and times its frames.
/// `PROCGENA_PROJECT` and `PROCGENA_BIOME` pick another Biome, `PROCGENA_ZOOMS`
/// the views, and `PROCGENA_SCENE_IMAGES` a folder to save the pictures in,
/// beside those with cards instead of models.
#[test]
#[ignore = "requires a GPU and full regional placement"]
fn biomes_are_drawn_with_models() {
    let folder = std::env::var_os("PROCGENA_SCENE_IMAGES").map(PathBuf::from);
    let zooms = std::env::var("PROCGENA_ZOOMS").unwrap_or_else(|_| "1 4 16 64".into());
    let root = std::env::var_os("PROCGENA_PROJECT").map(PathBuf::from);
    let name = std::env::var("PROCGENA_BIOME").unwrap_or_else(|_| "pine_glade".into());
    let mut library = crate::studio::StudioLibrary::open(root.as_deref());
    let kind = crate::recipes::BIOME;
    let spec = library
        .open_key(kind, &name, root.is_none())
        .current
        .clone();

    // Place the whole region, and wait for its models.
    let subject = Subject::alone(spec);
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

    let size = [1600, 900];
    viewer.resize(&d, size);
    let target = Target::new(&d, size);
    let output = crate::preview::tests::readable_output(&d, size);
    let colour = output.create_view(&Default::default());
    let id = bevy::render::render_resource::Texture::from(output.clone()).id();
    let mut ground = terrain::Stage::new(&d, &q).unwrap();
    let mut preview = Preview::new(&mut Default::default(), &mut Default::default());
    for zoom in zooms.split_whitespace() {
        let zoom: f32 = zoom.parse().unwrap();
        let still = View {
            zoom,
            pitch: 0.6,
            ..Default::default()
        };
        preview.view = still;

        // Prepare the cover and ground of the view.
        let window = region.window(still, size);
        let fine = (window != Window::default()).then(|| {
            let survey = survey.clone().refine(&biomes, window).unwrap();
            upload(&mut stage, survey, Some(&overview))
        });
        let close = fine.as_ref().unwrap_or(&overview);
        let survey = close.survey().unwrap();
        d.poll(PollType::wait_indefinitely()).unwrap();
        let prepare = |ground: &mut terrain::Stage, eye| loop {
            let land = (&region, eye);
            ground
                .prepare_biome(&d, &q, &preview, land, size, id)
                .unwrap();
            d.poll(PollType::Poll).unwrap();
            if !ground.active() {
                break;
            }
            std::thread::sleep(Duration::from_millis(4));
        };
        prepare(&mut ground, Some(survey.eye(still)));

        // List every object.
        let panorama = |view| Panorama {
            region: &overview,
            close,
            eye: survey.eye(view),
        };
        let start = Instant::now();
        let objects = panorama(still).objects();
        let seated = start.elapsed();
        viewer.show(&objects);
        eprintln!(
            "{name} {zoom}×: {} objects seated in {seated:.0?}, listed in {:.0?}",
            objects.len(),
            start.elapsed() - seated,
        );

        let mut render = |viewer: &mut lodlets::Viewer, view: View, pick: Option<Pick>| {
            let begin = Instant::now();
            let all = panorama(view);
            let mut encoder = d.create_command_encoder(&Default::default());
            let picked = pick.as_ref().map(|pick| pick.at);
            let batches = all.batches(&d, &mut encoder, view, size, picked);
            let frame = all.frame(&d, &q, view, ground.scene());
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
            q.submit([encoder.finish()]);
            let cpu = begin.elapsed();
            d.poll(PollType::wait_indefinitely()).unwrap();
            let times = [cpu, begin.elapsed()];
            (times, viewer.settled(), viewer.counts(), viewer.drawn())
        };

        let mut draw = |view, pick| render(&mut viewer, view, pick);

        // Let voxels load and shadows get ready first.
        let start = Instant::now();
        while !draw(still, None).1 && start.elapsed().as_secs() < 30 {}
        let read = || lodlets::tests::read(&d, &q, &output);
        let save = |label: &str| {
            if let Some(folder) = &folder {
                let path = folder.join(format!("{name}_{zoom}_{label}.png"));
                read().save(path).unwrap();
            }
        };
        save("models");
        let plain = read();

        // Colouring the levels of detail shows which pixels are models. Look for
        // some where that also holds for all pixels around them.
        let levels = View {
            paint: true,
            ..still
        };
        while !draw(levels, None).1 {}
        save("levels");
        let painted = read();
        let differs = |x: u32, y: u32| {
            let [a, b] = [&plain, &painted].map(|picture| picture.get_pixel(x, y).0);
            a.iter().zip(b).any(|(&a, b)| a.abs_diff(b) > 40)
        };
        let is_covered = |&(x, y): &(u32, u32)| {
            let around = (x - 1..=x + 1).flat_map(|x| (y - 1..=y + 1).map(move |y| (x, y)));
            around.into_iter().all(|(x, y)| differs(x, y))
        };
        let pixels = (1..size[1] - 1).flat_map(|y| (1..size[0] - 1).map(move |x| (x, y)));
        let models: Vec<_> = pixels.filter(is_covered).collect();
        while !draw(still, None).1 {}

        // Every click finds something, and the ground behind it. Only the sky,
        // and models in front of it, have none. Clicks on models find one,
        // apart from a few that slip between leaves.
        let is_model = |id: u32| (1..=overview.groups.len() as u32).contains(&id);
        let eye = survey.eye(still);
        let labels = panorama(still).labels();
        let mut found = std::collections::BTreeSet::new();
        let mut click = |at: [f32; 2]| {
            let (tx, rx) = std::sync::mpsc::channel();
            let done = Box::new(move |id, ground| tx.send((id, ground)).unwrap());
            draw(still, Some(Pick { at, done }));
            let (id, point) = rx.try_recv().unwrap();
            assert!(id as usize <= labels.len() + 1);
            let ground = survey.along(eye.at, eye.ray(render::screen(at, size)));
            let ground = ground.map(|point| [point.x, point.z]);
            assert_eq!(point, ground, "{id} at {at:?}");
            assert!(
                is_model(id) || (id == 0) == point.is_none(),
                "{id} at {at:?}"
            );
            found.insert(id);
            id
        };
        for i in 0..24 {
            click([(i % 6) as f32 / 6. + 0.08, (i / 6) as f32 / 8. + 0.45]);
        }
        let targets = models.iter().step_by((models.len() / 24).max(1));
        let (mut tried, mut hits) = (0, 0);
        for &(x, y) in targets {
            let at = [(x, size[0]), (y, size[1])].map(|(i, n)| (i as f32 + 0.5) / n as f32);
            tried += 1;
            hits += usize::from(is_model(click(at)));
        }
        eprintln!(
            "  clicks find {found:?}; {hits} of {tried} on the {} pixels of models hit one",
            models.len()
        );
        assert!(4 * hits >= 3 * tried);

        let mut draw = |view| draw(view, None);
        let median = |mut times: Vec<[Duration; 2]>| {
            [0, 1].map(|i| {
                times.sort_by_key(|own| own[i]);
                times[times.len() / 2][i]
            })
        };
        let rest = median((0..31).map(|_| draw(still).0).collect());
        eprintln!("  {zoom}×: CPU and whole frame {rest:.1?} still");

        // Move the camera, and let it stop. Shadows aren't drawn in every such
        // frame, so report the average and the slowest one.
        for (label, turn, pan) in [("turning", 0.01, 0.), ("panning", 0., 0.01)] {
            let views = (1..=31).chain([31; 4]).map(|i| View {
                yaw: still.yaw + turn * i as f32,
                pan: [still.pan[0] + pan * i as f32, still.pan[1]],
                ..still
            });
            let frames: Vec<_> = views.map(&mut draw).collect();
            let average = [0, 1].map(|i| {
                let own = frames.iter().map(|(times, ..)| times[i]);
                own.sum::<Duration>() / frames.len() as u32
            });
            // The frame after it reports what it drew.
            let pairs = frames.windows(2);
            let slowest = pairs.max_by_key(|pair| pair[0].0[1]).unwrap();
            let (times, _, counts, _) = &slowest[0];
            let drawn = slowest[1].3.unwrap();
            eprintln!(
                "    {label}: {average:.1?} on average; slowest {times:.1?} with \
                 {:.1} M triangles, voxels {:?}, {counts:?}",
                drawn.meshlets.triangles as f32 * 1e-6,
                drawn.voxels,
            );
        }

        // Compare the qualities, and the same view without objects.
        use crate::preview::Quality;
        for quality in [Quality::High, Quality::Medium, Quality::Low] {
            let view = View { quality, ..still };
            let start = Instant::now();
            while !draw(view).1 && start.elapsed().as_secs() < 30 {}
            save(&format!("{quality:?}"));
            let [_, whole] = median((0..21).map(|_| draw(view).0).collect());
            let drawn = draw(view).3.unwrap();
            eprintln!("  {quality:?}: whole frame {whole:.1?}; {drawn:?}");
        }
        viewer.show(&[]);
        let mut empty = || render(&mut viewer, still, None);
        for _ in 0..8 {
            empty();
        }
        let [_, whole] = median((0..21).map(|_| empty().0).collect());
        eprintln!("  without objects: whole frame {whole:.1?}");

        // Draw the same view with cards.
        let view = View {
            asset_lod: AssetLod::Reduced,
            ..still
        };
        prepare(&mut ground, None);
        let mut encoder = d.create_command_encoder(&Default::default());
        let batches = close.batches(&d, &mut encoder, view, size);
        let frame = close.frame(&d, &q, view, ground.scene());
        stage.draw_batches(
            &q,
            &d,
            &mut encoder,
            &batches,
            &target,
            &colour,
            view,
            None,
            frame,
        );
        q.submit([encoder.finish()]);
        save("cards");
    }
}

#[test]
#[ignore = "requires a GPU and full regional placement"]
fn biome_assets_draw_at_every_level() {
    let root = std::env::var_os("PROCGENA_PROJECT").map(PathBuf::from);
    let name = std::env::var("PROCGENA_BIOME").unwrap_or_else(|_| "pine_glade".into());
    if let Some(path) = &root {
        assert!(path.join("recipes").is_dir());
    }
    let mut library = crate::studio::StudioLibrary::open(root.as_deref());
    let spec = library
        .open_key(crate::recipes::BIOME, &name, root.is_none())
        .current
        .clone();
    let subject = Subject::alone(spec);
    let biomes = subject.biomes().unwrap();
    let region = Region::new(&biomes).unwrap();
    let tiles = Arc::new(Tiles::populate(&biomes, &region, &AtomicBool::new(false)).unwrap());
    let survey =
        Arc::new(Survey::sample(region.clone(), &biomes, Window::default(), false).unwrap());
    eprintln!(
        "{name} spans {:.0} m, {} point placements",
        region.span,
        tiles.count()
    );

    let gpu = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(gpu.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut stage = Stage::new(&d);
    stage.maps.set_library(library.core());
    let generator = Generator::new(&d);
    let upload = |stage: &mut Stage, survey: Arc<Survey>, previous| {
        let data = Prepared::regional(&biomes, survey, false, Some(tiles.clone())).unwrap();
        let mut encoder = d.create_command_encoder(&Default::default());
        let scene = Scene::upload(
            Upload {
                device: &d,
                queue: &q,
                stage,
                encoder: &mut encoder,
                generator: &generator,
            },
            &subject,
            previous,
            data,
        )
        .unwrap();
        q.submit([encoder.finish()]);
        d.poll(PollType::wait_indefinitely()).unwrap();
        assert!(!scene.measuring());
        scene
    };
    let overview = upload(&mut stage, survey.clone(), None);
    let deadline = Instant::now() + Duration::from_secs(90);
    let mut changed = false;
    while stage.maps.waiting() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(20));
        let (fresh, error) = stage.maps.poll(&d, &q);
        assert_eq!(error, None);
        changed |= fresh;
    }
    if changed {
        let mut e = d.create_command_encoder(&Default::default());
        overview.refresh_bakes(&d, &q, &mut e, &mut stage, None);
        q.submit([e.finish()]);
    }
    let mut n = 0;
    let mut point_kinds = BTreeMap::new();
    for g in &overview.groups {
        if matches!(g.variant.far, Far::Asset(_)) {
            let geo = g.variant.geometry.get().unwrap().expect("generated mesh");
            // The overview holds every copy inside its window.
            let copies = g.transforms.drawn(&d, &q) as usize;
            assert_eq!(copies, g.transforms.count() as usize);
            eprintln!(
                "{} x{copies}: {} full triangles, {:.2}m",
                g.variant.item.kind,
                geo.triangles,
                geo.size.max_element(),
            );
            *point_kinds.entry(g.variant.item.kind).or_insert(0usize) += copies;
            n += copies;
        }
    }
    eprintln!(
        "Asset placements {point_kinds:?}, cover {}",
        overview.instances - n
    );
    assert_eq!(n, tiles.count());
    assert!(n > 0);
    // The overview must include every cached point instance from every chunk.
    assert_eq!(check_chunks(&overview), tiles.count());
    assert!(overview.chunks().iter().all(|chunk| chunk.is_complete()));
    let size = [1280, 768];
    let target = Target::new(&d, size);
    let output = crate::preview::tests::readable_output(&d, size);
    let colour = output.create_view(&Default::default());
    let id = bevy::render::render_resource::Texture::from(output.clone()).id();
    let mut preview = Preview::new(&mut Default::default(), &mut Default::default());
    let mut ground = terrain::Stage::new(&d, &q).unwrap();
    let span = region.span as f32;
    let trees = overview
        .groups
        .iter()
        .filter(|g| g.variant.item.kind == "flora" && matches!(g.variant.far, Far::Asset(_)));
    let tallest = trees
        .max_by(|a, b| {
            let height = |g: &Group| g.variant.geometry.get().unwrap().unwrap().size.y;
            height(a).total_cmp(&height(b))
        })
        .expect("choose a Biome with trees");
    let root = |m: &[f32; 16]| Vec3::from_slice(&m[12..]);
    let seated = tiles.seated(&overview.seating, overview.survey().unwrap());
    let rows = tallest.rows.clone().unwrap();
    let closest = seated[rows.start as usize..rows.end as usize]
        .iter()
        .min_by(|a, b| {
            root(a)
                .length_squared()
                .total_cmp(&root(b).length_squared())
        })
        .unwrap();
    let height = tallest.variant.geometry.get().unwrap().unwrap().size.y * lod::scale(closest);
    let centre = (root(closest) + Vec3::Y * height * 0.35) / span;
    let mut reduced_seen = false;
    for (label, px, mode) in [
        ("far", 36., AssetLod::Reduced),
        ("reduced", 112., AssetLod::Reduced),
        ("direct", 112., AssetLod::Direct),
        ("near", 294., AssetLod::Reduced),
    ] {
        let mut view = View {
            asset_lod: mode,
            zoom: px * 1.44 * span / (height * size[1] as f32),
            pitch: 0.59,
            ..Default::default()
        };
        view.centre_on(centre);
        preview.view = view;
        let window = region.window(view, size);
        let fine = (window != Window::default()).then(|| {
            upload(
                &mut stage,
                survey.clone().refine(&biomes, window).unwrap(),
                Some(&overview),
            )
        });
        // A smaller window can omit instances but must still index all the ones it includes.
        if let Some(fine) = &fine {
            assert!(check_chunks(fine) <= tiles.count());
        }
        let scene = fine.as_ref().unwrap_or(&overview);
        let deadline = Instant::now() + Duration::from_secs(90);
        loop {
            ground
                .prepare_biome(&d, &q, &preview, (&region, None), size, id)
                .unwrap();
            // Drive the terrain diagnostics callbacks that Bevy normally
            // polls each frame, including when no draw was submitted.
            d.poll(PollType::Poll).unwrap();
            if !ground.active() {
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(4));
        }
        let mut e = d.create_command_encoder(&Default::default());
        let batches = scene.batches(&d, &mut e, view, size);
        q.submit([e.finish()]);
        let mut counts = [0u32; 4];
        for b in &batches {
            let variant = &scene.groups[b.pick_id as usize - 1].variant;
            let idx = match (&variant.far, b.draw) {
                (Far::Cover(_), Draw::Mesh | Draw::Card(_)) => 3,
                (Far::Asset(_), Draw::Asset(_)) => 2,
                (Far::Asset(_), Draw::Mesh) if std::ptr::eq(&variant.mesh, b.mesh) => 0,
                (Far::Asset(_), Draw::Mesh) => 1,
                _ => panic!("wrong distant representation"),
            };
            counts[idx] += b.transforms.drawn(&d, &q);
        }
        eprintln!(
            "{label} zoom {:.2}, full/reduced/card/cover draws {counts:?}",
            view.zoom
        );
        if label == "far" {
            assert!(counts[2] > 0);
        }
        if mode == AssetLod::Direct {
            assert_eq!(counts[1], 0);
        }
        if label == "near" {
            assert!(counts[0] > 0);
        }
        reduced_seen |= counts[1] > 0;

        // Draw the view, and save the picture if a folder is given.
        let mut e = d.create_command_encoder(&Default::default());
        let batches = scene.batches(&d, &mut e, view, size);
        let frame = scene.frame(&d, &q, view, ground.scene());
        stage.draw_batches(
            &q, &d, &mut e, &batches, &target, &colour, view, None, frame,
        );
        let buffer = d.create_buffer(&BufferDescriptor {
            label: None,
            size: u64::from(size[0] * size[1] * 4),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        e.copy_texture_to_buffer(
            output.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size[0] * 4),
                    rows_per_image: None,
                },
            },
            output.size(),
        );
        q.submit([e.finish()]);
        buffer.map_async(MapMode::Read, .., |r| r.unwrap());
        d.poll(PollType::wait_indefinitely()).unwrap();
        if let Some(dir) = std::env::var_os("PROCGENA_BIOME_IMAGES") {
            image::save_buffer(
                PathBuf::from(dir).join(format!("biome-{label}.png")),
                &buffer.get_mapped_range(..).unwrap(),
                size[0],
                size[1],
                image::ExtendedColorType::Rgba8,
            )
            .unwrap();
        }
    }
    assert!(reduced_seen);
}

#[test]
#[ignore = "requires a GPU"]
fn bracken_zoom_preserves_placement_and_switches_mesh() {
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut stage = Stage::new(&d);
    let mut encoder = d.create_command_encoder(&Default::default());
    let spec = crate::recipes::resolve(
        &crate::recipes::builtin_library(),
        "ecotope",
        "mature_bracken",
        procgena_core::library::Layer::BuiltIn,
    )
    .unwrap();
    let subject = Subject::alone(spec);
    let data = Prepared::new(&subject, None, Default::default(), false).unwrap();
    let scene = Scene::upload(
        Upload {
            device: &d,
            queue: &q,
            stage: &mut stage,
            encoder: &mut encoder,
            generator: &Generator::new(&d),
        },
        &subject,
        None,
        data,
    )
    .unwrap();
    q.submit([encoder.finish()]);
    d.poll(PollType::wait_indefinitely()).unwrap();
    assert!(!scene.measuring());
    // Compare against the actual seeded specimen meshes. Zooming
    // changes the visible subset. Changing asset policy never should.
    let placements: Vec<_> = scene.groups.iter().map(|g| g.placements.clone()).collect();
    assert!(
        scene
            .groups
            .iter()
            .all(|g| matches!(g.variant.far, Far::Cover(_)))
    );
    for (zoom, reduced) in [(0.5, true), (16., false)] {
        let counts = |asset_lod| {
            let view = View {
                zoom,
                pitch: 1.5,
                asset_lod,
                ..Default::default()
            };
            let mut draws = Vec::new();
            let mut e = d.create_command_encoder(&Default::default());
            for b in scene.batches(&d, &mut e, view, [512, 512]) {
                let index = b.pick_id as usize - 1;
                let v = &scene.groups[index].variant;
                assert!(!matches!(b.draw, Draw::Asset(_)));
                if !scene.labels[index].contains("mature_bracken") || !matches!(b.draw, Draw::Mesh)
                {
                    continue;
                }
                let lower = v.lower.as_ref().unwrap();
                assert!(lower.vertex_count < v.mesh.vertex_count);
                assert!(std::ptr::eq(b.mesh, if reduced { lower } else { &v.mesh }));
                draws.push((b.pick_id, b.transforms.count()));
            }
            draws
        };
        let draws = counts(AssetLod::Reduced);
        assert!(!draws.is_empty());
        assert_eq!(draws, counts(AssetLod::Direct));
        for (g, original) in scene.groups.iter().zip(&placements) {
            assert_eq!(&g.placements, original);
        }
    }
}
