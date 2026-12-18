//! Textures as KTX2 files: every mip level, as BC7 blocks or plain RGBA
//! with 8 bits per channel, or as BC4 blocks or plain single bytes for
//! one-channel textures, each level compressed with Zstd, and text of our
//! own in the file's key/value data.

use std::ops::Range;

use intel_tex_2::{RSurface, RgbaSurface, bc4, bc7};
use ruzstd::encoding::{CompressionLevel, compress_to_vec};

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

/// The key of this crate's text in a file's key/value data.
const METADATA_KEY: &str = "procgena.impostor";

/// The key/value entry naming the program that wrote a file.
const WRITER_KEY: &str = "KTXwriter";

/// Bytes in a BC7 block, which holds 4 × 4 texels.
const BLOCK_BYTES: usize = 16;

/// Bytes in a BC4 block, which holds 4 × 4 texels of one channel.
const BC4_BLOCK_BYTES: usize = 8;

/// How a texture's texels are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pixels {
    /// BC7 blocks of 4 × 4 texels, 16 bytes each, which the GPU samples
    /// directly. Every level's side must be a multiple of 4.
    Bc7,
    /// RGBA with 8 bits per channel, exactly as given.
    Rgba8,
    /// BC4 blocks of 4 × 4 texels of one channel, 8 bytes each, which the
    /// GPU samples directly as red. Every level's side must be a multiple
    /// of 4. Always linear.
    Bc4,
    /// One channel of 8 bits, exactly as given. Always linear.
    R8,
}

impl Pixels {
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
}

/// Whether `levels` levels of a texture `size` texels square, each half the
/// side of the one before, are all whole 4 × 4 blocks, as BC7 and BC4
/// need.
pub(crate) fn whole_blocks(size: u32, levels: usize) -> bool {
    (0..levels as u32).all(|level| {
        let side = size.checked_shr(level).unwrap_or(0);
        side > 0 && side.is_multiple_of(4)
    })
}

/// The BC7 blocks of the block rows `block_rows` of `pixels`, an RGBA
/// image with 8 bits per channel, `side` texels square, rows from the top.
/// The blocks come row by row, as a level of a BC7 texture holds them, so
/// the blocks of consecutive ranges join into the whole level. Without
/// `alpha`, the image's alpha is ignored, so the blocks spend their bits on
/// colour, and decode with an alpha of 254 or 255.
///
/// # Panics
///
/// If `side` isn't a multiple of 4, `pixels` doesn't hold `side × side`
/// texels, or `block_rows` goes past the last row of blocks.
pub(crate) fn bc7_blocks(pixels: &[u8], side: u32, block_rows: Range<u32>, alpha: bool) -> Vec<u8> {
    assert!(side.is_multiple_of(4) && pixels.len() == (side * side * 4) as usize);
    assert!(block_rows.start <= block_rows.end && block_rows.end * 4 <= side);
    let row_bytes = side as usize * 4;
    let rows = block_rows.start as usize * 4..block_rows.end as usize * 4;
    let surface = RgbaSurface {
        data: &pixels[rows.start * row_bytes..rows.end * row_bytes],
        width: side,
        height: (block_rows.end - block_rows.start) * 4,
        stride: side * 4,
    };
    let settings = if alpha {
        bc7::alpha_basic_settings()
    } else {
        bc7::opaque_basic_settings()
    };
    bc7::compress_blocks(&settings, &surface)
}

/// The BC4 blocks of `pixels`, a one-channel image with 8 bits per texel,
/// `side` texels square, rows from the top, row by row as a level of a BC4
/// texture holds them.
///
/// # Panics
///
/// If `side` isn't a multiple of 4 or `pixels` doesn't hold `side × side`
/// texels.
pub(crate) fn bc4_blocks(pixels: &[u8], side: u32) -> Vec<u8> {
    assert!(side.is_multiple_of(4) && pixels.len() == (side * side) as usize);
    let surface = RSurface {
        data: pixels,
        width: side,
        height: side,
        stride: side,
    };
    bc4::compress_blocks(&surface)
}

/// One mip level, compressed with Zstd and ready for [`file`].
#[derive(Debug, Clone)]
pub(crate) struct Level {
    compressed: Vec<u8>,
    /// Bytes of the level before compression.
    length: usize,
}

impl Level {
    /// Compresses `data`, the level's texels as its [`Pixels`] store them.
    pub(crate) fn compress(data: &[u8]) -> Self {
        Self {
            compressed: compress_to_vec(data, CompressionLevel::Fastest),
            length: data.len(),
        }
    }
}

/// The bytes of a KTX2 file of a 2D texture `size` texels square, with
/// `levels` from the full size down, each half the side of the one before,
/// stored as `pixels`. `srgb` marks the colour as sRGB; `metadata` is text
/// that [`metadata`] reads back from the file.
pub(crate) fn file(
    pixels: Pixels,
    srgb: bool,
    size: u32,
    levels: &[Level],
    metadata: &str,
) -> Vec<u8> {
    // The parts after the level index, then where each level goes: right
    // after them, smallest level first, as the format asks.
    let dfd = data_format_descriptor(pixels, srgb);
    let kvd = key_value_data(&[(WRITER_KEY, "procgena_impostor"), (METADATA_KEY, metadata)]);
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

/// The text [`file`] stored in `file`'s key/value data, or `None` if the
/// file is too short, isn't KTX2, or holds no such text.
pub(crate) fn metadata(file: &[u8]) -> Option<&str> {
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
        Pixels::Bc7 => (MODEL_BC7, 3, BLOCK_BYTES as u8, vec![(0, 127, 0, u32::MAX)]),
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

/// Bytes of the BC7 blocks of a level `side` texels square.
pub(crate) fn bc7_len(side: u32) -> usize {
    (side as usize / 4).pow(2) * BLOCK_BYTES
}

#[cfg(test)]
mod tests {
    use bevy::asset::RenderAssetUsages;
    use bevy::image::{CompressedImageFormats, Image, ImageSampler, ImageType};
    use bevy::render::render_resource::TextureFormat;

    use super::*;

    /// Levels of a `size` image, each with its own pattern.
    fn levels(size: u32, count: u32) -> Vec<Vec<u8>> {
        (0..count)
            .map(|level| {
                let side = size >> level;
                (0..side * side * 4)
                    .map(|i| (i * 7 + level * 31) as u8)
                    .collect()
            })
            .collect()
    }

    /// A file of `levels` stored as `pixels`.
    fn encode(levels: &[Vec<u8>], size: u32, pixels: Pixels, srgb: bool, text: &str) -> Vec<u8> {
        let stored: Vec<Level> = levels
            .iter()
            .enumerate()
            .map(|(level, data)| match pixels {
                Pixels::Rgba8 | Pixels::R8 => Level::compress(data),
                Pixels::Bc7 => {
                    let side = size >> level;
                    Level::compress(&bc7_blocks(data, side, 0..side / 4, true))
                }
                Pixels::Bc4 => Level::compress(&bc4_blocks(data, size >> level)),
            })
            .collect();
        file(pixels, srgb, size, &stored, text)
    }

    fn load(file: &[u8], formats: CompressedImageFormats, srgb: bool) -> Option<Image> {
        Image::from_buffer(
            file,
            ImageType::Extension("ktx2"),
            formats,
            srgb,
            ImageSampler::Default,
            RenderAssetUsages::default(),
        )
        .ok()
    }

    #[test]
    fn bevy_reads_every_bc7_level_back() {
        let file = encode(&levels(32, 3), 32, Pixels::Bc7, true, "a");
        let image = load(&file, CompressedImageFormats::BC, true).unwrap();
        assert_eq!(
            image.texture_descriptor.format,
            TextureFormat::Bc7RgbaUnormSrgb
        );
        assert_eq!(image.texture_descriptor.mip_level_count, 3);
        assert_eq!(image.width(), 32);
        // 64, 16 and 4 blocks of 16 bytes, largest level first.
        assert_eq!(image.data.as_ref().unwrap().len(), (64 + 16 + 4) * 16);

        let linear = encode(&levels(16, 1), 16, Pixels::Bc7, false, "a");
        let linear = load(&linear, CompressedImageFormats::BC, false).unwrap();
        assert_eq!(
            linear.texture_descriptor.format,
            TextureFormat::Bc7RgbaUnorm
        );

        // Refused where the GPU has no BC7.
        assert!(load(&file, CompressedImageFormats::NONE, true).is_none());
    }

    #[test]
    fn rgba_levels_come_back_exactly() {
        let levels = levels(16, 3);
        for (srgb, format) in [
            (true, TextureFormat::Rgba8UnormSrgb),
            (false, TextureFormat::Rgba8Unorm),
        ] {
            let file = encode(&levels, 16, Pixels::Rgba8, srgb, "a");
            let image = load(&file, CompressedImageFormats::NONE, srgb).unwrap();
            assert_eq!(image.texture_descriptor.format, format);
            assert_eq!(image.texture_descriptor.mip_level_count, 3);
            assert_eq!(image.data.as_ref().unwrap(), &levels.concat());
        }
    }

    /// One-channel levels of a `size` image, each a gentle ramp, one step
    /// per texel across and down, with its own offset, as depth across a
    /// surface is.
    fn depth_levels(size: u32, count: u32) -> Vec<Vec<u8>> {
        (0..count)
            .map(|level| {
                let side = size >> level;
                (0..side * side)
                    .map(|i| (i % side + i / side + 40 + level * 9) as u8)
                    .collect()
            })
            .collect()
    }

    #[test]
    fn one_channel_levels_come_back_exactly_or_as_bc4() {
        let levels = depth_levels(16, 3);

        // Exact single bytes.
        let file = encode(&levels, 16, Pixels::R8, false, "a");
        let image = load(&file, CompressedImageFormats::NONE, false).unwrap();
        assert_eq!(image.texture_descriptor.format, TextureFormat::R8Unorm);
        assert_eq!(image.texture_descriptor.mip_level_count, 3);
        assert_eq!(image.data.as_ref().unwrap(), &levels.concat());

        // BC4 blocks, which decode close to the ramp.
        let file = encode(&levels, 16, Pixels::Bc4, false, "a");
        let image = load(&file, CompressedImageFormats::BC, false).unwrap();
        assert_eq!(image.texture_descriptor.format, TextureFormat::Bc4RUnorm);
        assert_eq!(image.texture_descriptor.mip_level_count, 3);
        // 16, 4 and 1 blocks of 8 bytes, largest level first.
        let data = image.data.as_ref().unwrap();
        assert_eq!(data.len(), (16 + 4 + 1) * BC4_BLOCK_BYTES);
        let mut decoded = vec![0u8; 16 * 16];
        for (i, block) in data[..16 * BC4_BLOCK_BYTES]
            .chunks(BC4_BLOCK_BYTES)
            .enumerate()
        {
            let (bx, by) = (i % 4, i / 4);
            bcdec_rs::bc4(block, &mut decoded[by * 4 * 16 + bx * 4..], 16, false);
        }
        let worst = decoded
            .iter()
            .zip(&levels[0])
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap();
        assert!(worst <= 1, "BC4 strays {worst} steps from a gentle ramp");

        // Refused where the GPU has no BC4.
        assert!(load(&file, CompressedImageFormats::NONE, false).is_none());
    }

    #[test]
    fn block_rows_join_into_the_whole_level() {
        let level = &levels(32, 1)[0];
        for alpha in [true, false] {
            let whole = bc7_blocks(level, 32, 0..8, alpha);
            let parts = [
                bc7_blocks(level, 32, 0..3, alpha),
                bc7_blocks(level, 32, 3..8, alpha),
            ]
            .concat();
            assert_eq!(parts, whole);
            assert_eq!(whole.len(), bc7_len(32));
        }
    }

    #[test]
    fn metadata_comes_back_and_is_absent_from_other_files() {
        let text = "format 3\nbake 0123\n";
        let file = encode(&levels(8, 1), 8, Pixels::Rgba8, false, text);
        assert_eq!(metadata(&file), Some(text));
        assert_eq!(metadata(&file[..60]), None, "cut off before the data");
        assert_eq!(metadata(b"not a texture at all"), None);
    }

    #[test]
    fn whole_blocks_need_every_level_a_multiple_of_4() {
        assert!(whole_blocks(16, 3));
        assert!(!whole_blocks(16, 4), "the fourth level is 2 texels");
        assert!(!whole_blocks(18, 1));
        assert!(!whole_blocks(4, 40));
    }

    /// A small random number generator for the leafy pattern.
    struct Random(u64);

    impl Random {
        /// A number from 0 to 1.
        fn next(&mut self) -> f32 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 40) as f32 / (1u64 << 24) as f32
        }
    }

    /// A normal atlas level `side` texels square of small leaves with gaps
    /// between them: each leaf faces its own way, and its normal changes
    /// strongly from texel to texel. RGBA, normals packed as `n * 0.5 +
    /// 0.5`, depth in alpha. Also returns where it is covered.
    fn leafy(side: u32) -> (Vec<u8>, Vec<bool>) {
        let mut random = Random(7);
        let mut pixels = [128u8, 128, 255, 0].repeat((side * side) as usize);
        let mut covered = vec![false; (side * side) as usize];
        for _ in 0..side * side / 40 {
            let (cx, cy) = (random.next() * side as f32, random.next() * side as f32);
            let radius = 1.5 + random.next() * 3.0;
            let facing = [random.next() * 2.0 - 1.0, random.next() * 2.0 - 1.0];
            let depth = 0.2 + random.next() * 0.6;
            let (x0, x1) = (
                (cx - radius).max(0.0) as u32,
                (cx + radius).min(side as f32 - 1.0) as u32,
            );
            let (y0, y1) = (
                (cy - radius).max(0.0) as u32,
                (cy + radius).min(side as f32 - 1.0) as u32,
            );
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                    if dx * dx + dy * dy > radius * radius {
                        continue;
                    }
                    // The leaf's way plus a strong ripple of its own.
                    let nx = facing[0] + (random.next() - 0.5) * 1.2;
                    let ny = facing[1] + (random.next() - 0.5) * 1.2;
                    let nz = 0.3 + random.next();
                    let length = (nx * nx + ny * ny + nz * nz).sqrt();
                    let pack = |v: f32| ((v / length * 0.5 + 0.5) * 255.0).round() as u8;
                    let tilt = (dx * facing[0] + dy * facing[1]) * 0.01;
                    let d = ((depth + tilt).clamp(0.0, 1.0) * 255.0).round() as u8;
                    let at = (y * side + x) as usize;
                    pixels[at * 4..at * 4 + 4].copy_from_slice(&[pack(nx), pack(ny), pack(nz), d]);
                    covered[at] = true;
                }
            }
        }
        (pixels, covered)
    }

    /// The level below `level` (`side` texels square): each texel the mean
    /// of the covered texels of its 2 × 2 footprint, or uncovered.
    fn halve(level: &(Vec<u8>, Vec<bool>), side: u32) -> (Vec<u8>, Vec<bool>) {
        let half = side / 2;
        let mut pixels = [128u8, 128, 255, 0].repeat((half * half) as usize);
        let mut covered = vec![false; (half * half) as usize];
        for y in 0..half {
            for x in 0..half {
                let mut sum = [0u32; 4];
                let mut count = 0;
                for (fx, fy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let at = ((2 * y + fy) * side + 2 * x + fx) as usize;
                    if level.1[at] {
                        count += 1;
                        for (total, &value) in sum.iter_mut().zip(&level.0[at * 4..at * 4 + 4]) {
                            *total += u32::from(value);
                        }
                    }
                }
                if count == 0 {
                    continue;
                }
                let at = (y * half + x) as usize;
                for (pixel, total) in pixels[at * 4..at * 4 + 4].iter_mut().zip(sum) {
                    *pixel = ((total + count / 2) / count) as u8;
                }
                covered[at] = true;
            }
        }
        (pixels, covered)
    }

    /// The median, 95th percentile and largest of `values`.
    fn spread(mut values: Vec<f32>) -> [f32; 3] {
        values.sort_by(f32::total_cmp);
        let at = |share: f32| values[((values.len() - 1) as f32 * share).round() as usize];
        [at(0.5), at(0.95), at(1.0)]
    }

    /// Measures what BC7 loses on a rough, leafy normal atlas, the hard
    /// case for it, and prints the normal's angle and the depth's error
    /// over covered texels at each level.
    #[test]
    #[ignore = "a measurement; takes a few seconds"]
    fn bc7_error_on_leaves() {
        let mut level = leafy(1024);
        let normal = |p: &[u8]| {
            let v = [p[0], p[1], p[2]].map(|c| f32::from(c) / 127.5 - 1.0);
            let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
            v.map(|c| c / length)
        };
        // Depth 0 to 1 spans the bounding sphere's diameter.
        let radius_per_step = 2.0 / 255.0;
        println!("level  covered  angle median/p95/max (°)  depth median/p95/max (× radius)");
        for index in 0..5 {
            let side = 1024 >> index;
            let blocks = bc7_blocks(&level.0, side, 0..side / 4, true);
            let mut decoded = vec![0u8; level.0.len()];
            for (i, block) in blocks.chunks(BLOCK_BYTES).enumerate() {
                let (bx, by) = (i as u32 % (side / 4), i as u32 / (side / 4));
                let start = ((by * 4 * side + bx * 4) * 4) as usize;
                bcdec_rs::bc7(block, &mut decoded[start..], side as usize * 4);
            }
            let mut angles = Vec::new();
            let mut depths = Vec::new();
            for (at, &covered) in level.1.iter().enumerate() {
                if !covered {
                    continue;
                }
                let (a, b) = (&level.0[at * 4..at * 4 + 4], &decoded[at * 4..at * 4 + 4]);
                let (na, nb) = (normal(a), normal(b));
                let cos = na[0] * nb[0] + na[1] * nb[1] + na[2] * nb[2];
                angles.push(cos.clamp(-1.0, 1.0).acos().to_degrees());
                depths.push(f32::from(a[3].abs_diff(b[3])) * radius_per_step);
            }
            let count = angles.len();
            let [am, ap, ax] = spread(angles);
            let [dm, dp, dx] = spread(depths);
            println!(
                "{index:>5}  {count:>7}  {am:.2} / {ap:.2} / {ax:.2}  {dm:.4} / {dp:.4} / {dx:.4}"
            );
            level = halve(&level, side);
        }
    }
}
