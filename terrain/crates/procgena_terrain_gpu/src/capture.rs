//! Tagged, single-copy extraction of a committed terrain chunk for clients
//! needing a CPU query index. Geometry and normals come from the device.
use crate::{
    Chunk, Field, Generator, Info, Vertex,
    gpu::{storage, upload},
};
use bytemuck::{Pod, Zeroable};
use wgpu::{Buffer, BufferUsages as U, CommandEncoder};

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Rim {
    pub position: [f32; 3],
    pub top: u32,
    pub normal: [f32; 3],
    pad: u32,
    pub indices: [u32; 12],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Shore {
    pub position: [f32; 3],
    pub index: u32,
}

pub struct Capture {
    staging: Buffer,
    vertices: usize,
    indices: usize,
    extras: usize,
    water: usize,
    revision: u32,
}

pub struct Captured {
    /// The chunk's build report.
    pub info: Info,
    /// The committed mesh's vertices. Those on the chunk's border come
    /// first, in order around it.
    pub vertices: Vec<Vertex>,
    /// The committed mesh's triangles, as indices into `vertices`.
    pub indices: Vec<u32>,
    /// The skirt hanging from the chunk's sides: one record for each border
    /// vertex.
    pub rim: Vec<Rim>,
    pub water: Vec<Shore>,
}

impl Generator {
    /// Records GPU commands in `encoder` to read a chunk's committed mesh
    /// back to the CPU exactly as it was built, with a skirt `skirt` metres
    /// deep around it and, at level 0, its water.
    ///
    /// Call it after building `chunk` from `field` at `revision`. Once the
    /// commands have run, map [`Capture::staging`] and call
    /// [`Capture::read`].
    ///
    /// # Errors
    ///
    /// Returns an error if `field` does not cover the chunk, or if `skirt`
    /// is negative or not finite.
    pub fn capture(
        &self,
        encoder: &mut CommandEncoder,
        field: &Field,
        chunk: &Chunk,
        revision: u32,
        skirt: f32,
    ) -> Result<Capture, String> {
        let device = &self.device;
        let key = chunk.key();
        let tile = field.grid.tile(key, revision, 0)?;
        if !skirt.is_finite() || skirt < 0. {
            return Err("Invalid terrain skirt depth".into());
        }

        // Without water the shader never reads the water samples, so any
        // buffer fills the binding.
        let wet = key.level == 0 && field.water.is_some();
        let sites = field.water.as_ref().unwrap_or(&field.heights);
        let cfg = upload(
            device,
            "terrain capture",
            &[tile[0], tile[1], revision, u32::from(wet), skirt.to_bits()],
        );
        let max_water = if wet { 64 * 64 * 6 } else { 1 };
        // Matches capture::Extras in the shader.
        const _: () = assert!(size_of::<Rim>() == 80);
        let extras = storage(
            device,
            "terrain skirts",
            (16 + size_of::<Rim>() * 256) as u64,
            U::COPY_SRC,
        );
        let shores = storage(
            device,
            "terrain water",
            (max_water * size_of::<Shore>()) as u64,
            U::COPY_SRC,
        );
        self.k
            .capture_stream
            .bind(
                device,
                &[
                    (0, &cfg),
                    (1, chunk.info()),
                    (2, chunk.vertices()),
                    (3, sites),
                    (4, &extras),
                    (5, &shores),
                ],
            )
            .run(&mut encoder.begin_compute_pass(&Default::default()), 1);
        let mut size = 0;
        let sources = [
            chunk.info(),
            chunk.vertices(),
            chunk.indices(),
            &extras,
            &shores,
        ];
        let [_, vertices, indices, extras, water] = sources.map(|b| {
            let at = size;
            size += b.size();
            at as usize
        });
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("terrain bulk extraction"),
            size,
            usage: U::COPY_DST | U::MAP_READ,
            mapped_at_creation: false,
        });
        let mut offset = 0;
        for b in sources {
            encoder.copy_buffer_to_buffer(b, 0, &staging, offset, b.size());
            offset += b.size();
        }
        Ok(Capture {
            staging,
            vertices,
            indices,
            extras,
            water,
            revision,
        })
    }
}
impl Capture {
    pub fn staging(&self) -> &Buffer {
        &self.staging
    }

    /// Decode the live records after mapping [Self::staging]. Reject a
    /// failed attempt even when an older revision was still resident.
    pub fn read(self) -> Result<Captured, String> {
        let bytes = self
            .staging
            .get_mapped_range(..)
            .map_err(|e| e.to_string())?;
        let rows = |at: usize| &bytes[at..at + 16];
        let info: Info = bytemuck::pod_read_unaligned(&bytes[..size_of::<Info>()]);
        let [revision, perimeter, water, _]: [u32; 4] =
            bytemuck::pod_read_unaligned(rows(self.extras));
        let report = info.committed;
        if info.attempt.status != 2
            || report.status != 2
            || revision != self.revision
            || report.revision != revision
            || info.attempt.revision != revision
        {
            return Err(format!(
                "GPU terrain attempt {} rejected (status {}, {} passes, {} vertices, residual {} m)",
                self.revision,
                info.attempt.status,
                info.attempt.passes,
                info.attempt.vertices,
                info.attempt.max_error
            ));
        }
        fn live<T: Pod>(bytes: &[u8], count: u32) -> Result<Vec<T>, String> {
            let (n, size) = (count as usize, size_of::<T>());
            if n > bytes.len() / size {
                return Err("Invalid terrain stream length".into());
            }
            Ok((0..n)
                .map(|i| bytemuck::pod_read_unaligned(&bytes[i * size..(i + 1) * size]))
                .collect())
        }
        if perimeter > 256
            || report.vertices > 4096
            || report.faces > 8192
            || report.faces + perimeter + 2 != 2 * report.vertices
        {
            return Err("Inconsistent GPU terrain border".into());
        }
        let vertices = live::<Vertex>(&bytes[self.vertices..self.indices], report.vertices)?;
        let indices = live::<u32>(&bytes[self.indices..self.extras], 3 * report.faces)?;
        let rim = live(&bytes[self.extras + 16..self.water], perimeter)?;
        let water = live(&bytes[self.water..], water)?;
        if indices.iter().any(|&i| i as usize >= vertices.len())
            || vertices
                .iter()
                .any(|v| !v.position.into_iter().chain(v.normal).all(f32::is_finite))
        {
            return Err("Invalid GPU terrain stream vertex or index".into());
        }
        drop(bytes);
        self.staging.unmap();
        Ok(Captured {
            info,
            vertices,
            indices,
            rim,
            water,
        })
    }
}
