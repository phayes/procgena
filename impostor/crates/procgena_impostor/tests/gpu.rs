//! Bakes impostors on a real GPU: checks that each key is baked once, that
//! an impostor arrives with every level filled in, that the saved files
//! hold what the GPU holds, and that a bake the device can't do is refused.
//! Prints how long a bake takes from request to ready.
//!
//! Needs a GPU, so it is ignored by default. Run it with:
//!
//! ```bash
//! cargo test -p procgena_impostor --test gpu -- --include-ignored --nocapture
//! ```

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bevy::app::{PluginsState, TerminalCtrlCHandlerPlugin};
use bevy::prelude::*;
use bevy::render::gpu_readback::{Readback, ReadbackComplete};
use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
use bevy::tasks::tick_global_task_pools_on_main_thread;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use procgena_core::{GeneratorKind, OptionsHash, PoolId, SpecimenId};
use procgena_impostor::{
    BakeOutput, BakePart, BakeSettings, BakeStandardMaterial, BakedImpostor, ImpostorBakeCamera,
    ImpostorBatch, ImpostorBatchProgress, ImpostorKey, ImpostorPlugin, ImpostorRequest,
    ImpostorSettings, ImpostorWrites, bake_standard,
};

/// The longest the test waits for anything before failing.
const LIMIT: Duration = Duration::from_secs(120);

/// The layout the timing is reported for: 8 × 8 views of 256 texels.
const BAKE: BakeSettings = BakeSettings::new(8, 256);

/// Mip levels of `BAKE`'s atlases: views of 256 down to 8 texels.
const LEVELS: u32 = 6;

/// An app that renders without a window, with impostors saved to `cache`.
fn headless_app(cache: &Path) -> App {
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins
            .build()
            .disable::<PipelinedRenderingPlugin>()
            .disable::<TerminalCtrlCHandlerPlugin>()
            .disable::<WinitPlugin>()
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            }),
        ImpostorPlugin {
            settings: ImpostorSettings {
                cache_dir: Some(cache.to_path_buf()),
                ..default()
            },
        },
    ));

    // The renderer starts in the background; wait for it.
    while app.plugins_state() == PluginsState::Adding {
        tick_global_task_pools_on_main_thread();
    }
    app.finish();
    app.cleanup();
    app
}

/// A fresh, empty folder for one test.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "procgena_impostor_gpu_{name}_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// A request for a coloured cube with a sphere on top, under specimen slot
/// `slot`, baked with `bake`.
fn request(app: &mut App, slot: u32, bake: BakeSettings) -> ImpostorRequest {
    let world = app.world_mut();
    let shapes = [
        (
            Mesh::from(Cuboid::new(1.0, 1.0, 1.0)),
            Color::srgb(0.8, 0.3, 0.1),
        ),
        (
            Mesh::from(Sphere::new(0.4)).translated_by(Vec3::Y * 0.7),
            Color::srgb(0.2, 0.6, 0.9),
        ),
    ];
    let mut parts = Vec::new();
    for (mesh, colour) in shapes {
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        let material = StandardMaterial::from(colour);
        let mut bake_materials = world.resource_mut::<Assets<BakeStandardMaterial>>();
        let albedo = bake_materials.add(bake_standard(&material, BakeOutput::Albedo));
        let normal = bake_materials.add(bake_standard(&material, BakeOutput::Normal));
        parts.push(BakePart::new(mesh, albedo, normal));
    }
    let pool = PoolId::new(GeneratorKind::from_key("impostor.gpu_test"), OptionsHash(0));
    ImpostorRequest {
        key: ImpostorKey::specimen(SpecimenId::new(0, pool, slot), bake, &[]),
        parts,
        wait_for: Vec::new(),
    }
}

/// Updates `app` until `done` holds, recording every bake camera seen in
/// `cameras`. Returns how long it took. Panics after [`LIMIT`].
fn update_until(
    app: &mut App,
    what: &str,
    cameras: &mut HashSet<Entity>,
    mut done: impl FnMut(&mut App) -> bool,
) -> Duration {
    let start = Instant::now();
    loop {
        app.update();
        let world = app.world_mut();
        cameras.extend(
            world
                .query_filtered::<Entity, With<ImpostorBakeCamera>>()
                .iter(world),
        );
        if done(app) {
            return start.elapsed();
        }
        assert!(start.elapsed() < LIMIT, "timed out waiting for {what}");
    }
}

/// The impostor on `entity`, once it is ready.
fn baked(app: &App, entity: Entity) -> Option<BakedImpostor> {
    app.world().get::<BakedImpostor>(entity).cloned()
}

/// Reads level 0 of `image` back from the GPU, rows packed tightly.
fn read_level_0(app: &mut App, image: Handle<Image>, size: u32) -> Vec<u8> {
    #[derive(Resource, Default)]
    struct Read(Option<Vec<u8>>);
    app.world_mut().insert_resource(Read::default());
    app.world_mut().spawn(Readback::texture(image)).observe(
        |event: On<ReadbackComplete>, mut read: ResMut<Read>, mut commands: Commands| {
            read.0.get_or_insert_with(|| event.data.clone());
            commands.entity(event.entity).try_despawn();
        },
    );
    update_until(app, "the readback", &mut HashSet::new(), |app| {
        app.world().resource::<Read>().0.is_some()
    });
    let data = app
        .world_mut()
        .remove_resource::<Read>()
        .unwrap()
        .0
        .unwrap();

    // Drop the padding the GPU adds to each row.
    let row = size as usize * 4;
    let padded = row.div_ceil(256) * 256;
    (0..size as usize)
        .flat_map(|y| &data[y * padded..y * padded + row])
        .copied()
        .collect()
}

/// Decodes `<key>.<atlas>.<level>.png` in `dir`.
fn saved(dir: &Path, key: ImpostorKey, atlas: &str, level: u32) -> image::RgbaImage {
    image::open(dir.join(format!("{key}.{atlas}.{level}.png")))
        .unwrap_or_else(|error| panic!("{atlas} level {level}: {error}"))
        .into_rgba8()
}

/// An sRGB byte in linear light.
fn linear(value: u8) -> f32 {
    let v = f32::from(value) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Checks that level `level` (colour, then normals and depth) is made from
/// level 0 (`full`) where a texel's whole footprint in level 0 is covered:
/// then every level between is fully covered too, so its colour is the
/// footprint's mean in linear light and its depth the footprint's mean,
/// within one rounding per level. Also checks the level isn't empty.
fn assert_made_from_full(full: &[image::RgbaImage; 2], small: [image::RgbaImage; 2], level: u32) {
    let [full_colour, full_detail] = full;
    let [small_colour, small_detail] = small;
    let side = 1u32 << level;
    let mut checked = 0;
    for (x, y, colour) in small_colour.enumerate_pixels() {
        let footprint: Vec<(u32, u32)> = (0..side * side)
            .map(|i| (x * side + i % side, y * side + i / side))
            .collect();
        if footprint
            .iter()
            .any(|&(fx, fy)| full_colour.get_pixel(fx, fy).0[3] == 0)
        {
            continue;
        }
        checked += 1;
        let count = footprint.len() as f32;
        for channel in 0..3 {
            let mean = footprint
                .iter()
                .map(|&(fx, fy)| linear(full_colour.get_pixel(fx, fy).0[channel]))
                .sum::<f32>()
                / count;
            let got = linear(colour.0[channel]);
            assert!(
                (got - mean).abs() <= 0.01 * level as f32,
                "level {level} ({x}, {y}) colour {channel}: {got} against {mean}"
            );
        }
        let depth = footprint
            .iter()
            .map(|&(fx, fy)| f32::from(full_detail.get_pixel(fx, fy).0[3]))
            .sum::<f32>()
            / count;
        let got = f32::from(small_detail.get_pixel(x, y).0[3]);
        assert!(
            (got - depth).abs() <= level as f32,
            "level {level} ({x}, {y}) depth: {got} against {depth}"
        );
    }
    assert!(checked > 0, "level {level} has fully covered texels");
}

#[test]
#[ignore = "requires a GPU"]
fn bakes_finish_on_the_gpu_once_per_key_and_save_what_it_holds() {
    let cache = folder("bakes");
    let mut app = headless_app(&cache);
    let mut cameras = HashSet::new();

    // One key asked for twice, another through a batch.
    let first = request(&mut app, 1, BAKE);
    let key = first.key;
    let a = app.world_mut().spawn(first.clone()).id();
    let b = app.world_mut().spawn(first).id();
    let batched = request(&mut app, 2, BAKE);
    let batch = app
        .world_mut()
        .spawn(ImpostorBatch::new(vec![batched]))
        .id();

    // Cold: pipelines are built on the way.
    let cold = update_until(&mut app, "the first impostor", &mut cameras, |app| {
        baked(app, a).is_some() && baked(app, b).is_some()
    });
    let impostor = baked(&app, a).unwrap().0;
    assert_eq!(baked(&app, b).unwrap().0, impostor, "one impostor per key");

    // Ready with every level, on the GPU's own textures.
    for handle in [&impostor.albedo, &impostor.normal] {
        let image = app.world().resource::<Assets<Image>>().get(handle).unwrap();
        assert_eq!(image.texture_descriptor.mip_level_count, LEVELS);
        assert_eq!(image.width(), BAKE.atlas_size());
    }

    // The batch finishes, and every file is written.
    update_until(&mut app, "the batch and the files", &mut cameras, |app| {
        let world = app.world();
        let progress = world.get::<ImpostorBatchProgress>(batch).unwrap();
        progress.done == 1
            && progress.total == 1
            && world.resource::<ImpostorWrites>().pending() == 0
    });
    assert_eq!(cameras.len(), 4, "two cameras for each of the two keys");

    // Warm: another bake with the pipelines built.
    let warm_request = request(&mut app, 3, BAKE);
    let warm_entity = app.world_mut().spawn(warm_request).id();
    let warm = update_until(&mut app, "the warm impostor", &mut cameras, |app| {
        baked(app, warm_entity).is_some()
    });
    println!(
        "8 × 8 by 256, request to ready: cold {:.0} ms, warm {:.0} ms",
        cold.as_secs_f64() * 1e3,
        warm.as_secs_f64() * 1e3
    );

    // The saved levels have the sizes their levels should have, and each
    // smaller one halves the one above.
    let size = BAKE.atlas_size();
    for atlas in ["albedo", "normal"] {
        for level in 0..LEVELS {
            let png = saved(&cache, key, atlas, level);
            assert_eq!(
                png.dimensions(),
                (size >> level, size >> level),
                "{atlas} {level}"
            );
        }
    }
    let full = [
        saved(&cache, key, "albedo", 0),
        saved(&cache, key, "normal", 0),
    ];
    for level in 1..LEVELS {
        let small = [
            saved(&cache, key, "albedo", level),
            saved(&cache, key, "normal", level),
        ];
        assert_made_from_full(&full, small, level);
    }

    // The full-size files hold exactly what the GPU holds, read back on
    // their own path, and empty texels were filled from the object.
    for (atlas, handle) in [("albedo", &impostor.albedo), ("normal", &impostor.normal)] {
        let gpu = read_level_0(&mut app, handle.clone(), size);
        assert_eq!(saved(&cache, key, atlas, 0).into_raw(), gpu, "{atlas}");
    }
    let albedo = saved(&cache, key, "albedo", 0);
    let filled = albedo
        .pixels()
        .filter(|p| p.0[3] == 0 && p.0[..3] != [0, 0, 0])
        .count();
    assert!(filled > 0, "empty texels are filled from the object");
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
#[ignore = "requires a GPU"]
fn a_bake_the_device_cannot_do_is_refused_once() {
    let cache = folder("refused");
    let mut app = headless_app(&cache);

    // An atlas of 64 × 512 = 32768 texels a side, over every GPU's limit.
    let too_large = request(&mut app, 4, BakeSettings::new(64, 512));
    let entity = app.world_mut().spawn(too_large).id();
    let mut cameras = HashSet::new();
    let mut frames = 0;
    update_until(&mut app, "frames to pass", &mut cameras, |_| {
        frames += 1;
        frames == 30
    });
    assert!(cameras.is_empty(), "no bake starts");
    assert!(baked(&app, entity).is_none());
    assert_eq!(app.world().resource::<ImpostorWrites>().pending(), 0);
    let _ = std::fs::remove_dir_all(&cache);
}
