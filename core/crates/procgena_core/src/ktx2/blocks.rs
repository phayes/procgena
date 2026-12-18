//! BC7 and BC4 blocks: compressing levels into them and decoding them.

use std::ops::Range;

use intel_tex_2::{RSurface, RgbaSurface, bc4, bc7};

/// Bytes in a BC7 block, which holds 4 × 4 texels.
pub const BC7_BLOCK_BYTES: usize = 16;

/// Bytes in a BC4 block, which holds 4 × 4 texels of one channel.
pub const BC4_BLOCK_BYTES: usize = 8;

/// Whether `levels` levels of a texture `size` texels square, each half the
/// side of the one before, are all whole 4 × 4 blocks, as BC7 and BC4
/// need.
pub fn whole_blocks(size: u32, levels: usize) -> bool {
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
#[must_use]
pub fn bc7_blocks(pixels: &[u8], side: u32, block_rows: Range<u32>, alpha: bool) -> Vec<u8> {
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
#[must_use]
pub fn bc4_blocks(pixels: &[u8], side: u32) -> Vec<u8> {
    assert!(side.is_multiple_of(4) && pixels.len() == (side * side) as usize);
    let surface = RSurface {
        data: pixels,
        width: side,
        height: side,
        stride: side,
    };
    bc4::compress_blocks(&surface)
}

/// The RGBA pixels, 8 bits per channel and rows from the top, of `blocks`,
/// one level of a BC7 texture `side` texels square. `None` if `side` isn't
/// a multiple of 4 or `blocks` isn't that level's size.
pub fn decode_bc7(blocks: &[u8], side: u32) -> Option<Vec<u8>> {
    decode(blocks, side, BC7_BLOCK_BYTES, 4, |block, out, pitch| {
        bcdec_rs::bc7(block, out, pitch);
    })
}

/// The pixels, one byte each and rows from the top, of `blocks`, one level
/// of a BC4 texture `side` texels square. `None` if `side` isn't a multiple
/// of 4 or `blocks` isn't that level's size.
pub fn decode_bc4(blocks: &[u8], side: u32) -> Option<Vec<u8>> {
    decode(blocks, side, BC4_BLOCK_BYTES, 1, |block, out, pitch| {
        bcdec_rs::bc4(block, out, pitch, false);
    })
}

/// Decodes `blocks`, a level `side` texels square of blocks of `block_bytes`
/// each, into pixels of `channels` bytes, decoding each block with
/// `block`, which is given the block, where its top-left pixel goes, and
/// the bytes per row.
fn decode(
    blocks: &[u8],
    side: u32,
    block_bytes: usize,
    channels: usize,
    block: impl Fn(&[u8], &mut [u8], usize),
) -> Option<Vec<u8>> {
    let across = side as usize / 4;
    if !side.is_multiple_of(4) || blocks.len() != across * across * block_bytes {
        return None;
    }
    let pitch = side as usize * channels;
    let mut pixels = vec![0; side as usize * pitch];
    for (i, bytes) in blocks.chunks_exact(block_bytes).enumerate() {
        let (bx, by) = (i % across, i / across);
        block(
            bytes,
            &mut pixels[by * 4 * pitch + bx * 4 * channels..],
            pitch,
        );
    }
    Some(pixels)
}

/// Bytes of the BC7 blocks of a level `side` texels square.
#[must_use]
pub fn bc7_len(side: u32) -> usize {
    (side as usize / 4).pow(2) * BC7_BLOCK_BYTES
}

/// Bytes of the BC4 blocks of a level `side` texels square.
#[must_use]
pub fn bc4_len(side: u32) -> usize {
    (side as usize / 4).pow(2) * BC4_BLOCK_BYTES
}
