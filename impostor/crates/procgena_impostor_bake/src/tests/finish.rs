//! The GPU finishing against the CPU reference, on one sample per texel.

use super::reference;
use super::support::{
    Finished, SHAPES, Shape, device, finish, fixture, max_difference, upload_first,
};
use crate::{BakeConfig, BakeError, Coverage, FinishOptions, Finisher, Normals};
use glam::Vec3;

/// The cut-off the CPU reference fills and keeps coverage at.
const CUTOFF: f32 = 0.5;

/// Views per side, texels per view and smallest view: the three shipped
/// layouts, odd views that can't be halved, and a chain down to 1 texel.
const LAYOUTS: [(u32, u32, u32); 6] = [
    (8, 256, 8),
    (6, 192, 3),
    (5, 64, 1),
    (3, 13, 1),
    (4, 7, 1),
    (4, 16, 1),
];

fn config(views: u32, texels: u32, smallest: u32, coverage: Coverage) -> BakeConfig {
    BakeConfig {
        views_per_side: views,
        texels_per_view: texels,
        smallest_view: smallest,
        samples: 1,
        coverage,
    }
}

/// Finishes `fixture(views, texels, faint)` with `config`, returning the
/// input and the result.
fn run(config: BakeConfig, faint: u8) -> (Vec<u8>, Vec<u8>, Finished) {
    run_with(config, faint, FinishOptions::default())
}

/// [`run`] with `options`.
fn run_with(config: BakeConfig, faint: u8, options: FinishOptions) -> (Vec<u8>, Vec<u8>, Finished) {
    let (device, queue) = device(wgpu::Features::empty());
    let (albedo, normal) = fixture(config.views_per_side, config.texels_per_view, faint);
    let first = upload_first(&device, &queue, &config, &albedo, &normal);
    let finisher = Finisher::with_options(&device, config, options).expect("a valid configuration");
    let finished = finish(&device, &queue, &finisher, first.each_ref());
    (albedo, normal, finished)
}

/// Byte tolerance for values the GPU writes through a render target: the
/// hardware's float-to-unorm and sRGB conversions may round a value that
/// lies near a half differently from the CPU's `f32::round`.
const ROUNDING: u8 = 1;

#[test]
#[ignore = "requires a GPU"]
fn filling_takes_a_nearest_covered_texel_of_the_same_view() {
    for (views, texels, smallest) in LAYOUTS {
        let config = config(views, texels, smallest, Coverage::Averaged);
        // Partly covered texels stay at or above the CPU's cut-off, so the
        // CPU and the GPU agree on which texels are empty.
        let (albedo, normal, finished) = run(config, 128);
        let size = config.atlas_size();
        let [colour, detail] = &finished.levels[0];

        let mut cpu_albedo = albedo.clone();
        let mut cpu_normal = normal.clone();
        let distances = reference::dilate(&mut cpu_albedo, &mut cpu_normal, size, views, CUTOFF);

        for y in 0..size {
            for x in 0..size {
                let p = (y * size + x) as usize;
                let t = p * 4;
                let at = |texels: &[u8], t: usize| texels[t..t + 4].to_vec();
                let label = format!("{views}×{texels}, texel ({x}, {y})");
                match distances[p] {
                    // Covered: as drawn.
                    Some(0) => {
                        assert!(
                            max_difference(&at(colour, t), &at(&albedo, t)) <= ROUNDING,
                            "{label}"
                        );
                        assert!(
                            max_difference(&at(detail, t), &at(&normal, t)) <= ROUNDING,
                            "{label}"
                        );
                    }
                    // In an empty view: as drawn, which is all zero.
                    None => {
                        assert_eq!(at(colour, t), at(&albedo, t), "{label}");
                        assert_eq!(at(detail, t), at(&normal, t), "{label}");
                    }
                    // Empty: from a covered texel of its view, at most one
                    // texel further than the nearest.
                    Some(nearest) => {
                        let source = finished.sources[p];
                        let (sx, sy) = (source & 0xffff, source >> 16);
                        assert!(sx < texels && sy < texels, "{label}: source {source:#x}");
                        let (sx, sy) = (x / texels * texels + sx, y / texels * texels + sy);
                        let s = ((sy * size + sx) * 4) as usize;
                        assert!(
                            albedo[s + 3] > 0,
                            "{label}: source ({sx}, {sy}) isn't covered"
                        );
                        // The brief allows one texel further than the
                        // nearest; the search finds a nearest one.
                        let distance = x.abs_diff(sx).max(y.abs_diff(sy));
                        assert_eq!(distance, nearest, "{label}");
                        assert_eq!(colour[t + 3], 0, "{label}: alpha");
                        let mut expected = at(&albedo, s);
                        expected[3] = 0;
                        assert!(
                            max_difference(&at(colour, t), &expected) <= ROUNDING,
                            "{label}"
                        );
                        assert!(
                            max_difference(&at(detail, t), &at(&normal, s)) <= ROUNDING,
                            "{label}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn partly_covered_texels_keep_their_own_colour() {
    let config = config(5, 64, 1, Coverage::Averaged);
    let (albedo, normal, finished) = run(config, 1);
    let [colour, detail] = &finished.levels[0];
    let mut faint = 0;
    for t in (0..albedo.len()).step_by(4) {
        if albedo[t + 3] > 0 {
            faint += usize::from(!reference::covers(albedo[t + 3], CUTOFF));
            assert!(max_difference(&colour[t..t + 4], &albedo[t..t + 4]) <= ROUNDING);
            assert!(max_difference(&detail[t..t + 4], &normal[t..t + 4]) <= ROUNDING);
        }
    }
    assert!(
        faint > 50,
        "the fixture has texels below the cut-off: {faint}"
    );
}

#[test]
#[ignore = "requires a GPU"]
fn averaged_levels_halve_the_level_above_as_the_cpu_does() {
    for normals in [Normals::Unit, Normals::Averaged] {
        let keep_length = normals == Normals::Averaged;
        let options = FinishOptions {
            normals,
            ..Default::default()
        };
        let mut shortest = 1.0f32;
        for (views, texels, smallest) in LAYOUTS {
            let config = config(views, texels, smallest, Coverage::Averaged);
            let (_, _, finished) = run_with(config, 1, options);
            assert_eq!(finished.levels.len() as u32, config.levels());
            // Each level against the CPU's halving of the GPU's level above,
            // so differences don't add up from level to level.
            for level in 1..config.levels() {
                let [above_colour, above_detail] = &finished.levels[level as usize - 1];
                let (colour, detail) = reference::halve(
                    above_colour,
                    above_detail,
                    config.level_size(level - 1),
                    keep_length,
                );
                let [gpu_colour, gpu_detail] = &finished.levels[level as usize];
                let label = format!("{normals:?} normals, {views}×{texels}, level {level}");
                assert!(
                    max_difference(gpu_colour, &colour) <= ROUNDING,
                    "{label}: colour"
                );
                assert!(
                    max_difference(gpu_detail, &detail) <= ROUNDING,
                    "{label}: normal and depth"
                );
                shortest = gpu_detail
                    .chunks(4)
                    .map(|texel| {
                        let unpack = |byte: u8| f32::from(byte) / 255.0 * 2.0 - 1.0;
                        Vec3::new(unpack(texel[0]), unpack(texel[1]), unpack(texel[2])).length()
                    })
                    .fold(shortest, f32::min);
            }
        }
        // The fixture's random normals disagree, so kept lengths are short
        // somewhere, and unit lengths never are.
        if keep_length {
            assert!(shortest < 0.5, "shortest kept normal {shortest}");
        } else {
            assert!(shortest > 0.98, "shortest unit normal {shortest}");
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn kept_coverage_matches_the_cpu() {
    for (views, texels, smallest) in LAYOUTS {
        let config = config(views, texels, smallest, Coverage::Kept { cutoff: CUTOFF });
        let (_, _, finished) = run(config, 1);
        let [full_colour, full_detail] = &finished.levels[0];
        let size = config.atlas_size();
        let cpu = reference::mip_chains(full_colour, full_detail, size, views, smallest, CUTOFF);
        assert_eq!(cpu.albedo.len() as u32, config.levels(), "{views}×{texels}");

        for level in 1..config.levels() as usize {
            let label = format!("{views}×{texels}, level {level}");
            let gpu = &finished.levels[level][0];
            let expected = &cpu.albedo[level];
            // Alpha: the GPU halves the same bytes, chooses the scale in the
            // same way and rounds the scaled alpha itself, so every byte
            // matches.
            let gpu_alpha: Vec<u8> = gpu.iter().skip(3).step_by(4).copied().collect();
            let cpu_alpha: Vec<u8> = expected.iter().skip(3).step_by(4).copied().collect();
            assert_eq!(max_difference(&gpu_alpha, &cpu_alpha), 0, "{label}: alpha");
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn kept_coverage_holds_at_other_cutoffs() {
    // The CPU reference chooses its scale by the alpha before it is stored,
    // which cuts out views whose stored alpha falls just short of cut-offs
    // like these, so these checks don't go through it.
    for cutoff in [0.35, 0.75] {
        for (views, texels, smallest) in [(6, 192, 3), (4, 16, 1)] {
            let kept = config(views, texels, smallest, Coverage::Kept { cutoff });
            let averaged = config(views, texels, smallest, Coverage::Averaged);
            let (_, _, kept) = run(kept, 1);
            let (_, _, averaged) = run(averaged, 1);
            let [full_colour, _] = &kept.levels[0];
            let size = views * texels;

            for level in 1..kept.levels.len() {
                let label = format!("cut-off {cutoff}, {views}×{texels}, level {level}");
                let [colour, detail] = &kept.levels[level];
                let [averaged_colour, averaged_detail] = &averaged.levels[level];

                // Only coverage differs from averaging.
                assert_eq!(detail, averaged_detail, "{label}: normal and depth");
                let colour_only = |texels: &[u8]| -> Vec<u8> {
                    texels
                        .chunks(4)
                        .flat_map(|texel| texel[..3].to_vec())
                        .collect()
                };
                assert_eq!(
                    colour_only(colour),
                    colour_only(averaged_colour),
                    "{label}: colour"
                );

                // Full views stay whole and empty views empty, and no view
                // is further from its full-size share than averaging leaves it.
                let level_size = size >> level;
                let view = texels >> level;
                for cell in 0..views * views {
                    let (x, y) = (cell % views, cell / views);
                    let share = |texels: &[u8], size, view| {
                        reference::view_coverage(texels, size, view, x, y, 1.0, cutoff)
                    };
                    let kept_share = share(colour, level_size, view);
                    let averaged_share = share(averaged_colour, level_size, view);
                    let full_share = share(full_colour, size, texels);
                    match SHAPES[cell as usize % SHAPES.len()] {
                        Shape::Full => assert_eq!(kept_share, 1.0, "{label}, view {cell}"),
                        Shape::Empty => assert_eq!(kept_share, 0.0, "{label}, view {cell}"),
                        _ => {}
                    }
                    assert!(
                        (kept_share - full_share).abs() <= (averaged_share - full_share).abs(),
                        "{label}, view {cell}: kept {kept_share}, averaged {averaged_share}, \
                         full size {full_share}"
                    );
                }
            }
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn mismatched_textures_are_errors() {
    // The queue must outlive the encoders.
    let (device, _queue) = device(wgpu::Features::empty());
    let config = config(4, 16, 1, Coverage::Averaged);
    let finisher = Finisher::new(&device, config).unwrap();
    let first = config
        .first_level_descriptors()
        .map(|d| device.create_texture(&d));
    let destination = config
        .destination_descriptors()
        .map(|d| device.create_texture(&d));
    let mut encoder = device.create_command_encoder(&Default::default());

    // The right textures in the wrong places.
    let swapped = finisher.encode(
        &device,
        &mut encoder,
        destination.each_ref(),
        first.each_ref(),
    );
    assert!(
        matches!(swapped, Err(BakeError::Texture { .. })),
        "{swapped:?}"
    );
    // The first level as its own destination, where the descriptors allow
    // it: one level, and copying added to the first level's usages.
    let single = BakeConfig {
        texels_per_view: 7,
        ..config
    };
    let both = single.first_level_descriptors().map(|mut d| {
        d.usage |= wgpu::TextureUsages::COPY_SRC;
        device.create_texture(&d)
    });
    let single_finisher = Finisher::new(&device, single).unwrap();
    let same = single_finisher.encode(&device, &mut encoder, both.each_ref(), both.each_ref());
    assert!(matches!(same, Err(BakeError::Texture { .. })), "{same:?}");
    // A smaller destination.
    let small = BakeConfig {
        texels_per_view: 8,
        ..config
    }
    .destination_descriptors()
    .map(|d| device.create_texture(&d));
    let wrong = finisher.encode(&device, &mut encoder, first.each_ref(), small.each_ref());
    assert!(matches!(wrong, Err(BakeError::Texture { .. })), "{wrong:?}");
}
