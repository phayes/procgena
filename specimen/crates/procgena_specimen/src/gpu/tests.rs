//! GPU tests of the sort and the prefix sum. Tests marked `#[ignore]` need a GPU; run them with
//! `cargo test -p procgena_specimen --lib -- --ignored gpu`.

use super::Compute;
use super::params::{ParamSlots, params_and_arena};
use super::scan::{SCAN_PARAMS_SIZE, Scanner, plan_scan, sums_words};
use super::sort::{SORT_PARAMS_SIZE, SortKey, Sorter, hist_words, plan_sort};
use procgena_core::Rng;
use wgpu::util::{BufferInitDescriptor, DeviceExt};

/// Packs parameter blocks into one uniform buffer and returns the buffer
/// and each block's byte offset.
fn uniform_slots(device: &wgpu::Device, blocks: &[&[u8]]) -> (wgpu::Buffer, Vec<u32>) {
    let mut slots = ParamSlots::new(device.limits().min_uniform_buffer_offset_alignment);
    let offsets = blocks.iter().map(|b| slots.push(b)).collect();
    (slots.finish(device), offsets)
}

/// Creates an arena buffer holding `words`.
fn arena_buffer(device: &wgpu::Device, words: &[u32]) -> wgpu::Buffer {
    device.create_buffer_init(&BufferInitDescriptor {
        label: Some("arena"),
        contents: bytemuck::cast_slice(words),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
    })
}

/// Runs the commands in `encoder` and returns the words that `arena` holds then.
fn read_words(gpu: &Compute, encoder: wgpu::CommandEncoder, arena: &wgpu::Buffer) -> Vec<u32> {
    let bytes = gpu.read(encoder, &[arena]).unwrap();
    bytemuck::pod_collect_to_vec(&bytes[0])
}

#[test]
#[ignore = "gpu: needs a GPU adapter"]
fn gpu_sort_is_a_stable_sort_by_every_key_word() {
    let gpu = Compute::headless().unwrap();
    let device = gpu.device();
    let scanner = Scanner::new(device);
    let sorter = Sorter::new(device);
    let max_groups = device.limits().max_compute_workgroups_per_dimension;
    let mut rng = Rng::new(17);

    for (capacity, count) in [(1, 1), (300, 300), (5_000, 4_321), (100_000, 99_000)] {
        // Regions: the count, two lists, two key words, then sort scratch.
        let count_offset = 3;
        let list_a = count_offset + 1;
        let list_b = list_a + capacity;
        let low = list_b + capacity;
        let high = low + capacity;
        let hist = high + capacity;
        let mut arena = vec![0xdead_beef; (hist + hist_words(capacity)) as usize];
        arena[count_offset as usize] = count;
        for i in 0..capacity {
            arena[(list_a + i) as usize] = i;
            // Many repeated keys, so stability matters.
            arena[(low + i) as usize] = (rng.next_f32() * 3000.0) as u32;
            arena[(high + i) as usize] = (rng.next_f32() * 4.0) as u32;
        }
        let keys = [
            SortKey {
                offset: low,
                bits: 12,
            },
            SortKey {
                offset: high,
                bits: 2,
            },
        ];
        let plan = plan_sort(capacity, count_offset, list_a, list_b, &keys, hist);

        // Parameter slots: every sort pass, then every scan level.
        let pass_params: Vec<_> = plan.passes.iter().map(|p| p.params()).collect();
        let scan_params: Vec<_> = plan.scan.iter().map(|l| l.params()).collect();
        let blocks: Vec<&[u8]> = pass_params
            .iter()
            .map(|p| p.as_slice())
            .chain(scan_params.iter().map(|p| p.as_slice()))
            .collect();
        let (params, offsets) = uniform_slots(device, &blocks);
        let (pass_offsets, scan_offsets) = offsets.split_at(pass_params.len());
        let arena_gpu = arena_buffer(device, &arena);
        let sort_group = params_and_arena(
            device,
            &sorter.layout,
            &params,
            SORT_PARAMS_SIZE,
            &arena_gpu,
        );
        let scan_group = params_and_arena(
            device,
            &scanner.layout,
            &params,
            SCAN_PARAMS_SIZE,
            &arena_gpu,
        );

        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            sorter.record(
                &mut pass,
                &scanner,
                &sort_group,
                &scan_group,
                &plan,
                pass_offsets,
                scan_offsets,
                max_groups,
            );
        }
        let out = read_words(&gpu, encoder, &arena_gpu);

        // The first `count` elements, stably sorted by (high, low).
        let mut expected: Vec<u32> = (0..count).collect();
        expected.sort_by_key(|&e| (arena[(high + e) as usize], arena[(low + e) as usize]));
        let start = plan.result_offset as usize;
        assert_eq!(
            &out[start..start + count as usize],
            expected.as_slice(),
            "capacity {capacity}"
        );
    }
}

#[test]
#[ignore = "gpu: needs a GPU adapter"]
fn gpu_scan_matches_cpu_prefix_sum() {
    let gpu = Compute::headless().unwrap();
    let device = gpu.device();
    let scanner = Scanner::new(device);
    let max_groups = device.limits().max_compute_workgroups_per_dimension;
    let mut rng = Rng::new(3);

    // (capacity, entries the caller uses); the rest of the capacity is junk.
    // 70,000 and 300,000 need three levels.
    for (capacity, used) in [
        (1, 1),
        (255, 255),
        (256, 256),
        (257, 200),
        (65_536, 65_536),
        (70_000, 69_999),
        (300_000, 123_457),
    ] {
        // The data region starts at an odd offset; the sums region follows it.
        let data_offset = 7;
        let sums_offset = data_offset + capacity + 3;
        let words = sums_offset + sums_words(capacity);
        let mut arena = vec![0xdead_beef_u32; words as usize];
        let data: Vec<u32> = (0..capacity)
            .map(|i| {
                if i < used {
                    (rng.next_f32() * 1000.0) as u32
                } else {
                    u32::MAX - i
                }
            })
            .collect();
        arena[data_offset as usize..(data_offset + capacity) as usize].copy_from_slice(&data);

        // One parameter slot per level.
        let levels = plan_scan(capacity, data_offset, sums_offset);
        let blocks: Vec<_> = levels.iter().map(|level| level.params()).collect();
        let blocks: Vec<&[u8]> = blocks.iter().map(|p| p.as_slice()).collect();
        let (params, offsets) = uniform_slots(device, &blocks);
        let arena_gpu = arena_buffer(device, &arena);
        let group = params_and_arena(
            device,
            &scanner.layout,
            &params,
            SCAN_PARAMS_SIZE,
            &arena_gpu,
        );

        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            scanner.record(&mut pass, &group, &levels, &offsets, max_groups);
        }
        let out = read_words(&gpu, encoder, &arena_gpu);

        // Every prefix up to and including the used count is exact; words
        // before the data region are untouched.
        let mut sum = 0u32;
        for i in 0..=used.min(capacity - 1) {
            let got = out[(data_offset + i) as usize];
            assert_eq!(got, sum, "capacity {capacity}, entry {i}");
            sum = sum.wrapping_add(data[i as usize]);
        }
        assert!(
            out[..data_offset as usize]
                .iter()
                .all(|&w| w == 0xdead_beef)
        );
    }
}
