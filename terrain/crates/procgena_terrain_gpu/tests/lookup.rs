//! Batched ground lookups against a check of every triangle.
mod builtin;

use futures_lite::future::block_on;
use glam::{DVec2, DVec3, Vec3};
use procgena_terrain::ChunkKey;
use procgena_terrain::tin::{Cm, CmHeight, NumericProfile, TinChunk, TinTriangle, TinVertex};
use procgena_terrain_gpu::{Chunk, Generator, Grid, GroundMesh, Hit, Info, Source, Vertex};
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

    /// The first triangle holding `p`, by testing every one.
    fn locate(&self, p: DVec2) -> Option<usize> {
        (0..self.0.len()).find(|&t| self.outside(t, p) <= 0.0)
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

            // The work: how many triangles each point was tested against.
            let tested: Vec<u32> = hits.iter().map(|h| h.tested).collect();
            let mean = tested.iter().sum::<u32>() as f64 / tested.len() as f64;
            let most = *tested.iter().max().unwrap();
            let faces = mesh.0.len();
            eprintln!("{name} level {level}: {faces} triangles, tested {mean:.1}, at most {most}");
            // The rough meshes are up to six times the largest built-in one.
            let limit = if rough { 32.0 } else { 8.0 };
            assert!(mean < limit && most <= 64, "too many triangles tested");
            assert!((most as usize) < faces, "the grid's lists overflowed");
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

/// A chunk of `strips` strips across its whole width, each two triangles,
/// `cm` centimetres deep.
fn strips(strips: i64, cm: i64) -> TinChunk {
    let at = |x: i64, row: i64| TinVertex {
        x: Cm(x),
        z: Cm(row * cm),
        h: CmHeight(((x / 64 + row * 37) % 900) as i32),
    };
    let row = |i: i64| 2 * i as u32;
    TinChunk {
        key: ChunkKey::new(0, 0, 0),
        profile: NumericProfile::GpuLatticeV1,
        tolerance: None,
        vertices: (0..=strips).flat_map(|i| [at(0, i), at(6400, i)]).collect(),
        triangles: (0..strips)
            .flat_map(|i| {
                let (a, b) = (row(i), row(i + 1));
                [TinTriangle([a, b, b + 1]), TinTriangle([a, b + 1, a + 1])]
            })
            .collect(),
        constraints: Vec::new(),
        unmet: Vec::new(),
        dropped: Vec::new(),
    }
}

#[test]
#[ignore = "requires a compute adapter"]
fn uploaded_triangles_answer_even_when_too_many_to_list() {
    let gpu = Gpu::new();
    // 100 strips fit the grid. 1,600 do not, so every triangle is tested.
    for (count, cm, all) in [(100, 64, false), (1600, 4, true)] {
        let chunk = strips(count, cm);
        let collider = chunk.collider();
        let mesh = Mesh(
            collider
                .indices
                .iter()
                .map(|t| t.map(|i| collider.vertices[i as usize].as_dvec3()))
                .collect(),
        );
        let uploaded = GroundMesh::new(&gpu.device, &chunk);
        assert_eq!(uploaded.key(), chunk.key);
        let points = spread(1000, 64.0);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let hits = gpu
            .generator
            .query_mesh(&mut encoder, &uploaded, &gpu.points(&points))
            .unwrap();
        gpu.queue.submit([encoder.finish()]);
        let hits: Vec<Hit> = gpu.read(&hits);
        mesh.check(&points, &hits, 1, 64.0);
        let every = hits.iter().all(|h| h.tested as usize == mesh.0.len());
        assert_eq!(every, all);
    }
}
