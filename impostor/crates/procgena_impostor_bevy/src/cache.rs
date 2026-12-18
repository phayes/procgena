//! Impostors on disk: a read-only folder shipped with a game, and a
//! writable cache folder that bakes are saved to.
//!
//! Each impostor is a set of KTX2 files named after its key, one per
//! texture, `<key>.<suffix>` with the suffixes of
//! [`Texture`](procgena_impostor::saved::Texture): `albedo.ktx2`,
//! `normal.ktx2`, `depth.ktx2`, and `material.ktx2` when the key's bake
//! settings ask for a material. What the files hold, and when a set can be
//! used, is `procgena_impostor`'s [`saved`] format. Files are written
//! under temporary names and renamed into place, so another process never
//! reads half a file.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::image::{
    CompressedImageFormatSupport, CompressedImageFormats, ImageSampler, ImageSamplerDescriptor,
};
use bevy::math::Vec3;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDataOrder, TextureDimension, TextureFormat};
use bevy::tasks::{AsyncComputeTaskPool, IoTaskPool, Task, block_on, poll_once};
use procgena_impostor::saved::{
    self, CompressedLevel, Encoding, Pixels, ReadTexture, StoredImpostor, Texture,
};

use crate::ImpostorSettings;
use crate::bake::{Impostor, Impostors};
use crate::finish;
use crate::key::ImpostorKey;
use crate::material::ImpostorMaterial;

/// An impostor read from disk, its textures ready for the GPU with every
/// mip level.
struct LoadedImpostor {
    frames: u32,
    center: Vec3,
    radius: f32,
    albedo: Image,
    normal: Image,
    depth: Image,
    material: Option<Image>,
}

/// The file holding `name`'s `texture` in `dir`; `name` is a key as text.
fn path(dir: &Path, name: &str, texture: Texture) -> PathBuf {
    dir.join(format!("{name}.{}", texture.suffix()))
}

/// Writes `contents` to `target` under a temporary name, then renames it
/// into place.
fn write_atomically(target: &Path, contents: &[u8]) -> io::Result<()> {
    let mut temporary = target.as_os_str().to_owned();
    temporary.push(format!(".{}.tmp", std::process::id()));
    fs::write(&temporary, contents)?;
    fs::rename(&temporary, target)
}

/// The bytes of the file `encoding` makes, holding `metadata` as its text.
///
/// The work is done on the [`AsyncComputeTaskPool`] as a series of short
/// tasks, one at a time, so it takes at most one of the pool's threads,
/// and other tasks can run between its pieces.
async fn encode(encoding: Arc<Encoding>, metadata: Arc<str>) -> Vec<u8> {
    let pool = AsyncComputeTaskPool::get();
    let mut levels: Vec<CompressedLevel> = Vec::with_capacity(encoding.level_count());
    for level in 0..encoding.level_count() {
        // Each part of the level in turn, then the level compressed.
        let mut data = Vec::new();
        for part in encoding.parts(level) {
            let encoding = encoding.clone();
            data.extend_from_slice(&pool.spawn(async move { encoding.encode(&part) }).await);
        }
        levels.push(pool.spawn(async move { Encoding::compress(&data) }).await);
    }
    encoding.file(&levels, &metadata)
}

/// Saves `stored` for `key` into `dir`, creating `dir` if needed: one KTX2
/// file per texture, in blocks where `blocks` allows, as the
/// [module](self) describes. Compressing runs on the
/// [`AsyncComputeTaskPool`], which must exist, one texture after the other
/// and on at most one thread at a time.
///
/// Fails if `stored`'s levels don't fit its size (see
/// [`StoredImpostor::encodings`]) or a file can't be written.
async fn save(
    dir: PathBuf,
    key: ImpostorKey,
    stored: StoredImpostor,
    blocks: bool,
) -> io::Result<()> {
    // Check every level before writing any; then each texture compressed
    // in turn, each holding the same metadata.
    let metadata: Arc<str> = stored.metadata(saved::new_bake_number()).text().into();
    let encodings = stored.encodings(blocks).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("impostor {key}: {error}"),
        )
    })?;
    let mut files = Vec::new();
    for encoding in encodings {
        let texture = encoding.texture();
        files.push((texture, encode(Arc::new(encoding), metadata.clone()).await));
    }

    // Then each file.
    fs::create_dir_all(&dir)?;
    let name = key.to_string();
    for (texture, file) in files {
        write_atomically(&path(&dir, &name, texture), &file)?;
    }
    Ok(())
}

/// Saves `stored` for `key` into `dir` as [`save`] does, and waits for it.
#[cfg(test)]
pub(crate) fn write(
    dir: &Path,
    key: ImpostorKey,
    stored: &StoredImpostor,
    bc7: bool,
) -> io::Result<()> {
    AsyncComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
    block_on(save(dir.to_path_buf(), key, stored.clone(), bc7))
}

/// `texture` as an image for the GPU, with every level it was saved with,
/// sampled linearly.
fn image(texture: ReadTexture) -> Image {
    let format = match (texture.pixels, texture.srgb) {
        (Pixels::Bc7, true) => TextureFormat::Bc7RgbaUnormSrgb,
        (Pixels::Bc7, false) => TextureFormat::Bc7RgbaUnorm,
        (Pixels::Rgba8, true) => TextureFormat::Rgba8UnormSrgb,
        (Pixels::Rgba8, false) => TextureFormat::Rgba8Unorm,
        (Pixels::Bc4, _) => TextureFormat::Bc4RUnorm,
        (Pixels::R8, _) => TextureFormat::R8Unorm,
    };
    let mut image = Image::default();
    image.texture_descriptor.format = format;
    image.texture_descriptor.size = Extent3d {
        width: texture.size,
        height: texture.size,
        depth_or_array_layers: 1,
    };
    image.texture_descriptor.mip_level_count = texture.levels.len() as u32;
    image.texture_descriptor.dimension = TextureDimension::D2;
    image.data = Some(texture.levels.concat());
    image.data_order = TextureDataOrder::MipMajor;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
    image
}

/// Reads the impostor stored for `key` in `dir` and prepares its textures
/// for the GPU with their stored mip levels, or `None` if a file isn't
/// there or the set can't be used (see
/// [`read_impostor`](saved::read_impostor)). The material file is read,
/// and needed, only when `key`'s bake settings ask for a material. `bc7`
/// says whether the GPU can sample BC formats (BC7 and BC4).
fn load(dir: &Path, key: ImpostorKey, bc7: bool) -> Option<LoadedImpostor> {
    let name = key.to_string();
    let read = saved::read_impostor(key.bake().material, bc7, |texture| {
        fs::read(path(dir, &name, texture)).ok()
    })?;
    Some(LoadedImpostor {
        frames: read.metadata.frames,
        center: read.metadata.center,
        radius: read.metadata.radius,
        albedo: image(read.albedo),
        normal: image(read.normal),
        depth: image(read.depth),
        material: read.material.map(image),
    })
}

/// Impostors being read from disk, and keys known not to be there.
#[derive(Resource, Default)]
pub(crate) struct DiskReads {
    reading: HashMap<ImpostorKey, Task<Option<LoadedImpostor>>>,
    missing: HashSet<ImpostorKey>,
}

impl DiskReads {
    /// Whether `key` should wait for the disk: it is being read, or hasn't
    /// been looked for yet, in which case this starts reading it from the
    /// shipped folder, then the cache folder. `bc7` says whether the GPU
    /// can sample BC7.
    pub(crate) fn wait_for(
        &mut self,
        key: ImpostorKey,
        settings: &ImpostorSettings,
        bc7: bool,
    ) -> bool {
        let dirs: Vec<PathBuf> = [&settings.shipped_dir, &settings.cache_dir]
            .into_iter()
            .flatten()
            .cloned()
            .collect();
        if dirs.is_empty() || self.missing.contains(&key) {
            return false;
        }
        self.reading.entry(key).or_insert_with(|| {
            IoTaskPool::get().spawn(async move { dirs.iter().find_map(|dir| load(dir, key, bc7)) })
        });
        true
    }
}

/// Whether the GPU can sample BC7 textures. False without a GPU.
pub(crate) fn supports_bc7(support: Option<&CompressedImageFormatSupport>) -> bool {
    support.is_some_and(|s| s.0.contains(CompressedImageFormats::BC))
}

/// Keeps impostors that finished reading from disk, and remembers keys that
/// weren't there so they are baked.
pub(crate) fn finish_reads(
    mut reads: ResMut<DiskReads>,
    mut impostors: ResMut<Impostors>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<ImpostorMaterial>>,
) {
    let reads = &mut *reads;
    let mut finished = Vec::new();
    for (key, task) in &mut reads.reading {
        if let Some(result) = block_on(poll_once(task)) {
            finished.push((*key, result));
        }
    }
    for (key, result) in finished {
        reads.reading.remove(&key);
        let Some(loaded) = result else {
            reads.missing.insert(key);
            continue;
        };
        let impostor = Impostor {
            albedo: images.add(loaded.albedo),
            normal: images.add(loaded.normal),
            depth: Some(images.add(loaded.depth)),
            material: loaded.material.map(|material| images.add(material)),
            normals: key.bake().normals,
            frames: loaded.frames,
            coverage: key.bake().coverage,
            center: loaded.center,
            radius: loaded.radius,
        };
        impostors.keep(key, impostor, &mut materials);
    }
}

/// An impostor read back from the GPU, waiting to be saved.
struct ToSave {
    key: ImpostorKey,
    impostor: Impostor,
    /// Every level of every texture, as [`finish::readback_layout`] lays
    /// them out.
    data: Vec<u8>,
    dir: PathBuf,
    bc7: bool,
}

/// Baked impostors being saved to the
/// [`cache_dir`](ImpostorSettings::cache_dir): read back from the GPU, then
/// compressed and written in the background, up to
/// [`saves_at_once`](ImpostorSettings::saves_at_once) impostors at a time.
#[derive(Resource, Default)]
pub struct ImpostorWrites {
    /// Impostors waiting for their textures to be read back.
    reading: HashMap<ImpostorKey, Impostor>,
    /// Impostors read back, waiting their turn to be saved.
    waiting: VecDeque<ToSave>,
    /// The impostors being compressed and written.
    writing: Vec<(ImpostorKey, Task<io::Result<()>>)>,
}

impl ImpostorWrites {
    /// How many baked impostors are still being read back, compressed or
    /// written. Wait for 0 before exiting a pre-baking app.
    ///
    /// Each impostor is compressed on at most one of Bevy's
    /// [`AsyncComputeTaskPool`] threads at a time, and a large one with BC7
    /// takes several seconds.
    pub fn pending(&self) -> usize {
        self.reading.len() + self.waiting.len() + self.writing.len()
    }

    /// Waits for `impostor`'s textures, baked under `key`, to be read back.
    pub(crate) fn expect(&mut self, key: ImpostorKey, impostor: &Impostor) {
        self.reading.insert(key, impostor.clone());
    }

    /// Saves the impostor expected under `key` from `read`, every level of
    /// every texture as [`finish::readback_layout`] lays them out, or
    /// logs why it can't be. The files are compressed and written in the
    /// background, after any saves already waiting, into `dir` if there is
    /// one, as BC7 if `bc7` is set.
    pub(crate) fn save(
        &mut self,
        dir: Option<&Path>,
        key: ImpostorKey,
        read: Result<Vec<u8>, String>,
        bc7: bool,
    ) {
        let Some(impostor) = self.reading.remove(&key) else {
            return;
        };
        let data = match read {
            Ok(data) => data,
            Err(error) => {
                error!("procgena_impostor_bevy: cannot read impostor {key} back: {error}");
                return;
            }
        };
        let Some(dir) = dir.map(Path::to_path_buf) else {
            return;
        };
        self.waiting.push_back(ToSave {
            key,
            impostor,
            data,
            dir,
            bc7,
        });
    }

    /// Starts saving the next waiting impostors, while fewer than `limit`
    /// are being saved.
    fn start_next(&mut self, limit: usize) {
        while self.writing.len() < limit.max(1) && !self.waiting.is_empty() {
            self.start_one();
        }
    }

    /// Starts saving the next waiting impostor, if there is one.
    fn start_one(&mut self) {
        let Some(ToSave {
            key,
            impostor,
            data,
            dir,
            bc7,
        }) = self.waiting.pop_front()
        else {
            return;
        };
        let config = finish::bake_config(key.bake());
        let task = AsyncComputeTaskPool::get().spawn(async move {
            let levels = finish::unpack(&data, &config)
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::UnexpectedEof, "the readback is too short")
                })?
                .split_depth();
            drop(data);
            let stored = StoredImpostor {
                frames: impostor.frames,
                size: config.atlas_size(),
                center: impostor.center,
                radius: impostor.radius,
                levels,
            };
            save(dir, key, stored, bc7).await
        });
        self.writing.push((key, task));
    }
}

impl ImpostorWrites {
    /// Forgets the impostors saved since the last call, logging any that
    /// couldn't be, and starts saving the next ones, keeping up to `limit`
    /// saving at once.
    fn poll(&mut self, limit: usize) {
        self.writing.retain_mut(|(key, task)| {
            let Some(written) = block_on(poll_once(task)) else {
                return true;
            };
            if let Err(error) = written {
                error!("procgena_impostor_bevy: cannot save impostor {key}: {error}");
            }
            false
        });
        self.start_next(limit);
    }
}

/// Moves the saving of baked impostors along, up to
/// [`saves_at_once`](ImpostorSettings::saves_at_once) impostors at a time.
pub(crate) fn finish_writes(mut writes: ResMut<ImpostorWrites>, settings: Res<ImpostorSettings>) {
    writes.poll(settings.saves_at_once);
}

#[cfg(test)]
mod tests {
    use bevy::image::ImageType;
    use procgena_impostor::saved::MipChains;

    use super::*;

    /// Colour and normals as plain RGBA, then depth as plain single bytes.
    const RGBA: [TextureFormat; 3] = [
        TextureFormat::Rgba8UnormSrgb,
        TextureFormat::Rgba8Unorm,
        TextureFormat::R8Unorm,
    ];

    /// Colour and normals as BC7, then depth as BC4.
    const BC7: [TextureFormat; 3] = [
        TextureFormat::Bc7RgbaUnormSrgb,
        TextureFormat::Bc7RgbaUnorm,
        TextureFormat::Bc4RUnorm,
    ];

    /// A fresh, empty folder for one test.
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "procgena_impostor_bevy_{name}_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    /// An impostor of two views a side, `size` pixels square, with `levels`
    /// mip levels, its depth split out of the normals' alpha, and a
    /// material texture from half size if `material` is set. Every level
    /// holds its own pattern.
    fn stored(size: u32, levels: usize, material: bool) -> StoredImpostor {
        let level = |level: usize, shrink: u32, offset: u8| -> Vec<u8> {
            let side = size >> (level as u32 + shrink);
            (0..side * side * 4)
                .map(|i| (i as u8).wrapping_add(offset) ^ (level as u8 * 37))
                .collect()
        };
        StoredImpostor {
            frames: 2,
            size,
            center: Vec3::new(0.5, 3.25, -1.0),
            radius: 4.5,
            levels: MipChains {
                albedo: (0..levels).map(|l| level(l, 0, 0)).collect(),
                normal: (0..levels).map(|l| level(l, 0, 101)).collect(),
                depth: Vec::new(),
                material: if material {
                    (0..levels - 1).map(|l| level(l, 1, 59)).collect()
                } else {
                    Vec::new()
                },
            }
            .split_depth(),
        }
    }

    /// A key for tests whose bake settings ask for a material.
    fn material_key(slot: u32) -> ImpostorKey {
        let pool = procgena_core::PoolId::new(
            procgena_core::GeneratorKind::from_key("impostor.test.material"),
            procgena_core::OptionsHash(0),
        );
        let bake = crate::BakeSettings::default().with_material();
        ImpostorKey::specimen(pool, slot, bake, &[])
    }

    /// The names of the files in `dir`, sorted.
    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    /// Asserts that `loaded` holds `stored`'s layout and bounds, with its
    /// colour, normals and depth in `formats` and as many levels as
    /// `stored`, sampled linearly.
    fn assert_loaded(
        loaded: &LoadedImpostor,
        stored: &StoredImpostor,
        formats: [TextureFormat; 3],
    ) {
        assert_eq!(loaded.frames, stored.frames);
        assert_eq!(loaded.center, stored.center);
        assert_eq!(loaded.radius, stored.radius);
        let images = [&loaded.albedo, &loaded.normal, &loaded.depth];
        for (image, format) in images.into_iter().zip(formats) {
            assert_eq!(image.texture_descriptor.format, format);
            assert_eq!(
                image.texture_descriptor.mip_level_count,
                stored.levels.albedo.len() as u32
            );
            assert_eq!(image.width(), stored.size);
            assert_eq!(
                image.sampler,
                ImageSampler::Descriptor(ImageSamplerDescriptor::linear())
            );
        }
    }

    #[test]
    fn exact_impostors_load_as_images_with_every_level() {
        let dir = folder("round_trip");
        let key = ImpostorKey::test(1);
        assert!(load(&dir, key, false).is_none(), "nothing is stored yet");
        let impostor = stored(16, 3, false);
        write(&dir, key, &impostor, false).unwrap();

        // Every level comes back unchanged, on a GPU with BC7 or without.
        for bc7 in [false, true] {
            let loaded = load(&dir, key, bc7).expect("the files are read");
            assert_loaded(&loaded, &impostor, RGBA);
            assert_eq!(
                loaded.albedo.data.as_ref(),
                Some(&impostor.levels.albedo.concat())
            );
            assert_eq!(
                loaded.normal.data.as_ref(),
                Some(&impostor.levels.normal.concat())
            );
            assert_eq!(
                loaded.depth.data.as_ref(),
                Some(&impostor.levels.depth.concat())
            );
        }

        // One file per texture; no temporary files are left behind.
        let name = key.to_string();
        assert_eq!(
            names(&dir),
            [
                format!("{name}.albedo.ktx2"),
                format!("{name}.depth.ktx2"),
                format!("{name}.normal.ktx2"),
            ]
        );

        // A missing file is no impostor.
        fs::remove_file(path(&dir, &name, Texture::Depth)).unwrap();
        assert!(load(&dir, key, false).is_none());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn materials_load_at_half_size_from_a_file_of_their_own() {
        let dir = folder("material");
        let key = material_key(1);
        let name = key.to_string();
        // Levels of 16, 8 and 4 pixels; the material's of 8 and 4.
        let impostor = stored(16, 3, true);
        write(&dir, key, &impostor, false).unwrap();
        assert_eq!(
            names(&dir),
            [
                format!("{name}.albedo.ktx2"),
                format!("{name}.depth.ktx2"),
                format!("{name}.material.ktx2"),
                format!("{name}.normal.ktx2"),
            ]
        );
        let loaded = load(&dir, key, false).expect("the files are read");
        assert_loaded(&loaded, &impostor, RGBA);
        let material = loaded.material.as_ref().expect("the material is read");
        assert_eq!(material.texture_descriptor.format, RGBA[1], "linear");
        assert_eq!(material.width(), 8);
        assert_eq!(material.texture_descriptor.mip_level_count, 2);
        assert_eq!(
            material.data.as_ref(),
            Some(&impostor.levels.material.concat())
        );

        // A key without a material ignores the file.
        let plain = ImpostorKey::test(1);
        write(&dir, plain, &stored(16, 3, false), false).unwrap();
        assert!(load(&dir, plain, false).unwrap().material.is_none());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn bc7_and_bc4_load_only_where_the_gpu_supports_them() {
        let dir = folder("bc7");
        let key = material_key(5);
        // Levels of 64, 32 and 16 pixels; the material's of 32 and 16.
        let impostor = stored(64, 3, true);
        write(&dir, key, &impostor, true).unwrap();
        let loaded = load(&dir, key, true).expect("the files are read");
        assert_loaded(&loaded, &impostor, BC7);
        // 16 × 16, 8 × 8 and 4 × 4 blocks of 16 bytes, and of 8 for depth.
        assert_eq!(
            loaded.albedo.data.as_ref().unwrap().len(),
            (256 + 64 + 16) * 16
        );
        assert_eq!(
            loaded.depth.data.as_ref().unwrap().len(),
            (256 + 64 + 16) * 8
        );
        let material = loaded.material.unwrap();
        assert_eq!(material.texture_descriptor.format, BC7[1]);
        assert_eq!(material.width(), 32);

        // Not used where the GPU can't sample BC7.
        assert!(load(&dir, key, false).is_none());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn bevys_own_reader_reads_the_same_images() {
        // Exact and in blocks, with every texture.
        for (blocks, size) in [(false, 16), (true, 64)] {
            let impostor = stored(size, 3, true);
            let files = impostor.clone().files(blocks, 7).unwrap();
            let read = saved::read_impostor(true, true, |texture| {
                files
                    .iter()
                    .find(|(t, _)| *t == texture)
                    .map(|(_, file)| file.clone())
            })
            .unwrap();
            let ours = [
                image(read.albedo),
                image(read.normal),
                image(read.depth),
                image(read.material.unwrap()),
            ];
            for ((texture, file), ours) in files.iter().zip(ours) {
                let bevys = Image::from_buffer(
                    file,
                    ImageType::Extension("ktx2"),
                    CompressedImageFormats::BC,
                    texture.srgb(),
                    ImageSampler::Default,
                    RenderAssetUsages::default(),
                )
                .unwrap();
                assert_eq!(
                    bevys.texture_descriptor, ours.texture_descriptor,
                    "{texture:?}"
                );
                assert_eq!(bevys.data_order, ours.data_order, "{texture:?}");
                assert!(bevys.data == ours.data, "{texture:?}");
            }
        }
    }

    #[test]
    fn levels_that_do_not_fit_are_not_written() {
        let dir = folder("bad_levels");
        let key = ImpostorKey::test(7);
        let mut uneven = stored(16, 3, false);
        uneven.levels.normal.pop();
        let error = write(&dir, key, &uneven, false).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert!(!dir.exists(), "nothing is written");
    }

    /// Writes waiting to save the impostors under `keys`, with empty
    /// readbacks, into `dir`.
    fn waiting_writes(dir: &Path, keys: &[ImpostorKey]) -> ImpostorWrites {
        let mut writes = ImpostorWrites::default();
        for &key in keys {
            let impostor = Impostor {
                albedo: Handle::default(),
                normal: Handle::default(),
                depth: None,
                material: None,
                normals: key.bake().normals,
                frames: key.bake().frames,
                coverage: key.bake().coverage,
                center: Vec3::ZERO,
                radius: 1.0,
            };
            writes.expect(key, &impostor);
            let (_, length) = finish::readback_layout(&finish::bake_config(key.bake()));
            writes.save(Some(dir), key, Ok(vec![0; length as usize]), false);
        }
        writes
    }

    #[test]
    fn impostors_are_saved_one_at_a_time_in_turn() {
        AsyncComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
        let dir = folder("one_at_a_time");
        let keys = [ImpostorKey::test(11), ImpostorKey::test(12)];
        let mut writes = waiting_writes(&dir, &keys);
        assert_eq!(writes.pending(), 2);

        // The first starts alone; the second waits until it is written.
        let started = std::time::Instant::now();
        let mut order = Vec::new();
        while writes.pending() > 0 {
            writes.poll(1);
            assert!(writes.writing.len() <= 1);
            if let Some((key, _)) = writes.writing.first()
                && order.last() != Some(key)
            {
                order.push(*key);
                assert_eq!(writes.waiting.len(), keys.len() - order.len());
            }
            assert!(started.elapsed().as_secs() < 60, "the saves never finished");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(order, keys);
        for key in keys {
            assert!(load(&dir, key, false).is_some(), "{key} was saved");
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn several_impostors_save_at_once_up_to_the_limit() {
        AsyncComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
        let dir = folder("at_once");
        let keys = [21, 22, 23].map(ImpostorKey::test);
        let mut writes = waiting_writes(&dir, &keys);

        // Two start together, and the third waits for one of them.
        writes.poll(2);
        assert_eq!((writes.writing.len(), writes.waiting.len()), (2, 1));
        let started = std::time::Instant::now();
        while writes.pending() > 0 {
            writes.poll(2);
            assert!(writes.writing.len() <= 2);
            assert!(started.elapsed().as_secs() < 60, "the saves never finished");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        for key in keys {
            assert!(load(&dir, key, false).is_some(), "{key} was saved");
        }
        fs::remove_dir_all(&dir).unwrap();
    }
}
