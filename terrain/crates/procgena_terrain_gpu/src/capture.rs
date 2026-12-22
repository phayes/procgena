//! Tagged, single-copy extraction of a committed terrain chunk for clients
//! needing a CPU query index. Geometry and normals come from the device.
use crate::{
    Chunk, Field, Generator, Ground, Info, Vertex,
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
    water: usize,
    extras: usize,
    revision: u32,
}

pub struct Captured {
    /// Report for the audited adaptive mesh, before splitting the boundary.
    pub info: Info,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub rim: Vec<Rim>,
    pub water: Vec<Shore>,
}

impl Generator {
    /// Record auxiliary draws and one readback. Call after GPU publication
    /// in queue order. Supply the same ground as for the field.
    /// The same revision guards all copied buffers. The capture splits
    /// boundary triangles at shared metre positions through level 4.
    /// Beyond that the edge spacing doubles with the level, keeping
    /// additional boundary storage bounded by 4096 points per chunk.
    pub fn capture(
        &self,
        encoder: &mut CommandEncoder,
        field: &Field,
        ground: Ground<'_>,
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

        // The finest chunks already have a sample every metre of their sides.
        let factor = 1u32 << key.level.min(4);
        let step = (key.step() / f64::from(factor)) as f32;
        let profiles = if key.level == 0 {
            field.heights.clone()
        } else {
            self.edge_profiles(encoder, ground, key, factor)?
        };

        // Without water the shader never reads the water samples, so any
        // buffer fills the binding.
        let wet = key.level == 0 && field.water.is_some();
        let sites = field.water.as_ref().unwrap_or(&field.heights);
        let cfg = upload(
            device,
            "terrain capture",
            &[
                tile[0],
                tile[1],
                revision,
                u32::from(wet),
                skirt.to_bits(),
                factor,
                step.to_bits(),
            ],
        );
        let max_water = if wet { 64 * 64 * 6 } else { 1 };
        // Matches capture::Product and capture::Extras in the shader.
        const _: () = assert!(crate::mesh::V == 4096 && size_of::<Rim>() == 80);
        let vertex_bytes = 8192 * size_of::<Vertex>();
        let index_bytes = 36864 * size_of::<u32>();
        let product = storage(
            device,
            "joined terrain mesh",
            (vertex_bytes + index_bytes + max_water * size_of::<Shore>()) as u64,
            U::COPY_SRC,
        );
        let bytes = 16 + size_of::<Rim>() * 256 * factor as usize;
        let extras = storage(
            device,
            "terrain skirts and water",
            bytes as u64,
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
                    (5, chunk.indices()),
                    (6, &profiles),
                    (7, &product),
                ],
            )
            .run(&mut encoder.begin_compute_pass(&Default::default()), 1);
        let mut size = 0;
        let sources = [chunk.info(), &product, &extras];
        let [_, vertices, extras] = sources.map(|b| {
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
            indices: vertices + vertex_bytes,
            water: vertices + vertex_bytes + index_bytes,
            extras,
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
        let [revision, perimeter, water, added]: [u32; 4] =
            bytemuck::pod_read_unaligned(rows(self.extras));
        let report = info.committed;
        if info.attempt.status == 2 && report.revision == self.revision && revision == 0 {
            return Err("GPU terrain boundary failed the winding or area audit".into());
        }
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
        if added >= perimeter
            || perimeter > 4096
            || report.vertices > 4096
            || report.faces > 8192
            || report.faces + perimeter - added + 2 != 2 * report.vertices
        {
            return Err("Inconsistent GPU terrain edge profile".into());
        }
        let vertices =
            live::<Vertex>(&bytes[self.vertices..self.indices], report.vertices + added)?;
        let indices = live::<u32>(&bytes[self.indices..self.water], 3 * (report.faces + added))?;
        let rim = live(&bytes[self.extras + 16..], perimeter)?;
        let water = live(&bytes[self.water..self.extras], water)?;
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
