//! Bakes impostors on a real GPU: checks that each key is baked once, that
//! an impostor arrives with every level filled in, that the saved files
//! hold what the GPU holds and are loaded again instead of baking, and that
//! a bake the device can't do is refused. Prints how long a bake takes from
//! request to ready, how long saving and loading take, and file sizes.
//!
//! Needs a GPU, so it is ignored by default. Run it with:
//!
//! ```bash
//! cargo test -p procgena_impostor --test gpu -- --include-ignored --nocapture
//! ```

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use bevy::app::{PluginsState, TerminalCtrlCHandlerPlugin};
use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormatSupport, CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::render::gpu_readback::{Readback, ReadbackComplete};
use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{
    BufferInitDescriptor, BufferUsages, LoadOp, Operations, RenderPassColorAttachment,
    RenderPassDescriptor, StoreOp, TextureFormat,
};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::tasks::tick_global_task_pools_on_main_thread;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use procgena_core::{GeneratorKind, OptionsHash, PoolId, SpecimenId};
use procgena_impostor::{
    BakePart, BakeSettings, BakeStandardMaterial, BakedImpostor, FirstLevelToDraw,
    FirstLevelsToDraw, Impostor, ImpostorBakeCamera, ImpostorBatch, ImpostorBatchProgress,
    ImpostorKey, ImpostorMaterial, ImpostorPlugin, ImpostorQuad, ImpostorRequest, ImpostorSettings,
    ImpostorWrites, Impostors, bake_standard,
};

/// The longest the test waits for anything before failing.
const LIMIT: Duration = Duration::from_secs(120);

/// The layout the timing is reported for: 8 × 8 views of 256 texels.
const BAKE: BakeSettings = BakeSettings::new(8, 256);

/// Mip levels of `BAKE`'s atlases: views of 256 down to 8 texels.
const LEVELS: u32 = 6;

/// The two saved atlases: their name in the files, and whether they hold
/// sRGB colour.
const TEXTURES: [(&str, bool); 2] = [("albedo", true), ("normal", false)];

/// The saved depth: its name in the files, and that it is linear.
const DEPTH: (&str, bool) = ("depth", false);

/// The formats of colour, normals and depth saved exactly.
const EXACT: [TextureFormat; 3] = [
    TextureFormat::Rgba8UnormSrgb,
    TextureFormat::Rgba8Unorm,
    TextureFormat::R8Unorm,
];

/// The formats of colour, normals and depth saved in blocks.
const BLOCKS: [TextureFormat; 3] = [
    TextureFormat::Bc7RgbaUnormSrgb,
    TextureFormat::Bc7RgbaUnorm,
    TextureFormat::Bc4RUnorm,
];

/// An app that renders without a window, with impostors saved to `cache`,
/// as BC7 where it can be if `save_as_bc7` is set. Unless `bc7` is set,
/// the app acts as if the GPU couldn't sample BC7.
fn headless_app(cache: &Path, bc7: bool, save_as_bc7: bool) -> App {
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
                save_as_bc7,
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
    let supported = app.world().resource::<CompressedImageFormatSupport>().0;
    if bc7 {
        assert!(
            supported.contains(CompressedImageFormats::BC),
            "this GPU can't sample BC7"
        );
    } else {
        app.insert_resource(CompressedImageFormatSupport(CompressedImageFormats::NONE));
    }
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
    request_with(app, slot, bake, |_, material| material)
}

/// [`request`], with each part's material changed by `change`, which is
/// given the part's index (0 for the cube, 1 for the sphere) and its
/// material.
fn request_with(
    app: &mut App,
    slot: u32,
    bake: BakeSettings,
    mut change: impl FnMut(usize, StandardMaterial) -> StandardMaterial,
) -> ImpostorRequest {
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
    for (index, (mesh, colour)) in shapes.into_iter().enumerate() {
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        let material = change(index, StandardMaterial::from(colour));
        let mut bake_materials = world.resource_mut::<Assets<BakeStandardMaterial>>();
        parts.push(BakePart::new(mesh, |output| {
            bake_materials.add(bake_standard(&material, output))
        }));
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

/// Whether `app` has saved everything it baked.
fn saved_all(app: &mut App) -> bool {
    app.world().resource::<ImpostorWrites>().pending() == 0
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

/// The path of `key`'s saved `texture` in `dir`.
fn file(dir: &Path, key: ImpostorKey, texture: &str) -> PathBuf {
    dir.join(format!("{key}.{texture}.ktx2"))
}

/// Reads `key`'s saved `texture` in `dir` with Bevy's own KTX2 reader.
fn saved(dir: &Path, key: ImpostorKey, (texture, srgb): (&str, bool)) -> Image {
    let bytes =
        std::fs::read(file(dir, key, texture)).unwrap_or_else(|error| panic!("{texture}: {error}"));
    Image::from_buffer(
        &bytes,
        ImageType::Extension("ktx2"),
        CompressedImageFormats::BC,
        srgb,
        ImageSampler::Default,
        RenderAssetUsages::default(),
    )
    .unwrap_or_else(|error| panic!("{texture}: {error}"))
}

/// One level of an RGBA texture.
struct Level {
    side: u32,
    data: Vec<u8>,
}

impl Level {
    fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let at = (y * self.side + x) as usize * 4;
        self.data[at..at + 4].try_into().unwrap()
    }
}

/// Every level of `image`, an RGBA texture, from the full size down.
fn levels(image: &Image) -> Vec<Level> {
    let data = image.data.as_ref().unwrap();
    let mut levels = Vec::new();
    let mut at = 0;
    for level in 0..image.texture_descriptor.mip_level_count {
        let side = image.width() >> level;
        let length = (side * side * 4) as usize;
        levels.push(Level {
            side,
            data: data[at..at + length].to_vec(),
        });
        at += length;
    }
    assert_eq!(at, data.len(), "every byte belongs to a level");
    levels
}

/// Every level of `image`, a BC7 texture, decoded to RGBA, from the full
/// size down.
fn decode_bc7(image: &Image) -> Vec<Level> {
    let data = image.data.as_ref().unwrap();
    let mut levels = Vec::new();
    let mut at = 0;
    for level in 0..image.texture_descriptor.mip_level_count {
        let side = image.width() >> level;
        let blocks = side / 4;
        let mut pixels = vec![0; (side * side * 4) as usize];
        for by in 0..blocks {
            for bx in 0..blocks {
                let start = ((by * 4 * side + bx * 4) * 4) as usize;
                bcdec_rs::bc7(&data[at..at + 16], &mut pixels[start..], side as usize * 4);
                at += 16;
            }
        }
        levels.push(Level { side, data: pixels });
    }
    assert_eq!(at, data.len(), "every block belongs to a level");
    levels
}

/// Every level of `image`, a one-channel texture of single bytes or of BC4
/// blocks, as bytes, from the full size down.
fn depth_levels(image: &Image) -> Vec<Vec<u8>> {
    let data = image.data.as_ref().unwrap();
    let bc4 = image.texture_descriptor.format == TextureFormat::Bc4RUnorm;
    let mut levels = Vec::new();
    let mut at = 0;
    for level in 0..image.texture_descriptor.mip_level_count {
        let side = image.width() >> level;
        if !bc4 {
            let length = (side * side) as usize;
            levels.push(data[at..at + length].to_vec());
            at += length;
            continue;
        }
        let blocks = side / 4;
        let mut pixels = vec![0; (side * side) as usize];
        for by in 0..blocks {
            for bx in 0..blocks {
                let start = (by * 4 * side + bx * 4) as usize;
                bcdec_rs::bc4(
                    &data[at..at + 8],
                    &mut pixels[start..],
                    side as usize,
                    false,
                );
                at += 8;
            }
        }
        levels.push(pixels);
    }
    assert_eq!(at, data.len(), "every byte belongs to a level");
    levels
}

/// `normals`, the levels of a saved normal atlas, with the levels of
/// `depth` put back in their alpha, as the GPU holds a fresh impostor's
/// normal atlas. Checks that the saved normals' alpha was at least
/// `alpha`: 255 when saved exactly, 254 as BC7.
fn with_depth(mut normals: Vec<Level>, depth: &[Vec<u8>], alpha: u8) -> Vec<Level> {
    assert_eq!(normals.len(), depth.len(), "as many depth levels");
    for (level, depth) in normals.iter_mut().zip(depth) {
        assert_eq!(level.data.len(), depth.len() * 4);
        for (texel, &d) in level.data.chunks_mut(4).zip(depth) {
            assert!(texel[3] >= alpha, "the saved normals hold no depth");
            texel[3] = d;
        }
    }
    normals
}

/// The median, 95th percentile and largest of `values`.
fn spread(mut values: Vec<f32>) -> [f32; 3] {
    values.sort_by(f32::total_cmp);
    let at = |share: f32| values[((values.len() - 1) as f32 * share).round() as usize];
    [at(0.5), at(0.95), at(1.0)]
}

/// Prints, for each level, how far the BC7 normals and depths are from the
/// exact ones over the texels the exact colour covers: the normal's angle
/// in degrees, and the depth as a share of the bounding sphere's radius.
/// Also how many texels BC7 covers or uncovers. Each of `exact` and `bc7`
/// is the colour levels, then the normal levels.
fn print_bc7_error(exact: [&[Level]; 2], bc7: [&[Level]; 2]) {
    // Depth 0 to 1 spans the sphere's diameter and a margin of 1/256 of
    // its radius on each side.
    let radius_per_step = 2.0 * (1.0 + 1.0 / 256.0) / 255.0;
    let normal = |p: [u8; 4]| {
        Vec3::new(f32::from(p[0]), f32::from(p[1]), f32::from(p[2])) / 127.5 - Vec3::ONE
    };
    println!(
        "level  covered  changed at 0 / 0.5  angle median/p95/max (°)  \
         depth median/p95/max (× radius)  colour median/p95/max (sRGB steps)"
    );
    for level in 0..exact[0].len() {
        let [exact_colour, exact_normal] = exact.map(|levels| &levels[level]);
        let [bc7_colour, bc7_normal] = bc7.map(|levels| &levels[level]);
        let mut angles = Vec::new();
        let mut depths = Vec::new();
        let mut colours = Vec::new();
        let mut changed = [0; 2];
        for y in 0..exact_colour.side {
            for x in 0..exact_colour.side {
                let (a, b) = (exact_colour.pixel(x, y), bc7_colour.pixel(x, y));
                changed[0] += usize::from((a[3] > 0) != (b[3] > 0));
                changed[1] += usize::from((a[3] >= 128) != (b[3] >= 128));
                if a[3] == 0 {
                    continue;
                }
                let steps = (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap();
                colours.push(f32::from(steps));
                let (a, b) = (exact_normal.pixel(x, y), bc7_normal.pixel(x, y));
                let cos = normal(a).normalize().dot(normal(b).normalize());
                angles.push(cos.clamp(-1.0, 1.0).acos().to_degrees());
                depths.push(f32::from(a[3].abs_diff(b[3])) * radius_per_step);
            }
        }
        let covered = angles.len();
        let [am, ap, ax] = spread(angles);
        let [dm, dp, dx] = spread(depths);
        let [cm, cp, cx] = spread(colours);
        println!(
            "{level:>5}  {covered:>7}  {:>8} / {:<8}  {am:.2} / {ap:.2} / {ax:.2}  \
             {dm:.4} / {dp:.4} / {dx:.4}  {cm} / {cp} / {cx}",
            changed[0], changed[1]
        );
    }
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
fn assert_made_from_full(full: [&Level; 2], small: [&Level; 2], level: u32) {
    let [full_colour, full_detail] = full;
    let [small_colour, small_detail] = small;
    let side = 1u32 << level;
    let mut checked = 0;
    for y in 0..small_colour.side {
        for x in 0..small_colour.side {
            let colour = small_colour.pixel(x, y);
            let footprint: Vec<(u32, u32)> = (0..side * side)
                .map(|i| (x * side + i % side, y * side + i / side))
                .collect();
            if footprint
                .iter()
                .any(|&(fx, fy)| full_colour.pixel(fx, fy)[3] == 0)
            {
                continue;
            }
            checked += 1;
            let count = footprint.len() as f32;
            for (channel, &value) in colour[..3].iter().enumerate() {
                let mean = footprint
                    .iter()
                    .map(|&(fx, fy)| linear(full_colour.pixel(fx, fy)[channel]))
                    .sum::<f32>()
                    / count;
                let got = linear(value);
                assert!(
                    (got - mean).abs() <= 0.01 * level as f32,
                    "level {level} ({x}, {y}) colour {channel}: {got} against {mean}"
                );
            }
            let depth = footprint
                .iter()
                .map(|&(fx, fy)| f32::from(full_detail.pixel(fx, fy)[3]))
                .sum::<f32>()
                / count;
            let got = f32::from(small_detail.pixel(x, y)[3]);
            assert!(
                (got - depth).abs() <= level as f32,
                "level {level} ({x}, {y}) depth: {got} against {depth}"
            );
        }
    }
    assert!(checked > 0, "level {level} has fully covered texels");
}

/// Asks a fresh app on `cache` for the impostor saved under `slot`, and
/// checks that it is read from disk, not baked, with its colour, normals
/// and depth in `formats` and every level. Returns how long it took to
/// arrive.
fn load_again(cache: &Path, bc7: bool, slot: u32, formats: [TextureFormat; 3]) -> Duration {
    let mut app = headless_app(cache, bc7, true);
    let mut cameras = HashSet::new();
    let asked = request(&mut app, slot, BAKE);
    let entity = app.world_mut().spawn(asked).id();
    let took = update_until(&mut app, "the saved impostor", &mut cameras, |app| {
        baked(app, entity).is_some()
    });
    assert!(cameras.is_empty(), "a saved impostor is not baked again");
    let impostor = baked(&app, entity).unwrap().0;
    let images = app.world().resource::<Assets<Image>>();
    let depth = impostor
        .depth
        .as_ref()
        .expect("a loaded impostor has depth");
    for (handle, format) in [
        (&impostor.albedo, formats[0]),
        (&impostor.normal, formats[1]),
        (depth, formats[2]),
    ] {
        let image = images.get(handle).unwrap();
        assert_eq!(image.texture_descriptor.format, format);
        assert_eq!(image.texture_descriptor.mip_level_count, LEVELS);
        assert_eq!(image.width(), BAKE.atlas_size());
    }
    took
}

/// Roughness, reflectance and metallic of the test object's two parts: a
/// glossy cube and a rough metal sphere.
const MATERIALS: [[f32; 3]; 2] = [[0.2, 0.5, 0.0], [0.9, 0.3, 1.0]];

/// [`request`] for an impostor with a material texture, whose parts have
/// the roughness, reflectance and metallic of [`MATERIALS`], and no
/// occlusion texture.
fn material_request(app: &mut App, slot: u32, bake: BakeSettings) -> ImpostorRequest {
    request_with(app, slot, bake.with_material(), |index, mut material| {
        let [roughness, reflectance, metallic] = MATERIALS[index];
        material.perceptual_roughness = roughness;
        material.reflectance = reflectance;
        material.metallic = metallic;
        material
    })
}

/// The shared material drawing `key`'s impostor, and the material texture
/// it binds.
fn drawn_with(app: &App, key: ImpostorKey) -> (Handle<ImpostorMaterial>, Option<Handle<Image>>) {
    let handle = app
        .world()
        .resource::<Impostors>()
        .material(key)
        .expect("the impostor is kept")
        .clone();
    let material = app
        .world()
        .resource::<Assets<ImpostorMaterial>>()
        .get(&handle);
    let texture = material.unwrap().extension.material.clone();
    (handle, texture)
}

/// Draws `impostor` with `material` from a camera 3 m away, lit by one sun
/// and the app's ambient light, and reads the picture back once two
/// pictures in a row agree and show the impostor. Removes what it spawned.
fn draw(app: &mut App, impostor: &Impostor, material: Handle<ImpostorMaterial>) -> Vec<u8> {
    draw_lit(app, impostor, material, true)
}

/// [`draw`], lit by the app's ambient light alone unless `sun` is set.
/// Without the sun the picture is not tone mapped, so its linear values are
/// proportional to the light.
fn draw_lit(
    app: &mut App,
    impostor: &Impostor,
    material: Handle<ImpostorMaterial>,
    sun: bool,
) -> Vec<u8> {
    const SIZE: u32 = 128;
    let world = app.world_mut();
    let mut image = Image::new_target_texture(SIZE, SIZE, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= bevy::render::render_resource::TextureUsages::COPY_SRC;
    let target = world.resource_mut::<Assets<Image>>().add(image);
    let quad = world.resource::<ImpostorQuad>().clone();
    let mut spawned = vec![
        world
            .spawn((
                Camera3d::default(),
                Camera {
                    clear_color: ClearColorConfig::Custom(Color::BLACK),
                    ..default()
                },
                bevy::camera::RenderTarget::Image(target.clone().into()),
                Msaa::Off,
                Transform::from_xyz(0.0, 0.6, 3.0).looking_at(Vec3::Y * 0.2, Vec3::Y),
            ))
            .id(),
        world.spawn(impostor.bundle(&quad, material)).id(),
    ];
    if !sun {
        world
            .entity_mut(spawned[0])
            .insert(bevy::core_pipeline::tonemapping::Tonemapping::None);
    }
    if sun {
        spawned.push(
            world
                .spawn((
                    DirectionalLight::default(),
                    Transform::from_xyz(1.0, 2.0, 1.5).looking_at(Vec3::ZERO, Vec3::Y),
                ))
                .id(),
        );
    }

    let picture = settled(app, &target, SIZE);
    for entity in spawned {
        app.world_mut().entity_mut(entity).despawn();
    }
    picture
}

/// Updates `app` until the pipelines are built and two pictures in a row
/// of `target`, `size` texels square, agree and show more than 500 pixels
/// that aren't black, and returns that picture.
fn settled(app: &mut App, target: &Handle<Image>, size: u32) -> Vec<u8> {
    let start = Instant::now();
    let mut previous: Option<Vec<u8>> = None;
    loop {
        for _ in 0..5 {
            app.update();
        }
        let picture = read_level_0(app, target.clone(), size);
        let shown = picture.chunks(4).filter(|p| p[..3] != [0, 0, 0]).count();
        if shown > 500 && previous.as_ref() == Some(&picture) {
            return picture;
        }
        previous = Some(picture);
        assert!(start.elapsed() < LIMIT, "timed out waiting for the picture");
    }
}

/// Draws `impostor` with `material`, if given, from a camera above and in
/// front of it that has a depth prepass, lit by a sun from the left with
/// shadow maps on, and reads the picture back once it settles. With
/// `ground`, the impostor stands on a grey ground, where its shadow falls
/// to its right; without, the background is black. Removes what it
/// spawned.
fn draw_shadowed(
    app: &mut App,
    impostor: Option<(&Impostor, Handle<ImpostorMaterial>)>,
    ground: bool,
) -> Vec<u8> {
    const SIZE: u32 = 128;
    let world = app.world_mut();
    let mut image = Image::new_target_texture(SIZE, SIZE, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= bevy::render::render_resource::TextureUsages::COPY_SRC;
    let target = world.resource_mut::<Assets<Image>>().add(image);
    let mut spawned = vec![
        world
            .spawn((
                Camera3d::default(),
                Camera {
                    clear_color: ClearColorConfig::Custom(Color::BLACK),
                    ..default()
                },
                bevy::camera::RenderTarget::Image(target.clone().into()),
                Msaa::Off,
                bevy::core_pipeline::prepass::DepthPrepass,
                Transform::from_xyz(0.6, 2.5, 4.0).looking_at(Vec3::new(0.6, -0.3, 0.0), Vec3::Y),
            ))
            .id(),
        world
            .spawn((
                DirectionalLight {
                    shadow_maps_enabled: true,
                    ..default()
                },
                Transform::from_xyz(-3.0, 2.5, 0.5).looking_at(Vec3::ZERO, Vec3::Y),
            ))
            .id(),
    ];
    if let Some((impostor, material)) = impostor {
        let quad = world.resource::<ImpostorQuad>().clone();
        spawned.push(world.spawn(impostor.bundle(&quad, material)).id());
    }
    if ground {
        // The cube's base is at y = -0.5.
        let mesh = world
            .resource_mut::<Assets<Mesh>>()
            .add(Plane3d::default().mesh().size(8.0, 8.0));
        let grey = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(Color::srgb(0.5, 0.5, 0.45));
        spawned.push(
            world
                .spawn((
                    Mesh3d(mesh),
                    MeshMaterial3d(grey),
                    Transform::from_xyz(0.0, -0.5, 0.0),
                ))
                .id(),
        );
    }

    let picture = settled(app, &target, SIZE);
    for entity in spawned {
        app.world_mut().entity_mut(entity).despawn();
    }
    picture
}

#[test]
#[ignore = "requires a GPU"]
fn materials_are_baked_saved_loaded_and_drawn() {
    // Saved as exact RGBA.
    let cache = folder("material");
    let mut app = headless_app(&cache, true, false);
    let mut cameras = HashSet::new();
    let asked = material_request(&mut app, 6, BAKE);
    let key = asked.key;
    let entity = app.world_mut().spawn(asked).id();
    let took = update_until(&mut app, "the impostor", &mut cameras, |app| {
        baked(app, entity).is_some()
    });
    update_until(&mut app, "the files", &mut cameras, saved_all);
    assert_eq!(cameras.len(), 3, "one camera per texture");
    println!(
        "8 × 8 by 256 with a material, request to ready, cold: {:.0} ms",
        took.as_secs_f64() * 1e3
    );

    // The material texture, finished at half size, holds the parts'
    // values: most texels one part's, the rest where the parts meet, or
    // the filling meets them, a mix of both. Occlusion is 1 throughout.
    let impostor = baked(&app, entity).unwrap().0;
    let (material, texture) = drawn_with(&app, key);
    let texture = texture.expect("the impostor has a material texture");
    let half = BAKE.atlas_size() / 2;
    let image = app
        .world()
        .resource::<Assets<Image>>()
        .get(&texture)
        .unwrap();
    assert_eq!(image.texture_descriptor.format, TextureFormat::Rgba8Unorm);
    assert_eq!(image.texture_descriptor.mip_level_count, LEVELS - 1);
    assert_eq!(image.width(), half);
    let gpu = read_level_0(&mut app, texture, half);
    let expected = MATERIALS.map(|values| values.map(|v| (v * 255.0).round() as u8));
    let mut found = [0; 2];
    let mut mixed = 0;
    for texel in gpu.chunks(4) {
        assert_eq!(texel[3], 255, "occlusion");
        let part = expected
            .iter()
            .position(|values| (0..3).all(|i| texel[i].abs_diff(values[i]) <= 1));
        match part {
            Some(part) => found[part] += 1,
            None => mixed += 1,
        }
    }
    let texels = (half * half) as usize;
    assert!(found.iter().all(|&count| count > texels / 10), "{found:?}");
    assert!(mixed < texels / 10, "{mixed} of {texels} texels mixed");

    // Saved as a third file holding what the GPU holds.
    let saved_material = saved(&cache, key, ("material", false));
    assert_eq!(
        saved_material.texture_descriptor.format,
        TextureFormat::Rgba8Unorm
    );
    assert_eq!(
        saved_material.texture_descriptor.mip_level_count,
        LEVELS - 1
    );
    assert_eq!(saved_material.width(), half);
    assert!(levels(&saved_material)[0].data == gpu);

    // The material changes the picture, and a later run that reads the
    // files draws the same picture as the fresh bake.
    let fresh = draw(&mut app, &impostor, material.clone());
    let mut without = app
        .world()
        .resource::<Assets<ImpostorMaterial>>()
        .get(&material)
        .unwrap()
        .clone();
    without.extension.material = None;
    let without = app
        .world_mut()
        .resource_mut::<Assets<ImpostorMaterial>>()
        .add(without);
    let plain = draw(&mut app, &impostor, without);
    assert!(fresh != plain, "the material changes the picture");
    drop(app);
    let mut app = headless_app(&cache, true, false);
    let mut cameras = HashSet::new();
    let asked = material_request(&mut app, 6, BAKE);
    let entity = app.world_mut().spawn(asked).id();
    update_until(&mut app, "the saved impostor", &mut cameras, |app| {
        baked(app, entity).is_some()
    });
    assert!(cameras.is_empty(), "a saved impostor is not baked again");
    let loaded = baked(&app, entity).unwrap().0;
    let (material, texture) = drawn_with(&app, key);
    assert!(texture.is_some(), "the loaded impostor has its material");
    let again = draw(&mut app, &loaded, material);
    assert!(again == fresh, "the loaded impostor draws as the fresh one");
    drop(app);
    let _ = std::fs::remove_dir_all(&cache);

    // Saved as BC7, the material is BC7 too, at its own size, and is read
    // back as BC7.
    let cache = folder("material_bc7");
    let mut app = headless_app(&cache, true, true);
    let mut cameras = HashSet::new();
    let asked = material_request(&mut app, 7, BAKE);
    let key = asked.key;
    let entity = app.world_mut().spawn(asked).id();
    update_until(&mut app, "the impostor", &mut cameras, |app| {
        baked(app, entity).is_some()
    });
    update_until(&mut app, "the BC7 files", &mut cameras, saved_all);
    drop(app);
    let compressed = saved(&cache, key, ("material", false));
    assert_eq!(
        compressed.texture_descriptor.format,
        TextureFormat::Bc7RgbaUnorm
    );
    assert_eq!(compressed.texture_descriptor.mip_level_count, LEVELS - 1);
    assert_eq!(compressed.width(), half);
    let mut app = headless_app(&cache, true, true);
    let mut cameras = HashSet::new();
    let asked = material_request(&mut app, 7, BAKE);
    let entity = app.world_mut().spawn(asked).id();
    update_until(&mut app, "the saved BC7 impostor", &mut cameras, |app| {
        baked(app, entity).is_some()
    });
    assert!(cameras.is_empty(), "a saved impostor is not baked again");
    let (_, texture) = drawn_with(&app, key);
    let images = app.world().resource::<Assets<Image>>();
    let image = images.get(&texture.unwrap()).unwrap();
    assert_eq!(image.texture_descriptor.format, TextureFormat::Bc7RgbaUnorm);
    assert_eq!(image.width(), half);
    drop(app);
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
#[ignore = "requires a GPU"]
fn a_material_textures_occlusion_darkens_the_drawn_impostor() {
    // Occlusion is the red channel of a material's occlusion texture: here
    // one texel of 64 / 255, about a quarter, for both parts.
    const OCCLUSION: u8 = 64;
    let cache = folder("occlusion");
    let mut app = headless_app(&cache, true, false);
    let texture = app
        .world_mut()
        .resource_mut::<Assets<Image>>()
        .add(Image::new_fill(
            bevy::render::render_resource::Extent3d::default(),
            bevy::render::render_resource::TextureDimension::D2,
            &[OCCLUSION, OCCLUSION, OCCLUSION, 255],
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::default(),
        ));

    // Two impostors of the same rough, dull object, one with the occlusion
    // texture and one without, so that diffuse ambient light is nearly all
    // the light they reflect.
    let dull = |mut material: StandardMaterial| {
        material.perceptual_roughness = 1.0;
        material.reflectance = 0.0;
        material.metallic = 0.0;
        material
    };
    let mut cameras = HashSet::new();
    let bake = BAKE.with_material();
    let mut drawn = Vec::new();
    for (slot, occluded) in [(8, false), (9, true)] {
        let asked = request_with(&mut app, slot, bake, |_, material| {
            let mut material = dull(material);
            if occluded {
                material.occlusion_texture = Some(texture.clone());
            }
            material
        });
        let key = asked.key;
        let entity = app.world_mut().spawn(asked).id();
        update_until(&mut app, "the impostor", &mut cameras, |app| {
            baked(app, entity).is_some()
        });
        let impostor = baked(&app, entity).unwrap().0;
        let (material, _) = drawn_with(&app, key);
        drawn.push((impostor, material));
    }

    // The occluded impostor's material texture holds the occlusion, the
    // other's holds 1, everywhere: the filling copies covered texels'
    // values outwards.
    let half = BAKE.atlas_size() / 2;
    for ((impostor, _), expected) in drawn.iter().zip([255, OCCLUSION]) {
        let material = impostor.material.clone().expect("a material texture");
        let gpu = read_level_0(&mut app, material, half);
        let worst = gpu
            .chunks(4)
            .map(|texel| texel[3].abs_diff(expected))
            .max()
            .unwrap();
        assert!(worst <= 1, "occlusion off by {worst} from {expected}");
    }

    // Lit by ambient light alone, the occluded impostor is about as much
    // darker as its occlusion says, summed over the pixels it covers.
    app.world_mut()
        .resource_mut::<GlobalAmbientLight>()
        .brightness = 500.0;
    let [open, occluded] = [0, 1].map(|index| {
        let (impostor, material) = drawn[index].clone();
        draw_lit(&mut app, &impostor, material, false)
    });
    let brightness = |pixel: &[u8]| pixel[..3].iter().map(|&c| linear(c)).sum::<f32>();
    let (mut lit, mut darkened) = (0.0, 0.0);
    for (a, b) in open.chunks(4).zip(occluded.chunks(4)) {
        if a[..3] != [0, 0, 0] {
            lit += brightness(a);
            darkened += brightness(b);
        }
    }
    let ratio = darkened / lit;
    let expected = f32::from(OCCLUSION) / 255.0;
    println!("occluded / open ambient light: {ratio:.3}, occlusion {expected:.3}");
    assert!(
        (ratio - expected).abs() < 0.1,
        "occlusion {expected:.3} let through {ratio:.3} of the ambient light"
    );
    drop(app);
    let _ = std::fs::remove_dir_all(&cache);
}

/// The sizes of `key`'s saved files in `dir`, in bytes.
fn file_sizes(dir: &Path, key: ImpostorKey) -> [u64; 3] {
    [TEXTURES[0], TEXTURES[1], DEPTH]
        .map(|(texture, _)| std::fs::metadata(file(dir, key, texture)).unwrap().len())
}

#[test]
#[ignore = "requires a GPU"]
fn bakes_finish_on_the_gpu_once_per_key_and_save_what_it_holds() {
    // On a GPU with BC7, but saving exact RGBA.
    let cache = folder("bakes");
    let mut app = headless_app(&cache, true, false);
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

    // Ready with every level, on the GPU's own textures, depth in the
    // normal atlas.
    for handle in [&impostor.albedo, &impostor.normal] {
        let image = app.world().resource::<Assets<Image>>().get(handle).unwrap();
        assert_eq!(image.texture_descriptor.mip_level_count, LEVELS);
        assert_eq!(image.width(), BAKE.atlas_size());
    }
    assert!(
        impostor.depth.is_none(),
        "a fresh impostor has no depth texture"
    );

    // The batch finishes, and every file is written.
    update_until(&mut app, "the batch and the files", &mut cameras, |app| {
        let progress = app.world().get::<ImpostorBatchProgress>(batch).unwrap();
        progress.done == 1 && progress.total == 1 && saved_all(app)
    });
    assert_eq!(cameras.len(), 4, "two cameras for each of the two keys");

    // Warm: another bake with the pipelines built, then its saving.
    let warm_request = request(&mut app, 3, BAKE);
    let warm_entity = app.world_mut().spawn(warm_request).id();
    let warm = update_until(&mut app, "the warm impostor", &mut cameras, |app| {
        baked(app, warm_entity).is_some()
    });
    let save = update_until(&mut app, "the warm files", &mut cameras, saved_all);
    println!(
        "8 × 8 by 256, request to ready: cold {:.0} ms, warm {:.0} ms; \
         ready to saved as RGBA: {:.0} ms",
        cold.as_secs_f64() * 1e3,
        warm.as_secs_f64() * 1e3,
        save.as_secs_f64() * 1e3
    );

    // The saved textures are exact RGBA, and depth exact single bytes, with
    // every level, each the size its level should be, and each smaller
    // level made from the full size.
    let size = BAKE.atlas_size();
    let [colour, normals] = TEXTURES.map(|texture| {
        let image = saved(&cache, key, texture);
        let format = if texture.1 {
            TextureFormat::Rgba8UnormSrgb
        } else {
            TextureFormat::Rgba8Unorm
        };
        assert_eq!(image.texture_descriptor.format, format);
        assert_eq!(image.texture_descriptor.mip_level_count, LEVELS);
        assert_eq!(image.width(), size);
        levels(&image)
    });
    let depth = saved(&cache, key, DEPTH);
    assert_eq!(depth.texture_descriptor.format, TextureFormat::R8Unorm);
    assert_eq!(depth.texture_descriptor.mip_level_count, LEVELS);
    assert_eq!(depth.width(), size);
    let detail = with_depth(normals, &depth_levels(&depth), 255);
    for level in 1..LEVELS as usize {
        assert_made_from_full(
            [&colour[0], &detail[0]],
            [&colour[level], &detail[level]],
            level as u32,
        );
    }

    // The full-size levels hold exactly what the GPU holds, read back on
    // their own path, and empty texels were filled from the object.
    for (levels, handle) in [(&colour, &impostor.albedo), (&detail, &impostor.normal)] {
        let gpu = read_level_0(&mut app, handle.clone(), size);
        assert!(
            levels[0].data == gpu,
            "a saved level differs from the GPU's"
        );
    }
    let filled = colour[0]
        .data
        .chunks(4)
        .filter(|p| p[3] == 0 && p[..3] != [0, 0, 0])
        .count();
    assert!(filled > 0, "empty texels are filled from the object");

    // A later run reads it instead of baking it, on a GPU with BC7 too.
    drop(app);
    let load = load_again(&cache, true, 1, EXACT);
    println!(
        "RGBA files: {:?} bytes; request to ready from them: {:.0} ms",
        file_sizes(&cache, key),
        load.as_secs_f64() * 1e3
    );
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
#[ignore = "requires a GPU with BC7"]
fn impostors_are_saved_and_loaded_as_bc7_where_the_gpu_has_it() {
    let cache = folder("bc7");
    let mut app = headless_app(&cache, true, true);
    let mut cameras = HashSet::new();

    // A bake, then its saving in the background.
    let baking = request(&mut app, 5, BAKE);
    let key = baking.key;
    let entity = app.world_mut().spawn(baking).id();
    update_until(&mut app, "the impostor", &mut cameras, |app| {
        baked(app, entity).is_some()
    });
    let save = update_until(&mut app, "the files", &mut cameras, saved_all);
    drop(app);

    // Both atlases are BC7 with every level, and depth BC4.
    let [colour, normals] = TEXTURES.map(|texture| {
        let image = saved(&cache, key, texture);
        let format = if texture.1 {
            TextureFormat::Bc7RgbaUnormSrgb
        } else {
            TextureFormat::Bc7RgbaUnorm
        };
        assert_eq!(image.texture_descriptor.format, format);
        assert_eq!(image.texture_descriptor.mip_level_count, LEVELS);
        assert_eq!(image.width(), BAKE.atlas_size());
        decode_bc7(&image)
    });
    let depth = saved(&cache, key, DEPTH);
    assert_eq!(depth.texture_descriptor.format, TextureFormat::Bc4RUnorm);
    assert_eq!(depth.texture_descriptor.mip_level_count, LEVELS);
    assert_eq!(depth.width(), BAKE.atlas_size());
    let compressed = [colour, with_depth(normals, &depth_levels(&depth), 254)];
    let bc7_sizes = file_sizes(&cache, key);

    // A later run reads them as BC7 and BC4 instead of baking.
    let load = load_again(&cache, true, 5, BLOCKS);
    println!(
        "BC7 files: {bc7_sizes:?} bytes; ready to saved: {:.0} ms; \
         request to ready from them: {:.0} ms",
        save.as_secs_f64() * 1e3,
        load.as_secs_f64() * 1e3
    );

    // Where the GPU can't sample them, the impostor is baked again, and
    // saved as exact RGBA over them.
    let mut app = headless_app(&cache, false, true);
    let mut cameras = HashSet::new();
    let again = request(&mut app, 5, BAKE);
    let entity = app.world_mut().spawn(again).id();
    update_until(&mut app, "the bake without BC7", &mut cameras, |app| {
        baked(app, entity).is_some()
    });
    assert!(!cameras.is_empty(), "baked again without BC7");
    update_until(&mut app, "the exact files", &mut cameras, saved_all);
    drop(app);
    load_again(&cache, false, 5, EXACT);

    // What BC7 and BC4 lost, against that bake of the same object.
    let [colour, normals] = TEXTURES.map(|texture| levels(&saved(&cache, key, texture)));
    let exact = [
        colour,
        with_depth(normals, &depth_levels(&saved(&cache, key, DEPTH)), 255),
    ];
    print_bc7_error([&exact[0], &exact[1]], [&compressed[0], &compressed[1]]);
    let _ = std::fs::remove_dir_all(&cache);
}

/// How far picture `b` is from picture `a`, both RGBA with black where
/// nothing is drawn: the share of pixels drawn in one but not the other,
/// and the median, 99th percentile and largest difference of the pixels
/// drawn in both, in sRGB steps of the channel that differs most.
fn picture_difference(a: &[u8], b: &[u8]) -> (f32, [f32; 3]) {
    let drawn = |p: &[u8]| p[..3] != [0, 0, 0];
    let mut only_one = 0;
    let mut both = Vec::new();
    for (p, q) in a.chunks(4).zip(b.chunks(4)) {
        match (drawn(p), drawn(q)) {
            (true, true) => {
                let steps = (0..3).map(|c| p[c].abs_diff(q[c])).max().unwrap();
                both.push(f32::from(steps));
            }
            (false, false) => {}
            _ => only_one += 1,
        }
    }
    let shown = both.len() + only_one;
    let mut values = both;
    values.sort_by(f32::total_cmp);
    let at = |share: f32| values[((values.len() - 1) as f32 * share).round() as usize];
    (only_one as f32 / shown as f32, [at(0.5), at(0.99), at(1.0)])
}

#[test]
#[ignore = "requires a GPU with BC7"]
fn an_impostor_saved_as_bc7_and_bc4_draws_as_the_fresh_one() {
    // A fresh bake, drawn, then saved as BC7 colour and normals and BC4
    // depth.
    let cache = folder("bc7_drawn");
    let mut app = headless_app(&cache, true, true);
    let mut cameras = HashSet::new();
    let baking = request(&mut app, 8, BAKE);
    let key = baking.key;
    let entity = app.world_mut().spawn(baking).id();
    update_until(&mut app, "the impostor", &mut cameras, |app| {
        baked(app, entity).is_some()
    });
    let fresh_impostor = baked(&app, entity).unwrap().0;
    let (material, _) = drawn_with(&app, key);
    let fresh = draw(&mut app, &fresh_impostor, material);
    update_until(&mut app, "the files", &mut cameras, saved_all);
    drop(app);
    assert_eq!(
        saved(&cache, key, DEPTH).texture_descriptor.format,
        TextureFormat::Bc4RUnorm
    );

    // A later run reads the files and draws them.
    let mut app = headless_app(&cache, true, true);
    let mut cameras = HashSet::new();
    let asked = request(&mut app, 8, BAKE);
    let entity = app.world_mut().spawn(asked).id();
    update_until(&mut app, "the saved impostor", &mut cameras, |app| {
        baked(app, entity).is_some()
    });
    assert!(cameras.is_empty(), "a saved impostor is not baked again");
    let loaded = baked(&app, entity).unwrap().0;
    assert!(loaded.depth.is_some(), "the loaded impostor has its depth");
    let (material, _) = drawn_with(&app, key);
    let again = draw(&mut app, &loaded, material.clone());

    // The same picture, within what BC7 and BC4 lose.
    let (outline, [median, p99, largest]) = picture_difference(&fresh, &again);
    println!(
        "BC7 + BC4 against fresh: outline {:.2}% of drawn pixels; \
         steps median {median}, p99 {p99}, largest {largest}",
        outline * 100.0
    );
    assert!(outline <= 0.01, "outline differs at {outline}");
    assert!(median <= 1.0 && p99 <= 8.0, "colour: {median}, {p99}");

    // Without its depth texture the same files draw a different picture,
    // so the comparison above sees depth.
    let mut flat = app
        .world()
        .resource::<Assets<ImpostorMaterial>>()
        .get(&material)
        .unwrap()
        .clone();
    flat.extension.depth = None;
    let flat = app
        .world_mut()
        .resource_mut::<Assets<ImpostorMaterial>>()
        .add(flat);
    let without = draw(&mut app, &loaded, flat);
    let (flat_outline, [_, flat_p99, _]) = picture_difference(&fresh, &without);
    println!(
        "without depth: outline {:.2}%, p99 {flat_p99}",
        flat_outline * 100.0
    );
    assert!(
        flat_outline > 2.0 * outline.max(0.005) || flat_p99 > 2.0 * p99.max(4.0),
        "the picture doesn't depend on depth"
    );
    drop(app);
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
#[ignore = "requires a GPU"]
fn a_loaded_impostor_casts_the_same_shadow_as_the_fresh_one() {
    // A fresh bake, saved exactly, drawn on the ground in the sun; and on
    // its own, to tell its pixels from the ground's.
    let cache = folder("shadow");
    let mut app = headless_app(&cache, true, false);
    let mut cameras = HashSet::new();
    let baking = request(&mut app, 9, BAKE);
    let key = baking.key;
    let entity = app.world_mut().spawn(baking).id();
    update_until(&mut app, "the impostor", &mut cameras, |app| {
        baked(app, entity).is_some()
    });
    let fresh_impostor = baked(&app, entity).unwrap().0;
    let (material, _) = drawn_with(&app, key);
    let alone = draw_shadowed(&mut app, Some((&fresh_impostor, material.clone())), false);
    let empty = draw_shadowed(&mut app, None, true);
    let fresh = draw_shadowed(&mut app, Some((&fresh_impostor, material)), true);
    update_until(&mut app, "the files", &mut cameras, saved_all);
    drop(app);

    // The ground pixels the impostor's shadow darkens, at least 3 pixels
    // from the impostor itself, so a change in its outline isn't counted.
    let side = (alone.len() / 4).isqrt() as i32;
    let bare = |x: i32, y: i32| {
        !(0..side).contains(&x)
            || !(0..side).contains(&y)
            || alone[(y * side + x) as usize * 4..][..3] == [0, 0, 0]
    };
    let ground: Vec<usize> = (0..side * side)
        .filter(|&i| {
            let (x, y) = (i % side, i / side);
            (-3..=3).all(|dy| (-3..=3).all(|dx| bare(x + dx, y + dy)))
        })
        .map(|i| i as usize)
        .collect();
    let differs = |a: &[u8], b: &[u8], i: usize| a[i * 4..i * 4 + 3] != b[i * 4..i * 4 + 3];
    let shadow = ground
        .iter()
        .filter(|&&i| differs(&fresh, &empty, i))
        .count();
    assert!(shadow > 100, "only {shadow} ground pixels in the shadow");

    // A later run reads the files and draws the same picture, shadow and
    // all, through the depth texture.
    let mut app = headless_app(&cache, true, false);
    let mut cameras = HashSet::new();
    let asked = request(&mut app, 9, BAKE);
    let entity = app.world_mut().spawn(asked).id();
    update_until(&mut app, "the saved impostor", &mut cameras, |app| {
        baked(app, entity).is_some()
    });
    assert!(cameras.is_empty(), "a saved impostor is not baked again");
    let loaded = baked(&app, entity).unwrap().0;
    assert!(loaded.depth.is_some(), "the loaded impostor has its depth");
    let (material, _) = drawn_with(&app, key);
    let again = draw_shadowed(&mut app, Some((&loaded, material.clone())), true);
    assert!(again == fresh, "the loaded impostor draws as the fresh one");

    // Without its depth texture, the same files cast another shadow.
    let mut flat = app
        .world()
        .resource::<Assets<ImpostorMaterial>>()
        .get(&material)
        .unwrap()
        .clone();
    flat.extension.depth = None;
    let flat = app
        .world_mut()
        .resource_mut::<Assets<ImpostorMaterial>>()
        .add(flat);
    let without = draw_shadowed(&mut app, Some((&loaded, flat)), true);
    let moved = ground
        .iter()
        .filter(|&&i| differs(&fresh, &without, i))
        .count();
    println!("shadow: {shadow} ground pixels; without depth, {moved} ground pixels change");
    assert!(moved > shadow / 10, "the shadow doesn't depend on depth");
    drop(app);
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
#[ignore = "requires a GPU"]
fn a_bake_the_device_cannot_do_is_refused_once() {
    let cache = folder("refused");
    let mut app = headless_app(&cache, false, true);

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
    let key = app.world().get::<ImpostorRequest>(entity).unwrap().key;
    let failure = app.world().resource::<Impostors>().failure(key);
    assert!(
        failure.is_some_and(|reason| reason.contains("limit")),
        "{failure:?}"
    );
    assert_eq!(app.world().resource::<ImpostorWrites>().pending(), 0);
    let _ = std::fs::remove_dir_all(&cache);
}

/// What the test's caller does with each caller-drawn key's first level.
#[derive(Clone, Debug)]
enum Plan {
    /// Clears every texture to [`DRAWN`] and hands it over with this
    /// sphere: the centre's x, y and z, then the radius.
    Draw([f32; 4]),
    /// Fails it for this reason.
    Fail(&'static str),
    /// Never draws it.
    Never,
}

/// Linear values the test's caller clears each first-level texture to:
/// colour, normal and depth, then material.
const DRAWN: [[f32; 4]; 3] = [
    [0.25, 0.5, 1.0, 1.0],
    [0.5, 1.0, 0.5, 0.75],
    [0.3, 0.5, 0.0, 0.8],
];

/// The test's caller, in the render world: a plan per key, and how many
/// first levels it has drawn.
#[derive(Resource, Clone, Default)]
struct Caller {
    plans: Vec<(ImpostorKey, Plan)>,
    draws: Arc<AtomicUsize>,
}

/// Adds the test's caller to `app`'s render world, following `plans`.
/// Returns the count of first levels it draws.
fn add_caller(app: &mut App, plans: Vec<(ImpostorKey, Plan)>) -> Arc<AtomicUsize> {
    let caller = Caller {
        plans,
        draws: Arc::default(),
    };
    let draws = caller.draws.clone();
    app.sub_app_mut(RenderApp)
        .insert_resource(caller)
        .add_systems(Render, draw_first_levels.in_set(RenderSystems::Queue));
    draws
}

/// Draws, fails or ignores every first level waiting, as the test's
/// caller's plans say.
fn draw_first_levels(
    mut to_draw: ResMut<FirstLevelsToDraw>,
    caller: Res<Caller>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    images: Res<RenderAssets<GpuImage>>,
) {
    let waiting: Vec<FirstLevelToDraw> = to_draw.iter().cloned().collect();
    for first in waiting {
        let Some((_, plan)) = caller.plans.iter().find(|(key, _)| *key == first.key) else {
            continue;
        };
        let sphere = match plan {
            Plan::Draw(sphere) => sphere,
            Plan::Fail(reason) => {
                to_draw.fail(first.key, *reason);
                continue;
            }
            Plan::Never => continue,
        };

        // Clear every texture, once they are all on the GPU.
        let ids = [Some(first.colour), Some(first.detail), first.material];
        let views: Vec<_> = ids
            .into_iter()
            .flatten()
            .map(|id| images.get(id).map(|image| image.texture_view.clone()))
            .collect();
        let Some(views) = views.into_iter().collect::<Option<Vec<_>>>() else {
            continue;
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        let attachments: Vec<_> = views
            .iter()
            .zip(DRAWN)
            .map(|(view, [r, g, b, a])| {
                Some(RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: Operations {
                        load: LoadOp::Clear(LinearRgba::new(r, g, b, a).into()),
                        store: StoreOp::Store,
                    },
                })
            })
            .collect();
        drop(encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Test first level"),
            color_attachments: &attachments,
            ..Default::default()
        }));
        let buffer = device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("Test sphere"),
            contents: &sphere.map(f32::to_ne_bytes).concat(),
            usage: BufferUsages::COPY_SRC,
        });
        queue.submit([encoder.finish()]);
        to_draw.drawn(first.key, buffer);
        caller.draws.fetch_add(1, Ordering::Relaxed);
    }
}

/// The key of a caller-drawn test impostor in specimen slot `slot`.
fn drawn_key(slot: u32, bake: BakeSettings) -> ImpostorKey {
    let pool = PoolId::new(
        GeneratorKind::from_key("impostor.gpu_drawn"),
        OptionsHash(0),
    );
    ImpostorKey::specimen(SpecimenId::new(0, pool, slot), bake, &[])
}

/// Asks `app` for every key in `keys` with `margin` each frame, until
/// `done` holds. Panics after [`LIMIT`].
fn request_drawn_until(
    app: &mut App,
    what: &str,
    keys: &[ImpostorKey],
    margin: f32,
    mut done: impl FnMut(&Impostors) -> bool,
) {
    let mut cameras = HashSet::new();
    update_until(app, what, &mut cameras, |app| {
        let mut impostors = app.world_mut().resource_mut::<Impostors>();
        for &key in keys {
            impostors.request_drawn(key, margin);
        }
        done(&impostors)
    });
    assert!(cameras.is_empty(), "the plugin's cameras draw nothing");
}

/// The 4 × 4 views of 32 texels caller-drawn test impostors are baked
/// with, and their material texture.
const DRAWN_BAKE: BakeSettings = BakeSettings::new(4, 32).with_material();

#[test]
#[ignore = "requires a GPU"]
fn caller_drawn_impostors_are_finished_kept_saved_and_loaded_again() {
    let cache = folder("caller_drawn");
    let key = drawn_key(1, DRAWN_BAKE);
    let sphere = [0.5, 2.0, -1.0, 3.0];
    let margin = 1.25;

    // Drawn by the caller once, finished, kept and saved.
    let mut app = headless_app(&cache, false, false);
    let draws = add_caller(&mut app, vec![(key, Plan::Draw(sphere))]);
    request_drawn_until(
        &mut app,
        "the drawn impostor",
        &[key],
        margin,
        |impostors| impostors.get(key).is_some(),
    );
    request_drawn_until(&mut app, "more frames", &[key], margin, |_| true);
    update_until(&mut app, "the files", &mut HashSet::new(), saved_all);
    assert_eq!(draws.load(Ordering::Relaxed), 1, "drawn once");
    let fresh = app
        .world()
        .resource::<Impostors>()
        .get(key)
        .unwrap()
        .clone();
    assert_eq!(fresh.center, Vec3::new(0.5, 2.0, -1.0));
    assert_eq!(fresh.radius, 3.0 * margin);
    assert_eq!(fresh.frames, DRAWN_BAKE.frames);
    assert_eq!(fresh.coverage, DRAWN_BAKE.coverage);
    assert_eq!(fresh.normals, DRAWN_BAKE.normals);
    assert!(fresh.material.is_some());

    // The finished textures hold what was drawn.
    let size = DRAWN_BAKE.atlas_size();
    let colour = read_level_0(&mut app, fresh.albedo.clone(), size);
    let detail = read_level_0(&mut app, fresh.normal.clone(), size);
    let material = read_level_0(&mut app, fresh.material.clone().unwrap(), size / 2);
    let expected_colour = Color::from(LinearRgba::from_f32_array(DRAWN[0]))
        .to_srgba()
        .to_u8_array();
    let byte = |value: f32| (value * 255.0).round() as u8;
    for (texels, expected) in [
        (&colour, expected_colour),
        (&detail, DRAWN[1].map(byte)),
        (&material, DRAWN[2].map(byte)),
    ] {
        for texel in texels.chunks(4) {
            for (got, want) in texel.iter().zip(expected) {
                assert!(got.abs_diff(want) <= 1, "{texel:?} for {expected:?}");
            }
        }
    }
    let fresh_material = drawn_with(&app, key);
    let fresh_binding = app
        .world()
        .resource::<Assets<ImpostorMaterial>>()
        .get(&fresh_material.0)
        .unwrap()
        .extension
        .clone();
    drop(app);
    for texture in ["albedo", "normal", "material"] {
        assert!(file(&cache, key, texture).exists(), "{texture} saved");
    }

    // A later run reads it from disk under the same key, without drawing,
    // and binds it as the fresh one was bound.
    let mut app = headless_app(&cache, false, false);
    let draws = add_caller(&mut app, vec![(key, Plan::Draw(sphere))]);
    request_drawn_until(
        &mut app,
        "the saved impostor",
        &[key],
        margin,
        |impostors| impostors.get(key).is_some(),
    );
    assert_eq!(
        draws.load(Ordering::Relaxed),
        0,
        "read from disk, not drawn"
    );
    let loaded = app
        .world()
        .resource::<Impostors>()
        .get(key)
        .unwrap()
        .clone();
    assert_eq!(loaded.center, fresh.center);
    assert_eq!(loaded.radius, fresh.radius);
    assert_eq!(loaded.frames, fresh.frames);
    assert_eq!(loaded.coverage, fresh.coverage);
    assert_eq!(loaded.normals, fresh.normals);
    assert!(loaded.material.is_some());
    let (handle, _) = drawn_with(&app, key);
    let binding = &app
        .world()
        .resource::<Assets<ImpostorMaterial>>()
        .get(&handle)
        .unwrap()
        .extension;
    assert_eq!(binding.params, fresh_binding.params);
    assert_eq!(binding.normals, fresh_binding.normals);
    assert!(binding.material.is_some());
    let loaded_material = read_level_0(&mut app, loaded.material.clone().unwrap(), size / 2);
    assert!(
        loaded_material == material,
        "the saved material is what was drawn"
    );
    drop(app);
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
#[ignore = "requires a GPU"]
fn caller_drawn_impostors_that_fail_or_are_never_drawn_fail_without_hanging() {
    let cache = folder("caller_failed");
    let mut app = headless_app(&cache, false, false);
    app.world_mut()
        .resource_mut::<ImpostorSettings>()
        .caller_draw_frames = 30;
    let failed = drawn_key(1, DRAWN_BAKE);
    let empty = drawn_key(2, DRAWN_BAKE);
    let never = drawn_key(3, DRAWN_BAKE);
    // An atlas of 64 × 512 = 32768 texels a side, over every GPU's limit.
    let refused = drawn_key(4, BakeSettings::new(64, 512));
    let draws = add_caller(
        &mut app,
        vec![
            (failed, Plan::Fail("the specimen has no mesh")),
            (empty, Plan::Draw([0.0; 4])),
            (never, Plan::Never),
            (refused, Plan::Draw([0.0, 0.0, 0.0, 1.0])),
        ],
    );
    let keys = [failed, empty, never, refused];
    request_drawn_until(&mut app, "every failure", &keys, 1.0, |impostors| {
        keys.iter().all(|key| impostors.failure(*key).is_some())
    });
    let impostors = app.world().resource::<Impostors>();
    let failure = |key| impostors.failure(key).unwrap().to_string();
    assert!(failure(failed).contains("no mesh"), "{}", failure(failed));
    assert!(failure(empty).contains("empty"), "{}", failure(empty));
    assert!(failure(never).contains("30 frames"), "{}", failure(never));
    assert!(failure(refused).contains("limit"), "{}", failure(refused));
    assert!(keys.iter().all(|key| impostors.get(*key).is_none()));
    assert_eq!(
        draws.load(Ordering::Relaxed),
        1,
        "only the empty one is drawn"
    );

    // A failed key isn't tried again.
    request_drawn_until(&mut app, "more frames", &keys, 1.0, |_| true);
    assert_eq!(draws.load(Ordering::Relaxed), 1);
    assert_eq!(app.world().resource::<ImpostorWrites>().pending(), 0);
    let _ = std::fs::remove_dir_all(&cache);
}
