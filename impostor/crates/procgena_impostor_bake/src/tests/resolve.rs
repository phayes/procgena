//! Resolving a first level drawn with 4 samples per texel, against values
//! worked out on the CPU from `test_pattern.wesl`'s pattern.

use glam::Vec3;

use super::reference::{linear_to_srgb, srgb_to_linear, to_byte};
use super::support::{device, draw_pattern, finish, hash, max_difference};
use crate::{BakeConfig, Coverage, FinishOptions, Finisher, Normals};

/// The pattern's layout: 4 × 4 views of 16 texels.
const VIEWS: u32 = 4;
const TEXELS: u32 = 16;
const SIZE: u32 = VIEWS * TEXELS;

/// `test_pattern.wesl`'s `byte`.
fn byte(x: u32, y: u32, layer: u32, salt: u32) -> u32 {
    hash(x + 256 * y + 65536 * (layer * 8 + salt)) & 255
}

/// `test_pattern.wesl`'s `unit`.
fn unit(x: u32, y: u32, layer: u32, salt: u32) -> f32 {
    byte(x, y, layer, salt) as f32 / 255.0
}

/// The samples layer `layer` covers at texel `(x, y)`.
fn mask(x: u32, y: u32, layer: u32) -> u32 {
    if (x < TEXELS && y < TEXELS) || byte(x, y, 0, 1).is_multiple_of(3) {
        0
    } else {
        byte(x, y, layer, 0) & 15
    }
}

/// One sample as stored: linear colour after the sRGB target's rounding,
/// and the normal and depth after the unorm target's.
#[derive(Clone, Copy)]
struct Sample {
    colour: Vec3,
    normal: Vec3,
    depth: f32,
}

/// Layer `layer`'s sample at `(x, y)`, as the GPU stores it.
fn sample(x: u32, y: u32, layer: u32) -> Sample {
    let colour = Vec3::new(
        unit(x, y, layer, 2),
        unit(x, y, layer, 3),
        unit(x, y, layer, 4),
    );
    let normal = Vec3::new(unit(x, y, layer, 5) - 0.5, unit(x, y, layer, 6) - 0.5, 1.0).normalize();
    let packed = normal * 0.5 + 0.5;
    let unpack = |value: f32| f32::from(to_byte(value)) / 255.0 * 2.0 - 1.0;
    Sample {
        colour: colour
            .to_array()
            .map(|c| srgb_to_linear(linear_to_srgb(c)))
            .into(),
        normal: packed.to_array().map(unpack).into(),
        depth: f32::from(to_byte(unit(x, y, layer, 7))) / 255.0,
    }
}

/// The resolved colour and detail texels at `(x, y)`, or `None` if no
/// sample is covered. With `keep_length`, the normal keeps the length of the
/// samples' average rather than being made unit length.
fn expected(x: u32, y: u32, keep_length: bool) -> Option<([u8; 4], [u8; 4])> {
    let masks = [mask(x, y, 0), mask(x, y, 1)];
    let covered = masks[0] | masks[1];
    if covered == 0 {
        return None;
    }
    // Layer 1 is drawn over layer 0.
    let samples: Vec<Sample> = (0..4)
        .filter(|s| covered & (1 << s) != 0)
        .map(|s| sample(x, y, if masks[1] & (1 << s) != 0 { 1 } else { 0 }))
        .collect();
    let count = samples.len() as f32;
    let colour = samples.iter().map(|s| s.colour).sum::<Vec3>() / count;
    let mean = samples.iter().map(|s| s.normal).sum::<Vec3>() / count;
    let normal = if keep_length {
        mean
    } else {
        mean.normalize_or_zero()
    };
    let depth = samples.iter().map(|s| s.depth).sum::<f32>() / count;
    let colour = colour.to_array().map(linear_to_srgb);
    let normal = (normal * 0.5 + 0.5).to_array().map(to_byte);
    Some((
        [colour[0], colour[1], colour[2], to_byte(count / 4.0)],
        [normal[0], normal[1], normal[2], to_byte(depth)],
    ))
}

#[test]
#[ignore = "requires a GPU"]
fn four_samples_resolve_over_covered_samples_only() {
    let (device, queue) = device(wgpu::Features::empty());
    let config = BakeConfig {
        views_per_side: VIEWS,
        texels_per_view: TEXELS,
        smallest_view: 1,
        samples: 4,
        coverage: Coverage::Kept { cutoff: 0.5 },
    };

    // Draw the pattern's two layers.
    let first = draw_pattern(&device, &queue, &config, false);

    for normals in [Normals::Unit, Normals::Averaged] {
        let keep_length = normals == Normals::Averaged;
        let options = FinishOptions {
            normals,
            ..Default::default()
        };
        let finisher = Finisher::with_options(&device, config, options).unwrap();
        let finished = finish(&device, &queue, &finisher, [&first[0], &first[1]]);
        assert_eq!(
            finished.levels.len(),
            5,
            "views of 16, 8, 4, 2 and 1 texels"
        );
        let [colour, detail] = &finished.levels[0];

        // Covered texels resolve over their covered samples; empty ones take
        // a covered texel's values with alpha 0; the empty view stays clear.
        let mut partly = 0;
        let mut short = 0;
        for y in 0..SIZE {
            for x in 0..SIZE {
                let p = (y * SIZE + x) as usize;
                let t = p * 4;
                let label = format!("{normals:?} normals, texel ({x}, {y})");
                let (want_colour, want_detail) = match expected(x, y, keep_length) {
                    Some(values) => values,
                    None if x < TEXELS && y < TEXELS => ([0; 4], [0; 4]),
                    None => {
                        let source = finished.sources[p];
                        let (sx, sy) = (
                            x / TEXELS * TEXELS + (source & 0xffff),
                            y / TEXELS * TEXELS + (source >> 16),
                        );
                        let (mut colour, detail) = expected(sx, sy, keep_length)
                            .unwrap_or_else(|| panic!("{label}: source ({sx}, {sy}) is empty"));
                        colour[3] = 0;
                        (colour, detail)
                    }
                };
                partly += usize::from(want_colour[3] > 0 && want_colour[3] < 255);
                let unpack = |byte: u8| f32::from(byte) / 255.0 * 2.0 - 1.0;
                let length = Vec3::from_array([0, 1, 2].map(|i| unpack(want_detail[i]))).length();
                short += usize::from(length < 0.95);
                assert!(
                    max_difference(&colour[t..t + 4], &want_colour) <= 1,
                    "{label}: colour {:?} against {want_colour:?}",
                    &colour[t..t + 4]
                );
                assert!(
                    max_difference(&detail[t..t + 4], &want_detail) <= 1,
                    "{label}: detail {:?} against {want_detail:?}",
                    &detail[t..t + 4]
                );
            }
        }
        assert!(
            partly > 100,
            "the pattern has partly covered texels: {partly}"
        );
        // Samples of two layers facing different ways average to shorter
        // normals, which only `Averaged` keeps, in covered texels and in
        // those filled from them.
        if keep_length {
            assert!(short > 100, "short normals: {short}");
        } else {
            assert_eq!(short, 0, "unit normals");
        }

        // The last level has one texel per view.
        assert_eq!(finished.levels[4][0].len() as u32, VIEWS * VIEWS * 4);
    }
}
