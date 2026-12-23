//! Exercise Studio's complete tiled placement with a real project recipe.
//! Choose a tree near the middle for repeatable, matched cameras.
use super::*;
use crate::preview::{
    Preview,
    render::{AssetLod, Target},
    terrain, voxels,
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
                    .prepare_biome(&d, &q, &preview, &region, size, id)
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

#[test]
#[ignore = "requires a GPU and full regional placement"]
fn biome_voxlets() {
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
        if let Far::Voxlets(field) = &g.variant.far {
            let occupied = check_field(&d, &q, field);
            let geo = g.variant.geometry.get().unwrap().expect("generated mesh");
            // The overview holds every copy inside its window.
            let copies = g.transforms.drawn(&d, &q) as usize;
            assert_eq!(copies, g.transforms.count() as usize);
            eprintln!(
                "{} x{copies}: {} full triangles, {:.2}m, {:?} active cells",
                g.variant.item.kind,
                geo.triangles,
                geo.size.max_element(),
                occupied
            );
            *point_kinds.entry(g.variant.item.kind).or_insert(0usize) += copies;
            n += copies;
        }
    }
    eprintln!(
        "Volume placements {point_kinds:?}, cover {}",
        overview.instances - n
    );
    assert_eq!(n, tiles.count());
    assert!(n > 0);
    // The overview must include every cached point instance from every chunk.
    assert_eq!(check_chunks(&overview), tiles.count());
    assert!(overview.chunks().iter().all(|chunk| chunk.is_complete()));
    let frames: usize = std::env::var("PROCGENA_MOTION_FRAMES")
        .ok()
        .map_or(0, |n| n.parse().unwrap());
    let size = if frames > 0 {
        [1600, 1440]
    } else {
        [1280, 768]
    };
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
        .filter(|g| g.variant.item.kind == "flora" && matches!(g.variant.far, Far::Voxlets(_)));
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
    let comparisons = [
        ("far", 36., AssetLod::Reduced),
        ("reduced", 112., AssetLod::Reduced),
        ("direct", 112., AssetLod::Direct),
        ("volumes", 112., AssetLod::Voxlets),
        ("near", 294., AssetLod::Reduced),
    ];
    let motion = [
        ("overview", 1., AssetLod::Voxlets),
        ("pan", 4., AssetLod::Voxlets),
        ("close", 12., AssetLod::Voxlets),
    ];
    for &(label, px, mode) in if frames == 0 {
        &comparisons[..]
    } else {
        &motion[..]
    } {
        let mut view = View {
            asset_lod: mode,
            zoom: px * 1.44 * span / (height * size[1] as f32),
            pitch: 0.59,
            ..Default::default()
        };
        if frames > 0 {
            view.zoom = px;
            view.pitch = View::default().pitch;
        } else {
            view.centre_on(centre);
        }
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
                .prepare_biome(&d, &q, &preview, &region, size, id)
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
        if frames > 0 {
            let controls = std::env::var_os("PROCGENA_MOTION_CONTROLS").is_some();
            let compare = std::env::var_os("PROCGENA_SHADOW_LOD").is_some();
            for case in [
                "all",
                "no-voxel-shadows",
                "no-voxels",
                "light-cold",
                "eye-cold",
                "half-cold",
            ] {
                if case.ends_with("-cold") && !compare {
                    continue;
                }
                if case != "all" && !controls {
                    continue;
                }
                let mut cpu = vec![];
                let mut complete = vec![];
                for i in 0..frames + 3 {
                    let mut pose = view;
                    let t = (i as f32 - 3.) / frames as f32;
                    pose.yaw += t * 0.075;
                    pose.pan = [(t - 0.5) * 0.15, 0.03 * (t * 6.).sin()];
                    if case.ends_with("-cold") {
                        stage.shadow_miss();
                    }
                    stage.shadow_rate = match case {
                        "eye-cold" => Some(size[1] as f32 * pose.zoom / (1.44 * span)),
                        "half-cold" => {
                            Some(0.5 * Stage::sun_texels(scene.survey().unwrap().span as f32))
                        }
                        _ => None,
                    };
                    let start = Instant::now();
                    let mut e = d.create_command_encoder(&Default::default());
                    let mut draws = scene.batches(&d, &mut e, pose, size);
                    let frame = scene.frame(&d, &q, pose, ground.scene());
                    match case {
                        "no-voxel-shadows" => {
                            for b in &mut draws {
                                if matches!(b.draw, Draw::Voxlets(_)) {
                                    b.cast_shadow = false;
                                }
                            }
                        }
                        "no-voxels" => draws.retain(|b| !matches!(b.draw, Draw::Voxlets(_))),
                        _ => {}
                    }
                    stage.draw_batches(&q, &d, &mut e, &draws, &target, &colour, pose, None, frame);
                    q.submit([e.finish()]);
                    let encode = start.elapsed();
                    d.poll(PollType::wait_indefinitely()).unwrap();
                    if i >= 3 {
                        complete.push(start.elapsed().as_secs_f64() * 1000.);
                        cpu.push(encode.as_secs_f64() * 1000.);
                    }
                }
                cpu.sort_by(f64::total_cmp);
                complete.sort_by(f64::total_cmp);
                let median = (frames - 1) / 2;
                eprintln!(
                    "MOTION {label} {case} frames={frames} CPU={:.2} ms median={:.2} ms p95={:.2} ms",
                    cpu[median],
                    complete[median],
                    complete[(frames * 95).div_ceil(100) - 1]
                );
            }
        }
        stage.shadow_rate = None;
        let mut e = d.create_command_encoder(&Default::default());
        let batches = scene.batches(&d, &mut e, view, size);
        q.submit([e.finish()]);
        let mut counts = [0u32; 4];
        for b in &batches {
            let variant = &scene.groups[b.pick_id as usize - 1].variant;
            let idx = match (&variant.far, b.draw) {
                (Far::Cover(_), Draw::Mesh | Draw::Card(_)) => 3,
                (Far::Voxlets(_), Draw::Voxlets(_)) => 2,
                (Far::Voxlets(_), Draw::Mesh) if std::ptr::eq(&variant.mesh, b.mesh) => 0,
                (Far::Voxlets(_), Draw::Mesh) => 1,
                _ => panic!("wrong distant representation"),
            };
            counts[idx] += b.transforms.drawn(&d, &q);
        }
        eprintln!(
            "{label} zoom {:.2}, full/reduced/voxlets/cover draws {counts:?}",
            view.zoom
        );
        if mode == AssetLod::Voxlets {
            assert_eq!(counts[..2], [0, 0]);
            assert!(counts[2] > 0);
        }
        if mode == AssetLod::Direct {
            assert_eq!(counts[1], 0);
        }
        if label == "near" && frames == 0 {
            assert!(counts[0] > 0);
        }
        reduced_seen |= counts[1] > 0;
        let mut baseline = Vec::new();
        let mut original = Vec::new();
        let samples = if frames != 0 && std::env::var_os("PROCGENA_SHADOW_TEST").is_some() {
            13
        } else {
            1
        };
        for sample in 0..samples {
            let mut view = view;
            stage.force_overflow(sample == 11);
            stage.shadow_rate = None;
            let suffix = match sample {
                1 => {
                    view.pan[0] += 16. / size[1] as f32;
                    "-shift"
                }
                2 => {
                    view.yaw += 0.03;
                    "-orbit"
                }
                3 => {
                    view.zoom *= 1.06;
                    "-zoom"
                }
                4 => {
                    view.sun += 0.3;
                    "-sun"
                }
                5 => {
                    view.pan[0] += 1. / size[1] as f32;
                    "-halfpan"
                }
                6 => {
                    view.yaw += 0.001;
                    "-slow"
                }
                7 => {
                    stage.shadow_rate = Some(size[1] as f32 * view.zoom / (1.44 * span));
                    "-eye"
                }
                8 => {
                    stage.shadow_rate =
                        Some(0.5 * Stage::sun_texels(scene.survey().unwrap().span as f32));
                    "-half"
                }
                9 => {
                    stage.shadow_rate = Some(100000.);
                    "-fine"
                }
                10 => "-none",
                11 => "-raster",
                12 => {
                    stage.shadow_miss();
                    "-rebuilt"
                }
                _ => "",
            };
            let mut e = d.create_command_encoder(&Default::default());
            let mut batches = scene.batches(&d, &mut e, view, size);
            if sample == 10 {
                for b in &mut batches {
                    if matches!(b.draw, Draw::Voxlets(_)) {
                        b.cast_shadow = false;
                    }
                }
            }
            stage.draw_batches(
                &q,
                &d,
                &mut e,
                &batches,
                &target,
                &colour,
                view,
                None,
                scene.frame(&d, &q, view, ground.scene()),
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
            let shadow = stage.shadow_depth();
            let depth = (samples > 1).then(|| {
                d.create_buffer(&BufferDescriptor {
                    label: Some("Read shadow for camera stability"),
                    size: u64::from(shadow.width() * shadow.height() * 4),
                    usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                })
            });
            if let Some(depth) = &depth {
                e.copy_texture_to_buffer(
                    shadow.as_image_copy(),
                    TexelCopyBufferInfo {
                        buffer: depth,
                        layout: TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(shadow.width() * 4),
                            rows_per_image: None,
                        },
                    },
                    shadow.size(),
                );
            }
            q.submit([e.finish()]);
            if let Some(depth) = &depth {
                depth.map_async(MapMode::Read, .., |r| r.unwrap());
            }
            buffer.map_async(MapMode::Read, .., |r| r.unwrap());
            d.poll(PollType::wait_indefinitely()).unwrap();
            let bytes = buffer.get_mapped_range(..).unwrap();
            if let Some(depth) = &depth {
                let values = depth.get_mapped_range(..).unwrap();
                let raw: &[u32] = bytemuck::cast_slice(&values);
                if sample == 0 {
                    baseline.extend_from_slice(raw);
                    original.extend_from_slice(&bytes[..]);
                }
                let changed = raw.iter().zip(&baseline).filter(|(x, y)| x != y).count();
                eprintln!("SHADOW {label}{suffix} changed {changed}/{}", raw.len());
                if matches!(sample, 1 | 5 | 11 | 12) {
                    assert_eq!(
                        changed, 0,
                        "camera pans, fallback and shadow rebuilds must preserve the light map"
                    );
                }
                if sample == 1 {
                    // The camera moves eight whole pixels. Compare only
                    // overlapping pixels after undoing the translation.
                    let width = size[0] as usize;
                    let (before, _) = original.as_chunks::<4>();
                    let (after, _) = bytes.as_chunks::<4>();
                    let changed = before
                        .chunks_exact(width)
                        .zip(after.chunks_exact(width))
                        .flat_map(|(a, b)| a.iter().zip(&b[8..]))
                        .filter(|(a, b)| {
                            let luma = |p: &[u8; 4]| {
                                2126 * i32::from(p[0])
                                    + 7152 * i32::from(p[1])
                                    + 722 * i32::from(p[2])
                            };
                            (luma(a) - luma(b)).abs() > 8 * 10000
                        })
                        .count();
                    eprintln!("ALIGNED {label} luma changes above 8/255: {changed}");
                }
                if sample == 11 || sample == 12 {
                    let mae = bytes
                        .iter()
                        .zip(&original)
                        .map(|(x, y)| u64::from(x.abs_diff(*y)))
                        .sum::<u64>() as f64
                        / bytes.len() as f64;
                    eprintln!("MATCH {label}{suffix} mean absolute byte difference {mae:.5}");
                    assert!(
                        mae < 0.25,
                        "unexpected difference between equivalent camera paths"
                    );
                }
                if let Some(dir) = std::env::var_os("PROCGENA_VOXLETS_DIR") {
                    std::fs::write(
                        PathBuf::from(dir).join(format!("depth-{label}{suffix}.bin")),
                        &values[..],
                    )
                    .unwrap();
                }
            }
            if let Some(dir) = std::env::var_os("PROCGENA_VOXLETS_DIR") {
                image::save_buffer(
                    PathBuf::from(dir).join(format!("biome-{label}{suffix}.png")),
                    &bytes,
                    size[0],
                    size[1],
                    image::ExtendedColorType::Rgba8,
                )
                .unwrap();
            }
        }
        stage.force_overflow(false);
        stage.shadow_rate = None;
    }
    if frames == 0 {
        assert!(reduced_seen);
    }
}

/// Read only in the conformance test. Reorder the atomically allocated
/// bricks and check the records with the canonical Voxlets validators.
fn check_field(d: &Device, q: &Queue, field: &voxels::Field) -> Vec<usize> {
    use voxlets_core::{Fit, Level, Voxels};
    let (tx, rx) = std::sync::mpsc::channel();
    util::DownloadBuffer::read_buffer(d, q, &field.0.slice(..), move |r| tx.send(r).unwrap());
    d.poll(PollType::wait_indefinitely()).unwrap();
    let buffer = rx.recv().unwrap().unwrap();
    let words: &[u32] = bytemuck::cast_slice(&buffer);
    let mut levels = vec![];
    for (grid, offset) in voxels::levels() {
        let mip = &words[offset as usize..];
        let mut cells = vec![];
        let bricks = grid.cells() as usize / 64;
        let mut used = std::collections::BTreeSet::new();
        for block in 0..bricks {
            let mut next = mip[block * 3 + 2] as usize;
            for lane in 0..64 {
                if mip[block * 3 + lane / 32] & (1 << (lane % 32)) == 0 {
                    continue;
                }
                let i = bricks * 3 + next * 6;
                assert!(used.insert(next));
                cells.push((
                    (64 * block + lane) as u32,
                    mip[i..i + 6].try_into().unwrap(),
                ));
                next += 1;
            }
        }
        assert!(!cells.is_empty());
        assert_eq!(used.last(), Some(&(cells.len() - 1)));
        levels.push(Level::pack(grid, Fit::Directional, cells).unwrap());
    }
    Voxels::exact([0; 16], levels)
        .unwrap()
        .levels()
        .iter()
        .map(Level::occupied)
        .collect()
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
                assert!(!matches!(b.draw, Draw::Voxlets(_)));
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
        assert_eq!(draws, counts(AssetLod::Voxlets));
        for (g, original) in scene.groups.iter().zip(&placements) {
            assert_eq!(&g.placements, original);
        }
    }
}
