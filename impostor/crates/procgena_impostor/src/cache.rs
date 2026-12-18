//! Impostors on disk: a read-only folder shipped with a game, and a
//! writable cache folder that bakes are saved to.
//!
//! Each impostor is a set of KTX2 files named after its key, one per
//! texture: `<key>.albedo.ktx2`, `<key>.normal.ktx2` (normals, alpha 255)
//! and `<key>.depth.ktx2` (one channel), and `<key>.material.ktx2` at half
//! the size when the key's bake settings ask for a material. Each holds
//! every mip level, as BC7 blocks (BC4 for depth) when saved with block
//! compression, the GPU can sample them, and every level is a whole number
//! of 4 × 4 blocks, otherwise as exact pixels, and each level is
//! compressed with Zstd. Each file also holds the impostor's
//! layout and bounds, and a number shared by the files of one bake; a set
//! is used only if every file is there, can be read, and is from the same
//! bake. Files are written under temporary names and renamed into place,
//! so another process never reads half a file.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use bevy::asset::RenderAssetUsages;
use bevy::image::{
    CompressedImageFormatSupport, CompressedImageFormats, ImageSampler, ImageSamplerDescriptor,
    ImageType,
};
use bevy::math::Vec3;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, IoTaskPool, Task, block_on, poll_once};

use crate::ImpostorSettings;
use crate::bake::{Impostor, Impostors};
use crate::finish;
use crate::key::ImpostorKey;
use crate::ktx2::{self, Level, Pixels};
use crate::material::ImpostorMaterial;

/// An impostor's colour and normal atlases at every mip level, the
/// full-size level first, each level half the side of the one before, its
/// depth at the same levels or none, and its material texture's levels from
/// half size, or none. Each level is rows from the top, RGBA with 8 bits
/// per channel, except depth, which has one byte per texel.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MipChains {
    pub(crate) albedo: Vec<Vec<u8>>,
    /// Normals, with depth in alpha while `depth` is empty, and alpha 255
    /// once [`split_depth`](Self::split_depth) has moved it out.
    pub(crate) normal: Vec<Vec<u8>>,
    pub(crate) depth: Vec<Vec<u8>>,
    pub(crate) material: Vec<Vec<u8>>,
}

impl MipChains {
    /// These chains with depth moved out of the normal atlas's alpha into
    /// `depth`, and the normals' alpha set to 255. Does nothing if `depth`
    /// already has levels.
    pub(crate) fn split_depth(mut self) -> Self {
        if !self.depth.is_empty() {
            return self;
        }
        self.depth = self
            .normal
            .iter_mut()
            .map(|level| {
                level
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .map(|texel| std::mem::replace(&mut texel[3], 255))
                    .collect()
            })
            .collect();
        self
    }
}

/// An impostor as stored: its layout, bounds and the pixels of its
/// textures at every mip level (rows from the top). Both atlases and the
/// depth must have the same number of levels, each half the side of the
/// one before. The material, if any, has one level fewer, starting at half
/// size.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StoredImpostor {
    pub(crate) frames: u32,
    /// Pixels along each side of each atlas at full size.
    pub(crate) size: u32,
    pub(crate) center: Vec3,
    pub(crate) radius: f32,
    pub(crate) levels: MipChains,
}

/// One of the textures an impostor is saved as.
#[derive(Debug, Clone, Copy)]
struct TextureFile {
    /// What follows the key in the file's name.
    suffix: &'static str,
    /// Whether the texture holds sRGB colour.
    srgb: bool,
    /// How many times the texture is halved along each side from the
    /// atlas size.
    shrink: u32,
    /// Channels per texel: 4 (RGBA) or 1.
    channels: usize,
    /// Whether an RGBA texture holds anything but 255 in alpha.
    alpha: bool,
}

/// The colour atlas, with coverage in alpha.
const ALBEDO: TextureFile = TextureFile {
    suffix: "albedo.ktx2",
    srgb: true,
    shrink: 0,
    channels: 4,
    alpha: true,
};

/// The normal atlas, with alpha 255.
const NORMAL: TextureFile = TextureFile {
    suffix: "normal.ktx2",
    srgb: false,
    shrink: 0,
    channels: 4,
    alpha: false,
};

/// The depth, one channel at the atlas size.
const DEPTH: TextureFile = TextureFile {
    suffix: "depth.ktx2",
    srgb: false,
    shrink: 0,
    channels: 1,
    alpha: false,
};

/// The material texture at half size: roughness, reflectance, metallic and
/// occlusion.
const MATERIAL: TextureFile = TextureFile {
    suffix: "material.ktx2",
    srgb: false,
    shrink: 1,
    channels: 4,
    alpha: true,
};

/// Version of the stored files; impostors of another version are ignored.
///
/// - 2: every mip level is stored, not only the full size.
/// - 3: one KTX2 file per texture, holding the layout and bounds.
/// - 4: a material texture at half size, when the key asks for one.
/// - 5: depth in a file of its own, BC4 or one byte per texel, and none in
///   the normal file.
const FORMAT: u32 = 5;

/// The layout, bounds and bake that every file of a saved impostor holds,
/// stored as text.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Metadata {
    /// A number shared only by the files of one bake.
    bake: u64,
    frames: u32,
    /// Pixels along each side of the atlas at full size.
    size: u32,
    center: Vec3,
    radius: f32,
}

impl Metadata {
    /// The text stored in each file.
    fn text(&self) -> String {
        let c = self.center;
        format!(
            "format {FORMAT}\nbake {:016x}\nframes {}\nsize {}\ncenter {} {} {}\nradius {}\n",
            self.bake, self.frames, self.size, c.x, c.y, c.z, self.radius
        )
    }

    /// Reads `text` as [`Metadata::text`] writes it, or `None` if it is of
    /// another format version or isn't whole.
    fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let mut field = |field: &str| -> Option<Vec<&str>> {
            let rest = lines.next()?.strip_prefix(field)?.strip_prefix(' ')?;
            Some(rest.split(' ').collect())
        };
        if field("format")?.first()?.parse::<u32>().ok()? != FORMAT {
            return None;
        }
        let bake = u64::from_str_radix(field("bake")?.first()?, 16).ok()?;
        let frames = field("frames")?.first()?.parse().ok()?;
        let size = field("size")?.first()?.parse().ok()?;
        let center: Vec<f32> = field("center")?
            .iter()
            .map(|v| v.parse().ok())
            .collect::<Option<_>>()?;
        let radius = field("radius")?.first()?.parse().ok()?;
        Some(Self {
            bake,
            frames,
            size,
            center: Vec3::from_slice(center.get(..3)?),
            radius,
        })
    }
}

/// An impostor read from disk, its atlases ready for the GPU with every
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

/// The file holding `name`'s `suffix` in `dir`; `name` is a key as text.
fn path(dir: &Path, name: &str, suffix: &str) -> PathBuf {
    dir.join(format!("{name}.{suffix}"))
}

/// Writes `contents` to `target` under a temporary name, then renames it
/// into place.
fn write_atomically(target: &Path, contents: &[u8]) -> io::Result<()> {
    let mut temporary = target.as_os_str().to_owned();
    temporary.push(format!(".{}.tmp", std::process::id()));
    fs::write(&temporary, contents)?;
    fs::rename(&temporary, target)
}

/// A number unlikely to be given to any other bake.
fn bake_number() -> u64 {
    let mut hasher = RandomState::new().build_hasher();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    hasher.write_u128(now.as_nanos());
    hasher.write_u32(std::process::id());
    hasher.finish()
}

/// Rows of BC7 blocks compressed by one task: about a quarter of a second
/// of work at 2048 texels a side.
const BLOCK_ROWS_PER_TASK: u32 = 16;

/// The bytes of `texture`'s KTX2 file from `levels`, pixels with the
/// texture's channels from its own size down (`atlas` texels square,
/// halved as the texture's `shrink` says), each half the side of the one
/// before, with `metadata` as its text. With `blocks` set and every level
/// whole blocks, the texels are BC7, or BC4 for a one-channel texture;
/// otherwise they are stored exactly.
///
/// The work is done on the [`AsyncComputeTaskPool`] as a series of short
/// tasks, one at a time, so it takes at most one of the pool's threads,
/// and other tasks can run between its pieces.
async fn encode(
    texture: TextureFile,
    levels: Arc<Vec<Vec<u8>>>,
    atlas: u32,
    blocks: bool,
    metadata: Arc<str>,
) -> Vec<u8> {
    let pool = AsyncComputeTaskPool::get();
    let size = atlas >> texture.shrink;
    let whole = blocks && ktx2::whole_blocks(size, levels.len());
    let pixels = match (texture.channels, whole) {
        (1, true) => Pixels::Bc4,
        (1, false) => Pixels::R8,
        (_, true) => Pixels::Bc7,
        (_, false) => Pixels::Rgba8,
    };

    // Each level in turn: its blocks (BC7 a few rows at a time), then the
    // level compressed with Zstd.
    let mut stored = Vec::with_capacity(levels.len());
    for level in 0..levels.len() {
        let side = size >> level;
        let blocks = match pixels {
            Pixels::Rgba8 | Pixels::R8 => None,
            Pixels::Bc4 => {
                let levels = levels.clone();
                Some(
                    pool.spawn(async move { ktx2::bc4_blocks(&levels[level], side) })
                        .await,
                )
            }
            Pixels::Bc7 => {
                let rows = side / 4;
                let mut blocks = Vec::with_capacity(ktx2::bc7_len(side));
                for start in (0..rows).step_by(BLOCK_ROWS_PER_TASK as usize) {
                    let levels = levels.clone();
                    let block_rows = start..(start + BLOCK_ROWS_PER_TASK).min(rows);
                    let part = pool.spawn(async move {
                        ktx2::bc7_blocks(&levels[level], side, block_rows, texture.alpha)
                    });
                    blocks.extend_from_slice(&part.await);
                }
                Some(blocks)
            }
        };
        let levels = levels.clone();
        let compressed =
            pool.spawn(async move { Level::compress(blocks.as_deref().unwrap_or(&levels[level])) });
        stored.push(compressed.await);
    }
    ktx2::file(pixels, texture.srgb, size, &stored, &metadata)
}

/// Saves `stored` for `key` into `dir`, creating `dir` if needed: one KTX2
/// file per texture, BC7 and BC4 where `blocks` allows, as the
/// [module](self) describes. Compressing runs on the
/// [`AsyncComputeTaskPool`], which must exist, one texture after the other
/// and on at most one thread at a time.
///
/// Writes the material file only when `stored` has material levels.
///
/// Fails if the atlases have no levels or different numbers of them, the
/// depth's levels aren't as many (see [`MipChains::split_depth`]), the
/// material's levels aren't one fewer, a level isn't the size its level
/// should be, or a file can't be written.
async fn save(
    dir: PathBuf,
    key: ImpostorKey,
    stored: StoredImpostor,
    blocks: bool,
) -> io::Result<()> {
    // Check every level before writing any.
    let levels = &stored.levels;
    let whole = |texture: TextureFile, chain: &[Vec<u8>]| {
        chain.iter().enumerate().all(|(level, pixels)| {
            let shift = level as u32 + texture.shrink;
            let side = stored.size.checked_shr(shift).unwrap_or(0) as usize;
            side > 0 && pixels.len() == side * side * texture.channels
        })
    };
    let material = !levels.material.is_empty();
    if levels.albedo.is_empty()
        || levels.albedo.len() != levels.normal.len()
        || levels.albedo.len() != levels.depth.len()
        || !whole(ALBEDO, &levels.albedo)
        || !whole(NORMAL, &levels.normal)
        || !whole(DEPTH, &levels.depth)
        || (material && levels.material.len() + 1 != levels.albedo.len())
        || !whole(MATERIAL, &levels.material)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("impostor {key}: its textures' mip levels don't match its size"),
        ));
    }

    // Each texture compressed in turn, each holding the same metadata.
    let metadata: Arc<str> = Metadata {
        bake: bake_number(),
        frames: stored.frames,
        size: stored.size,
        center: stored.center,
        radius: stored.radius,
    }
    .text()
    .into();
    let StoredImpostor { size, levels, .. } = stored;
    let mut textures = vec![
        (ALBEDO, levels.albedo),
        (NORMAL, levels.normal),
        (DEPTH, levels.depth),
    ];
    if material {
        textures.push((MATERIAL, levels.material));
    }
    let mut files = Vec::new();
    for (texture, levels) in textures {
        let file = encode(texture, Arc::new(levels), size, blocks, metadata.clone()).await;
        files.push((texture, file));
    }

    // Then each file.
    fs::create_dir_all(&dir)?;
    let name = key.to_string();
    for (texture, file) in files {
        write_atomically(&path(&dir, &name, texture.suffix), &file)?;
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

/// Reads `texture`'s file for `name` in `dir` and prepares it for the GPU,
/// with its metadata. `None` if the file is missing, can't be read, holds
/// no metadata of this format version, isn't the size its metadata gives,
/// or holds BC7 or BC4 and `bc7` isn't set.
fn read_texture(
    dir: &Path,
    name: &str,
    texture: TextureFile,
    bc7: bool,
) -> Option<(Metadata, Image)> {
    let bytes = fs::read(path(dir, name, texture.suffix)).ok()?;
    let metadata = Metadata::parse(ktx2::metadata(&bytes)?)?;
    let formats = if bc7 {
        CompressedImageFormats::BC
    } else {
        CompressedImageFormats::NONE
    };
    let mut image = Image::from_buffer(
        &bytes,
        ImageType::Extension("ktx2"),
        formats,
        texture.srgb,
        ImageSampler::Default,
        RenderAssetUsages::RENDER_WORLD,
    )
    .ok()?;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
    let side = metadata.size.checked_shr(texture.shrink)?;
    (image.width() == side && image.height() == side).then_some((metadata, image))
}

/// Reads the impostor stored for `key` in `dir` and prepares its textures
/// for the GPU with their stored mip levels, or `None` if a file isn't
/// there or can't be used, or the files aren't from the same bake. The
/// material file is read, and needed, only when `key`'s bake settings ask
/// for a material. `bc7` says whether the GPU can sample BC formats (BC7
/// and BC4).
fn load(dir: &Path, key: ImpostorKey, bc7: bool) -> Option<LoadedImpostor> {
    let name = key.to_string();
    let (metadata, albedo) = read_texture(dir, &name, ALBEDO, bc7)?;
    let (normal_metadata, normal) = read_texture(dir, &name, NORMAL, bc7)?;
    let (depth_metadata, depth) = read_texture(dir, &name, DEPTH, bc7)?;
    let same_levels =
        depth.texture_descriptor.mip_level_count == albedo.texture_descriptor.mip_level_count;
    if depth_metadata != metadata || !same_levels {
        return None;
    }
    let material = if key.bake().material {
        let (material_metadata, material) = read_texture(dir, &name, MATERIAL, bc7)?;
        let one_fewer = material.texture_descriptor.mip_level_count + 1
            == albedo.texture_descriptor.mip_level_count;
        (material_metadata == metadata && one_fewer).then_some(Some(material))?
    } else {
        None
    };
    (normal_metadata == metadata).then_some(LoadedImpostor {
        frames: metadata.frames,
        center: metadata.center,
        radius: metadata.radius,
        albedo,
        normal,
        depth,
        material,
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
/// compressed and written in the background, one impostor at a time.
#[derive(Resource, Default)]
pub struct ImpostorWrites {
    /// Impostors waiting for their textures to be read back.
    reading: HashMap<ImpostorKey, Impostor>,
    /// Impostors read back, waiting their turn to be saved.
    waiting: VecDeque<ToSave>,
    /// The impostor being compressed and written.
    writing: Option<(ImpostorKey, Task<io::Result<()>>)>,
}

impl ImpostorWrites {
    /// How many baked impostors are still being read back, compressed or
    /// written. Wait for 0 before exiting a pre-baking app.
    ///
    /// Impostors are compressed one at a time, on at most one of Bevy's
    /// [`AsyncComputeTaskPool`] threads; a large one with BC7 takes several
    /// seconds.
    pub fn pending(&self) -> usize {
        self.reading.len() + self.waiting.len() + usize::from(self.writing.is_some())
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
                error!("procgena_impostor: cannot read impostor {key} back: {error}");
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

    /// Starts saving the next waiting impostor, if none is being saved.
    fn start_next(&mut self) {
        if self.writing.is_some() {
            return;
        }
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
        self.writing = Some((key, task));
    }
}

impl ImpostorWrites {
    /// Forgets the impostor being saved once it has been, logging it if it
    /// couldn't be, and starts saving the next one.
    fn poll(&mut self) {
        if let Some((key, task)) = &mut self.writing
            && let Some(written) = block_on(poll_once(task))
        {
            if let Err(error) = written {
                error!("procgena_impostor: cannot save impostor {key}: {error}");
            }
            self.writing = None;
        }
        self.start_next();
    }
}

/// Moves the saving of baked impostors along, one impostor at a time.
pub(crate) fn finish_writes(mut writes: ResMut<ImpostorWrites>) {
    writes.poll();
}

#[cfg(test)]
mod tests {
    use bevy::render::render_resource::TextureFormat;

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
        let dir =
            std::env::temp_dir().join(format!("procgena_impostor_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    /// An impostor of two views a side, `size` pixels square, with `levels`
    /// mip levels, its depth split out of the normals' alpha. Every level
    /// holds its own pattern, unlike any the mip code would make, so a
    /// level made again instead of read shows.
    fn stored(size: u32, shade: u8, levels: usize) -> StoredImpostor {
        let level = |level: usize, offset: u8| -> Vec<u8> {
            let side = size >> level;
            (0..side * side * 4)
                .map(|i| (i as u8).wrapping_add(shade).wrapping_add(offset) ^ (level as u8 * 37))
                .collect()
        };
        StoredImpostor {
            frames: 2,
            size,
            center: Vec3::new(0.5, 3.25, -1.0),
            radius: 4.5,
            levels: MipChains {
                albedo: (0..levels).map(|l| level(l, 0)).collect(),
                normal: (0..levels).map(|l| level(l, 101)).collect(),
                depth: Vec::new(),
                material: Vec::new(),
            }
            .split_depth(),
        }
    }

    #[test]
    fn splitting_depth_moves_the_normals_alpha_into_its_own_levels() {
        let chains = MipChains {
            albedo: vec![vec![1; 16]],
            normal: vec![vec![10, 20, 30, 40, 11, 21, 31, 41], vec![12, 22, 32, 42]],
            depth: Vec::new(),
            material: Vec::new(),
        }
        .split_depth();
        assert_eq!(
            chains.normal,
            [
                vec![10, 20, 30, 255, 11, 21, 31, 255],
                vec![12, 22, 32, 255]
            ]
        );
        assert_eq!(chains.depth, [vec![40, 41], vec![42]]);
        assert_eq!(chains.clone().split_depth(), chains, "already split");
    }

    /// [`stored`] with a material texture of `levels - 1` levels from half
    /// size, each with its own pattern.
    fn stored_with_material(size: u32, shade: u8, levels: usize) -> StoredImpostor {
        let mut impostor = stored(size, shade, levels);
        impostor.levels.material = (1..levels)
            .map(|level| {
                let side = size >> level;
                (0..side * side * 4)
                    .map(|i| (i as u8).wrapping_mul(3).wrapping_add(shade) ^ (level as u8 * 59))
                    .collect()
            })
            .collect();
        impostor
    }

    /// A key for tests whose bake settings ask for a material.
    fn material_key(slot: u32) -> ImpostorKey {
        let pool = procgena_core::PoolId::new(
            procgena_core::GeneratorKind::from_key("impostor.test.material"),
            procgena_core::OptionsHash(0),
        );
        let bake = crate::BakeSettings::default().with_material();
        ImpostorKey::pool_part(pool, &slot.to_string(), bake, &[])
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
    /// `stored`.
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
        }
    }

    #[test]
    fn rgba_impostors_round_trip_exactly() {
        let dir = folder("round_trip");
        let key = ImpostorKey::test(1);
        assert!(load(&dir, key, false).is_none(), "nothing is stored yet");
        let impostor = stored(16, 7, 3);
        write(&dir, key, &impostor, false).unwrap();

        // Every level of both atlases and the depth comes back unchanged,
        // through Bevy's own reader, on a GPU with BC7 or without.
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
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn materials_round_trip_at_half_size_in_a_file_of_their_own() {
        let dir = folder("material");
        let key = material_key(1);
        let name = key.to_string();
        // Levels of 16, 8 and 4 pixels; the material's of 8 and 4.
        let impostor = stored_with_material(16, 9, 3);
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
        for bc7 in [false, true] {
            let loaded = load(&dir, key, bc7).expect("the files are read");
            assert_loaded(&loaded, &impostor, RGBA);
            let material = loaded.material.as_ref().expect("the material is read");
            assert_eq!(material.texture_descriptor.format, RGBA[1], "linear");
            assert_eq!(material.width(), 8);
            assert_eq!(material.texture_descriptor.mip_level_count, 2);
            assert_eq!(
                material.data.as_ref(),
                Some(&impostor.levels.material.concat())
            );
        }

        // A key without a material ignores the file, and the same files
        // under a key with one need all three.
        let plain = ImpostorKey::test(1);
        write(&dir, plain, &stored(16, 9, 3), false).unwrap();
        assert!(load(&dir, plain, false).unwrap().material.is_none());
        fs::remove_file(path(&dir, &name, MATERIAL.suffix)).unwrap();
        assert!(load(&dir, key, false).is_none(), "the material is missing");

        // A material from another bake of the same impostor.
        write(&dir, key, &impostor, false).unwrap();
        let earlier = fs::read(path(&dir, &name, MATERIAL.suffix)).unwrap();
        write(&dir, key, &impostor, false).unwrap();
        fs::write(path(&dir, &name, MATERIAL.suffix), earlier).unwrap();
        assert!(load(&dir, key, false).is_none(), "from two bakes");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn materials_are_bc7_at_their_own_size() {
        let dir = folder("material_bc7");
        // Levels of 64, 32 and 16 pixels, whole blocks; the material's of
        // 32 and 16.
        let key = material_key(2);
        let impostor = stored_with_material(64, 4, 3);
        write(&dir, key, &impostor, true).unwrap();
        let loaded = load(&dir, key, true).expect("the files are read");
        assert_loaded(&loaded, &impostor, BC7);
        let material = loaded.material.unwrap();
        assert_eq!(material.texture_descriptor.format, BC7[1]);
        assert_eq!(material.width(), 32);
        // 8 × 8 and 4 × 4 blocks of 16 bytes.
        assert_eq!(material.data.as_ref().unwrap().len(), (64 + 16) * 16);

        // Levels of 16, 8 and 4 pixels, then 2: not whole blocks, so every
        // texture is written exactly, the material's 8, 4 and 2 included.
        let key = material_key(3);
        let impostor = stored_with_material(16, 4, 4);
        write(&dir, key, &impostor, true).unwrap();
        let loaded = load(&dir, key, true).expect("the files are read");
        assert_loaded(&loaded, &impostor, RGBA);
        assert_eq!(
            loaded.material.unwrap().data.as_ref(),
            Some(&impostor.levels.material.concat())
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn materials_that_do_not_fit_are_not_written() {
        let dir = folder("bad_material");
        let key = material_key(4);
        let mut too_many = stored_with_material(16, 1, 3);
        too_many.levels.material.push(vec![0; 4 * 4]);
        let mut full_size = stored_with_material(16, 1, 3);
        full_size.levels.material[0] = vec![0; 16 * 16 * 4];
        for impostor in [too_many, full_size] {
            assert!(write(&dir, key, &impostor, false).is_err());
            assert!(load(&dir, key, false).is_none());
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bc7_is_written_where_the_gpu_supports_it() {
        let dir = folder("bc7");
        let key = ImpostorKey::test(5);
        // Views of 32 pixels: levels of 32, 16 and 8 pixels a view.
        let impostor = stored(64, 3, 3);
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

        // Not used where the GPU can't sample BC7.
        assert!(load(&dir, key, false).is_none());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn levels_that_are_not_whole_blocks_are_written_exactly() {
        let dir = folder("not_blocks");
        // Levels of 8, 4 and 2 pixels; and a full size of 6.
        for (id, size, levels) in [(6, 8, 3), (9, 6, 1)] {
            let key = ImpostorKey::test(id);
            let impostor = stored(size, 3, levels);
            write(&dir, key, &impostor, true).unwrap();
            let loaded = load(&dir, key, true).expect("the files are read");
            assert_loaded(&loaded, &impostor, RGBA);
            assert_eq!(
                loaded.albedo.data.as_ref(),
                Some(&impostor.levels.albedo.concat())
            );
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn levels_that_do_not_fit_the_size_are_not_written() {
        let dir = folder("bad_levels");
        let key = ImpostorKey::test(7);
        let mut uneven = stored(16, 1, 3);
        uneven.levels.normal.pop();
        let mut uneven_depth = stored(16, 1, 3);
        uneven_depth.levels.depth.pop();
        let mut wrong_size = stored(16, 1, 2);
        wrong_size.levels.albedo[1].pop();
        let mut depth_as_rgba = stored(16, 1, 2);
        depth_as_rgba.levels.depth = depth_as_rgba.levels.normal.clone();
        let none = stored(16, 1, 0);
        for impostor in [uneven, uneven_depth, wrong_size, depth_as_rgba, none] {
            assert!(write(&dir, key, &impostor, false).is_err());
            assert!(load(&dir, key, false).is_none());
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_cut_off_or_mixed_files_are_ignored() {
        let dir = folder("damaged");
        let key = ImpostorKey::test(2);
        let name = key.to_string();
        let file = |texture: TextureFile| path(&dir, &name, texture.suffix);
        let impostor = stored(16, 1, 2);
        for bc7 in [false, true] {
            write(&dir, key, &impostor, bc7).unwrap();
            assert!(load(&dir, key, bc7).is_some());

            // A missing texture.
            fs::remove_file(file(NORMAL)).unwrap();
            assert!(load(&dir, key, bc7).is_none());
            write(&dir, key, &impostor, bc7).unwrap();
            fs::remove_file(file(DEPTH)).unwrap();
            assert!(load(&dir, key, bc7).is_none());

            // A texture cut off in its levels, or in its key/value data.
            for cut in [|len: usize| len - 1, |_| 200] {
                write(&dir, key, &impostor, bc7).unwrap();
                let bytes = fs::read(file(ALBEDO)).unwrap();
                fs::write(file(ALBEDO), &bytes[..cut(bytes.len())]).unwrap();
                assert!(load(&dir, key, bc7).is_none());
            }

            // Textures from two bakes, even of the same impostor.
            write(&dir, key, &impostor, bc7).unwrap();
            let earlier = fs::read(file(ALBEDO)).unwrap();
            write(&dir, key, &impostor, bc7).unwrap();
            assert!(load(&dir, key, bc7).is_some());
            fs::write(file(ALBEDO), earlier).unwrap();
            assert!(load(&dir, key, bc7).is_none());
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn impostors_are_saved_one_at_a_time_in_turn() {
        AsyncComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
        let dir = folder("one_at_a_time");
        let mut writes = ImpostorWrites::default();
        let keys = [ImpostorKey::test(11), ImpostorKey::test(12)];
        for key in keys {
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
            writes.save(Some(&dir), key, Ok(vec![0; length as usize]), false);
        }
        assert_eq!(writes.pending(), 2);

        // The first starts alone; the second waits until it is written.
        let started = std::time::Instant::now();
        let mut order = Vec::new();
        while writes.pending() > 0 {
            writes.poll();
            if let Some((key, _)) = &writes.writing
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
    fn impostors_saved_in_older_formats_are_ignored() {
        let dir = folder("old_format");
        let key = ImpostorKey::test(8);
        let name = key.to_string();
        fs::create_dir_all(&dir).unwrap();

        // Version 2: a `.txt` and a PNG per level, no KTX2 files.
        for suffix in ["albedo.0.png", "normal.0.png"] {
            fs::write(path(&dir, &name, suffix), b"\x89PNG").unwrap();
        }
        fs::write(
            path(&dir, &name, "txt"),
            "procgena_impostor 2\nframes 2\nsize 8\ncenter 0 0 0\nradius 1\nlevels 1\n",
        )
        .unwrap();
        assert!(load(&dir, key, false).is_none());

        // KTX2 files that Bevy can read, but without our metadata, or with
        // that of another format version.
        let metadata = Metadata {
            bake: 1,
            frames: 2,
            size: 8,
            center: Vec3::ZERO,
            radius: 1.0,
        }
        .text();
        let file = |texture: TextureFile, text: &str| {
            let pixels = if texture.channels == 1 {
                Pixels::R8
            } else {
                Pixels::Rgba8
            };
            let level = Level::compress(&vec![1; 8 * 8 * texture.channels]);
            ktx2::file(pixels, texture.srgb, 8, std::slice::from_ref(&level), text)
        };
        for texture in [ALBEDO, NORMAL, DEPTH] {
            fs::write(path(&dir, &name, texture.suffix), file(texture, &metadata)).unwrap();
        }
        assert!(load(&dir, key, false).is_some(), "this version is read");

        let older = metadata.replace(&format!("format {FORMAT}"), "format 2");
        for text in ["", older.as_str()] {
            for texture in [ALBEDO, NORMAL, DEPTH] {
                fs::write(path(&dir, &name, texture.suffix), file(texture, text)).unwrap();
            }
            assert!(load(&dir, key, false).is_none(), "{text:?}");
        }
        fs::remove_dir_all(&dir).unwrap();
    }
}
