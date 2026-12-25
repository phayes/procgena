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
            0.70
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
    let views = [whole, close, View { mode: 3, ..close }];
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
