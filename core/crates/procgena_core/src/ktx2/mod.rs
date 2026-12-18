//! Textures as KTX2 files: every mip level, as BC7 blocks or plain RGBA
//! with 8 bits per channel, or as BC4 blocks or plain single bytes for
//! one-channel textures, each level compressed with Zstd, and text of our
//! own in the file's key/value data.
//!
//! To save a texture, compress each level's texels with [`bc7_blocks`] or
//! [`bc4_blocks`] when it is stored as blocks, wrap each level with
//! [`CompressedLevel::compress`], and write them with [`file()`]. [`read`]
//! reads such a file back; [`decode_bc7`] and [`decode_bc4`] turn blocks
//! back into texels.

mod blocks;

use ruzstd::decoding::FrameDecoder;
use ruzstd::encoding::{CompressionLevel, compress_to_vec};

pub use blocks::{
    BC4_BLOCK_BYTES, BC7_BLOCK_BYTES, bc4_blocks, bc4_len, bc7_blocks, bc7_len, decode_bc4,
    decode_bc7, whole_blocks,
};

/// The 12 bytes every KTX2 file starts with.
const MAGIC: [u8; 12] = [
    0xAB, 0x4B, 0x54, 0x58, 0x20, 0x32, 0x30, 0xBB, 0x0D, 0x0A, 0x1A, 0x0A,
];

/// Bytes before the level index: the magic and the fixed header.
const HEADER_BYTES: usize = 80;

/// Bytes of one entry in the level index.
const LEVEL_INDEX_BYTES: usize = 24;

/// KTX2's number for levels compressed with Zstd.
const SUPERCOMPRESSION_ZSTD: u32 = 2;

/// The key of our text in a file's key/value data.
const METADATA_KEY: &str = "procgena.impostor";

/// The key/value entry naming the program that wrote a file.
const WRITER_KEY: &str = "KTXwriter";

/// The writer named in every file.
const WRITER: &str = "procgena_impostor";

/// How a saved texture's texels are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pixels {
    /// BC7 blocks of 4 × 4 texels, 16 bytes each, which the GPU samples
    /// directly. Every level's side is a multiple of 4.
    Bc7,
    /// RGBA with 8 bits per channel, exactly as baked.
    Rgba8,
    /// BC4 blocks of 4 × 4 texels of one channel, 8 bytes each, which the
    /// GPU samples directly as red. Every level's side is a multiple of 4.
    /// Always linear.
    Bc4,
    /// One channel of 8 bits, exactly as baked. Always linear.
    R8,
}

impl Pixels {
    /// Whether these are compressed blocks (BC7 or BC4), which a GPU can
    /// sample only if it supports BC formats.
    pub fn is_blocks(self) -> bool {
        matches!(self, Pixels::Bc7 | Pixels::Bc4)
    }

    /// Whether each texel has one channel (BC4 or R8) rather than four.
    pub fn is_one_channel(self) -> bool {
        matches!(self, Pixels::Bc4 | Pixels::R8)
    }

    /// Bytes of a level `side` texels square stored as these texels, or
    /// `None` for blocks if `side` isn't a multiple of 4.
    pub fn level_len(self, side: u32) -> Option<usize> {
        let texels = side as usize * side as usize;
        match self {
            Pixels::Rgba8 => Some(texels * 4),
            Pixels::R8 => Some(texels),
            Pixels::Bc7 => side.is_multiple_of(4).then(|| bc7_len(side)),
            Pixels::Bc4 => side.is_multiple_of(4).then(|| bc4_len(side)),
        }
    }

    /// Vulkan's number for these texels, sRGB or linear. The one-channel
    /// kinds are always linear.
    fn vk_format(self, srgb: bool) -> u32 {
        match (self, srgb) {
            (Pixels::Bc7, false) => 145,
            (Pixels::Bc7, true) => 146,
            (Pixels::Rgba8, false) => 37,
            (Pixels::Rgba8, true) => 43,
            (Pixels::Bc4, _) => 139,
            (Pixels::R8, _) => 9,
        }
    }

    /// The texels and whether they are sRGB for Vulkan's number `format`,
    /// if it is one [`Pixels::vk_format`] gives.
    fn from_vk_format(format: u32) -> Option<(Self, bool)> {
        Some(match format {
            145 => (Pixels::Bc7, false),
            146 => (Pixels::Bc7, true),
            37 => (Pixels::Rgba8, false),
            43 => (Pixels::Rgba8, true),
            139 => (Pixels::Bc4, false),
            9 => (Pixels::R8, false),
            _ => return None,
        })
    }
}

/// One mip level of a texture being saved, compressed with Zstd.
#[derive(Debug, Clone)]
pub struct CompressedLevel {
    compressed: Vec<u8>,
    /// Bytes of the level before compression.
    length: usize,
}

impl CompressedLevel {
    /// Compresses `data`, the level's texels as its [`Pixels`] store them.
    #[must_use]
    pub fn compress(data: &[u8]) -> Self {
        Self {
            compressed: compress_to_vec(data, CompressionLevel::Fastest),
            length: data.len(),
        }
    }
}

/// The bytes of a KTX2 file of a 2D texture `size` texels square, with
/// `levels` from the full size down, each half the side of the one before,
/// stored as `pixels`. `srgb` marks the colour as sRGB; `metadata` is text
/// that [`read`] gives back.
#[must_use]
pub fn file(
    pixels: Pixels,
    srgb: bool,
    size: u32,
    levels: &[CompressedLevel],
    metadata: &str,
) -> Vec<u8> {
    // The parts after the level index, then where each level goes: right
    // after them, smallest level first, as the format asks.
    let dfd = data_format_descriptor(pixels, srgb);
    let kvd = key_value_data(&[(WRITER_KEY, WRITER), (METADATA_KEY, metadata)]);
    let dfd_offset = HEADER_BYTES + LEVEL_INDEX_BYTES * levels.len();
    let kvd_offset = dfd_offset + dfd.len();
    let data_offset = kvd_offset + kvd.len();
    let mut offsets = vec![0; levels.len()];
    let mut end = data_offset;
    for (level, data) in levels.iter().enumerate().rev() {
        offsets[level] = end;
        end += data.compressed.len();
    }

    // The header.
    let mut file = Vec::with_capacity(end);
    file.extend_from_slice(&MAGIC);
    let words = [
        pixels.vk_format(srgb),
        1, // type size: 1 for bytes and for block-compressed formats
        size,
        size,
        0, // depth: not a 3D texture
        0, // layers: not an array
        1, // faces: not a cube map
        levels.len() as u32,
        SUPERCOMPRESSION_ZSTD,
        dfd_offset as u32,
        dfd.len() as u32,
        kvd_offset as u32,
        kvd.len() as u32,
    ];
    for word in words {
        file.extend_from_slice(&word.to_le_bytes());
    }
    file.extend_from_slice(&0u64.to_le_bytes()); // no supercompression data
    file.extend_from_slice(&0u64.to_le_bytes());

    // The level index, the descriptor, the key/value data and the levels.
    for (level, data) in levels.iter().enumerate() {
        file.extend_from_slice(&(offsets[level] as u64).to_le_bytes());
        file.extend_from_slice(&(data.compressed.len() as u64).to_le_bytes());
        file.extend_from_slice(&(data.length as u64).to_le_bytes());
    }
    file.extend_from_slice(&dfd);
    file.extend_from_slice(&kvd);
    for data in levels.iter().rev() {
        file.extend_from_slice(&data.compressed);
    }
    file
}

/// A texture read from a KTX2 file that [`file()`] wrote.
#[derive(Debug, Clone, PartialEq)]
pub struct Read<'a> {
    /// How the texels are stored.
    pub pixels: Pixels,
    /// Whether the colour is sRGB.
    pub srgb: bool,
    /// Texels along each side at full size.
    pub size: u32,
    /// Every level from the full size down, as `pixels` store them.
    pub levels: Vec<Vec<u8>>,
    /// The text [`file()`] stored.
    pub metadata: &'a str,
}

/// The texture in `file`, or `None` unless it is a whole 2D KTX2 file of
/// the kind [`file()`] writes: one of [`Pixels`]' formats, every level
/// compressed with Zstd and half the side of the one before, with text
/// stored under our key.
#[must_use]
pub fn read(file: &[u8]) -> Option<Read<'_>> {
    // The header.
    if file.get(..MAGIC.len())? != MAGIC {
        return None;
    }
    let word = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?))
    };
    let long = |at: usize| -> Option<usize> {
        usize::try_from(u64::from_le_bytes(file.get(at..at + 8)?.try_into().ok()?)).ok()
    };
    let (pixels, srgb) = Pixels::from_vk_format(word(12)?)?;
    let size = word(20)?;
    let level_count = word(40)? as usize;
    let whole_texture = word(16)? == 1
        && size > 0
        && word(24)? == size
        && word(28)? == 0
        && word(32)? == 0
        && word(36)? == 1
        && (1..=32).contains(&level_count)
        && word(44)? == SUPERCOMPRESSION_ZSTD;
    if !whole_texture {
        return None;
    }
    let metadata = metadata(file)?;

    // Each level from the index, decompressed to the length its side needs.
    let mut levels = Vec::with_capacity(level_count);
    for level in 0..level_count {
        let entry = HEADER_BYTES + LEVEL_INDEX_BYTES * level;
        let (offset, length, unpacked) = (long(entry)?, long(entry + 8)?, long(entry + 16)?);
        let side = size.checked_shr(level as u32).filter(|&side| side > 0)?;
        let expected = pixels.level_len(side)?;
        if unpacked != expected {
            return None;
        }
        let compressed = file.get(offset..offset.checked_add(length)?)?;
        let mut data = Vec::with_capacity(expected);
        FrameDecoder::new()
            .decode_all_to_vec(compressed, &mut data)
            .ok()?;
        if data.len() != expected {
            return None;
        }
        levels.push(data);
    }
    Some(Read {
        pixels,
        srgb,
        size,
        levels,
        metadata,
    })
}

/// The text [`file()`] stored in `file`'s key/value data, or `None` if the
/// file is too short, isn't KTX2, or holds no such text.
#[must_use]
pub fn metadata(file: &[u8]) -> Option<&str> {
    if file.get(..MAGIC.len())? != MAGIC {
        return None;
    }
    let word = |at: usize| -> Option<usize> {
        let bytes = file.get(at..at + 4)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?) as usize)
    };
    let start = word(56)?;
    let kvd = file.get(start..start.checked_add(word(60)?)?)?;

    // Each entry: its length, the key ending in a zero byte, the value,
    // then padding to a multiple of 4 bytes.
    let mut at = 0;
    while at + 4 <= kvd.len() {
        let length = u32::from_le_bytes(kvd[at..at + 4].try_into().ok()?) as usize;
        let entry = kvd.get(at + 4..(at + 4).checked_add(length)?)?;
        let nul = entry.iter().position(|&b| b == 0)?;
        if &entry[..nul] == METADATA_KEY.as_bytes() {
            let value = &entry[nul + 1..];
            let value = value.strip_suffix(&[0]).unwrap_or(value);
            return std::str::from_utf8(value).ok();
        }
        at = (at + 4 + length).next_multiple_of(4);
    }
    None
}

/// Key/value data holding `entries`, whose keys must be sorted. Each value
/// is stored as text ending in a zero byte.
fn key_value_data(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut kvd = Vec::new();
    for (key, value) in entries {
        let length = key.len() + 1 + value.len() + 1;
        kvd.extend_from_slice(&(length as u32).to_le_bytes());
        kvd.extend_from_slice(key.as_bytes());
        kvd.push(0);
        kvd.extend_from_slice(value.as_bytes());
        kvd.push(0);
        kvd.resize(kvd.len().next_multiple_of(4), 0);
    }
    kvd
}

/// The data format descriptor of `pixels`: one basic block, preceded by the
/// descriptor's total length.
fn data_format_descriptor(pixels: Pixels, srgb: bool) -> Vec<u8> {
    const MODEL_RGBSDA: u8 = 1;
    const MODEL_BC4: u8 = 131;
    const MODEL_BC7: u8 = 134;
    const PRIMARIES_BT709: u8 = 1;
    const TRANSFER_LINEAR: u8 = 1;
    const TRANSFER_SRGB: u8 = 2;
    /// The qualifier marking a sample as linear in an sRGB texture.
    const LINEAR: u8 = 0x10;

    /// A sample: its first bit, its bit count less one, its channel, and the
    /// largest value it holds.
    type Sample = (u16, u8, u8, u32);

    // The colour model, the block size less one along each axis, the bytes
    // of a block, and each sample.
    let (model, block, bytes, samples): (u8, u8, u8, Vec<Sample>) = match pixels {
        // One 128-bit sample, the BC7 colour channel.
        Pixels::Bc7 => (
            MODEL_BC7,
            3,
            BC7_BLOCK_BYTES as u8,
            vec![(0, 127, 0, u32::MAX)],
        ),
        // One 64-bit sample, the BC4 red channel.
        Pixels::Bc4 => (
            MODEL_BC4,
            3,
            BC4_BLOCK_BYTES as u8,
            vec![(0, 63, 0, u32::MAX)],
        ),
        // Red alone, 8 bits.
        Pixels::R8 => (MODEL_RGBSDA, 0, 1, vec![(0, 7, 0, 255)]),
        // Red, green, blue and alpha, 8 bits each; alpha stays linear.
        Pixels::Rgba8 => {
            let alpha = if srgb { 15 | LINEAR } else { 15 };
            let samples = vec![
                (0, 7, 0, 255),
                (8, 7, 1, 255),
                (16, 7, 2, 255),
                (24, 7, alpha, 255),
            ];
            (MODEL_RGBSDA, 0, 4, samples)
        }
    };
    let block_length = (24 + 16 * samples.len()) as u16;

    let mut dfd = Vec::with_capacity(4 + usize::from(block_length));
    dfd.extend_from_slice(&(4 + u32::from(block_length)).to_le_bytes());
    // Vendor Khronos and descriptor type basic (both 0), version 2.
    dfd.extend_from_slice(&0u32.to_le_bytes());
    dfd.extend_from_slice(&2u16.to_le_bytes());
    dfd.extend_from_slice(&block_length.to_le_bytes());
    let transfer = if srgb { TRANSFER_SRGB } else { TRANSFER_LINEAR };
    dfd.extend_from_slice(&[model, PRIMARIES_BT709, transfer, 0]);
    dfd.extend_from_slice(&[block, block, 0, 0]);
    dfd.extend_from_slice(&[bytes, 0, 0, 0, 0, 0, 0, 0]);
    for (offset, bits, channel, upper) in samples {
        dfd.extend_from_slice(&offset.to_le_bytes());
        dfd.extend_from_slice(&[bits, channel]);
        dfd.extend_from_slice(&[0; 4]);
        dfd.extend_from_slice(&0u32.to_le_bytes());
        dfd.extend_from_slice(&upper.to_le_bytes());
    }
    dfd
}
