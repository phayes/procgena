use futures_lite::future::block_on;
use glam::DVec2;
use procgena_terrain::{
    ChunkKey, Convergence, Elevation, RegionGraph, RegionId, RegionSpec, StitchedWorld,
    TerrainGenerator, TerrainPreset, WorldTerrain, WorldTerrainOptions,
};
use procgena_terrain_gpu::{
    Border, Chunk, Generator, Grid, Hit, Info, Neighbourhood, Source, Vertex,
};
use wgpu::util::DeviceExt;
use wgpu::{Buffer, BufferUsages as U, Device, Queue};

fn setup() -> (Device, Queue, Generator) {
    let adapter = block_on(wgpu::Instance::default().request_adapter(&Default::default())).unwrap();
    eprintln!(
        "{} {:?}",
        adapter.get_info().name,
        adapter.get_info().backend
    );
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let g = Generator::new(&d).unwrap();
    (d, q, g)
}

fn read<T: bytemuck::Pod>(d: &Device, q: &Queue, b: &Buffer) -> Vec<T> {
    let staging = d.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: b.size(),
        usage: U::COPY_DST | U::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = d.create_command_encoder(&Default::default());
    enc.copy_buffer_to_buffer(b, 0, &staging, 0, b.size());
    q.submit([enc.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    staging
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
    d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    rx.recv().unwrap().unwrap();
    bytemuck::cast_slice(&staging.get_mapped_range(..).unwrap()).to_vec()
}

#[test]
#[ignore = "requires a compute adapter"]
fn signed_hash_vectors() {
    let (d, q, _) = setup();
    let cells = [
        [-1, -1],
        [-1, 0],
        [0, -1],
        [0, 0],
        [i32::MIN, i32::MAX],
        [i32::MAX, i32::MIN],
        [123, -456],
    ];
    // Frozen outputs from Procgena's original i64 fold and PCG3D for seed 2718.
    let expected = [
        0xa51532eb, 0x057c4588, 0xd3561837, 0x21138da7, 0x24215da3, 0xf61728c4, 0x60a19830,
    ];
    let buffer = vectors(
        &d,
        &q,
        &cells,
        cells.len() as u32,
        wgpu::include_wgsl!(concat!(env!("OUT_DIR"), "/hash_check.wgsl")),
    );
    let words = read::<[u32; 2]>(&d, &q, &buffer);
    assert_eq!(words.iter().map(|c| c[0]).collect::<Vec<_>>(), expected);
}

#[test]
#[ignore = "requires a compute adapter"]
fn source_fidelity() {
    let (d, q, g) = setup();
    let mut cases = Vec::new();
    for preset in TerrainPreset::all() {
        for seed in [1, 2718] {
            let src = Source::new(preset.terrain.clone(), seed);
            for level in [0, 3, 6] {
                let far = (10_000_000 / 64) >> level;
                for (x, z) in [
                    (0, 0),
                    (-1, -1),
                    (-64, 32),
                    (48, 87),
                    (-far, far),
                    (far, -far),
                ] {
                    cases.push((ChunkKey::new(x, z, level), src.clone()));
                }
            }
        }
    }
    let mut custom = Source::new(TerrainPreset::mountains().terrain.clone(), 71);
    custom.world_seed = 901;
    custom.terrain.base.mountains.coverage = 0.3125;
    custom.terrain.base.hills.wavelength *= 1.75;
    custom.terrain.base.swells.height *= 1.5;
    custom.elevation.continents.wavelength *= 1.75;
    custom.elevation.tilt = DVec2::new(-0.002, 0.003);
    custom.elevation.bumps.push(procgena_terrain::HeightBump {
        centre: DVec2::new(35., 24.),
        radius: 55.,
        height: -0.22,
    });
    cases.push((ChunkKey::new(0, 0, 0), custom));
    let mut worst = 0f32;
    let mut worst_e = 0f32;
    let mut slope = 0f32;
    for (key, src) in &cases {
        let e = Elevation::new(src.elevation.clone(), src.world_seed).unwrap();
        let cpu = TerrainGenerator::new(src.terrain.clone())
            .unwrap()
            .with_elevation(e.clone());
        let mut enc = d.create_command_encoder(&Default::default());
        let field = g.sample(&mut enc, Grid::single(*key), src).unwrap();
        q.submit([enc.finish()]);
        let h = read::<[f32; 2]>(&d, &q, field.heights());
        assert_eq!(h.len(), 67 * 67);
        let mut previous = 0.;
        for (i, [ground, elevation]) in h.into_iter().enumerate() {
            let p =
                key.min_corner() + (DVec2::new((i % 67) as f64, (i / 67) as f64) - 1.) * key.step();
            let delta = ground - cpu.natural_height(p);
            assert!(delta.is_finite() && elevation.is_finite());
            worst = worst.max(delta.abs());
            worst_e = worst_e.max((elevation - e.height(p)).abs());
            if i % 67 != 0 {
                slope = slope.max((delta - previous).abs() / key.step() as f32);
            }
            previous = delta;
        }
    }
    eprintln!(
        "{} samples, max height {worst} m, elevation {worst_e} m, X slope {slope}",
        cases.len() * 4489
    );
    assert!(worst < 0.01 && worst_e < 0.001 && slope < 0.01);
}

#[test]
#[ignore = "requires a compute adapter"]
fn mountain_mesh_and_atomic_rebuild() {
    let (d, q, g) = setup();
    let mut encoder = d.create_command_encoder(&Default::default());
    let key = ChunkKey::new(0, 0, 0);
    let source = Source::new(TerrainPreset::mountains().terrain.clone(), 1);
    let field = g.sample(&mut encoder, Grid::single(key), &source).unwrap();
    let chunk = Chunk::new(&d, key);
    g.build(&mut encoder, &field, &chunk, 1).unwrap();
    q.submit([encoder.finish()]);
    let info = read::<Info>(&d, &q, chunk.info())[0];
    eprintln!("{info:?}");
    let heights = read::<[f32; 2]>(&d, &q, field.heights());
    let oracle = TerrainGenerator::new(source.terrain.clone())
        .unwrap()
        .with_elevation(Elevation::new(source.elevation.clone(), 1).unwrap());
    let mut worst = 0f32;
    for (i, h) in heights.iter().enumerate() {
        assert!(h[0].is_finite());
        let p = DVec2::new((i % 67) as f64 - 1., (i / 67) as f64 - 1.);
        worst = worst.max((h[0] - oracle.natural_height(p)).abs());
    }
    eprintln!("max error {worst}");
    assert!(worst < 0.01);
    assert_eq!(info.committed.status, 2);
    let snapshot = snapshot(&d, &q, &chunk);
    audit(&snapshot, &heights, 67, 68, 1.);
    let mut points = vec![
        [1.25f32, 4.5],
        [44.5, 37.25],
        [64., 20.25],
        [0., 0.],
        [-1., 32.],
    ];
    let mut expected_edges = Vec::new();
    for face in snapshot.ids.as_chunks::<3>().0 {
        for edge in [(0, 1), (1, 2), (2, 0)] {
            let a = snapshot.v[face[edge.0] as usize].position;
            let b = snapshot.v[face[edge.1] as usize].position;
            for t in [0.5, 0.336375] {
                points.push([a[0] + (b[0] - a[0]) * t, a[2] + (b[2] - a[2]) * t]);
                expected_edges.push(a[1] + (b[1] - a[1]) * t);
            }
        }
    }
    let inputs = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&points),
        usage: U::STORAGE,
    });
    let mut enc = d.create_command_encoder(&Default::default());
    let changed = Source::new(source.terrain.clone(), 2718);
    let new_field = g.sample(&mut enc, Grid::single(key), &changed).unwrap();
    g.build_bounded(&mut enc, &new_field, &chunk, 2, 1).unwrap();
    let hits = g.query(&mut enc, &chunk, &inputs).unwrap();
    q.submit([enc.finish()]);
    let failed = read::<Info>(&d, &q, chunk.info())[0];
    assert_eq!(failed.attempt.revision, 2);
    assert_ne!(failed.attempt.status, 2);
    assert_eq!(failed.committed.revision, 1);
    let results = read::<Hit>(&d, &q, &hits);
    assert_eq!(results.len(), points.len());
    for (i, &p) in points.iter().take(4).enumerate() {
        let expected = snapshot.height(p);
        assert_eq!(results[i].revision, 1);
        assert!((results[i].height - expected).abs() < 0.0001);
        assert!(results[i].normal[1] > 0.);
    }
    assert_eq!(results[4].revision, 0);
    for (hit, expected) in results[5..].iter().zip(expected_edges) {
        assert_eq!(hit.revision, 1);
        assert!((hit.height - expected).abs() < 0.001);
    }
    let mut enc = d.create_command_encoder(&Default::default());
    g.build(&mut enc, &new_field, &chunk, 3).unwrap();
    g.build(&mut enc, &field, &chunk, 1).unwrap();
    q.submit([enc.finish()]);
    let current = read::<Info>(&d, &q, chunk.info())[0];
    assert_eq!(current.committed.revision, 3);
    assert_eq!(current.attempt.status, 10);
    // The origin has zero gradient-noise displacement for every seed.
    // Compare the far corner to the independently seeded reference.
    let next = TerrainGenerator::new(changed.terrain)
        .unwrap()
        .with_elevation(Elevation::new(changed.elevation, 2718).unwrap());
    let expected = next.natural_height(DVec2::splat(64.));
    let far = read::<Vertex>(&d, &q, chunk.vertices())
        .into_iter()
        .find(|v| v.sample_id == 4224)
        .unwrap();
    assert!((expected - far.position[1]).abs() < 0.01);
    assert!((expected - snapshot.height([64., 64.])).abs() > 1.);
}

#[test]
#[ignore = "requires a compute adapter"]
fn sliced_mountain_build_matches_the_full_mesh_and_can_be_cancelled() {
    use procgena_terrain_gpu::BuildProgress;
    let (d, q, g) = setup();
    let key = ChunkKey::new(0, 0, 4);
    let source = Source::new(TerrainPreset::mountains().terrain.clone(), 1);
    let mut enc = d.create_command_encoder(&Default::default());
    let grid = Grid {
        first: ChunkKey::new(-2, -2, 4),
        width: 4,
        depth: 8,
    };
    let field = g.sample(&mut enc, grid, &source).unwrap();
    let chunks: Vec<_> = (0..32)
        .map(|i| Chunk::new(&d, ChunkKey::new(i % 4 - 2, i / 4 - 2, 4)))
        .collect();
    let resident = &chunks[10];
    let reference = Chunk::new(&d, key);
    let mut job = g
        .begin_build(&mut enc, &field, &chunks, 1)
        .unwrap()
        .publish_as_ready();
    let mut early = false;
    assert_eq!(job.step(&mut enc, 1).unwrap(), BuildProgress::Advanced);
    assert_eq!(job.step(&mut enc, 1).unwrap(), BuildProgress::Waiting);
    // The single-submit path must not overwrite a paused job's scratch.
    g.build(&mut enc, &field, &reference, 1).unwrap();
    q.submit([enc.finish()]);
    let full = snapshot(&d, &q, &reference);
    assert_eq!(read::<Info>(&d, &q, resident.info())[0].draw, [0; 5]);
    for i in 0..1024 {
        let mut enc = d.create_command_encoder(&Default::default());
        let progress = job.step(&mut enc, 1 + i % 4).unwrap();
        assert_ne!(progress, BuildProgress::Waiting);
        q.submit([enc.finish()]);
        d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        if progress == BuildProgress::Finished {
            assert_eq!(job.recorded_slots(), u32::MAX);
            break;
        }
        if !early && job.recorded_slots() != 0 {
            let slot = job.recorded_slots().trailing_zeros() as usize;
            assert_eq!(
                read::<Info>(&d, &q, chunks[slot].info())[0]
                    .committed
                    .revision,
                1
            );
            let waiting = job.recorded_slots().trailing_ones() as usize;
            assert_eq!(
                read::<Info>(&d, &q, chunks[waiting].info())[0]
                    .committed
                    .revision,
                0
            );
            assert_capture(&d, &q, &g, &chunks[slot]);
            early = true;
        }
    }
    assert!(
        early,
        "mixed mountain batch should publish individual slots"
    );
    let heights = read::<[f32; 2]>(&d, &q, field.heights());
    let stride = field.stride() as usize;
    let meshes: Vec<_> = chunks.iter().map(|c| snapshot(&d, &q, c)).collect();
    for (i, m) in meshes.iter().enumerate() {
        let offset = 1 + 64 * (i % 4) + (1 + 64 * (i / 4)) * stride;
        audit(m, &heights, stride, offset, 16.);
        if i % 4 != 0 {
            assert_eq!(meshes[i - 1].edge(0, 1024.), m.edge(0, 0.));
        }
        if i >= 4 {
            assert_eq!(meshes[i - 4].edge(2, 1024.), m.edge(2, 0.));
        }
    }
    for c in &chunks {
        assert_capture(&d, &q, &g, c);
    }
    // Cells adjacent to the common edge need two columns from the
    // opposite mesh. Compare the squared gradient on both sides.
    let mut enc = d.create_command_encoder(&Default::default());
    for (i, j, columns) in [(10, 11, [14, 15]), (11, 10, [0, 1])] {
        let tags = g
            .classify(&mut enc, &chunks[i], &[&chunks[j]], None)
            .unwrap();
        q.submit([enc.finish()]);
        enc = d.create_command_encoder(&Default::default());
        let obs = read::<procgena_terrain_gpu::TagMeasures>(&d, &q, tags.measures());
        let h = |x: i32, z: i32| {
            let tile = if (0..16).contains(&x) { i } else { j };
            meshes[tile].height([32. + 64. * x.rem_euclid(16) as f32, 32. + 64. * z as f32])
        };
        for z in 2..14 {
            for x in columns {
                let gx = (h(x + 1, z) - h(x - 1, z)) / 128.;
                let gz = (h(x, z + 1) - h(x, z - 1)) / 128.;
                assert!((obs[(x + 16 * z) as usize].slope2 - gx * gx - gz * gz).abs() < 0.001);
                let u = (h(x + 2, z) - 2. * h(x, z) + h(x - 2, z)) / 16384.;
                let v = (h(x, z + 2) - 2. * h(x, z) + h(x, z - 2)) / 16384.;
                let m = obs[(x + 16 * z) as usize];
                assert!((m.convex + m.concave + u + v).abs() < 1e-6);
            }
        }
    }
    let actual = &meshes[10];
    assert_eq!(actual.ids, full.ids);
    assert_eq!(
        bytemuck::cast_slice::<_, u8>(&actual.v),
        bytemuck::cast_slice::<_, u8>(&full.v)
    );
    assert_eq!(actual.error, full.error);
    let mut enc = d.create_command_encoder(&Default::default());
    let mut cancelled = g.begin_build(&mut enc, &field, &chunks, 2).unwrap();
    cancelled.step(&mut enc, 1).unwrap();
    q.submit([enc.finish()]);
    drop(cancelled);
    let info = read::<Info>(&d, &q, resident.info())[0];
    assert_eq!(info.committed.revision, 1);
    assert_eq!(info.attempt.revision, 1);
}

struct Mesh {
    v: Vec<Vertex>,
    ids: Vec<u32>,
    error: f32,
}

fn snapshot(d: &Device, q: &Queue, c: &Chunk) -> Mesh {
    let info = read::<Info>(d, q, c.info())[0];
    let r = info.committed;
    assert_eq!(r.status, 2, "{info:?}");
    assert_eq!(info.draw, [3 * r.faces, 1, 0, 0, 0]);
    assert!((4..=4096).contains(&r.vertices));
    let mut v = read::<Vertex>(d, q, c.vertices());
    let mut ids = read::<u32>(d, q, c.indices());
    v.truncate(r.vertices as usize);
    ids.truncate(3 * r.faces as usize);
    Mesh {
        v,
        ids,
        error: r.max_error,
    }
}

impl Mesh {
    fn height(&self, p: [f32; 2]) -> f32 {
        for ids in self.ids.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|i| glam::Vec3::from(self.v[ids[i] as usize].position));
            let n = (b - a).cross(c - a);
            let q = glam::Vec3::new(p[0], 0., p[1]);
            if [(a, b), (b, c), (c, a)]
                .iter()
                .all(|&(x, y)| (y - x).cross(q - x).y >= 0.)
            {
                return (a - q).dot(n) / n.y;
            }
        }
        panic!("no triangle at {p:?}")
    }

    fn edge(&self, axis: usize, value: f32) -> Vec<[u32; 6]> {
        let mut points: Vec<_> = self
            .v
            .iter()
            .filter(|v| v.position[axis] == value)
            .map(|v| {
                [
                    v.position[2 - axis],
                    v.position[1],
                    v.normal[0],
                    v.normal[1],
                    v.normal[2],
                    v.elevation,
                ]
                .map(f32::to_bits)
            })
            .collect();
        points.sort_unstable();
        assert!(points.len() >= 5);
        points
    }
}

fn audit(mesh: &Mesh, field: &[[f32; 2]], stride: usize, offset: usize, step: f32) {
    // Every interior diagonal needs the local Delaunay property, even
    // when a flip changed only one face of the pair. Check this directly
    // in signed integer lattice coordinates, independently of the GPU.
    let mut opposite = std::collections::BTreeMap::new();
    let point = |v: u32| {
        let id = i64::from(mesh.v[v as usize].sample_id);
        glam::I64Vec2::new(id % 65, id / 65)
    };
    let mut covered = vec![false; 65 * 65];
    let mut total = 0.;
    let mut worst = 0f64;
    let mut present = [false; 65 * 65];
    for v in &mesh.v {
        let used = &mut present[v.sample_id as usize];
        assert!(!*used, "duplicate probe {}", v.sample_id);
        *used = true;
        let i = v.sample_id as usize;
        let row = offset + i / 65 * stride + i % 65;
        assert_eq!(
            v.position,
            [
                (i % 65) as f32 * step,
                field[row][0],
                (i / 65) as f32 * step
            ]
        );
        let normal = glam::Vec3::new(
            field[row - 1][0] - field[row + 1][0],
            2. * step,
            field[row - stride][0] - field[row + stride][0],
        )
        .normalize();
        assert!(normal.distance(v.normal.into()) < 1e-5);
    }
    for z in (0..=64).step_by(16) {
        for x in (0..=64).step_by(16) {
            assert!(present[z * 65 + x], "missing anchor ({x},{z})");
        }
    }
    for face in mesh.ids.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2]
            .map(|k| glam::DVec3::from(glam::Vec3::from(mesh.v[face[k] as usize].position)));
        let n = (b - a).cross(c - a);
        assert!(n.y > 0.);
        for i in 0..3 {
            let [u, v, w] = [0, 1, 2].map(|j| face[(i + j) % 3]);
            if let Some(d) = opposite.insert((u.min(v), u.max(v)), point(w)) {
                // Clockwise in XZ. A negative determinant puts d inside
                // the circumcircle and would require another edge flip.
                let [a, b, c] = [u, v, w].map(|k| point(k) - d);
                let det = a.length_squared() * b.perp_dot(c)
                    + b.length_squared() * c.perp_dot(a)
                    + c.length_squared() * a.perp_dot(b);
                assert!(det >= 0, "illegal diagonal {u}–{v}");
                if det == 0 {
                    // The chosen diagonal touches the first point in XZ order.
                    let key = |v: glam::I64Vec2| (v.x, v.y);
                    assert!(key(a).min(key(b)) < key(c).min((0, 0)), "wrong tie {u}–{v}");
                }
            }
        }
        total += n.y;
        for edge in [b - a, c - b, a - c] {
            assert!(edge.x * edge.x + edge.z * edge.z <= (32. * f64::from(step)).powi(2));
        }
        let low = a.min(b).min(c) / f64::from(step);
        let high = a.max(b).max(c) / f64::from(step);
        for z in low.z as usize..=high.z as usize {
            for x in low.x as usize..=high.x as usize {
                let h = field[offset + z * stride + x][0];
                assert!(h.is_finite());
                let p = glam::DVec3::new(
                    x as f64 * f64::from(step),
                    f64::from(h),
                    z as f64 * f64::from(step),
                );
                if [(a, b), (b, c), (c, a)]
                    .iter()
                    .all(|&(s, t)| (t - s).cross(p - s).y >= 0.)
                {
                    covered[z * 65 + x] = true;
                    worst = worst.max(((p - a).dot(n) / n.y).abs());
                }
            }
        }
    }
    assert_eq!(total, 8192. * f64::from(step).powi(2));
    assert!(covered.iter().all(|&p| p));
    assert!(worst <= 0.5 * f64::from(step));
    assert!((worst - f64::from(mesh.error)).abs() < 1e-4);
}

fn mixed(seed: u32) -> Source {
    let mut source = Source::new(TerrainPreset::plains().terrain.clone(), seed);
    let mut east = TerrainPreset::mountains().terrain.clone();
    east.default_seed = seed;
    source.border = Some(Border {
        east,
        meeting: -1.,
        polyline: [
            (-80., -800.),
            (-30., -320.),
            (60., -180.),
            (0., 0.),
            (-50., 95.),
            (20., 192.),
            (100., 800.),
        ]
        .map(|(x, z)| DVec2::new(x, z))
        .to_vec(),
    });
    source
}

#[test]
#[ignore = "requires a compute adapter"]
fn signed_layers_reflect_around_world_elevation_plus_offset() {
    let (d, q, g) = setup();
    for level in [0, 4] {
        let grid = Grid::single(ChunkKey::new(-1, 0, level));
        for layer in 0..3 {
            let sample = |height| {
                let mut src = Source::new(TerrainPreset::mountains().terrain.clone(), 1);
                src.elevation.tilt = DVec2::new(0.001, -0.001);
                let b = &mut src.terrain.base;
                b.elevation = -9.;
                b.swells.height = if layer == 0 { height } else { 0. };
                b.hills.height = if layer == 1 { height } else { 0. };
                b.mountains.height = if layer == 2 { height } else { 0. };
                b.mountains.coverage = 1.;
                let mut enc = d.create_command_encoder(&Default::default());
                let field = g.sample(&mut enc, grid, &src).unwrap();
                q.submit([enc.finish()]);
                read::<[f32; 2]>(&d, &q, field.heights())
            };
            let mut peak = 0f32;
            for ([up, e], [down, other_e]) in sample(100.).into_iter().zip(sample(-100.)) {
                assert_eq!(e, other_e);
                assert!((up + down - 2. * (e - 9.)).abs() < 0.0001);
                if layer == 2 {
                    assert!(down <= e - 9.);
                }
                peak = peak.max((down - (e - 9.)).abs());
            }
            assert!(peak > 1., "layer {layer} was inactive at L{level}");
        }
    }
}

#[test]
#[ignore = "requires a compute adapter"]
fn preview_extents_and_presets() {
    let (d, q, g) = setup();
    for name in ["plains", "rolling_hills", "mountains", "mixed"] {
        let source = if name == "mixed" {
            mixed(2718)
        } else {
            Source::new(TerrainPreset::named(name).unwrap().terrain.clone(), 1)
        };
        for level in 0..=3 {
            let mut enc = d.create_command_encoder(&Default::default());
            let grid = Grid {
                first: ChunkKey::new(-1, -1, level),
                width: 2,
                depth: 2,
            };
            let field = g.sample(&mut enc, grid, &source).unwrap();
            let chunks = [(-1, -1), (0, -1), (-1, 0), (0, 0)]
                .map(|(x, z)| Chunk::new(&d, ChunkKey::new(x, z, level)));
            for chunk in &chunks {
                g.build(&mut enc, &field, chunk, 1).unwrap();
            }
            q.submit([enc.finish()]);
            let heights = read::<[f32; 2]>(&d, &q, field.heights());
            eprintln!("{name} level {level}");
            audit_patch(
                &chunks.each_ref().map(|c| snapshot(&d, &q, c)),
                &heights,
                grid.first.step() as f32,
            );
        }
    }
}

fn audit_patch(meshes: &[Mesh], heights: &[[f32; 2]], step: f32) {
    let n = meshes.len().isqrt();
    let stride = 64 * n + 3;
    assert_eq!(meshes.len(), n * n);
    for (i, m) in meshes.iter().enumerate() {
        audit(
            m,
            heights,
            stride,
            stride + 1 + (i % n) * 64 + (i / n) * 64 * stride,
            step,
        );
        if i % n + 1 < n {
            assert_eq!(m.edge(0, 64. * step), meshes[i + 1].edge(0, 0.));
        }
        if i / n + 1 < n {
            assert_eq!(m.edge(2, 64. * step), meshes[i + n].edge(2, 0.));
        }
    }
}

#[test]
#[ignore = "requires a compute adapter"]
fn whole_region() {
    let (d, q, g) = setup();
    for (seed, level, inside, outside, inverted) in [
        (1, 4, "mountains", "plains", false),
        (2718, 5, "rolling_hills", "mountains", false),
        (31, 4, "plains", "plains", false),
        (31, 4, "mountains", "mountains", true),
    ] {
        let graph = RegionGraph::new(Default::default(), seed).unwrap();
        let key = graph.region_at(DVec2::ZERO);
        let mut src = Source::new(TerrainPreset::named(inside).unwrap().terrain.clone(), seed);
        if seed == 2718 {
            src.terrain.edges.stiffness = 3.;
        }
        if inverted {
            let b = &mut src.terrain.base;
            b.swells.height = -24.;
            b.hills.height = -8.;
            b.mountains.height = -250.;
        }
        let ring = Neighbourhood::new(
            &graph,
            key,
            TerrainPreset::named(outside).unwrap().terrain.clone(),
        );
        let grid = Grid {
            first: ChunkKey::new(-2, -2, level),
            width: 4,
            depth: 4,
        };
        let mut enc = d.create_command_encoder(&Default::default());
        let field = g.sample_region(&mut enc, grid, &src, &ring).unwrap();
        if inside == outside && !inverted {
            let plain = g.sample(&mut enc, grid, &src).unwrap();
            q.submit([enc.finish()]);
            assert_eq!(
                read::<[f32; 2]>(&d, &q, field.heights()),
                read::<[f32; 2]>(&d, &q, plain.heights())
            );
            continue;
        }
        let mut chunks = Vec::new();
        for z in -2..2 {
            for x in -2..2 {
                let c = Chunk::new(&d, ChunkKey::new(x, z, level));
                g.build(&mut enc, &field, &c, 1).unwrap();
                chunks.push(c);
            }
        }
        q.submit([enc.finish()]);
        let samples = read::<[f32; 2]>(&d, &q, field.heights());
        let step = grid.first.step();
        let meshes = chunks
            .iter()
            .map(|c| snapshot(&d, &q, c))
            .collect::<Vec<_>>();
        audit_patch(&meshes, &samples, step as f32);

        // Compare with independently built world regions, sampling the
        // whole map and placing extra probes around every mixed corner.
        let outer = ring.neighbours.clone();
        let world = WorldTerrain::new(
            WorldTerrainOptions {
                seed,
                ..Default::default()
            },
            std::sync::Arc::new(move |id: RegionId, _: DVec2, _: &Elevation| {
                if id == key.id() {
                    src.terrain.clone()
                } else {
                    outer.clone()
                }
            }),
        )
        .unwrap();
        let mut worst = 0f32;
        let mut at = DVec2::ZERO;
        let mut check = |x: i32, z: i32| {
            if x.abs() > 129 || z.abs() > 129 {
                return;
            }
            let p = DVec2::new(x.into(), z.into()) * step;
            let expected = world.terrain_at(p).unwrap().uncarved_height(p);
            let actual = samples[((z + 129) * 259 + x + 129) as usize][0];
            let diff = (expected - actual).abs();
            assert!(diff.is_finite());
            if diff > worst {
                worst = diff;
                at = p;
            }
        };
        for z in (-129..=129).step_by(6) {
            for x in (-129..=129).step_by(6) {
                check(x, z);
            }
        }
        for edge in &ring.centre().edges {
            for point in &edge.polyline {
                let a = (*point / step).round().as_ivec2();
                for z in a.y - 2..=a.y + 2 {
                    for x in a.x - 2..=a.x + 2 {
                        check(x, z);
                    }
                }
            }
        }
        eprintln!("{inside} in {outside} maximum error {worst} m at {at}");
        assert!(worst < 0.01);

        if seed == 1 {
            // Some of the regions influencing this corner only touch the
            // centre at one point. Probe both sides at metre resolution.
            assert!(ring.regions().len() > ring.centre().edges.len() + 1);
            let corner = ring
                .centre()
                .corners
                .iter()
                .find(|c| c.incident.len() >= 4)
                .unwrap();
            let lower = (corner.position / 64.).round().as_i64vec2() - glam::I64Vec2::ONE;
            let close = Grid {
                first: ChunkKey::new(lower.x, lower.y, 0),
                width: 2,
                depth: 2,
            };
            let mut enc = d.create_command_encoder(&Default::default());
            let centre = Source::new(TerrainPreset::mountains().terrain.clone(), seed);
            let field = g.sample_region(&mut enc, close, &centre, &ring).unwrap();
            q.submit([enc.finish()]);
            let near = read::<[f32; 2]>(&d, &q, field.heights());
            let terrains = corner
                .incident
                .iter()
                .map(|&id| world.terrain(id).unwrap())
                .collect::<Vec<_>>();
            let mut max = 0f32;
            for (i, sample) in near.iter().enumerate() {
                let p = close.first.min_corner()
                    + DVec2::new((i % 131) as f64 - 1., (i / 131) as f64 - 1.);
                let owner = terrains.iter().find(|t| t.region().boundary.contains(p));
                let terrain = owner
                    .cloned()
                    .unwrap_or_else(|| world.terrain_at(p).unwrap());
                let error = (sample[0] - terrain.uncarved_height(p)).abs();
                assert!(error.is_finite());
                max = max.max(error);
            }
            eprintln!("four-way corner maximum error {max} m");
            assert!(max < 0.01);
        }
    }
}

#[test]
#[ignore = "requires a compute adapter"]
fn neighbourhood_rejects_conflicting_or_invalid_settings() {
    let (d, q, g) = setup();
    let grid = Grid::single(ChunkKey::new(0, 0, 0));
    let graph = RegionGraph::new(Default::default(), 1).unwrap();
    let mut ring = Neighbourhood::new(
        &graph,
        graph.region_at(DVec2::ZERO),
        TerrainPreset::rolling_hills().terrain.clone(),
    );
    let mut enc = d.create_command_encoder(&Default::default());
    let mut source = mixed(1);
    assert!(g.sample_region(&mut enc, grid, &source, &ring).is_err());
    source.border = None;
    ring.meeting = f32::NAN;
    assert!(g.sample_region(&mut enc, grid, &source, &ring).is_err());
    ring.meeting = 0.;
    let field = g.sample_region(&mut enc, grid, &source, &ring).unwrap();
    q.submit([enc.finish()]);
    let heights = read::<[f32; 2]>(&d, &q, field.heights());
    assert!(heights.iter().all(|pair| pair[0].is_finite()));
    assert!(heights.iter().any(|pair| pair[0] != pair[1]));
}

fn stitched(source: &Source) -> StitchedWorld {
    let edge = source.border.as_ref().unwrap();
    let poly = &edge.polyline;
    let mut west = poly.clone();
    west.extend([DVec2::new(-900., 800.), DVec2::new(-900., -800.)]);
    let mut east: Vec<_> = poly.iter().rev().copied().collect();
    east.extend([DVec2::new(900., -800.), DVec2::new(900., 800.)]);
    StitchedWorld::build(
        vec![
            RegionSpec {
                id: RegionId(1),
                polygon: west,
                options: source.terrain.clone(),
            },
            RegionSpec {
                id: RegionId(2),
                polygon: east,
                options: edge.east.clone(),
            },
        ],
        &Convergence {
            meeting: edge.meeting,
        },
        &Elevation::new(source.elevation.clone(), source.world_seed).unwrap(),
    )
    .unwrap()
}

#[test]
#[ignore = "requires a compute adapter"]
fn near_border_agrees_with_reference() {
    let (d, q, g) = setup();
    let key = ChunkKey::new(0, 0, 0);
    // At this distance the unscaled f32 weight 1 / distance^16 overflows.
    // The two signs put the same column on opposite sides of the boundary.
    for x in [-0.0001, 0., 0.0001] {
        let mut src = mixed(2718);
        src.terrain.edges.stiffness = 3.;
        let edge = src.border.as_mut().unwrap();
        edge.polyline = vec![DVec2::new(x, -800.), DVec2::new(x, 800.)];
        let oracle = stitched(&src);
        let mut encoder = d.create_command_encoder(&Default::default());
        let field = g.sample(&mut encoder, Grid::single(key), &src).unwrap();
        q.submit([encoder.finish()]);
        let samples = read::<[f32; 2]>(&d, &q, field.heights());
        for z in 0..=64 {
            let p = DVec2::new(0., z as f64);
            let h = samples[(z + 1) * 67 + 1][0];
            let expected = oracle.owner(p).unwrap().uncarved_height(p);
            assert!(
                (h - expected).abs() < 0.01,
                "border {x}, z {z}, height {h}, expected {expected}"
            );
        }
    }
}

#[test]
#[ignore = "requires a compute adapter"]
fn fine_seed_and_mixed_borders() {
    let (d, q, g) = setup();
    let plains = Source::new(TerrainPreset::plains().terrain.clone(), 1);
    for level in [0, 1] {
        let mut enc = d.create_command_encoder(&Default::default());
        let key = ChunkKey::new(0, 0, level);
        let flat = Chunk::new(&d, key);
        let field = g.sample(&mut enc, Grid::single(key), &plains).unwrap();
        // A smooth patch with all anchors in its seed fits one batch.
        g.build_bounded(&mut enc, &field, &flat, 1, 1).unwrap();
        q.submit([enc.finish()]);
        let mesh = snapshot(&d, &q, &flat);
        assert_eq!((mesh.v.len(), mesh.ids.len() / 3), (25, 32));
        audit_patch(&[mesh], &read(&d, &q, field.heights()), key.step() as f32);

        let mut enc = d.create_command_encoder(&Default::default());
        let grid = Grid {
            first: ChunkKey::new(-1, -1, level),
            width: 2,
            depth: 2,
        };
        let field = g.sample(&mut enc, grid, &mixed(2718)).unwrap();
        let chunks = [(-1, -1), (0, -1), (-1, 0), (0, 0)]
            .map(|(x, z)| Chunk::new(&d, ChunkKey::new(x, z, level)));
        let mut job = g.begin_build(&mut enc, &field, &chunks, 1).unwrap();
        loop {
            let status = job.step(&mut enc, 3).unwrap();
            assert_ne!(status, procgena_terrain_gpu::BuildProgress::Waiting);
            q.submit([enc.finish()]);
            d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            if status == procgena_terrain_gpu::BuildProgress::Finished {
                break;
            }
            enc = d.create_command_encoder(&Default::default());
        }
        let meshes = chunks.each_ref().map(|c| snapshot(&d, &q, c));
        audit_patch(&meshes, &read(&d, &q, field.heights()), key.step() as f32);
    }
}

#[test]
#[ignore = "requires a compute adapter"]
fn four_chunks() {
    let (d, q, g) = setup();
    let mut enc = d.create_command_encoder(&Default::default());
    let grid = Grid {
        first: ChunkKey::new(-1, -1, 3),
        width: 2,
        depth: 2,
    };
    let source = mixed(1);
    let field = g.sample(&mut enc, grid, &source).unwrap();
    let chunks =
        [(-1, -1), (0, -1), (-1, 0), (0, 0)].map(|(x, z)| Chunk::new(&d, ChunkKey::new(x, z, 3)));
    for chunk in &chunks {
        g.build(&mut enc, &field, chunk, 1).unwrap();
    }
    q.submit([enc.finish()]);
    let info = chunks.each_ref().map(|c| read::<Info>(&d, &q, c.info())[0]);
    for i in &info {
        eprintln!("{i:?}");
    }
    let oracle = stitched(&source);
    let heights = read::<[f32; 2]>(&d, &q, field.heights());
    let mut worst = 0f32;
    let mut pos = DVec2::ZERO;
    assert_eq!(heights.len(), 131 * 131);
    for (i, h) in heights.iter().enumerate() {
        assert!(h[0].is_finite());
        let p =
            grid.first.min_corner() + DVec2::new((i % 131) as f64 - 1., (i / 131) as f64 - 1.) * 8.;
        let error = (h[0] - oracle.owner(p).unwrap().uncarved_height(p)).abs();
        if error > worst {
            worst = error;
            pos = p;
        }
    }
    eprintln!("mixed field max error {worst} at {pos}");
    assert!(worst < 0.01);
    assert!(info.iter().all(|i| i.committed.status == 2));
    let meshes = chunks.each_ref().map(|chunk| snapshot(&d, &q, chunk));
    audit_patch(&meshes, &heights, 8.);
    let mut enc = d.create_command_encoder(&Default::default());
    for c in chunks.iter().rev() {
        g.build(&mut enc, &field, c, 2).unwrap();
    }
    q.submit([enc.finish()]);
    for (c, m) in chunks.iter().zip(meshes.iter()) {
        let again = snapshot(&d, &q, c);
        assert_eq!(read::<Info>(&d, &q, c.info())[0].committed.revision, 2);
        assert_eq!(m.ids, again.ids);
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(&m.v),
            bytemuck::cast_slice::<_, u8>(&again.v)
        );
    }
    let mut enc = d.create_command_encoder(&Default::default());
    let single = Grid::single(chunks[1].key());
    // Request the shared polyline in the opposite direction on a cold build.
    let mut reverse = source.clone();
    reverse.border.as_mut().unwrap().polyline.reverse();
    let field = g.sample(&mut enc, single, &reverse).unwrap();
    let cold = Chunk::new(&d, single.first);
    g.build(&mut enc, &field, &cold, 1).unwrap();
    q.submit([enc.finish()]);
    let again = snapshot(&d, &q, &cold);
    assert_eq!(again.ids, meshes[1].ids);
    assert_eq!(
        bytemuck::cast_slice::<_, u8>(&again.v),
        bytemuck::cast_slice::<_, u8>(&meshes[1].v)
    );
}

#[test]
#[ignore = "requires a compute adapter"]
fn classification_matches_projection_and_tracks_publication() {
    use procgena_terrain_gpu::{ContextGrid, TagMeasures, TerrainTags as T};
    let (d, q, g) = setup();
    let mut e = d.create_command_encoder(&Default::default());
    let key = ChunkKey::new(-1, 0, 0);
    let source = Source::new(TerrainPreset::mountains().terrain.clone(), 2718);
    let field = g.sample(&mut e, Grid::single(key), &source).unwrap();
    let chunk = Chunk::new(&d, key);
    g.build(&mut e, &field, &chunk, 2).unwrap();
    let tags = g.classify(&mut e, &chunk, &[], None).unwrap();
    let projected = g.classify_projected(&mut e, &chunk, &[], None).unwrap();
    let v = g.tag_vertices(&mut e, &chunk, &tags).unwrap();
    q.submit([e.finish()]);
    let mesh = snapshot(&d, &q, &chunk);
    let grids = read::<ContextGrid>(&d, &q, tags.contexts());
    assert_eq!(grids[0].revisions, [0, 0, 0, 0, 2, 0, 0, 0, 0]);
    assert_eq!(grids[0].faces as usize, mesh.ids.len() / 3);
    assert_eq!(grids[0].vertices as usize, mesh.v.len());
    assert_eq!(grids, read::<ContextGrid>(&d, &q, projected.contexts()));
    let observations = read::<TagMeasures>(&d, &q, tags.measures());
    let reference = read::<TagMeasures>(&d, &q, projected.measures());
    let mut points = Vec::new();
    for z in 2..14 {
        for x in 2..14 {
            let i = z * 16 + x;
            let h =
                |dx: f32, dz: f32| mesh.height([x as f32 * 4. + 2. + dx, z as f32 * 4. + 2. + dz]);
            let gx = (h(4., 0.) - h(-4., 0.)) / 8.;
            let gz = (h(0., 4.) - h(0., -4.)) / 8.;
            assert!((observations[i].slope2 - gx * gx - gz * gz).abs() < 0.001);
            assert!((observations[i].relief - reference[i].relief).abs() < 0.001);
        }
    }
    for ids in mesh.ids.as_chunks::<3>().0 {
        let [a, b, c] = ids.map(|j| mesh.v[j as usize].position);
        points.push([(a[0] + b[0] + c[0]) / 3., (a[2] + b[2] + c[2]) / 3.]);
    }
    let mut e = d.create_command_encoder(&Default::default());
    let input = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        usage: U::STORAGE,
        contents: bytemuck::cast_slice(&points),
    });
    let at = g.tag_points(&mut e, &tags, &input).unwrap();
    g.build(&mut e, &field, &chunk, 1).unwrap();
    let stale = g.classify(&mut e, &chunk, &[], None).unwrap();
    g.build(&mut e, &field, &chunk, 3).unwrap();
    let invalid = g.tag_vertices(&mut e, &chunk, &tags).unwrap();
    q.submit([e.finish()]);
    assert_eq!(grids, read::<ContextGrid>(&d, &q, stale.contexts()));
    let faces = read::<T>(&d, &q, tags.faces());
    assert_eq!(&faces[..points.len()], read::<T>(&d, &q, &at));
    assert!(
        faces[..points.len()]
            .iter()
            .any(|t| t.local() != T::PENDING)
    );
    let vertices = read::<T>(&d, &q, &v);
    for (i, p) in mesh.v.iter().enumerate() {
        let cell = |t: f32| ((t / 4.) as usize).min(15);
        let expected = grids[0].cells[cell(p.position[0]) + 16 * cell(p.position[2])];
        assert_eq!(
            vertices[i].local() & !(T::SHEER_CLIFF | T::STEEP_CLIFF),
            expected
        );
    }
    assert!(
        read::<T>(&d, &q, &invalid)[..mesh.v.len()]
            .iter()
            .all(|t| t.local() == T::PENDING)
    );
}

#[test]
#[ignore = "requires a compute adapter"]
fn classification_transfers_across_independent_triangulations() {
    use procgena_terrain_gpu::{ContextGrid, TerrainTags as T};
    let (d, q, g) = setup();
    let key = ChunkKey::new(-1, -1, 3);
    let child = Chunk::new(&d, key);
    let parent = Chunk::new(&d, key.parent().unwrap());
    let mut e = d.create_command_encoder(&Default::default());
    let mountains = Source::new(TerrainPreset::mountains().terrain.clone(), 1);
    let field = g
        .sample(&mut e, Grid::single(parent.key()), &mountains)
        .unwrap();
    g.build(&mut e, &field, &parent, 1).unwrap();
    let root = g.classify(&mut e, &parent, &[], None).unwrap();
    q.submit([e.finish()]);
    let source = read::<ContextGrid>(&d, &q, root.contexts())[0];
    assert_eq!(source.revisions[4], 1);
    let mut topologies = Vec::new();
    let mut inherited_sites = Vec::new();
    let plains = Source::new(TerrainPreset::plains().terrain.clone(), 2);
    for (revision, terrain) in [(1, &plains), (2, &mountains)] {
        let mut e = d.create_command_encoder(&Default::default());
        let field = g.sample(&mut e, Grid::single(key), terrain).unwrap();
        g.build(&mut e, &field, &child, revision).unwrap();
        let tags = g.classify(&mut e, &child, &[], Some(&root)).unwrap();
        let sites = upload_grid_sites(&d);
        let words = g.tag_points(&mut e, &tags, &sites).unwrap();
        q.submit([e.finish()]);
        let mesh = snapshot(&d, &q, &child);
        let faces = read::<T>(&d, &q, tags.faces());
        let mut known = 0;
        // Evaluate the parent address independently in world metres.
        // The child covers [-512,0)² and the parent [-1024,0)².
        for (i, ids) in mesh.ids.as_chunks::<3>().0.iter().enumerate() {
            let axis = |a: usize| {
                let centre = ids
                    .iter()
                    .map(|&v| f64::from(mesh.v[v as usize].position[a]))
                    .sum::<f64>()
                    / 3.
                    - 512.;
                ((centre + 1024.) / 64.).floor() as usize
            };
            let expected = source.cells[axis(0) + 16 * axis(2)]
                & (T::RIDGE | T::VALLEY | T::PEAK | T::BASIN | T::CLIFF | T::PENDING);
            assert_eq!(faces[i].inherited(), expected);
            if expected != 0 && expected != T::PENDING {
                known += 1;
            }
        }
        assert!(known > 0);
        topologies.push(mesh.ids);
        inherited_sites.push(
            read::<T>(&d, &q, &words)
                .into_iter()
                .map(T::inherited)
                .collect::<Vec<_>>(),
        );
    }
    assert_ne!(topologies[0], topologies[1]);
    assert_eq!(inherited_sites[0], inherited_sites[1]);
}

fn upload_grid_sites(d: &Device) -> Buffer {
    let centres: Vec<_> = (0..256)
        .map(|i| [(i % 16) as f32 * 32. + 16., (i / 16) as f32 * 32. + 16.])
        .collect();
    d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        usage: U::STORAGE,
        contents: bytemuck::cast_slice(&centres),
    })
}

fn vectors(
    d: &Device,
    q: &Queue,
    cells: &[[i32; 2]],
    groups: u32,
    module: wgpu::ShaderModuleDescriptor<'_>,
) -> Buffer {
    let buffer = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(cells),
        usage: U::STORAGE | U::COPY_SRC,
    });
    let module = d.create_shader_module(module);
    let pipeline = d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        module: &module,
        entry_point: None,
        layout: None,
        cache: None,
        compilation_options: Default::default(),
    });
    let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    });
    let mut enc = d.create_command_encoder(&Default::default());
    let mut pass = enc.begin_compute_pass(&Default::default());
    pass.set_pipeline(&pipeline);
    pass.set_bind_group(0, &bind, &[]);
    pass.dispatch_workgroups(groups, 1, 1);
    drop(pass);
    q.submit([enc.finish()]);

    buffer
}

#[test]
#[ignore = "requires a compute adapter"]
fn bounded_predicates_match_wide_reference() {
    let (d, q, _) = setup();
    let mut random = 2718u32;
    let mut next = || {
        random = random.wrapping_mul(1664525).wrapping_add(1013904223);
        random
    };
    let mut data = Vec::new();
    for i in 0..4096 {
        match i {
            0 => data.extend([[0, 0], [64, 64], [0, 64], [64, 0]]),
            1 => data.extend([[64, 0], [0, 64], [0, 0], [64, 64]]),
            2 => data.extend([[0, 0], [1, 1], [2, 2], [64, 63]]),
            _ => {
                for _ in 0..4 {
                    data.push([(next() % 65) as i32, (next() % 65) as i32]);
                }
            }
        }
        if i % 5 == 0 {
            data.extend([[i32::MIN, i32::MIN], [i32::MIN, i32::MAX]]);
        } else {
            data.extend([
                [next() as i32, next() as i32],
                [next() as i32, next() as i32],
            ]);
        }
    }
    let b = vectors(
        &d,
        &q,
        &data,
        4096,
        wgpu::include_wgsl!(concat!(env!("OUT_DIR"), "/probe_check.wgsl")),
    );
    for (i, c) in read::<[i32; 2]>(&d, &q, &b)
        .as_chunks::<6>()
        .0
        .iter()
        .enumerate()
    {
        assert_eq!(c[0], [1, 1], "case {i}");
    }
}

fn assert_capture(d: &Device, q: &Queue, g: &Generator, c: &Chunk) {
    use procgena_terrain_gpu::TagMeasures;
    let mut enc = d.create_command_encoder(&Default::default());
    let a = g.classify(&mut enc, c, &[], None).unwrap();
    let b = g.classify_projected(&mut enc, c, &[], None).unwrap();
    q.submit([enc.finish()]);
    for (x, y) in read::<TagMeasures>(d, q, a.measures())
        .iter()
        .zip(read::<TagMeasures>(d, q, b.measures()))
    {
        assert!((x.relief - y.relief).abs() < 0.001 && (x.slope2 - y.slope2).abs() < 0.001);
        assert!((x.convex - y.convex).abs() < 1e-6 && (x.concave - y.concave).abs() < 1e-6);
    }
}
