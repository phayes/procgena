//! Batched ground lookups on the GPU: the triangle, height and slope under
//! each of many points.
use crate::{
    Chunk, Generator,
    gpu::{Kernel, Kernels, storage, upload},
};
use bytemuck::{Pod, Zeroable};
use glam::DVec2;
use procgena_terrain::ChunkKey;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use wgpu::util::DeviceExt;
use wgpu::{Buffer, BufferUsages as U, CommandEncoder, ComputePass, Device};

/// Squares along each side of a chunk's finest lookup grid. Matches `SIDE`
/// in the shader.
const SIDE: u64 = 32;
/// The most triangles a grid can list, counting a triangle once for each
/// square it touches. The shader widens the squares until the lists fit.
const LISTED: u64 = 48 * 1024;
/// Words before the listed triangles: revision, side, width, and where each
/// square's list starts, with one more entry at the end.
const HEAD: u64 = 3 + SIDE * SIDE + 1;
// A grid of one square always fits.
const _: () = assert!(LISTED >= crate::mesh::F);

/// The ground under one point of a lookup.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Hit {
    /// The triangle's upward unit normal.
    pub normal: [f32; 3],
    /// The ground's height there, in metres.
    pub height: f32,
    /// The triangle, by its place in the chunk's index buffer. A point on
    /// an edge or corner gets the triangle that comes first by where its
    /// corners are, as CPU lookups do.
    pub face: u32,
    /// The revision of the mesh that answered, or 0 if there is none: no
    /// ground is loaded there, or the point is outside the chunk or isn't
    /// finite. The other fields mean nothing then.
    pub revision: u32,
    /// How many triangles were tested for this point.
    pub tested: u32,
    padding: u32,
}

/// Looks up the ground under many points at once, on the GPU.
///
/// Make one for a device and keep it. It is much cheaper to make than a
/// [`Generator`], which holds one of its own for [`Generator::query`].
pub struct GroundLookup {
    device: Device,
    index_ground: Kernel,
    query: Kernel,
    query_run: Kernel,
}

macro_rules! shaders {
    ($($name:literal),+) => {
        [$(($name, include_str!(concat!(env!("OUT_DIR"), "/", $name, ".wgsl")))),+]
    };
}

/// The shaders a lookup runs.
const LOOKUPS: [(&str, &str); 3] = shaders!("index_ground", "query", "query_run");

impl GroundLookup {
    /// Prepares lookups on `device`, which must be the one the chunks were
    /// built on.
    pub fn new(device: &Device) -> Self {
        let [index_ground, query, query_run] =
            LOOKUPS.map(|(name, src)| Kernel::new(device, name, src));
        Self {
            device: device.clone(),
            index_ground,
            query,
            query_run,
        }
    }

    /// Shares the pipelines a [`Generator`] has made.
    pub(crate) fn from_kernels(device: &Device, k: &Kernels) -> Self {
        Self {
            device: device.clone(),
            index_ground: k.index_ground.clone(),
            query: k.query.clone(),
            query_run: k.query_run.clone(),
        }
    }

    /// Looks up the committed ground of `chunk`.
    ///
    /// `points` is a storage buffer of `[x, z]` pairs of `f32`, in metres
    /// from the chunk's smallest corner. The returned buffer holds one
    /// [`Hit`] for each, in order.
    ///
    /// Each point is tested only against the triangles near it. The first
    /// lookup after a mesh is published also sorts its triangles into a
    /// grid, in the same encoder. Put all of a chunk's points in one call
    /// where you can.
    ///
    /// # Errors
    ///
    /// If `points` is empty, isn't a storage buffer of whole pairs, or
    /// holds more points than the device can answer in one dispatch.
    pub fn chunk(
        &self,
        encoder: &mut CommandEncoder,
        chunk: &Chunk,
        points: &Buffer,
    ) -> Result<Buffer, String> {
        let n = points.size() / 8;
        if n == 0 || !points.size().is_multiple_of(8) || !points.usage().contains(U::STORAGE) {
            return Err("Expected a nonempty storage array of XZ pairs".into());
        }
        let hits = self.hits(n)?;
        let mut pass = encoder.begin_compute_pass(&Default::default());
        let grid = self.sort(&mut pass, chunk);
        self.query
            .bind(
                &self.device,
                &[
                    (0, chunk.vertices()),
                    (1, chunk.indices()),
                    (2, chunk.info()),
                    (3, points),
                    (4, &hits),
                    (6, grid),
                ],
            )
            .run(&mut pass, n.div_ceil(64) as u32);
        Ok(hits)
    }

    /// Looks up the ground at world positions (x and z, metres) spread over
    /// any of `ground`'s chunks. The returned buffer holds one [`Hit`] for
    /// each point, in order. Its revision is 0 where no ground is loaded:
    /// don't take that for empty space.
    ///
    /// # Errors
    ///
    /// If `points` is empty, or more than the device can answer at once.
    pub fn world(
        &self,
        encoder: &mut CommandEncoder,
        ground: &ResidentChunks,
        points: &[DVec2],
    ) -> Result<Buffer, String> {
        // Give each point to the chunk that owns it, in that chunk's frame.
        // Subtract while still in f64, so far from the origin is as exact.
        let hits = self.hits(points.len() as u64)?;
        let mut local = vec![[0f32; 2]; points.len()];
        let mut runs: BTreeMap<ChunkKey, Vec<u32>> = BTreeMap::new();
        let levels = ground.levels();
        for (i, &p) in points.iter().enumerate() {
            if let Some(key) = ground.owner(p, &levels) {
                local[i] = (p - key.min_corner()).as_vec2().to_array();
                runs.entry(key).or_default().push(i as u32);
            }
        }
        let order: Vec<u32> = runs.values().flatten().copied().collect();
        let local = upload(&self.device, "ground lookup points", &local);
        let order = upload(&self.device, "ground lookup order", &order);

        // Answer each chunk's points. The rest keep the zeros that new
        // buffers hold: not loaded.
        let mut pass = encoder.begin_compute_pass(&Default::default());
        let mut first = 0;
        for (key, points) in &runs {
            let chunk = &ground.chunks[key];
            let count = points.len() as u32;
            let run = self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("ground lookup run"),
                    usage: U::UNIFORM,
                    contents: bytemuck::cast_slice(&[first, count, 0, 0]),
                });
            let grid = self.sort(&mut pass, chunk);
            self.query_run
                .bind(
                    &self.device,
                    &[
                        (0, chunk.vertices()),
                        (1, chunk.indices()),
                        (2, chunk.info()),
                        (3, &local),
                        (4, &hits),
                        (6, grid),
                        (7, &order),
                        (8, &run),
                    ],
                )
                .run(&mut pass, count.div_ceil(64));
            first += count;
        }
        drop(pass);
        Ok(hits)
    }

    /// Room for `n` hits, if one dispatch can fill it.
    fn hits(&self, n: u64) -> Result<Buffer, String> {
        let limits = self.device.limits();
        let size = n * size_of::<Hit>() as u64;
        let most = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);
        if n == 0
            || n.div_ceil(64) > u64::from(limits.max_compute_workgroups_per_dimension)
            || size > most
        {
            return Err(format!("One ground lookup can't answer {n} points"));
        }
        Ok(storage(&self.device, "ground hits", size, U::COPY_SRC))
    }

    /// Records the update of `chunk`'s lookup grid. The shader leaves a grid
    /// of the committed mesh as it is, so the host needn't know whether a
    /// build was accepted.
    fn sort<'a>(&self, pass: &mut ComputePass<'_>, chunk: &'a Chunk) -> &'a Buffer {
        let grid = chunk
            .grid
            .get_or_init(|| new_grid(&self.device, chunk.key()));
        self.index_ground
            .bind(
                &self.device,
                &[
                    (0, chunk.vertices()),
                    (1, chunk.indices()),
                    (2, chunk.info()),
                    (5, grid),
                ],
            )
            .run(pass, 1);
        grid
    }
}

impl Generator {
    /// [`GroundLookup::chunk`], for a host that has a generator already.
    ///
    /// # Errors
    ///
    /// As [`GroundLookup::chunk`].
    pub fn query(
        &self,
        encoder: &mut CommandEncoder,
        chunk: &Chunk,
        points: &Buffer,
    ) -> Result<Buffer, String> {
        self.lookup.chunk(encoder, chunk, points)
    }
}

/// The chunks kept on the GPU for [`GroundLookup::world`].
///
/// Each point belongs to one chunk: the one whose square holds it, with its
/// low-x and low-z sides but not its high ones. Where chunks of different
/// levels overlap, the finest answers.
#[derive(Clone, Default)]
pub struct ResidentChunks {
    chunks: BTreeMap<ChunkKey, Arc<Chunk>>,
}

impl ResidentChunks {
    /// Keeps `chunk`, replacing any at the same key.
    pub fn insert(&mut self, chunk: Arc<Chunk>) {
        self.chunks.insert(chunk.key(), chunk);
    }

    /// Lets go of chunk `key`, returning it if it was kept.
    pub fn remove(&mut self, key: ChunkKey) -> Option<Arc<Chunk>> {
        self.chunks.remove(&key)
    }

    /// The chunk at `key`, if it is kept.
    pub fn get(&self, key: ChunkKey) -> Option<&Arc<Chunk>> {
        self.chunks.get(&key)
    }

    /// How many chunks are kept.
    pub fn len(&self) -> usize {
        self.chunks.len()
    }

    /// Whether no chunk is kept.
    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    /// The levels of the chunks kept, finest first.
    fn levels(&self) -> BTreeSet<u8> {
        self.chunks.keys().map(|key| key.level).collect()
    }

    /// The finest kept chunk that `p` belongs to, among `levels`.
    fn owner(&self, p: DVec2, levels: &BTreeSet<u8>) -> Option<ChunkKey> {
        levels
            .iter()
            .map(|&level| ChunkKey::containing(p, level))
            .find(|key| p.is_finite() && self.chunks.contains_key(key))
    }
}

impl std::fmt::Debug for ResidentChunks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_set().entries(self.chunks.keys()).finish()
    }
}

/// An empty lookup grid for a mesh of chunk `key`, holding no revision yet.
fn new_grid(device: &Device, key: ChunkKey) -> Buffer {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ground lookup grid"),
        size: 4 * (HEAD + LISTED),
        usage: U::STORAGE,
        mapped_at_creation: true,
    });
    buffer
        .slice(..12)
        .get_mapped_range_mut()
        .expect("mapped at creation")
        .copy_from_slice(bytemuck::cast_slice(&[
            0,
            SIDE as u32,
            (key.size() as f32).to_bits(),
        ]));
    buffer.unmap();
    buffer
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Vertex, gpu::read_all};
    use futures_lite::future::block_on;

    /// `strips` strips across a level-0 chunk's whole width, each two
    /// triangles, listed last strip first.
    fn strips(device: &Device, strips: u32) -> Chunk {
        let at = |x: f32, row: u32| Vertex {
            position: [x, row as f32, 64.0 * row as f32 / strips as f32],
            ..Vertex::zeroed()
        };
        let vertices: Vec<Vertex> = (0..=strips)
            .flat_map(|i| [at(0.0, i), at(64.0, i)])
            .collect();
        let faces: Vec<[u32; 3]> = (0..strips)
            .rev()
            .flat_map(|i| {
                let (a, b) = (2 * i, 2 * i + 2);
                [[a, b + 1, a + 1], [a, b, b + 1]]
            })
            .collect();
        Chunk::committed(device, ChunkKey::new(0, 0, 0), &vertices, &faces)
    }

    #[test]
    #[ignore = "requires a compute adapter"]
    fn crowded_grids_widen_their_squares_and_edges_go_to_the_first_triangle() {
        let instance = wgpu::Instance::default();
        let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
        let lookup = GroundLookup::new(&device);
        // Every triangle touches a whole row of squares, so 2,048 strips
        // list over 131,000 entries in the finest grid.
        for count in [8u32, 128, 2048] {
            let chunk = strips(&device, count);
            let depth = 64.0 / count as f32;
            // A point inside each strip, and one on the edge below it.
            let points: Vec<[f32; 2]> = (0..count)
                .flat_map(|i| [[40.0, (i as f32 + 0.25) * depth], [20.0, i as f32 * depth]])
                .collect();
            let input = upload(&device, "points", &points);
            let mut encoder = device.create_command_encoder(&Default::default());
            let hits = lookup.chunk(&mut encoder, &chunk, &input).unwrap();
            queue.submit([encoder.finish()]);
            let hits: Vec<Hit> = read_all(&device, &queue, &hits);
            for (i, pair) in hits.as_chunks::<2>().0.iter().enumerate() {
                let row = i as u32;
                assert!(pair.iter().all(|h| h.revision == 1));
                assert!((pair[0].height - (row as f32 + 0.25)).abs() < 1e-2);
                assert!((pair[1].height - row as f32).abs() < 1e-2);
                // The lower strip's triangles start at a smaller z, so the
                // edge is theirs, though they are listed last.
                let owner = row.saturating_sub(1);
                assert_eq!(pair[1].face / 2, count - 1 - owner, "row {row} of {count}");
                // Far fewer than all, however crowded.
                assert!(pair[0].tested <= (2 * count).min(64 + count / 2));
            }
        }
    }
}
