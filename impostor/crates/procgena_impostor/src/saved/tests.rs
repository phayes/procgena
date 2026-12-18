//! Saving impostors to files and reading them back, all in memory.

use std::collections::HashMap;

use glam::Vec3;

use super::blocks::{BC4_BLOCK_BYTES, BC7_BLOCK_BYTES, bc7_blocks, bc7_len};
use super::ktx2::{self, CompressedLevel};
use super::*;

/// A bake number for tests.
const BAKE: u64 = 0x0123_4567_89ab_cdef;

/// An impostor of two views a side, `size` pixels square, with `levels`
/// mip levels, its depth split out of the normals' alpha. Every level holds
/// its own pattern.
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

/// `impostor`'s files, by texture.
fn saved_files(impostor: &StoredImpostor, blocks: bool, bake: u64) -> HashMap<Texture, Vec<u8>> {
    impostor
        .clone()
        .files(blocks, bake)
        .unwrap()
        .into_iter()
        .collect()
}

/// Reads the impostor in `files`.
fn read_set(
    files: &HashMap<Texture, Vec<u8>>,
    material: bool,
    blocks: bool,
) -> Option<ReadImpostor> {
    read_impostor(material, blocks, |texture| files.get(&texture).cloned())
}

/// Asserts that `read` holds `stored`'s layout and bounds, with its colour,
/// normals and depth stored as `pixels` (colour and normals, then depth)
/// and as many levels as `stored`.
fn assert_read(read: &ReadImpostor, stored: &StoredImpostor, pixels: [Pixels; 2]) {
    assert_eq!(read.metadata.frames, stored.frames);
    assert_eq!(read.metadata.size, stored.size);
    assert_eq!(read.metadata.center, stored.center);
    assert_eq!(read.metadata.radius, stored.radius);
    for (texture, pixels) in [
        (&read.albedo, pixels[0]),
        (&read.normal, pixels[0]),
        (&read.depth, pixels[1]),
    ] {
        assert_eq!(texture.pixels, pixels);
        assert_eq!(texture.levels.len(), stored.levels.albedo.len());
        assert_eq!(texture.size, stored.size);
    }
    assert!(read.albedo.srgb && !read.normal.srgb && !read.depth.srgb);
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

#[test]
fn exact_impostors_round_trip_exactly() {
    let impostor = stored(16, 7, 3);
    let files = saved_files(&impostor, false, BAKE);
    let textures: Vec<Texture> = impostor
        .clone()
        .files(false, BAKE)
        .unwrap()
        .into_iter()
        .map(|(texture, _)| texture)
        .collect();
    assert_eq!(
        textures,
        [Texture::Albedo, Texture::Normal, Texture::Depth],
        "one file per texture, no material"
    );

    // Every level of both atlases and the depth comes back unchanged,
    // whether blocks would be used or not.
    for blocks in [false, true] {
        let read = read_set(&files, false, blocks).expect("the files are read");
        assert_read(&read, &impostor, [Pixels::Rgba8, Pixels::R8]);
        assert_eq!(read.metadata.bake, BAKE);
        assert_eq!(read.albedo.levels, impostor.levels.albedo);
        assert_eq!(read.normal.levels, impostor.levels.normal);
        assert_eq!(read.depth.levels, impostor.levels.depth);
        assert!(read.material.is_none());
    }
}

#[test]
fn materials_round_trip_at_half_size_in_a_file_of_their_own() {
    // Levels of 16, 8 and 4 pixels; the material's of 8 and 4.
    let impostor = stored_with_material(16, 9, 3);
    let mut files = saved_files(&impostor, false, BAKE);
    assert_eq!(files.len(), 4);
    let read = read_set(&files, true, false).expect("the files are read");
    assert_read(&read, &impostor, [Pixels::Rgba8, Pixels::R8]);
    let material = read.material.expect("the material is read");
    assert_eq!(material.pixels, Pixels::Rgba8);
    assert!(!material.srgb, "linear");
    assert_eq!(material.size, 8);
    assert_eq!(material.levels, impostor.levels.material);

    // Not asked for, the material is ignored; asked for, it is needed.
    assert!(read_set(&files, false, false).unwrap().material.is_none());
    let without = {
        let mut files = files.clone();
        files.remove(&Texture::Material);
        files
    };
    assert!(
        read_set(&without, true, false).is_none(),
        "the material is missing"
    );

    // A material from another bake of the same impostor.
    let other = saved_files(&impostor, false, BAKE + 1);
    files.insert(Texture::Material, other[&Texture::Material].clone());
    assert!(read_set(&files, true, false).is_none(), "from two bakes");
}

#[test]
fn materials_are_bc7_at_their_own_size() {
    // Levels of 64, 32 and 16 pixels, whole blocks; the material's of 32
    // and 16.
    let impostor = stored_with_material(64, 4, 3);
    let files = saved_files(&impostor, true, BAKE);
    let read = read_set(&files, true, true).expect("the files are read");
    assert_read(&read, &impostor, [Pixels::Bc7, Pixels::Bc4]);
    let material = read.material.unwrap();
    assert_eq!(material.pixels, Pixels::Bc7);
    assert_eq!(material.size, 32);
    // 8 × 8 and 4 × 4 blocks of 16 bytes.
    assert_eq!(material.levels.concat().len(), (64 + 16) * 16);

    // Levels of 16, 8 and 4 pixels, then 2: not whole blocks, so every
    // texture is written exactly, the material's 8, 4 and 2 included.
    let impostor = stored_with_material(16, 4, 4);
    let files = saved_files(&impostor, true, BAKE);
    let read = read_set(&files, true, true).expect("the files are read");
    assert_read(&read, &impostor, [Pixels::Rgba8, Pixels::R8]);
    assert_eq!(read.material.unwrap().levels, impostor.levels.material);
}

#[test]
fn levels_that_do_not_fit_are_not_saved() {
    let mut uneven = stored(16, 1, 3);
    uneven.levels.normal.pop();
    let mut uneven_depth = stored(16, 1, 3);
    uneven_depth.levels.depth.pop();
    let mut wrong_size = stored(16, 1, 2);
    wrong_size.levels.albedo[1].pop();
    let mut depth_as_rgba = stored(16, 1, 2);
    depth_as_rgba.levels.depth = depth_as_rgba.levels.normal.clone();
    let mut unsplit = stored(16, 1, 2);
    unsplit.levels.depth.clear();
    let none = stored(16, 1, 0);
    let mut too_many = stored_with_material(16, 1, 3);
    too_many.levels.material.push(vec![0; 4 * 4]);
    let mut full_size = stored_with_material(16, 1, 3);
    full_size.levels.material[0] = vec![0; 16 * 16 * 4];
    for impostor in [
        uneven,
        uneven_depth,
        wrong_size,
        depth_as_rgba,
        unsplit,
        none,
        too_many,
        full_size,
    ] {
        assert_eq!(impostor.files(false, BAKE).err(), Some(LevelsDontFit));
    }
}

#[test]
fn blocks_are_saved_where_asked_and_read_only_where_usable() {
    // Views of 32 pixels: levels of 64, 32 and 16 pixels.
    let impostor = stored(64, 3, 3);
    let files = saved_files(&impostor, true, BAKE);
    let read = read_set(&files, false, true).expect("the files are read");
    assert_read(&read, &impostor, [Pixels::Bc7, Pixels::Bc4]);
    // 16 × 16, 8 × 8 and 4 × 4 blocks of 16 bytes, and of 8 for depth.
    assert_eq!(
        read.albedo.levels.concat().len(),
        (256 + 64 + 16) * BC7_BLOCK_BYTES
    );
    assert_eq!(
        read.depth.levels.concat().len(),
        (256 + 64 + 16) * BC4_BLOCK_BYTES
    );
    // Each level decodes to the level's size.
    for (level, blocks) in read.depth.levels.iter().enumerate() {
        let side = 64 >> level;
        assert_eq!(
            decode_bc4(blocks, side).unwrap().len(),
            (side * side) as usize
        );
    }
    assert_eq!(
        decode_bc7(&read.albedo.levels[2], 16).unwrap().len(),
        16 * 16 * 4
    );
    assert_eq!(decode_bc7(&read.albedo.levels[2], 32), None, "wrong side");

    // Not used where blocks can't be sampled.
    assert!(read_set(&files, false, false).is_none());
}

#[test]
fn levels_that_are_not_whole_blocks_are_saved_exactly() {
    // Levels of 8, 4 and 2 pixels; and a full size of 6.
    for (size, levels) in [(8, 3), (6, 1)] {
        let impostor = stored(size, 3, levels);
        let files = saved_files(&impostor, true, BAKE);
        let read = read_set(&files, false, true).expect("the files are read");
        assert_read(&read, &impostor, [Pixels::Rgba8, Pixels::R8]);
        assert_eq!(read.albedo.levels, impostor.levels.albedo);
    }
}

#[test]
fn missing_cut_off_or_mixed_files_are_not_read() {
    let impostor = stored(16, 1, 2);
    for blocks in [false, true] {
        let files = saved_files(&impostor, blocks, BAKE);
        assert!(read_set(&files, false, blocks).is_some());

        // A missing texture.
        for texture in [Texture::Albedo, Texture::Normal, Texture::Depth] {
            let mut files = files.clone();
            files.remove(&texture);
            assert!(read_set(&files, false, blocks).is_none(), "{texture:?}");
        }

        // A texture cut off in its levels, or in its key/value data.
        for cut in [|len: usize| len - 1, |_| 200] {
            let mut files = files.clone();
            let bytes = files.get_mut(&Texture::Albedo).unwrap();
            bytes.truncate(cut(bytes.len()));
            assert!(read_set(&files, false, blocks).is_none());
        }

        // Textures from two bakes, even of the same impostor.
        let mut mixed = files.clone();
        let other = saved_files(&impostor, blocks, BAKE + 1);
        mixed.insert(Texture::Albedo, other[&Texture::Albedo].clone());
        assert!(read_set(&mixed, false, blocks).is_none());

        // One texture's file in another's place.
        let mut swapped = files.clone();
        swapped.insert(Texture::Normal, files[&Texture::Albedo].clone());
        assert!(read_set(&swapped, false, blocks).is_none(), "sRGB normals");
        let mut swapped = files.clone();
        swapped.insert(Texture::Depth, files[&Texture::Normal].clone());
        assert!(read_set(&swapped, false, blocks).is_none(), "RGBA depth");
    }
}

#[test]
fn files_of_other_format_versions_or_without_metadata_are_not_read() {
    let metadata = stored(8, 1, 1).metadata(1).text();
    let file = |texture: Texture, text: &str| {
        let pixels = if texture.channels() == 1 {
            Pixels::R8
        } else {
            Pixels::Rgba8
        };
        let level = CompressedLevel::compress(&vec![1; 8 * 8 * texture.channels()]);
        ktx2::file(
            pixels,
            texture.srgb(),
            8,
            std::slice::from_ref(&level),
            text,
        )
    };
    let set = |text: &str| -> HashMap<Texture, Vec<u8>> {
        [Texture::Albedo, Texture::Normal, Texture::Depth]
            .into_iter()
            .map(|texture| (texture, file(texture, text)))
            .collect()
    };
    assert!(
        read_set(&set(&metadata), false, false).is_some(),
        "this version is read"
    );
    let older = metadata.replace(&format!("format {FORMAT}"), "format 2");
    for text in ["", older.as_str()] {
        assert!(read_set(&set(text), false, false).is_none(), "{text:?}");
    }
}

#[test]
fn metadata_comes_back_and_is_absent_from_other_files() {
    let text = "format 3\nbake 0123\n";
    let level = CompressedLevel::compress(&[1; 8 * 8 * 4]);
    let file = ktx2::file(Pixels::Rgba8, false, 8, &[level], text);
    assert_eq!(ktx2::metadata(&file), Some(text));
    assert_eq!(ktx2::metadata(&file[..60]), None, "cut off before the data");
    assert_eq!(ktx2::metadata(b"not a texture at all"), None);
    assert_eq!(ktx2::read(b"not a texture at all"), None);
}

#[test]
fn metadata_text_reads_back() {
    let metadata = stored(16, 1, 1).metadata(BAKE);
    assert_eq!(Metadata::parse(&metadata.text()), Some(metadata));
    assert!(metadata.text().starts_with(&format!("format {FORMAT}\n")));
    assert_eq!(Metadata::parse("format 5\nbake 12\n"), None, "not whole");
    assert_ne!(new_bake_number(), new_bake_number());
}

#[test]
fn whole_blocks_need_every_level_a_multiple_of_4() {
    assert!(whole_blocks(16, 3));
    assert!(!whole_blocks(16, 4), "the fourth level is 2 texels");
    assert!(!whole_blocks(18, 1));
    assert!(!whole_blocks(4, 40));
}

#[test]
fn block_rows_join_into_the_whole_level() {
    let level = &stored(32, 1, 1).levels.albedo[0];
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
fn a_large_bc7_level_is_split_into_parts_that_join_into_it() {
    // 128 texels: 32 rows of blocks, in two parts.
    let impostor = stored(128, 5, 1);
    let level = impostor.levels.albedo[0].clone();
    let encoding = impostor
        .encodings(true)
        .unwrap()
        .into_iter()
        .find(|encoding| encoding.texture() == Texture::Albedo)
        .unwrap();
    let parts = encoding.parts(0);
    assert_eq!(parts.len(), 2);
    let joined: Vec<u8> = parts
        .iter()
        .flat_map(|part| encoding.encode(part))
        .collect();
    assert_eq!(joined, bc7_blocks(&level, 128, 0..32, true));
}

#[test]
fn bc4_stays_within_a_step_of_a_gentle_ramp() {
    // Depth across a surface: one step per texel across and down.
    let side = 16u32;
    let ramp: Vec<u8> = (0..side * side)
        .map(|i| (i % side + i / side + 40) as u8)
        .collect();
    let blocks = super::blocks::bc4_blocks(&ramp, side);
    let decoded = decode_bc4(&blocks, side).unwrap();
    let worst = decoded
        .iter()
        .zip(&ramp)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap();
    assert!(worst <= 1, "BC4 strays {worst} steps from a gentle ramp");
}

/// The impostor the fixtures in `fixtures/` were saved from, by the
/// format-5 code before it moved to this crate: 16 texels square, three
/// levels, with a material.
fn fixture_impostor() -> StoredImpostor {
    let size = 16u32;
    let pattern = |len: usize, level: usize, seed: usize| -> Vec<u8> {
        (0..len)
            .map(|j| ((j * 7 + level * 31 + seed) as u8) ^ ((j / 16) as u8))
            .collect()
    };
    let chain = |shrink: u32, count: usize, seed: usize| -> Vec<Vec<u8>> {
        (0..count)
            .map(|level| {
                let side = (size >> (shrink + level as u32)) as usize;
                pattern(side * side * 4, level, seed)
            })
            .collect()
    };
    StoredImpostor {
        frames: 2,
        size,
        center: Vec3::new(0.5, 3.25, -1.0),
        radius: 4.5,
        levels: MipChains {
            albedo: chain(0, 3, 0),
            normal: chain(0, 3, 101),
            depth: Vec::new(),
            material: chain(1, 2, 59),
        }
        .split_depth(),
    }
}

/// The fixture saved for `texture`, exactly (`blocks` unset) or in blocks.
fn fixture(texture: Texture, blocks: bool) -> &'static [u8] {
    match (texture, blocks) {
        (Texture::Albedo, false) => include_bytes!("fixtures/exact.albedo.ktx2"),
        (Texture::Normal, false) => include_bytes!("fixtures/exact.normal.ktx2"),
        (Texture::Depth, false) => include_bytes!("fixtures/exact.depth.ktx2"),
        (Texture::Material, false) => include_bytes!("fixtures/exact.material.ktx2"),
        (Texture::Albedo, true) => include_bytes!("fixtures/blocks.albedo.ktx2"),
        (Texture::Normal, true) => include_bytes!("fixtures/blocks.normal.ktx2"),
        (Texture::Depth, true) => include_bytes!("fixtures/blocks.depth.ktx2"),
        (Texture::Material, true) => include_bytes!("fixtures/blocks.material.ktx2"),
    }
}

#[test]
fn files_are_byte_for_byte_those_of_format_5() {
    for blocks in [false, true] {
        let files = fixture_impostor().files(blocks, BAKE).unwrap();
        assert_eq!(files.len(), 4);
        for (texture, file) in files {
            assert!(
                file == fixture(texture, blocks),
                "{texture:?}, blocks {blocks}: not the bytes format 5 saved"
            );
        }
    }
}

#[test]
fn files_saved_in_format_5_are_read() {
    let impostor = fixture_impostor();
    for blocks in [false, true] {
        let read = read_impostor(true, true, |texture| {
            Some(fixture(texture, blocks).to_vec())
        })
        .expect("the fixtures are read");
        assert_eq!(read.metadata, impostor.metadata(BAKE));
        if blocks {
            assert_read(&read, &impostor, [Pixels::Bc7, Pixels::Bc4]);
            assert_eq!(read.material.unwrap().pixels, Pixels::Bc7);
        } else {
            assert_read(&read, &impostor, [Pixels::Rgba8, Pixels::R8]);
            assert_eq!(read.albedo.levels, impostor.levels.albedo);
            assert_eq!(read.normal.levels, impostor.levels.normal);
            assert_eq!(read.depth.levels, impostor.levels.depth);
            assert_eq!(read.material.unwrap().levels, impostor.levels.material);
        }
    }
}
