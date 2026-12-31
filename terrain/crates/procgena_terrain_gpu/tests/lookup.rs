//! Batched ground lookups against a check of every triangle.
mod builtin;

use futures_lite::future::block_on;
use glam::{DVec2, DVec3, Vec3};
use procgena_terrain::ChunkKey;
use procgena_terrain::tin::{
    Cm, CmHeight, NumericProfile, TinChunk, TinIndex, TinTriangle, TinVertex,
};
use procgena_terrain_gpu::{
    Chunk, Generator, Grid, GroundLookup, Hit, Info, ResidentChunks, Source, Vertex,
};
use wgpu::util::DeviceExt;
use wgpu::{Buffer, BufferUsages as U, Device, Queue};

struct Gpu {
    device: Device,
    queue: Queue,
    generator: Generator,
}

impl Gpu {
    fn new() -> Self {
        let instance = wgpu::Instance::default();
        let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
        let generator = Generator::new(&device).unwrap();
        Self {
            device,
            queue,
            generator,
        }
    }

    fn read<T: bytemuck::Pod>(&self, buffer: &Buffer) -> Vec<T> {
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: buffer.size(),
            usage: U::COPY_DST | U::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(buffer, 0, &staging, 0, buffer.size());
        self.queue.submit([encoder.finish()]);
        staging
            .slice(..)
            .map_async(wgpu::MapMode::Read, |mapped| mapped.unwrap());
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        bytemuck::cast_slice(&staging.get_mapped_range(..).unwrap()).to_vec()
    }

    fn points(&self, points: &[[f32; 2]]) -> Buffer {
        self.device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(points),
                usage: U::STORAGE,
            })
    }

    /// Builds `chunk` from `source`, and looks `points` up in the same
    /// submission.
    fn build_and_query(
        &self,
        source: &Source,
        chunk: &Chunk,
        revision: u32,
        points: &[[f32; 2]],
    ) -> Vec<Hit> {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let field = self
            .generator
            .sample(&mut encoder, Grid::single(chunk.key()), source)
            .unwrap();
        self.generator
            .build(&mut encoder, &field, chunk, revision)
            .unwrap();
        let hits = self
            .generator
            .query(&mut encoder, chunk, &self.points(points))
            .unwrap();
        self.queue.submit([encoder.finish()]);
        self.read(&hits)
    }

    fn query(&self, chunk: &Chunk, points: &[[f32; 2]]) -> Vec<Hit> {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let hits = self
            .generator
            .query(&mut encoder, chunk, &self.points(points))
            .unwrap();
        self.queue.submit([encoder.finish()]);
        self.read(&hits)
    }

    fn mesh(&self, chunk: &Chunk) -> Mesh {
        let info = self.read::<Info>(chunk.info())[0].committed;
        assert_eq!(info.status, 2, "{info:?}");
        let corners = self.read::<Vertex>(chunk.vertices());
        let ids = self.read::<u32>(chunk.indices());
        Mesh(
            ids.as_chunks::<3>().0[..info.faces as usize]
                .iter()
                .map(|t| t.map(|i| Vec3::from(corners[i as usize].position).as_dvec3()))
                .collect(),
        )
    }
}

/// A mesh's triangles, in order.
struct Mesh(Vec<[DVec3; 3]>);

impl Mesh {
    /// How far outside triangle `t` the point is: at most 0 inside it.
    fn outside(&self, t: usize, p: DVec2) -> f64 {
        let [a, b, c] = self.0[t].map(|v| DVec2::new(v.x, v.z));
        [(a, b), (b, c), (c, a)]
            .into_iter()
            .map(|(a, b)| (p - a).perp_dot(b - a) / a.distance(b))
            .map(|inside| -inside)
            .fold(f64::NEG_INFINITY, f64::max)
    }

    /// The first triangle holding `p`, by where their corners are, testing
    /// every one.
    fn locate(&self, p: DVec2) -> Option<usize> {
        (0..self.0.len())
            .filter(|&t| self.outside(t, p) <= 0.0)
            .min_by(|&a, &b| self.place(a).partial_cmp(&self.place(b)).unwrap())
    }

    /// Triangle `t`'s corners by z and then x, starting at the first.
    fn place(&self, t: usize) -> [[f64; 2]; 3] {
        let mut corners = self.0[t].map(|v| [v.z, v.x]);
        while corners[0] > corners[1] || corners[0] > corners[2] {
            corners.rotate_left(1);
        }
        corners
    }

    fn plane(&self, t: usize) -> (DVec3, DVec3) {
        let [a, b, c] = self.0[t];
        (a, (b - a).cross(c - a).normalize())
    }

    /// Checks `hits` for `points` against every triangle, to within
    /// rounding on a chunk `size` metres wide.
    fn check(&self, points: &[[f32; 2]], hits: &[Hit], revision: u32, size: f64) {
        assert_eq!(points.len(), hits.len());
        let near = size * 2e-6;
        for (&p, hit) in points.iter().zip(hits) {
            let p = glam::Vec2::from(p).as_dvec2();
            let Some(t) = self.locate(p) else {
                // On the chunk's side, the GPU may round the point into it.
                let rounded = hit.revision != 0 && self.outside(hit.face as usize, p) <= near;
                assert!(hit.revision == 0 || rounded, "{p} is outside the chunk");
                continue;
            };
            assert_eq!(hit.revision, revision, "{p} is in triangle {t}");
            let (a, n) = self.plane(t);
            let height = a.y - ((p.x - a.x) * n.x + (p.y - a.z) * n.z) / n.y;
            // A triangle this close to the point is steep at worst by the
            // rise of its own plane over that distance.
            let slope = n.x.hypot(n.z) / n.y;
            let allowed = 1e-3 + 1e-6 * height.abs() + 4.0 * near * (1.0 + slope);
            assert!(
                (f64::from(hit.height) - height).abs() < allowed,
                "{} is not {height} at {p}",
                hit.height
            );
            let face = hit.face as usize;
            assert!(self.outside(face, p) <= near, "{face} is not under {p}");
            if face != t {
                // Only a point on a shared edge, within rounding, may differ.
                assert!(self.outside(t, p) > -near, "{p} is well inside {t}");
            }
            let normal = Vec3::from(hit.normal).as_dvec3();
            assert!(normal.distance(self.plane(face).1) < 1e-3);
        }
    }

    /// Every vertex, points along every edge, and points a rounding step
    /// either side of them.
    fn edges(&self) -> Vec<[f32; 2]> {
        let mut points = Vec::new();
        for t in &self.0 {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                for u in [0.0, 1e-6, 0.336375, 0.5] {
                    let p = a.lerp(b, u);
                    let (x, z) = (p.x as f32, p.z as f32);
                    points.extend([[x, z], [x.next_up(), z], [x, z.next_down()]]);
                }
            }
        }
        points
    }
}

/// Checks that lattice points, which every device places exactly, go to the
/// first triangle sharing them.
fn check_corners(gpu: &Gpu, chunk: &Chunk, mesh: &Mesh) {
    let mut points: Vec<[f32; 2]> = Vec::new();
    for t in &mesh.0 {
        points.extend(t.map(|v| [v.x as f32, v.z as f32]));
        points.extend([(0, 1), (1, 2), (2, 0)].map(|(i, j)| {
            let middle = t[i].midpoint(t[j]);
            [middle.x as f32, middle.z as f32]
        }));
    }
    for (p, hit) in points.iter().zip(gpu.query(chunk, &points)) {
        let first = mesh.locate(glam::Vec2::from(*p).as_dvec2()).unwrap();
        assert_eq!(hit.face as usize, first, "{p:?} went to another triangle");
        let normal = Vec3::from(hit.normal).as_dvec3();
        assert!(normal.distance(mesh.plane(first).1) < 1e-4);
    }
}

/// `n` points spread over a chunk `size` metres wide, its sides, the lines
/// between the lookup grid's squares, and just outside it.
fn spread(n: usize, size: f32) -> Vec<[f32; 2]> {
    let mut rng = numbers(7);
    let mut points: Vec<[f32; 2]> = (0..n).map(|_| [rng() * size, rng() * size]).collect();
    for i in 0..=32 {
        let line = size * i as f32 / 32.0;
        for u in [0.0, rng(), rng(), 1.0] {
            points.extend([[line, u * size], [u * size, line]]);
        }
    }
    points.extend([[-1.0, 0.5 * size], [0.5 * size, size + 1.0]]);
    points
}

/// Numbers from 0 to 1, the same every run.
fn numbers(mut state: u64) -> impl FnMut() -> f32 {
    move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 40) as f32 / (1u64 << 24) as f32
    }
}

#[test]
#[ignore = "requires a compute adapter"]
fn lookups_match_a_check_of_every_triangle_and_test_few() {
    let gpu = Gpu::new();
    for name in builtin::KEYS.into_iter().chain(["rough"]) {
        for level in [0, 1, 4] {
            // The last is far rougher than any built-in terrain.
            let rough = name == "rough";
            let mut source =
                Source::new(builtin::options(if rough { "badlands" } else { name }), 1);
            if rough {
                source.terrain.base.hills.height = 60.0;
                source.terrain.base.hills.wavelength = 40.0;
            }
            let key = ChunkKey::new(-2, 3, level);
            let size = key.size() as f32;
            let chunk = Chunk::new(&gpu.device, key);
            let points = spread(4000, size);
            let hits = gpu.build_and_query(&source, &chunk, 1, &points);
            let mesh = gpu.mesh(&chunk);
            mesh.check(&points, &hits, 1, key.size());

            // The points most at risk from rounding: on vertices and edges.
            let edges = mesh.edges();
            let edge_hits = gpu.query(&chunk, &edges);
            mesh.check(&edges, &edge_hits, 1, key.size());
            check_corners(&gpu, &chunk, &mesh);

            // The work: how many triangles each point was tested against.
            let tested: Vec<u32> = hits.iter().map(|h| h.tested).collect();
            let mean = tested.iter().sum::<u32>() as f64 / tested.len() as f64;
            let most = *tested.iter().max().unwrap();
            let faces = mesh.0.len();
            eprintln!("{name} level {level}: {faces} triangles, tested {mean:.1}, at most {most}");
            // The rough meshes are up to six times the largest built-in one.
            let limit = if rough { 32.0 } else { 8.0 };
            assert!(mean < limit && most <= 64, "too many triangles tested");
        }
    }
}

#[test]
#[ignore = "requires a compute adapter"]
fn lookups_follow_the_committed_mesh() {
    let gpu = Gpu::new();
    let key = ChunkKey::new(0, 0, 0);
    let chunk = Chunk::new(&gpu.device, key);
    let points = spread(500, 64.0);

    // Nothing is committed yet.
    let none = gpu.query(&chunk, &points);
    assert!(none.iter().all(|h| h.revision == 0));

    // Each new mesh answers in the submission that publishes it.
    for (revision, name) in [(1, "mountains"), (2, "plains")] {
        let source = Source::new(builtin::options(name), revision);
        let hits = gpu.build_and_query(&source, &chunk, revision, &points);
        gpu.mesh(&chunk).check(&points, &hits, revision, 64.0);
    }

    // A stale build is refused, and the committed mesh still answers.
    let stale = Source::new(builtin::options("mountains"), 9);
    let hits = gpu.build_and_query(&stale, &chunk, 1, &points);
    gpu.mesh(&chunk).check(&points, &hits, 2, 64.0);
}

#[test]
#[ignore = "requires a compute adapter"]
fn points_that_are_not_finite_have_no_ground() {
    let gpu = Gpu::new();
    let source = Source::new(builtin::options("mountains"), 1);
    let chunk = Chunk::new(&gpu.device, ChunkKey::new(0, 0, 0));
    let bad = [f32::NAN, -f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    let mut points: Vec<[f32; 2]> = bad
        .into_iter()
        .flat_map(|b| [[b, 5.0], [5.0, b], [b, b]])
        .collect();
    points.push([5.0, 5.0]);
    let hits = gpu.build_and_query(&source, &chunk, 1, &points);
    let (good, bad) = hits.split_last().unwrap();
    assert_eq!(good.revision, 1);
    for (hit, point) in bad.iter().zip(&points) {
        assert_eq!(hit.revision, 0, "{point:?} found ground");
    }

    // Nor do they where the lookup finds each point's chunk.
    let mut ground = ResidentChunks::default();
    ground.insert(std::sync::Arc::new(chunk));
    let world: Vec<DVec2> = points
        .iter()
        .map(|&p| glam::Vec2::from(p).as_dvec2())
        .collect();
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    let lookup = GroundLookup::new(&gpu.device);
    let hits = lookup.world(&mut encoder, &ground, &world).unwrap();
    gpu.queue.submit([encoder.finish()]);
    let hits = gpu.read::<Hit>(&hits);
    let found = hits.iter().map(|h| h.revision).collect::<Vec<_>>();
    assert_eq!(found[..points.len() - 1], vec![0; points.len() - 1]);
    assert_eq!(found[points.len() - 1], 1);
}

#[test]
#[ignore = "requires a compute adapter"]
fn points_over_many_chunks_go_to_the_chunk_that_owns_them() {
    let gpu = Gpu::new();
    let source = Source::new(builtin::options("mountains"), 1);
    let lookup = GroundLookup::new(&gpu.device);
    let mut ground = ResidentChunks::default();
    let find = |ground: &ResidentChunks, points: &[DVec2]| {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let hits = lookup.world(&mut encoder, ground, points).unwrap();
        gpu.queue.submit([encoder.finish()]);
        gpu.read::<Hit>(&hits)
    };
    let nothing = find(&ground, &[DVec2::ZERO]);
    assert_eq!(nothing[0].revision, 0);

    // Three of the four chunks around the origin, and one never built.
    let keys = [(-1, -1), (0, -1), (-1, 0)].map(|(x, z)| ChunkKey::new(x, z, 0));
    let mut meshes = Vec::new();
    for key in keys {
        let chunk = Chunk::new(&gpu.device, key);
        gpu.build_and_query(&source, &chunk, 1, &[[1.0, 1.0]]);
        meshes.push((key, gpu.mesh(&chunk)));
        ground.insert(std::sync::Arc::new(chunk));
    }
    let unbuilt = ChunkKey::new(1, -1, 0);
    ground.insert(std::sync::Arc::new(Chunk::new(&gpu.device, unbuilt)));

    // Points all around, in no order, with the shared sides and corners.
    let mut rng = numbers(21);
    let mut points: Vec<DVec2> = (0..5000)
        .map(|_| DVec2::new(rng().into(), rng().into()) * 260.0 - 130.0)
        .collect();
    for i in -64..=64 {
        let i = f64::from(i);
        points.extend([
            DVec2::new(i, 0.0),
            DVec2::new(0.0, i),
            DVec2::new(-64.0, i),
            DVec2::new(i, -1e-9),
        ]);
        // Less than a centimetre either side of borders.
        for border in [-64.0, 0.0, 64.0] {
            for off in [-0.004, 0.004] {
                points.extend([DVec2::new(border + off, i), DVec2::new(i, border + off)]);
            }
        }
    }
    let hits = find(&ground, &points);
    let mut found = 0;
    for (&p, hit) in points.iter().zip(&hits) {
        let owner = ChunkKey::containing(p, 0);
        let Some((key, mesh)) = meshes.iter().find(|(key, _)| *key == owner) else {
            assert_eq!(hit.revision, 0, "{p} has no ground loaded");
            continue;
        };
        let local = (p - key.min_corner()).as_vec2().to_array();
        mesh.check(&[local], std::slice::from_ref(hit), 1, 64.0);
        found += 1;
    }
    assert!(found > 1000 && found < points.len() - 1000);

    // Letting a chunk go leaves its points without ground.
    assert!(ground.remove(keys[0]).is_some());
    let gone = find(&ground, &[DVec2::new(-5.0, -5.0), DVec2::new(5.0, -5.0)]);
    assert_eq!([gone[0].revision, gone[1].revision], [0, 1]);
}

/// `mesh` as a CPU lookup reads it, on chunk `key`.
fn cpu_index(mesh: &Mesh, key: ChunkKey) -> TinIndex {
    // Give each corner position one vertex, in the order first met.
    let mut ids = std::collections::HashMap::new();
    let mut vertices = Vec::new();
    let corner = key.min_corner();
    let triangles = mesh
        .0
        .iter()
        .map(|t| {
            TinTriangle(t.map(|v| {
                let vertex = TinVertex {
                    x: Cm::from_m(corner.x + v.x).unwrap(),
                    z: Cm::from_m(corner.y + v.z).unwrap(),
                    h: CmHeight::from_m(v.y).unwrap(),
                };
                *ids.entry(vertex).or_insert_with(|| {
                    vertices.push(vertex);
                    vertices.len() as u32 - 1
                })
            }))
        })
        .collect();
    let chunk = TinChunk {
        key,
        profile: NumericProfile::GpuLatticeV1,
        tolerance: None,
        vertices,
        triangles,
        constraints: Vec::new(),
        unmet: Vec::new(),
        dropped: Vec::new(),
    };
    TinIndex::new(std::sync::Arc::new(chunk.normalized()))
}

#[test]
#[ignore = "requires a compute adapter"]
fn the_cpu_and_the_gpu_give_shared_edges_to_the_same_triangle() {
    let gpu = Gpu::new();
    let source = Source::new(builtin::options("mountains"), 1);
    // Chunks either side of the origin, at three levels.
    for (x, z, level) in [(-2, 3, 0), (4, -7, 0), (-1, -1, 1), (0, 0, 4)] {
        let key = ChunkKey::new(x, z, level);
        let chunk = Chunk::new(&gpu.device, key);
        gpu.build_and_query(&source, &chunk, 1, &[[1.0, 1.0]]);
        let mesh = gpu.mesh(&chunk);
        let index = cpu_index(&mesh, key);

        // Every point of the half-metre grid, scaled to the level: every
        // corner and every edge's middle is one of them, and both sides
        // place them exactly.
        let half = key.step() / 2.0;
        let points: Vec<[f32; 2]> = (0..=128)
            .flat_map(|j| (0..=128).map(move |i| [i, j].map(|n| (f64::from(n) * half) as f32)))
            .collect();
        let mut shared = 0;
        for (&p, hit) in points.iter().zip(gpu.query(&chunk, &points)) {
            let p = glam::Vec2::from(p).as_dvec2();
            let world = key.min_corner() + p;
            let sample = index.sample(world).unwrap();
            let cpu = index.chunk().triangles[sample.triangle as usize]
                .0
                .map(|i| {
                    let v = index.chunk().vertices[i as usize];
                    DVec2::new(v.x.to_m(), v.z.to_m()) - key.min_corner()
                });
            let mut on_gpu = mesh.0[hit.face as usize].map(|v| DVec2::new(v.x, v.z));
            while on_gpu[0] != cpu[0] {
                on_gpu.rotate_left(1);
                assert!(on_gpu.contains(&cpu[0]), "{world} has two owners");
            }
            assert_eq!(on_gpu, cpu, "{world} has two owners");
            assert!((f64::from(hit.height) - sample.height).abs() < 0.0055);
            // Heights in centimetres tilt a small triangle a little.
            let normal = Vec3::from(hit.normal).as_dvec3();
            assert!(normal.distance(sample.normal) < 0.02, "{world}");
            let owners = (0..mesh.0.len()).filter(|&t| mesh.outside(t, p) <= 0.0);
            shared += usize::from(owners.take(2).count() == 2);
        }
        assert!(shared > 300, "only {shared} points on shared edges");
    }
}
