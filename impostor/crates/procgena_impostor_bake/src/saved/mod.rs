//! Impostors saved as files, and read back.
//!
//! A saved impostor is a set of KTX2 files, one per [`Texture`]: the
//! colour atlas, the normal atlas (alpha 255), the depth (one channel), and
//! the material texture at half the size when the impostor has one. Each
//! file holds every mip level, as BC7 blocks (BC4 for depth) when saved
//! with blocks and every level is a whole number of 4 × 4 blocks, otherwise
//! as exact pixels, each level compressed with Zstd. Each file also holds
//! the impostor's layout and bounds as text ([`Metadata`]), with a number
//! shared by the files of one bake, so a set mixed from two bakes is never
//! used.
//!
//! To save, build a [`StoredImpostor`] and call
//! [`StoredImpostor::files`], or [`StoredImpostor::encodings`] to spread
//! the slow BC7 work over short tasks. To read, pass each file's bytes to
//! [`read_impostor`]. Naming and writing the files is the caller's.

mod blocks;
mod ktx2;

#[cfg(test)]
mod tests;

use std::fmt;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::time::{SystemTime, UNIX_EPOCH};

use glam::Vec3;

pub use blocks::{decode_bc4, decode_bc7, whole_blocks};
pub use ktx2::{CompressedLevel, Pixels};

/// Version of the saved files; files of another version are not read.
///
/// - 2: every mip level is stored, not only the full size.
/// - 3: one KTX2 file per texture, holding the layout and bounds.
/// - 4: a material texture at half size, when the key asks for one.
/// - 5: depth in a file of its own, BC4 or one byte per texel, and none in
///   the normal file.
pub const FORMAT: u32 = 5;

/// One of the textures an impostor is saved as, each in a file of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Texture {
    /// The colour atlas, sRGB, with coverage in alpha.
    Albedo,
    /// The normal atlas, with alpha 255.
    Normal,
    /// The depth of every view, one channel at the atlas size.
    Depth,
    /// Roughness, reflectance, metallic and occlusion at half the atlas
    /// size, for impostors baked with a material texture.
    Material,
}

impl Texture {
    /// Every texture, in the order [`StoredImpostor::files`] gives them.
    pub const ALL: [Texture; 4] = [
        Texture::Albedo,
        Texture::Normal,
        Texture::Depth,
        Texture::Material,
    ];

    /// What follows an impostor's name in this texture's file name, such
    /// as `albedo.ktx2`.
    pub fn suffix(self) -> &'static str {
        match self {
            Texture::Albedo => "albedo.ktx2",
            Texture::Normal => "normal.ktx2",
            Texture::Depth => "depth.ktx2",
            Texture::Material => "material.ktx2",
        }
    }

    /// Whether the texture holds sRGB colour.
    pub fn srgb(self) -> bool {
        self == Texture::Albedo
    }

    /// How many times the texture is halved along each side from the atlas
    /// size: 1 for the material texture, 0 for the others.
    pub fn shrink(self) -> u32 {
        u32::from(self == Texture::Material)
    }

    /// Bytes per texel before compression: 1 for depth, 4 (RGBA) for the
    /// others.
    pub fn channels(self) -> usize {
        if self == Texture::Depth { 1 } else { 4 }
    }

    /// Whether an RGBA texture holds anything but 255 in alpha.
    fn alpha(self) -> bool {
        matches!(self, Texture::Albedo | Texture::Material)
    }

    /// How the texture is stored at `size` texels square with `levels`
    /// levels: in blocks if `blocks` is set and every level is whole
    /// blocks, otherwise exactly.
    fn pixels(self, size: u32, levels: usize, blocks: bool) -> Pixels {
        let whole = blocks && whole_blocks(size, levels);
        match (self.channels(), whole) {
            (1, true) => Pixels::Bc4,
            (1, false) => Pixels::R8,
            (_, true) => Pixels::Bc7,
            (_, false) => Pixels::Rgba8,
        }
    }
}

/// The layout, bounds and bake that every file of a saved impostor holds,
/// stored as text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metadata {
    /// A number shared only by the files of one bake; see
    /// [`new_bake_number`].
    pub bake: u64,
    /// Views along each side of the atlas.
    pub frames: u32,
    /// Texels along each side of the atlas at full size.
    pub size: u32,
    /// Centre of the baked object's bounding sphere.
    pub center: Vec3,
    /// Radius of the bounding sphere.
    pub radius: f32,
}

impl Metadata {
    /// The text stored in each file, starting with the [`FORMAT`] version.
    pub fn text(&self) -> String {
        let c = self.center;
        format!(
            "format {FORMAT}\nbake {:016x}\nframes {}\nsize {}\ncenter {} {} {}\nradius {}\n",
            self.bake, self.frames, self.size, c.x, c.y, c.z, self.radius
        )
    }

    /// Reads `text` as [`Metadata::text`] writes it, or `None` if it is of
    /// another format version or isn't whole.
    pub fn parse(text: &str) -> Option<Self> {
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

/// A number for a new bake, unlikely to be given to any other: different on
/// every call, in every process.
pub fn new_bake_number() -> u64 {
    let mut hasher = RandomState::new().build_hasher();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    hasher.write_u128(now.as_nanos());
    hasher.write_u32(std::process::id());
    hasher.finish()
}

/// An impostor's colour and normal atlases at every mip level, the
/// full-size level first, each level half the side of the one before, its
/// depth at the same levels, and its material texture's levels from half
/// size, or none. Each level is rows from the top, RGBA with 8 bits per
/// channel, except depth, which has one byte per texel.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MipChains {
    /// Colour, with coverage in alpha.
    pub albedo: Vec<Vec<u8>>,
    /// Normals, with depth in alpha while `depth` is empty, as a fresh bake
    /// holds them, and alpha 255 once [`split_depth`](Self::split_depth)
    /// has moved it out.
    pub normal: Vec<Vec<u8>>,
    /// Depth, one byte per texel; empty until
    /// [`split_depth`](Self::split_depth).
    pub depth: Vec<Vec<u8>>,
    /// Roughness, reflectance, metallic and occlusion, from half size.
    pub material: Vec<Vec<u8>>,
}

impl MipChains {
    /// These chains with depth moved out of the normal atlas's alpha into
    /// `depth`, and the normals' alpha set to 255. Does nothing if `depth`
    /// already has levels.
    pub fn split_depth(mut self) -> Self {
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

/// An impostor to save: its layout, bounds and the pixels of its textures
/// at every mip level.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredImpostor {
    /// Views along each side of the atlas.
    pub frames: u32,
    /// Texels along each side of each atlas at full size.
    pub size: u32,
    /// Centre of the baked object's bounding sphere.
    pub center: Vec3,
    /// Radius of the bounding sphere.
    pub radius: f32,
    /// Every level of every texture. Both atlases and the depth must have
    /// the same number of levels, each half the side of the one before;
    /// the material, if any, one fewer, starting at half size. Split depth
    /// out first (see [`MipChains::split_depth`]).
    pub levels: MipChains,
}

/// Why an impostor can't be saved: its textures' levels don't fit its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelsDontFit;

impl fmt::Display for LevelsDontFit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("its textures' mip levels don't match its size")
    }
}

impl std::error::Error for LevelsDontFit {}

impl StoredImpostor {
    /// The metadata every file of this impostor holds, for bake number
    /// `bake`.
    pub fn metadata(&self, bake: u64) -> Metadata {
        Metadata {
            bake,
            frames: self.frames,
            size: self.size,
            center: self.center,
            radius: self.radius,
        }
    }

    /// The work of saving each texture, in the order of [`Texture::ALL`],
    /// the material only when there are material levels. In blocks
    /// (BC7, BC4 for depth) if `blocks` is set and every level of a texture
    /// is whole blocks; otherwise exactly.
    ///
    /// Fails if the atlases have no levels or different numbers of them,
    /// the depth's levels aren't as many, the material's levels aren't one
    /// fewer, or a level isn't the size its level should be.
    pub fn encodings(self, blocks: bool) -> Result<Vec<Encoding>, LevelsDontFit> {
        // Check every level first.
        let size = self.size;
        let levels = self.levels;
        let fits = |texture: Texture, chain: &[Vec<u8>]| {
            chain.iter().enumerate().all(|(level, pixels)| {
                let shift = level as u32 + texture.shrink();
                let side = size.checked_shr(shift).unwrap_or(0) as usize;
                side > 0 && pixels.len() == side * side * texture.channels()
            })
        };
        let material = !levels.material.is_empty();
        if levels.albedo.is_empty()
            || levels.albedo.len() != levels.normal.len()
            || levels.albedo.len() != levels.depth.len()
            || !fits(Texture::Albedo, &levels.albedo)
            || !fits(Texture::Normal, &levels.normal)
            || !fits(Texture::Depth, &levels.depth)
            || (material && levels.material.len() + 1 != levels.albedo.len())
            || !fits(Texture::Material, &levels.material)
        {
            return Err(LevelsDontFit);
        }

        // One encoding per texture.
        let mut chains = vec![
            (Texture::Albedo, levels.albedo),
            (Texture::Normal, levels.normal),
            (Texture::Depth, levels.depth),
        ];
        if material {
            chains.push((Texture::Material, levels.material));
        }
        Ok(chains
            .into_iter()
            .map(|(texture, levels)| Encoding::new(texture, levels, size, blocks))
            .collect())
    }

    /// Each texture's file, as [`encodings`](Self::encodings) chooses,
    /// every one holding this impostor's metadata for bake number `bake`.
    /// Does all the work on this thread; BC7 takes seconds for a large
    /// impostor.
    ///
    /// Fails as [`encodings`](Self::encodings) does.
    pub fn files(self, blocks: bool, bake: u64) -> Result<Vec<(Texture, Vec<u8>)>, LevelsDontFit> {
        let text = self.metadata(bake).text();
        let encodings = self.encodings(blocks)?;
        Ok(encodings
            .into_iter()
            .map(|encoding| {
                let levels: Vec<CompressedLevel> = (0..encoding.level_count())
                    .map(|level| {
                        let data: Vec<u8> = encoding
                            .parts(level)
                            .into_iter()
                            .flat_map(|part| encoding.encode(&part))
                            .collect();
                        Encoding::compress(&data)
                    })
                    .collect();
                (encoding.texture(), encoding.file(&levels, &text))
            })
            .collect())
    }
}

/// Block rows of BC7 in one [`Part`]: about a quarter of a second of work
/// at 2048 texels a side.
const BLOCK_ROWS_PER_PART: u32 = 16;

/// The work of saving one texture of an impostor, split into parts that
/// can each run as a short task. For each level, in order: encode each of
/// its [`parts`](Self::parts), join the results and
/// [`compress`](Self::compress) them; then make the [`file`](Self::file)
/// from every compressed level.
#[derive(Debug, Clone)]
pub struct Encoding {
    texture: Texture,
    pixels: Pixels,
    /// Texels along each side of the texture at full size.
    size: u32,
    levels: Vec<Vec<u8>>,
}

/// A piece of one level of an [`Encoding`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    level: usize,
    /// Rows of blocks, or of texels when the level is stored exactly.
    rows: std::ops::Range<u32>,
}

impl Encoding {
    /// The work of saving `levels` of `texture` for an atlas `atlas` texels
    /// square, in blocks if `blocks` allows.
    fn new(texture: Texture, levels: Vec<Vec<u8>>, atlas: u32, blocks: bool) -> Self {
        let size = atlas >> texture.shrink();
        Self {
            texture,
            pixels: texture.pixels(size, levels.len(), blocks),
            size,
            levels,
        }
    }

    /// The texture this saves.
    pub fn texture(&self) -> Texture {
        self.texture
    }

    /// How the texture's texels are stored.
    pub fn pixels(&self) -> Pixels {
        self.pixels
    }

    /// The texture's mip levels.
    pub fn level_count(&self) -> usize {
        self.levels.len()
    }

    /// The parts of level `level`, in order: a few rows of blocks each for
    /// BC7, and the whole level otherwise.
    ///
    /// # Panics
    ///
    /// If `level` isn't one of the texture's levels.
    pub fn parts(&self, level: usize) -> Vec<Part> {
        assert!(level < self.levels.len(), "no level {level}");
        let side = self.size >> level;
        match self.pixels {
            Pixels::Bc7 => {
                let rows = side / 4;
                (0..rows)
                    .step_by(BLOCK_ROWS_PER_PART as usize)
                    .map(|start| Part {
                        level,
                        rows: start..(start + BLOCK_ROWS_PER_PART).min(rows),
                    })
                    .collect()
            }
            Pixels::Bc4 => vec![Part {
                level,
                rows: 0..side / 4,
            }],
            Pixels::Rgba8 | Pixels::R8 => vec![Part {
                level,
                rows: 0..side,
            }],
        }
    }

    /// The stored bytes of `part`: its blocks, or its texels as they are.
    /// The bytes of a level's parts, joined in order, are the level.
    pub fn encode(&self, part: &Part) -> Vec<u8> {
        let pixels = &self.levels[part.level];
        let side = self.size >> part.level;
        match self.pixels {
            Pixels::Bc7 => {
                blocks::bc7_blocks(pixels, side, part.rows.clone(), self.texture.alpha())
            }
            Pixels::Bc4 => blocks::bc4_blocks(pixels, side),
            Pixels::Rgba8 | Pixels::R8 => {
                let row = side as usize * self.texture.channels();
                pixels[part.rows.start as usize * row..part.rows.end as usize * row].to_vec()
            }
        }
    }

    /// Compresses `level`, the joined bytes of one level's parts, with
    /// Zstd.
    pub fn compress(level: &[u8]) -> CompressedLevel {
        CompressedLevel::compress(level)
    }

    /// The bytes of the texture's file from `levels`, every level
    /// compressed in order from the full size, holding `metadata` as its
    /// text (see [`Metadata::text`]).
    pub fn file(&self, levels: &[CompressedLevel], metadata: &str) -> Vec<u8> {
        ktx2::file(
            self.pixels,
            self.texture.srgb(),
            self.size,
            levels,
            metadata,
        )
    }
}

/// One texture of a saved impostor, read back.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadTexture {
    /// How the texels are stored.
    pub pixels: Pixels,
    /// Whether the texture holds sRGB colour.
    pub srgb: bool,
    /// Texels along each side at full size.
    pub size: u32,
    /// Every level from the full size down, as `pixels` store them; see
    /// [`decode_bc7`] and [`decode_bc4`] for blocks.
    pub levels: Vec<Vec<u8>>,
}

/// A saved impostor, read back from its files.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadImpostor {
    /// The layout and bounds every file holds.
    pub metadata: Metadata,
    pub albedo: ReadTexture,
    pub normal: ReadTexture,
    pub depth: ReadTexture,
    /// The material texture, when it was asked for.
    pub material: Option<ReadTexture>,
}

/// Reads `texture` from `file`, the bytes of its saved file, with the
/// metadata it holds. `None` if the file isn't a whole file of that
/// texture of this [`FORMAT`] version, isn't the size its metadata gives,
/// or holds blocks and `blocks` isn't set.
pub fn read_texture(
    texture: Texture,
    file: &[u8],
    blocks: bool,
) -> Option<(Metadata, ReadTexture)> {
    let read = ktx2::read(file)?;
    let metadata = Metadata::parse(read.metadata)?;
    let fits = read.pixels.is_one_channel() == (texture.channels() == 1)
        && read.srgb == texture.srgb()
        && (blocks || !read.pixels.is_blocks())
        && Some(read.size) == metadata.size.checked_shr(texture.shrink());
    fits.then_some((
        metadata,
        ReadTexture {
            pixels: read.pixels,
            srgb: read.srgb,
            size: read.size,
            levels: read.levels,
        },
    ))
}

/// Reads a saved impostor from its files, each given by `file`, which
/// returns a texture's file's bytes, or `None` if it isn't there. The
/// material texture is read, and needed, only if `material` is set. Files
/// holding blocks are used only if `blocks` is set, as where the GPU can
/// sample BC formats.
///
/// `None` if a file is missing or can't be used (see [`read_texture`]),
/// the files aren't all from the same bake, or their levels don't fit
/// together.
pub fn read_impostor(
    material: bool,
    blocks: bool,
    mut file: impl FnMut(Texture) -> Option<Vec<u8>>,
) -> Option<ReadImpostor> {
    let mut read = |texture: Texture| read_texture(texture, &file(texture)?, blocks);
    let (metadata, albedo) = read(Texture::Albedo)?;
    let levels = albedo.levels.len();
    let mut same = |texture: Texture, levels: usize| {
        let (other, read) = read(texture)?;
        (other == metadata && read.levels.len() == levels).then_some(read)
    };
    let normal = same(Texture::Normal, levels)?;
    let depth = same(Texture::Depth, levels)?;
    let material = if material {
        Some(same(Texture::Material, levels.checked_sub(1)?)?)
    } else {
        None
    };
    Some(ReadImpostor {
        metadata,
        albedo,
        normal,
        depth,
        material,
    })
}
