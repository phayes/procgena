//! Read the original top mip of a published BC7 texture.
use image::RgbaImage;
use std::io::Read;

pub fn decode(bytes: &[u8], key: &str) -> Result<RgbaImage, String> {
    let reader = ktx2::Reader::new(bytes).map_err(|e| format!("{e:?}"))?;
    let header = reader.header();
    if !matches!(
        header.format,
        Some(ktx2::Format::BC7_UNORM_BLOCK | ktx2::Format::BC7_SRGB_BLOCK)
    ) {
        return Err(format!("Expected BC7 texture {key}"));
    }
    let (w, h) = (header.pixel_width, header.pixel_height);
    let level = reader.levels().next().ok_or("Missing texture level")?;
    let mut unpacked = Vec::new();
    let data = if header.supercompression_scheme.is_some() {
        let mut decoder =
            ruzstd::decoding::StreamingDecoder::new(level.data).map_err(|e| e.to_string())?;
        decoder
            .read_to_end(&mut unpacked)
            .map_err(|e| e.to_string())?;
        unpacked.as_slice()
    } else {
        level.data
    };
    if w % 4 != 0 || h % 4 != 0 || w as usize * h as usize != data.len() {
        return Err(format!("Invalid BC7 image {key}"));
    }
    let mut pixels = RgbaImage::new(w, h);
    let mut tile = [0u8; 64];
    for (i, block) in data.as_chunks::<16>().0.iter().enumerate() {
        bcdec_rs::bc7(block, &mut tile, 16);
        let start = i / (w as usize / 4) * 4 * w as usize + i % (w as usize / 4) * 4;
        for row in 0..4 {
            let at = (start + row * w as usize) * 4;
            pixels.as_mut()[at..at + 16].copy_from_slice(&tile[row * 16..row * 16 + 16]);
        }
    }
    Ok(pixels)
}
