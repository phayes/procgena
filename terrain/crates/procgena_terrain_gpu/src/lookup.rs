//! Batched ground lookups on the GPU: the triangle, height and slope under
//! each of many points.
use crate::{
    Chunk, Generator, Info, Vertex,
    gpu::{storage, upload},
};
use bytemuck::{Pod, Zeroable};
use procgena_terrain::{ChunkKey, tin::TinChunk};
use std::sync::OnceLock;
use wgpu::{Buffer, BufferUsages as U, CommandEncoder, Device};

/// Squares along each side of a chunk's lookup grid. Matches `SIDE` in the
/// shader.
const SIDE: u64 = 32;
/// The most triangles a grid can list, counting a triangle once for each
/// square it touches. A mesh needing more is still answered correctly, by
/// testing every triangle.
const LISTED: u64 = 48 * 1024;
/// Words before the listed triangles: revision, overflow flag, scale, and
/// where each square's list starts, with one more entry at the end.
const HEAD: u64 = 3 + SIDE * SIDE + 1;

/// The ground under one point of a [`Generator::query`].
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Hit {
    /// The triangle's upward unit normal.
    pub normal: [f32; 3],
    /// The ground's height there, in metres.
    pub height: f32,
    /// The triangle's position in the mesh's triangle list. A point on an
    /// edge or vertex gets the first of the triangles sharing it.
    pub face: u32,
    /// The mesh revision that answered, or 0 if no triangle lies under the
    /// point. The other fields mean nothing then, except `tested`.
    pub revision: u32,
    /// How many triangles were tested for this point.
    pub tested: u32,
    padding: u32,
}

/// The triangles of one canonical chunk mesh on the GPU, for lookups with
/// [`Generator::query_mesh`].
///
/// Use it to look up exactly the ground a [`TinChunk`] holds, such as a
/// chunk drawn by `procgena_terrain_bevy`. A resident [`Chunk`] can differ
/// from the chunk mesh captured from it: capturing adds vertices along the
/// chunk's border and rounds heights to whole centimetres.
pub struct GroundMesh {
    key: ChunkKey,
    vertices: Buffer,
    indices: Buffer,
    info: Buffer,
    grid: OnceLock<Buffer>,
}

impl GroundMesh {
    /// Uploads `chunk`'s triangles. Hits report revision 1, and faces in
    /// the order of [`TinChunk::triangles`].
    pub fn new(device: &Device, chunk: &TinChunk) -> Self {
        let mesh = chunk.collider();
        let vertices: Vec<Vertex> = mesh
            .vertices
            .iter()
            .map(|p| Vertex {
                position: p.to_array(),
                sample_id: u32::MAX,
                ..Vertex::zeroed()
            })
            .collect();
        let mut info = Info::zeroed();
        info.committed.vertices = vertices.len() as u32;
        info.committed.faces = mesh.indices.len() as u32;
        info.committed.revision = 1;
        Self {
            key: chunk.key,
            vertices: upload(device, "ground lookup vertices", &vertices),
            indices: upload(device, "ground lookup triangles", &mesh.indices),
            info: upload(device, "ground lookup size", &[info]),
            grid: OnceLock::new(),
        }
    }

    /// The chunk these triangles cover.
    pub fn key(&self) -> ChunkKey {
        self.key
    }
}

/// The buffers one lookup reads.
struct Source<'a> {
    key: ChunkKey,
    vertices: &'a Buffer,
    indices: &'a Buffer,
    info: &'a Buffer,
    grid: &'a OnceLock<Buffer>,
}

impl Generator {
    /// Looks up the committed ground of `chunk` under many points at once.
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
    pub fn query(
        &self,
        encoder: &mut CommandEncoder,
        chunk: &Chunk,
        points: &Buffer,
    ) -> Result<Buffer, String> {
        let source = Source {
            key: chunk.key(),
            vertices: chunk.vertices(),
            indices: chunk.indices(),
            info: chunk.info(),
            grid: &chunk.grid,
        };
        self.find_ground(encoder, &source, points)
    }

    /// [`query`](Self::query) for the triangles of an uploaded
    /// [`GroundMesh`].
    ///
    /// # Errors
    ///
    /// As [`query`](Self::query).
    pub fn query_mesh(
        &self,
        encoder: &mut CommandEncoder,
        mesh: &GroundMesh,
        points: &Buffer,
    ) -> Result<Buffer, String> {
        let source = Source {
            key: mesh.key,
            vertices: &mesh.vertices,
            indices: &mesh.indices,
            info: &mesh.info,
            grid: &mesh.grid,
        };
        self.find_ground(encoder, &source, points)
    }

    /// Records the grid's update, if the mesh changed, and then the lookup.
    fn find_ground(
        &self,
        encoder: &mut CommandEncoder,
        source: &Source<'_>,
        points: &Buffer,
    ) -> Result<Buffer, String> {
        // Refuse points one dispatch can't answer.
        let n = points.size() / 8;
        let limits = self.device.limits();
        if n == 0
            || !points.size().is_multiple_of(8)
            || !points.usage().contains(U::STORAGE)
            || n.div_ceil(64) > u64::from(limits.max_compute_workgroups_per_dimension)
            || n * size_of::<Hit>() as u64
                > limits
                    .max_storage_buffer_binding_size
                    .min(limits.max_buffer_size)
        {
            return Err("Expected a nonempty, bindable storage array of XZ pairs".into());
        }

        // The shader leaves a grid of the committed revision as it is.
        let grid = source
            .grid
            .get_or_init(|| new_grid(&self.device, source.key));
        let mut pass = encoder.begin_compute_pass(&Default::default());
        self.k
            .index_ground
            .bind(
                &self.device,
                &[
                    (0, source.vertices),
                    (1, source.indices),
                    (2, source.info),
                    (5, grid),
                ],
            )
            .run(&mut pass, 1);

        // Look up every point.
        let hits = storage(
            &self.device,
            "ground hits",
            n * size_of::<Hit>() as u64,
            U::COPY_SRC,
        );
        self.k
            .query
            .bind(
                &self.device,
                &[
                    (0, source.vertices),
                    (1, source.indices),
                    (2, source.info),
                    (3, points),
                    (4, &hits),
                    (6, grid),
                ],
            )
            .run(&mut pass, n.div_ceil(64) as u32);
        Ok(hits)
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
    let scale = (SIDE as f64 / key.size()) as f32;
    buffer
        .slice(..12)
        .get_mapped_range_mut()
        .expect("mapped at creation")
        .copy_from_slice(bytemuck::cast_slice(&[0, 0, scale.to_bits()]));
    buffer.unmap();
    buffer
}
