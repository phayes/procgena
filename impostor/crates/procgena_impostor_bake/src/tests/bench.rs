//! How long finishing an 8 × 8 atlas of 256-texel views takes, for a
//! typical mix of shapes and for sparse views, where filled texels are
//! furthest from their sources. Run with
//! `cargo test -p procgena_impostor_bake finish_benchmark -- --ignored --nocapture`.

use std::time::Instant;

use wgpu::{Device, Queue};

use super::support::{destination, device, fixture, upload_first, wait};
use crate::{BakeConfig, Coverage, FinishOptions, Finisher, Normals};

/// Timed submissions per fixture and batch size, after one untimed one.
const RUNS: usize = 15;

/// Finishes in the larger batch.
const BATCH: usize = 8;

const VIEWS: u32 = 8;
const TEXELS: u32 = 256;
const SIZE: u32 = VIEWS * TEXELS;

#[test]
#[ignore = "requires a GPU; prints timings"]
fn finish_benchmark() {
    let (device, queue) = device(wgpu::Features::empty());
    let config = BakeConfig {
        views_per_side: VIEWS,
        texels_per_view: TEXELS,
        smallest_view: 8,
        samples: 1,
        coverage: Coverage::Kept { cutoff: 0.5 },
    };
    let finisher = Finisher::new(&device, config).unwrap();
    let (albedo, normal) = fixture(VIEWS, TEXELS, 1);
    time(&device, &queue, &finisher, "mixed shapes", &albedo, &normal);
    let (albedo, normal) = sparse(|x, y| x == TEXELS - 1 && y == TEXELS - 1);
    time(
        &device,
        &queue,
        &finisher,
        "one texel in a corner of each view",
        &albedo,
        &normal,
    );
    let (albedo, normal) = sparse(|x, y| x == y + 40 && (100..140).contains(&y));
    time(
        &device,
        &queue,
        &finisher,
        "a 40-texel diagonal twig in each view",
        &albedo,
        &normal,
    );

    // The mixed shapes again, with a material texture, and with normals
    // that keep their averaged length.
    let (albedo, normal) = fixture(VIEWS, TEXELS, 1);
    let options = FinishOptions {
        material: true,
        ..Default::default()
    };
    let with_material = Finisher::with_options(&device, config, options).unwrap();
    time_material(&device, &queue, &with_material, &albedo, &normal);
    let options = FinishOptions {
        normals: Normals::Averaged,
        ..Default::default()
    };
    let averaged = Finisher::with_options(&device, config, options).unwrap();
    time(
        &device,
        &queue,
        &averaged,
        "mixed shapes, averaged normals",
        &albedo,
        &normal,
    );
}

/// Times finishing `albedo` and `normal` with a material as grey as the
/// colour, with `finisher`, and prints the medians.
fn time_material(
    device: &Device,
    queue: &Queue,
    finisher: &Finisher,
    albedo: &[u8],
    normal: &[u8],
) {
    let config = finisher.config();
    let [colour, detail] = upload_first(device, queue, config, albedo, normal);
    let [mut first_material, material] = config.material_descriptors().unwrap();
    first_material.usage |= wgpu::TextureUsages::COPY_DST;
    let first_material = device.create_texture(&first_material);
    queue.write_texture(
        first_material.as_image_copy(),
        albedo,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(SIZE * 4),
            rows_per_image: None,
        },
        first_material.size(),
    );
    let material = device.create_texture(&material);
    let [target_colour, target_detail] = destination(device, config);
    let first = [&colour, &detail, &first_material];
    let target = [&target_colour, &target_detail, &material];
    report(
        "mixed shapes, with a material",
        config,
        |encoder| {
            finisher
                .encode_with_material(device, encoder, first, target)
                .unwrap();
        },
        device,
        queue,
    );
}

/// A first level whose every view covers, opaque grey, the texels at which
/// `covered(x, y)` holds, `x` and `y` being within the view.
fn sparse(covered: impl Fn(u32, u32) -> bool) -> (Vec<u8>, Vec<u8>) {
    let mut albedo = vec![0u8; (SIZE * SIZE * 4) as usize];
    let mut normal = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            if covered(x % TEXELS, y % TEXELS) {
                let t = ((y * SIZE + x) * 4) as usize;
                albedo[t..t + 4].copy_from_slice(&[128, 128, 128, 255]);
                normal[t..t + 4].copy_from_slice(&[128, 128, 255, 200]);
            }
        }
    }
    (albedo, normal)
}

/// Times finishing `albedo` and `normal` with `finisher`, and prints the
/// medians.
fn time(
    device: &Device,
    queue: &Queue,
    finisher: &Finisher,
    label: &str,
    albedo: &[u8],
    normal: &[u8],
) {
    let config = finisher.config();
    let first = upload_first(device, queue, config, albedo, normal);
    let target = destination(device, config);
    report(
        label,
        config,
        |encoder| {
            finisher
                .encode(device, encoder, first.each_ref(), target.each_ref())
                .unwrap();
        },
        device,
        queue,
    );
}

/// Times `finish`, which records one finish of `config` into the encoder
/// it is given, and prints the medians as `label`.
fn report(
    label: &str,
    config: &BakeConfig,
    finish: impl Fn(&mut wgpu::CommandEncoder),
    device: &Device,
    queue: &Queue,
) {
    // Time batches of finishes, one submission and wait each: one finish
    // alone, as a bake runs, and several, which spreads the cost of the
    // submission and the wait over the batch.
    for batch in [1, BATCH] {
        let mut times = Vec::new();
        for run in 0..=RUNS {
            let start = Instant::now();
            let mut encoder = device.create_command_encoder(&Default::default());
            for _ in 0..batch {
                finish(&mut encoder);
            }
            queue.submit([encoder.finish()]);
            wait(device);
            if run > 0 {
                times.push(start.elapsed().as_secs_f64() * 1000.0 / batch as f64);
            }
        }
        times.sort_by(f64::total_cmp);
        println!(
            "{label}: {VIEWS} × {VIEWS} views of {TEXELS} texels, {} levels: \
             {:.2} ms per finish (median of {RUNS} submissions of {batch}, fastest {:.2} ms)",
            config.levels(),
            times[times.len() / 2],
            times[0],
        );
    }
}
