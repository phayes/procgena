use super::*;
use bevy::image::ImageSampler;
use procgena_core::ktx2::decode_bc7;
use procgena_gpu::asset_library;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// An empty folder of its own for one test.
fn scratch(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "procgena_texture_saved_{name}_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

/// A saved texture of `size` texels in a store at `root`.
fn texture(root: &std::path::Path, size: u32) -> SavedTexture {
    SavedTexture {
        store: DerivedStore::new(root),
        name: "bark-16-orm".into(),
        key: DerivedKey(7),
        size,
    }
}

/// The levels of a map of `size` texels, from the full size down to one
/// texel, each a smooth ramp that differs between `map`s.
fn ramps(size: u32, map: u8) -> Vec<Vec<u8>> {
    (0..=size.ilog2())
        .map(|level| {
            let side = size >> level;
            (0..side * side)
                .flat_map(|i| {
                    let (x, y) = ((i % side) * 255 / side, (i / side) * 255 / side);
                    [x as u8, y as u8, map * 60, 255]
                })
                .collect()
        })
        .collect()
}

/// Saves smooth gradients as test maps for the built-in texture `name`. Each
/// map is `size` pixels square. The surface map uses metallic values in place
/// of height.
pub(crate) fn save_ramps(library: &Library, name: &str, size: u32) {
    let mut options = TextureOptions::find(library, name).unwrap();
    options.resolution = size;
    let saved = SavedTexture::find(library, name, &options, false).unwrap();
    saved
        .save(&[ramps(size, 0), ramps(size, 1), ramps(size, 2)])
        .unwrap();
}

/// Waits up to a minute for `saved`'s three files, written in the
/// background, and reads them.
fn wait_for(saved: &SavedTexture) -> [Image; 3] {
    let start = Instant::now();
    loop {
        if let Some(images) = saved.load(&ImageSampler::Default) {
            return images;
        }
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "the texture was never saved"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_built_in_texture_has_files_named_by_size_and_layout_and_keyed_by_its_settings() {
    let mut library = asset_library();
    let mut options = TextureOptions::find(&library, "silver_furrowed_bark").unwrap();
    options.resolution = 512;
    let saved = SavedTexture::find(&library, "silver_furrowed_bark", &options, false).unwrap();
    assert_eq!(saved.name, "silver_furrowed_bark-512-orm");
    assert_eq!(saved.size, 512);
    assert_eq!(
        saved.store.root(),
        library.derived().unwrap().root(),
        "kept with the built-in assets"
    );

    // The same texture under its namespace, and the same settings again,
    // share the files.
    let named = SavedTexture::find(&library, "builtin:silver_furrowed_bark", &options, false);
    assert_eq!(named.unwrap().key, saved.key);

    // Another layout, size or setting is another file or key.
    let height = SavedTexture::find(&library, "silver_furrowed_bark", &options, true).unwrap();
    assert_eq!(height.name, "silver_furrowed_bark-512-orh");
    assert_ne!(height.key, saved.key);
    let mut large = options.clone();
    large.resolution = 1024;
    let large = SavedTexture::find(&library, "silver_furrowed_bark", &large, false).unwrap();
    assert_eq!(large.name, "silver_furrowed_bark-1024-orm");
    assert_ne!(large.key, saved.key);
    let mut reseeded = options.clone();
    reseeded.default_seed += 1;
    let reseeded = SavedTexture::find(&library, "silver_furrowed_bark", &reseeded, false).unwrap();
    assert_eq!(reseeded.name, saved.name, "one file, replaced when changed");
    assert_ne!(reseeded.key, saved.key);

    // A project's texture, and a name nothing has, are never saved.
    library
        .add(
            "texture",
            "silver_furrowed_bark",
            "base: builtin:silver_furrowed_bark\n",
            None,
        )
        .unwrap();
    assert!(SavedTexture::find(&library, "silver_furrowed_bark", &options, false).is_none());
    assert!(SavedTexture::find(&library, "missing", &options, false).is_none());
}

#[test]
fn saved_maps_are_read_back_as_bc7_images_with_their_whole_block_levels() {
    let root = scratch("round_trip");
    let saved = texture(&root, 16);
    let maps = [ramps(16, 0), ramps(16, 1), ramps(16, 2)];
    saved.save(&maps).unwrap();

    let images = saved.load(&ImageSampler::Default).unwrap();
    let formats = [
        TextureFormat::Bc7RgbaUnormSrgb,
        TextureFormat::Bc7RgbaUnorm,
        TextureFormat::Bc7RgbaUnorm,
    ];
    for ((image, format), levels) in images.iter().zip(formats).zip(&maps) {
        let descriptor = &image.texture_descriptor;
        assert_eq!(descriptor.format, format);
        assert_eq!(descriptor.size.width, 16);
        // 16, 8 and 4 texels: the 2 and 1 texel levels aren't whole blocks.
        assert_eq!(descriptor.mip_level_count, 3);
        let data = image.data.as_ref().unwrap();
        assert_eq!(data.len(), (16 + 4 + 1) * BC7_BLOCK);

        // The full-size level decodes close to the ramp it was made from.
        let decoded = decode_bc7(&data[..16 * BC7_BLOCK], 16).unwrap();
        let worst = decoded
            .iter()
            .zip(&levels[0])
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap();
        assert!(worst <= 8, "texels differ by up to {worst}");
    }
    std::fs::remove_dir_all(root).unwrap();
}

/// Bytes in one BC7 block of 4 × 4 texels.
const BC7_BLOCK: usize = 16;

#[test]
fn missing_or_mismatched_files_are_not_read() {
    let root = scratch("mismatched");
    let saved = texture(&root, 16);
    assert!(saved.load(&ImageSampler::Default).is_none(), "no files yet");

    // Files of another size are someone else's.
    let maps = [ramps(16, 0), ramps(16, 1), ramps(16, 2)];
    saved.save(&maps).unwrap();
    let smaller = SavedTexture {
        size: 8,
        ..saved.clone()
    };
    assert!(smaller.load(&ImageSampler::Default).is_none());

    // One map missing leaves the texture unread.
    let normal = saved
        .store
        .file(FOLDER, &saved.name, saved.key, "normal.ktx2")
        .unwrap();
    std::fs::remove_file(normal).unwrap();
    assert!(saved.load(&ImageSampler::Default).is_none());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "needs a GPU that can sample BC7"]
fn a_painted_texture_is_saved_and_read_back_as_it_was_painted() {
    use bevy::tasks::block_on;

    // A device of its own, with BC7 textures.
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    assert!(
        adapter
            .features()
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
    );
    let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: wgpu::Features::TEXTURE_COMPRESSION_BC,
        ..Default::default()
    }))
    .unwrap();
    let device = RenderDevice::from(device);

    // Paint a built-in texture and save it as Studio does.
    let library = asset_library();
    let mut options = TextureOptions::find(&library, "silver_furrowed_bark").unwrap();
    options.resolution = 128;
    let root = scratch("painted");
    let saved = SavedTexture {
        store: DerivedStore::new(&root),
        ..SavedTexture::find(&library, "silver_furrowed_bark", &options, false).unwrap()
    };
    let painter = procgena_gpu::flora_maps::Painter::default();
    let mut encoder = device
        .wgpu_device()
        .create_command_encoder(&Default::default());
    let maps = painter
        .paint_material(device.wgpu_device(), &mut encoder, &options, false)
        .unwrap();
    saved
        .clone()
        .save_when_painted(&device, &mut encoder, &maps);
    queue.submit([encoder.finish()]);
    device
        .wgpu_device()
        .poll(wgpu::PollType::wait_indefinitely())
        .unwrap();

    // The files hold every whole-block level of each map: the colour map's
    // from 128 down to 4 texels, the others' one level. The colour map
    // isn't blank.
    let images = wait_for(&saved);
    for (image, levels) in images.iter().zip([6, 1, 1]) {
        assert_eq!(image.texture_descriptor.size.width, 128);
        assert_eq!(image.texture_descriptor.mip_level_count, levels);
    }
    let colour = decode_bc7(
        &images[0].data.as_ref().unwrap()[..32 * 32 * BC7_BLOCK],
        128,
    )
    .unwrap();
    let lightest = colour.chunks(4).map(|t| t[0]).max().unwrap();
    let darkest = colour.chunks(4).map(|t| t[0]).min().unwrap();
    assert!(lightest > darkest + 20, "the bark has no ridges");
    std::fs::remove_dir_all(root).unwrap();
}
