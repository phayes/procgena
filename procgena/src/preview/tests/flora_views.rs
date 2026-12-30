//! Render the material cutouts, shadows and two distances in a fixed camera sweep.
use super::*;
use glam::Vec3;

/// The TreeGen reference species the sheet shows, one pair of rows each.
const KEYS: [&str; 5] = [
    "tg_english_oak",
    "tg_english_oak_full",
    "tg_douglas_fir",
    "tg_salal",
    "tg_western_sword_fern",
];

#[test]
#[ignore = "requires a GPU"]
fn flora_views() {
    const N: u32 = 320;
    let i = Instance::new(InstanceDescriptor::new_without_display_handle());
    let a = block_on(i.request_adapter(&Default::default())).unwrap();
    let (device, q) = block_on(a.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&device);
    let target = Target::new(&device, [N, N]);
    let output = readable_output(&device, [N, N]);
    let view = output.create_view(&Default::default());
    let buffer = device.create_buffer(&BufferDescriptor {
        label: Some("Vegetation view"),
        size: u64::from(N * N * 4),
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut stage = Stage::new(&device);
    let mut sheet = image::RgbaImage::new(8 * N, 10 * N);
    for (row, key) in KEYS.into_iter().enumerate() {
        let s = super::flora_with_cards(key);
        let mut e = device.create_command_encoder(&Default::default());
        let library = asset_library();
        let mut high = super::super::grow(&generator, &device, &mut e, &s, &library).unwrap();
        let low = super::super::grow_lower(&generator, &device, &mut e, &s, &library)
            .unwrap()
            .unwrap();
        q.submit([e.finish()]);
        let mut draw = |mesh: &procgena_gpu::GpuMesh, angle: u32| {
            let mut e = device.create_command_encoder(&Default::default());
            stage.draw(
                &q,
                &device,
                &mut e,
                mesh,
                &target,
                &view,
                View {
                    yaw: angle as f32 * std::f32::consts::FRAC_PI_4,
                    grid: false,
                    ..Default::default()
                },
                None,
            );
            e.copy_texture_to_buffer(
                output.as_image_copy(),
                TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(4 * N),
                        rows_per_image: None,
                    },
                },
                output.size(),
            );
            q.submit([e.finish()]);
            buffer.map_async(MapMode::Read, .., |r| r.unwrap());
            device.poll(PollType::wait_indefinitely()).unwrap();
            let bytes = buffer.get_mapped_range(..).unwrap().to_vec();
            buffer.unmap();
            image::RgbaImage::from_raw(N, N, bytes).unwrap()
        };
        let mut scores = vec![];
        for angle in 0..8 {
            let a = draw(&high, angle);
            let b = draw(&low, angle);
            let indirect = high.indirect.take();
            let count = std::mem::take(&mut high.vertex_count);
            let empty = draw(&high, angle);
            high.indirect = indirect;
            high.vertex_count = count;
            let (mut both, mut either) = (0, 0);
            for ((a, b), c) in a.pixels().zip(b.pixels()).zip(empty.pixels()) {
                both += usize::from(a != c && b != c);
                either += usize::from(a != c || b != c);
            }
            assert!(both > 100, "{} view {angle} disappeared", key);
            scores.push(both as f32 / either as f32);
            for (level, pic) in [&a, &b].into_iter().enumerate() {
                image::imageops::replace(
                    &mut sheet,
                    pic,
                    i64::from(angle * N),
                    i64::from((2 * row + level) as u32 * N),
                );
            }
        }
        eprintln!("{} lit pixel overlap {scores:.2?}", key);
        // A fern reduces from individual pinnae to three projected planes.
        // A wrong atlas cell exposed a solid square and drove overlap to 0.33.
        let floor = if key == "tg_western_sword_fern" {
            0.38
        } else {
            0.60
        };
        assert!(scores.iter().all(|&s| s >= floor), "{} {scores:.2?}", key);
    }
    if let Some(path) = std::env::var_os("PROCGENA_FLORA_GALLERY") {
        sheet.save(path).unwrap();
    }
}

#[test]
#[ignore = "requires a GPU"]
fn sprigs_fill_the_crowns_of_broadleaf_trees() {
    for key in ["tg_english_oak_full", "tg_quaking_aspen", "tg_apple_tree"] {
        compare_sprigs_with_cards(key);
    }
}

#[test]
#[ignore = "requires a GPU"]
fn sprigs_fill_the_crowns_of_trees_with_divided_leaves_or_bracts() {
    for key in [
        "tg_white_ash",
        "tg_flowering_dogwood",
        "tg_bigleaf_maple",
        "tg_bigleaf_maple_medium",
    ] {
        compare_sprigs_with_cards(key);
    }
}

#[test]
#[ignore = "requires a GPU"]
fn sprigs_fill_the_crowns_of_shrubs() {
    for key in [
        "tg_salal",
        "tg_common_hazel",
        "tg_red_huckleberry",
        "tg_pussy_willow",
    ] {
        compare_sprigs_with_cards(key);
    }
}

#[test]
#[ignore = "requires a GPU"]
fn sprigs_fill_the_crowns_of_conifers() {
    for key in [
        "tg_scots_pine",
        "tg_eastern_white_pine",
        "tg_douglas_fir",
        "tg_western_redcedar",
    ] {
        compare_sprigs_with_cards(key);
    }
}

/// Draws contact sheets of the trees and shrubs whose recipe key contains one of the
/// comma-separated words in `PROCGENA_SPRIG_SPECIES`. Each row shows one plant: with
/// cards, with sprigs, then close-ups of the same two. Dead wood with leaves is drawn the
/// same way both times. The sheets are saved in the folder `PROCGENA_SPRIG_GALLERY`,
/// eight plants to each.
#[test]
#[ignore = "requires a GPU and only draws pictures"]
fn contact_sheets_of_sprigs() {
    const N: u32 = 384;
    const ROWS: usize = 8;
    let Some(folder) = std::env::var_os("PROCGENA_SPRIG_GALLERY") else {
        return;
    };
    let words = std::env::var("PROCGENA_SPRIG_SPECIES").unwrap_or_default();
    let words: Vec<_> = words.split(',').collect();
    let number = |key: &str, fallback: f32| {
        std::env::var(key).map_or(fallback, |text| text.parse().unwrap())
    };
    let i = Instance::new(InstanceDescriptor::new_without_display_handle());
    let a = block_on(i.request_adapter(&Default::default())).unwrap();
    let (device, q) = block_on(a.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&device);
    let library = asset_library();
    let target = Target::new(&device, [N, N]);
    let output = readable_output(&device, [N, N]);
    let mut stage = Stage::new(&device);

    let leafy = |key: &str| matches!(key, "sprouting_stump" | "seedling_log");
    let wood = library.entries("deadwood").into_iter();
    let keys: Vec<_> = library
        .entries("flora")
        .into_iter()
        .chain(wood.filter(|entry| leafy(&entry.key)))
        .map(|entry| entry.key.clone())
        .filter(|key| words.iter().any(|word| key.contains(word)))
        .collect();
    for (page, keys) in keys.chunks(ROWS).enumerate() {
        let mut sheet = image::RgbaImage::new(4 * N, keys.len() as u32 * N);
        for (y, key) in keys.iter().enumerate() {
            let whole = View {
                grid: false,
                ..Default::default()
            };
            let mut close = View {
                zoom: number("PROCGENA_SPRIG_ZOOM", 9.),
                ..whole
            };
            close.centre_on(Vec3::new(0.12, number("PROCGENA_SPRIG_HEIGHT", 0.1), 0.3));
            for (x, detail) in ["balanced", "sprigs"].into_iter().enumerate() {
                let plant = if leafy(key) {
                    let layer = procgena_core::library::Layer::BuiltIn;
                    crate::recipes::resolve(&library, "deadwood", key, layer).unwrap()
                } else {
                    let mut plant = super::flora(key);
                    let value = std::sync::Arc::make_mut(&mut plant.value);
                    value["game_level"] = "full".into();
                    value["recipe"]["detail"] = detail.into();
                    if let Ok(habit) = std::env::var("PROCGENA_SPRIG_HABIT") {
                        value["recipe"]["habit"] = habit.into();
                    }
                    plant
                };
                let mut e = device.create_command_encoder(&Default::default());
                let mesh = match super::super::grow(&generator, &device, &mut e, &plant, &library) {
                    Ok(mesh) => mesh,
                    Err(error) => {
                        eprintln!("{key}: {error}");
                        continue;
                    }
                };
                q.submit([e.finish()]);
                for (column, view) in [(x, whole), (x + 2, close)] {
                    let mut e = device.create_command_encoder(&Default::default());
                    let picture = output.create_view(&Default::default());
                    stage.draw(&q, &device, &mut e, &mesh, &target, &picture, view, None);
                    let row = (N * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
                    let buffer = device.create_buffer(&BufferDescriptor {
                        label: Some("Contact sheet"),
                        size: u64::from(N * row),
                        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    });
                    e.copy_texture_to_buffer(
                        output.as_image_copy(),
                        TexelCopyBufferInfo {
                            buffer: &buffer,
                            layout: TexelCopyBufferLayout {
                                offset: 0,
                                bytes_per_row: Some(row),
                                rows_per_image: None,
                            },
                        },
                        output.size(),
                    );
                    q.submit([e.finish()]);
                    buffer.map_async(MapMode::Read, .., |r| r.unwrap());
                    device.poll(PollType::wait_indefinitely()).unwrap();
                    let bytes = buffer.get_mapped_range(..).unwrap();
                    let picture = image::RgbaImage::from_fn(N, N, |x, y| {
                        let at = (y * row + 4 * x) as usize;
                        image::Rgba(bytes[at..at + 4].try_into().unwrap())
                    });
                    let [x, y] = [column, y].map(|at| at as i64 * i64::from(N));
                    image::imageops::replace(&mut sheet, &picture, x, y);
                }
            }
        }
        eprintln!("sheet {page}: {}", keys.join(", "));
        let name = std::path::Path::new(&folder).join(format!("sheet_{page:02}.png"));
        sheet.save(name).unwrap();
    }
}

/// Draws plants with two sets of settings side by side, for several seeds. `PROCGENA_FLORA_PAIRS`
/// names a folder with a `pairs.json`: a list of sheets like
/// `{"name": "maple", "key": "tg_bigleaf_maple", "seeds": [1, 2], "left": {"crook": 0},
/// "right": {}, "zoom": 1, "at": [0, 0, 0]}`. `left` and `right` replace settings of the recipe,
/// and the view looks at `at`, where the plant is about one unit high. Each sheet is saved in the
/// folder under its name, with a row for each seed.
#[test]
#[ignore = "requires a GPU and only draws pictures"]
fn pairs_of_settings() {
    const N: u32 = 800;
    let Some(folder) = std::env::var_os("PROCGENA_FLORA_PAIRS") else {
        return;
    };
    let folder = std::path::Path::new(&folder);
    let pairs = std::fs::read_to_string(folder.join("pairs.json")).unwrap();
    let pairs: Vec<serde_json::Value> = serde_json::from_str(&pairs).unwrap();
    let i = Instance::new(InstanceDescriptor::new_without_display_handle());
    let a = block_on(i.request_adapter(&Default::default())).unwrap();
    let (device, q) = block_on(a.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&device);
    let library = asset_library();
    let target = Target::new(&device, [N, N]);
    let output = readable_output(&device, [N, N]);
    let mut stage = Stage::new(&device);

    for pair in &pairs {
        let seeds = pair["seeds"].as_array().unwrap();
        let mut view = View {
            grid: false,
            zoom: pair["zoom"].as_f64().unwrap_or(1.) as f32,
            ..Default::default()
        };
        if let Some(at) = pair["at"].as_array() {
            let at = |i: usize| at[i].as_f64().unwrap() as f32;
            view.centre_on(Vec3::new(at(0), at(1), at(2)));
        }
        let mut sheet = image::RgbaImage::new(2 * N, seeds.len() as u32 * N);
        for (y, seed) in seeds.iter().enumerate() {
            for (x, side) in ["left", "right"].into_iter().enumerate() {
                let mut plant = super::flora(pair["key"].as_str().unwrap());
                let value = std::sync::Arc::make_mut(&mut plant.value);
                value["default_seed"] = seed.clone();
                for (setting, change) in pair[side].as_object().unwrap() {
                    value["recipe"][setting] = change.clone();
                }

                // Grow and draw this side.
                let mut e = device.create_command_encoder(&Default::default());
                let mesh =
                    super::super::grow(&generator, &device, &mut e, &plant, &library).unwrap();
                let picture = output.create_view(&Default::default());
                stage.draw(&q, &device, &mut e, &mesh, &target, &picture, view, None);
                let row = (N * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
                let buffer = device.create_buffer(&BufferDescriptor {
                    label: Some("Pair of settings"),
                    size: u64::from(N * row),
                    usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                e.copy_texture_to_buffer(
                    output.as_image_copy(),
                    TexelCopyBufferInfo {
                        buffer: &buffer,
                        layout: TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(row),
                            rows_per_image: None,
                        },
                    },
                    output.size(),
                );
                q.submit([e.finish()]);

                // Put the picture in its place on the sheet.
                buffer.map_async(MapMode::Read, .., |r| r.unwrap());
                device.poll(PollType::wait_indefinitely()).unwrap();
                let bytes = buffer.get_mapped_range(..).unwrap();
                let picture = image::RgbaImage::from_fn(N, N, |x, y| {
                    let at = (y * row + 4 * x) as usize;
                    image::Rgba(bytes[at..at + 4].try_into().unwrap())
                });
                let [x, y] = [x, y].map(|at| at as i64 * i64::from(N));
                image::imageops::replace(&mut sheet, &picture, x, y);
            }
        }
        let name = pair["name"].as_str().unwrap();
        sheet.save(folder.join(format!("{name}.png"))).unwrap();
    }
}

/// Compares one plant with leaf cards on the left and sprigs on the right. Set
/// `PROCGENA_SPRIG_GALLERY` to a folder to save a picture for each plant, named
/// after its recipe, with the full view and close-ups.
fn compare_sprigs_with_cards(key: &str) {
    const N: u32 = 900;
    let i = Instance::new(InstanceDescriptor::new_without_display_handle());
    let a = block_on(i.request_adapter(&Default::default())).unwrap();
    let (device, q) = block_on(a.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&device);
    let library = asset_library();
    let target = Target::new(&device, [N, N]);
    let output = readable_output(&device, [N, N]);
    let row = (N * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
    let mut stage = Stage::new(&device);

    let [cards, sprigs] = ["balanced", "sprigs"].map(|detail| {
        let mut plant = super::flora(key);
        let value = std::sync::Arc::make_mut(&mut plant.value);
        value["game_level"] = "full".into();
        value["recipe"]["detail"] = detail.into();
        plant
    });
    let whole = View {
        grid: false,
        ..Default::default()
    };
    let mut close = View { zoom: 7., ..whole };
    close.centre_on(Vec3::new(0.12, 0.1, 0.3));
    let wires = View {
        mode: Mode::Wire,
        ..close
    };
    let views = [whole, close, wires];
    let mut sheet = image::RgbaImage::new(2 * N, views.len() as u32 * N);

    // Hide the third tree to capture the background for the overlap comparison.
    let mut e = device.create_command_encoder(&Default::default());
    let mut trees = [&cards, &sprigs, &cards]
        .map(|spec| super::super::grow(&generator, &device, &mut e, spec, &library).unwrap());
    q.submit([e.finish()]);
    assert!(trees[0].sprigs.is_none() && trees[1].sprigs.is_some());
    trees[2].indirect = None;
    trees[2].vertex_count = 0;

    let mut overlaps = 0.;
    let mut hits = vec![];
    for (y, view) in views.into_iter().enumerate() {
        // Save each image and identify the part under each point of an 8 by 8 grid
        // over the middle of the picture, where the plant stands.
        let mut pictures = vec![];
        let mut kinds = vec![];
        for mesh in &trees {
            let mut e = device.create_command_encoder(&Default::default());
            let (tx, rx) = std::sync::mpsc::channel();
            for k in 0..64 {
                let tx = tx.clone();
                let at = [k % 8, k / 8].map(|x| 0.25 + (x as f32 + 0.5) / 16.);
                let pick = Pick {
                    at,
                    done: Box::new(move |id, _| tx.send(id >> 24).unwrap()),
                };
                let output = output.create_view(&Default::default());
                stage.draw(
                    &q,
                    &device,
                    &mut e,
                    mesh,
                    &target,
                    &output,
                    view,
                    Some(pick),
                );
            }
            let buffer = device.create_buffer(&BufferDescriptor {
                label: Some("Sprig view"),
                size: u64::from(N * row),
                usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            e.copy_texture_to_buffer(
                output.as_image_copy(),
                TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(row),
                        rows_per_image: None,
                    },
                },
                output.size(),
            );
            q.submit([e.finish()]);
            buffer.map_async(MapMode::Read, .., |r| r.unwrap());
            device.poll(PollType::wait_indefinitely()).unwrap();
            let bytes = buffer.get_mapped_range(..).unwrap();
            pictures.push(image::RgbaImage::from_fn(N, N, |x, y| {
                let at = (y * row + 4 * x) as usize;
                image::Rgba(bytes[at..at + 4].try_into().unwrap())
            }));
            kinds.push(rx.try_iter().collect::<Vec<u32>>());
        }
        for (x, picture) in pictures[..2].iter().enumerate() {
            let [x, y] = [x, y].map(|at| at as i64 * i64::from(N));
            image::imageops::replace(&mut sheet, picture, x, y);
        }
        if let Some(folder) = std::env::var_os("PROCGENA_SPRIG_GALLERY") {
            let name = std::path::Path::new(&folder).join(format!("{key}.png"));
            sheet.save(name).unwrap();
        }

        // Compare the pixels covered by each tree and its shadow against the empty scene.
        if y == 0 {
            let [mut both, mut either] = [0, 0];
            for ((a, b), empty) in pictures[0]
                .pixels()
                .zip(pictures[1].pixels())
                .zip(pictures[2].pixels())
            {
                both += u32::from(a != empty && b != empty);
                either += u32::from(a != empty || b != empty);
            }
            let overlap = both as f32 / either as f32;
            eprintln!("{key}: crown overlap {overlap:.2}");
            assert!(both > 10_000, "{key} disappeared");
            overlaps = overlap;
        }

        // Sprigs should register at least two thirds as many hits on leaves, needles,
        // flowers, whole-branch cards and fruit (classes 7 to 10, 14 and 16) as cards.
        let foliage = |kind: &&u32| matches!(kind, 7..=10 | 14 | 16);
        let [on_cards, on_sprigs] = [0, 1].map(|i: usize| kinds[i].iter().filter(foliage).count());
        eprintln!("{key}: leaves picked: {on_cards} on cards, {on_sprigs} on sprigs");
        assert!(on_cards > 5, "{key}: the view misses the crown");
        hits.push([on_cards, on_sprigs]);
    }

    // Judge the plant once all its pictures are saved.
    assert!(overlaps > 0.7, "{key}: {overlaps}");
    for [on_cards, on_sprigs] in hits {
        assert!(
            on_sprigs * 3 >= on_cards * 2,
            "{key}: {on_sprigs} of {on_cards}"
        );
    }
}
