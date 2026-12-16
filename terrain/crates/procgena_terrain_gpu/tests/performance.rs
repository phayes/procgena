//! Opt-in timings. Each stage includes encoding, submission and completion.
//! Keep this separate from the GPU correctness suite.
use futures_lite::future::block_on;
use procgena_terrain::{ChunkKey, TerrainPreset};
use procgena_terrain_gpu::{
    BuildProgress, Chunk, ClassificationInput, Generator, Grid, Info, Source,
};
use std::{io::Write, time::Instant};
use wgpu::util::DeviceExt;
use wgpu::{Buffer, Device, Queue, util::DownloadBuffer};

fn read(d: &Device, q: &Queue, b: &Buffer) -> DownloadBuffer {
    let (tx, rx) = std::sync::mpsc::channel();
    DownloadBuffer::read_buffer(d, q, &b.slice(..), move |r| tx.send(r).unwrap());
    d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    rx.recv().unwrap().unwrap()
}

// Compare the same cell centres on two meshes. Both sets of heights
// can also be compared with the original probes, independently of each
// other. Use identical source settings when recording and replaying.
fn compare_sites(previous: &[u8], current: &[(f32, u32)], heights: &[[f32; 2]], stride: usize) {
    use procgena_terrain_gpu::TerrainTags as Tags;
    assert_eq!(current.len(), 4096);
    let mut errors = Vec::with_capacity(current.len());
    let mut residual = [0.0_f64; 2];
    let (mut supported, mut changed) = (0, 0);
    let (mut gullies, mut lost, mut gained) = (0, 0, 0);
    for (i, (&(height, tags), pair)) in current.iter().zip(previous.as_chunks::<8>().0).enumerate()
    {
        let old = f32::from_le_bytes(pair[..4].try_into().unwrap());
        let mask = u32::from_le_bytes(pair[4..].try_into().unwrap());
        let tile = i / 256;
        // A one-probe halo, then 64 intervals per chunk.
        let x = 1 + tile % 4 * 64 + i % 16 * 4 + 2;
        let z = 1 + tile / 4 * 64 + (i / 16) % 16 * 4 + 2;
        let h = heights[z * stride + x][0];
        residual[0] += f64::from((old - h).abs());
        residual[1] += f64::from((height - h).abs());
        errors.push((old - height).abs());
        if (tags | mask) & Tags::PENDING == 0 {
            supported += 1;
            changed += usize::from(tags != mask);
            gullies += usize::from(mask & Tags::GULLY != 0);
            lost += usize::from(mask & !tags & Tags::GULLY != 0);
            gained += usize::from(tags & !mask & Tags::GULLY != 0);
        }
    }
    assert_eq!(supported, 3600);
    errors.sort_unstable_by(f32::total_cmp);
    let n = errors.len();
    let [a, b] = residual.map(|r| r / n as f64);
    eprintln!(
        "  mean/p95/max change {:.4}/{:.4}/{:.4} m, mean probe residual {a:.4} -> {b:.4} m, changed masks {changed}/{supported}, gullies {gullies} -{lost} +{gained}",
        errors.iter().sum::<f32>() / n as f32,
        errors[(95 * n).div_ceil(100) - 1],
        errors[n - 1]
    );
}

#[test]
#[ignore = "manual performance comparison on a compute adapter"]
fn terrain_stages() {
    let adapter = block_on(wgpu::Instance::default().request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let g = Generator::new(&d).unwrap();
    eprintln!(
        "{} {:?}",
        adapter.get_info().name,
        adapter.get_info().backend
    );
    let submit = |encoder: wgpu::CommandEncoder| {
        q.submit([encoder.finish()]);
        d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    };
    // Optional quality comparison across algorithm changes. The output
    // contains one [height_bits, tag_word] pair per fixed cell centre.
    let mut capture = std::env::var_os("PROCGENA_TERRAIN_SNAPSHOT")
        .map(|path| std::io::BufWriter::new(std::fs::File::create_new(path).unwrap()));
    let reference_data =
        std::env::var_os("PROCGENA_TERRAIN_REFERENCE").map(|path| std::fs::read(path).unwrap());
    let mut previous = reference_data.as_deref().map(|bytes| {
        assert_eq!(bytes.len(), 9 * 4096 * 8);
        bytes.as_chunks::<{ 4096 * 8 }>().0.iter()
    });
    for level in [4, 1, 0] {
        let grid = Grid {
            first: ChunkKey::new(-2, -2, level),
            width: 4,
            depth: 4,
        };
        let step = grid.first.step() as f32;
        let sites: Vec<_> = (0..256)
            .map(|i| {
                [
                    ((i % 16) * 4 + 2) as f32 * step,
                    ((i / 16) * 4 + 2) as f32 * step,
                ]
            })
            .collect();
        let points = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            usage: wgpu::BufferUsages::STORAGE,
            contents: bytemuck::cast_slice(&sites),
        });
        for name in ["plains", "rolling_hills", "mountains"] {
            let source = Source::new(TerrainPreset::named(name).unwrap().terrain.clone(), 1);
            let chunks: Vec<_> = (0..16)
                .map(|i| Chunk::new(&d, ChunkKey::new(i % 4 - 2, i / 4 - 2, level)))
                .collect();
            let mut times = [Vec::new(), Vec::new(), Vec::new()];
            let mut reference = None;
            for revision in 1..=8 {
                let start = Instant::now();
                let mut e = d.create_command_encoder(&Default::default());
                let field = g.sample(&mut e, grid, &source).unwrap();
                submit(e);
                let sampled = Instant::now();
                let mut e = d.create_command_encoder(&Default::default());
                let mut build = g
                    .begin_build(&mut e, &field, &chunks, revision)
                    .unwrap()
                    .publish_as_ready();
                let mut slices = 0;
                loop {
                    let state = build.step(&mut e, 3).unwrap();
                    if state == BuildProgress::Waiting {
                        std::thread::yield_now();
                        continue;
                    }
                    slices += 1;
                    submit(e);
                    if state == BuildProgress::Finished {
                        break;
                    }
                    e = d.create_command_encoder(&Default::default());
                }
                let built = Instant::now();
                let mut e = d.create_command_encoder(&Default::default());
                let mut inputs = Vec::new();
                for c in &chunks {
                    let k = c.key();
                    let neighbours = chunks
                        .iter()
                        .filter(|n| {
                            let a = n.key();
                            a != k && a.x.abs_diff(k.x) <= 1 && a.z.abs_diff(k.z) <= 1
                        })
                        .collect::<Vec<_>>();
                    inputs.push(ClassificationInput {
                        chunk: c,
                        neighbours,
                        margins: Vec::new(),
                        parent: None,
                    });
                }
                let tags = g.classify_batch(&mut e, &inputs).unwrap();
                submit(e);
                let done = Instant::now();
                if revision > 1 {
                    for (v, dt) in
                        times
                            .iter_mut()
                            .zip([sampled - start, built - sampled, done - built])
                    {
                        v.push(dt.as_secs_f64() * 1000.);
                    }
                }
                // Readbacks are outside timed sections. Each attempt must
                // publish. Fingerprint only live data in deterministic order.
                let mut hash = 0xcbf29ce484222325u64;
                let mut faces = 0;
                let mut passes = 0;
                let mut current = Vec::new();
                for (c, t) in chunks.iter().zip(tags) {
                    if revision == 8 && (capture.is_some() || previous.is_some()) {
                        let mut e = d.create_command_encoder(&Default::default());
                        let hits = g.query(&mut e, c, &points).unwrap();
                        let masks = g.tag_points(&mut e, &t, &points).unwrap();
                        submit(e);
                        let data = read(&d, &q, &hits);
                        let words = read(&d, &q, &masks);
                        for (hit, word) in
                            bytemuck::cast_slice::<_, procgena_terrain_gpu::Hit>(&data)
                                .iter()
                                .zip(words.as_chunks::<4>().0)
                        {
                            assert_eq!(hit.revision, revision);
                            current.push((hit.height, u32::from_le_bytes(*word)));
                        }
                    }
                    let info = bytemuck::pod_read_unaligned::<Info>(&read(&d, &q, c.info()));
                    assert_eq!(info.committed.revision, revision, "{info:?}");
                    let r = info.committed;
                    faces += r.faces;
                    passes += r.passes;
                    for (b, len) in [
                        (c.indices(), r.faces * 12),
                        (c.vertices(), r.vertices * 32),
                        (t.faces(), r.faces * 4),
                    ] {
                        for &v in &read(&d, &q, b)[..len as usize] {
                            hash = (hash ^ u64::from(v)).wrapping_mul(0x100000001b3);
                        }
                    }
                }
                if revision == 8 {
                    if let Some(out) = capture.as_mut() {
                        for (height, tags) in &current {
                            out.write_all(&height.to_le_bytes()).unwrap();
                            out.write_all(&tags.to_le_bytes()).unwrap();
                        }
                    }
                    if let Some(patches) = previous.as_mut() {
                        eprint!("{name} L{level}");
                        compare_sites(
                            patches.next().unwrap(),
                            &current,
                            bytemuck::cast_slice(&read(&d, &q, field.heights())),
                            field.stride() as usize,
                        );
                    }
                }
                let shape = (faces, passes, slices, hash);
                assert_eq!(*reference.get_or_insert(shape), shape);
            }
            if let Some(out) = capture.as_mut() {
                out.flush().unwrap();
            }
            let medians = times.map(|mut v| {
                v.sort_by(f64::total_cmp);
                v[v.len() / 2]
            });
            let (faces, passes, slices, hash) = reference.unwrap();
            eprintln!(
                "{name} 16 tiles L{level} median ms (n=7) sample={:.3} build={:.3} classify={:.3} faces={faces} passes={passes} slices={slices} hash={hash:016x}",
                medians[0], medians[1], medians[2]
            );
        }
    }
}

// A count, not a ground-truth detector. The minimum depth at these
// levels is comparable to the maximum permitted mesh residual.
#[test]
#[ignore = "manual classification diagnostic on a compute adapter"]
fn plains_incisions() {
    use procgena_terrain_gpu::{ContextGrid, TerrainTags};
    let adapter = block_on(wgpu::Instance::default().request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let g = Generator::new(&d).unwrap();
    for level in [0, 1] {
        for seed in [1, 2718] {
            let grid = Grid {
                first: ChunkKey::new(-2, -2, level),
                width: 4,
                depth: 4,
            };
            let source = Source::new(TerrainPreset::plains().terrain.clone(), seed);
            let mut e = d.create_command_encoder(&Default::default());
            let field = g.sample(&mut e, grid, &source).unwrap();
            let chunks: Vec<_> = (0..16)
                .map(|i| Chunk::new(&d, ChunkKey::new(i % 4 - 2, i / 4 - 2, level)))
                .collect();
            let mut job = g.begin_build(&mut e, &field, &chunks, 1).unwrap();
            assert_eq!(job.step(&mut e, u32::MAX).unwrap(), BuildProgress::Finished);
            let inputs = chunks
                .iter()
                .map(|c| {
                    let k = c.key();
                    let neighbours = chunks
                        .iter()
                        .filter(|n| {
                            let a = n.key();
                            a != k && a.x.abs_diff(k.x) <= 1 && a.z.abs_diff(k.z) <= 1
                        })
                        .collect();
                    ClassificationInput {
                        chunk: c,
                        neighbours,
                        margins: Vec::new(),
                        parent: None,
                    }
                })
                .collect::<Vec<_>>();
            let tags = g.classify_batch(&mut e, &inputs).unwrap();
            q.submit([e.finish()]);
            let mut count = 0;
            let mut supported = 0;
            for t in tags {
                let context =
                    bytemuck::pod_read_unaligned::<ContextGrid>(&read(&d, &q, t.contexts()));
                assert_eq!(context.revisions[4], 1);
                for word in context.cells {
                    if word & TerrainTags::PENDING == 0 {
                        supported += 1;
                        if word & TerrainTags::GULLY != 0 {
                            count += 1;
                        }
                    }
                }
            }
            assert_eq!(supported, 3600);
            eprintln!("Plains L{level} seed {seed}: {count} gully cells / {supported} supported");
        }
    }
}
