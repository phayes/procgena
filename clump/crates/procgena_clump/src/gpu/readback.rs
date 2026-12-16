//! Upload an imported or tagged host once and obtain an explicit copy of
//! the generated surface for Bevy mesh assets or further host queries.

use glam::Affine3A;
use procgena_specimen::{Surface, gpu::Compute};
use wgpu::util::{BufferInitDescriptor, DeviceExt};

use super::{
    GPU_VERTEX_SIZE, GpuClumpGenerator, GpuClumpRequest, GpuClumpStatus, GpuSurfaceInput,
    GpuVertexFormat,
};
use crate::{BuildStats, Clump, ClumpError, ClumpMesh, ClumpOptions};

impl Clump {
    /// Grow on an existing resident host range. The input transform and
    /// options use the same space. The caller supplies an initial area
    /// estimate for allocation only. The GPU decides the covered surface.
    pub fn on_gpu(
        gpu: &Compute,
        surface: GpuSurfaceInput<'_>,
        options: &ClumpOptions,
        covered_area: f32,
    ) -> Result<Self, ClumpError> {
        options.validate()?;
        let generator = gpu.pipeline(GpuClumpGenerator::new);
        let mut request = GpuClumpRequest::new(surface, options.clone(), covered_area);
        // A refinement pass can exhaust its work arena before reaching the
        // final count. Retry the same input and seed with growing capacities.
        for _ in 0..12 {
            let mut encoder = gpu.device().create_command_encoder(&Default::default());
            let batch = generator
                .encode(gpu.device(), &mut encoder, std::slice::from_ref(&request))
                .map_err(|e| ClumpError::Gpu(e.to_string()))?;
            let status_bytes = gpu
                .read(encoder, &[&batch.status])
                .map_err(ClumpError::Gpu)?;
            let status = GpuClumpStatus::decode(&status_bytes[0]);
            if status.input_overflow {
                return Err(ClumpError::Gpu(
                    "host mesh exceeds its declared range".into(),
                ));
            }
            if status.vertex_overflow || status.index_overflow {
                if status.vertex_overflow {
                    request.vertex_capacity = request.vertex_capacity.saturating_mul(2).max(64);
                }
                if status.index_overflow {
                    request.index_capacity = request.index_capacity.saturating_mul(2).max(192);
                }
                request.grow_to_fit(&status);
                continue;
            }
            if options.mesh.strict && status.crossings > 0 {
                return Err(ClumpError::Gpu(format!(
                    "{} unresolved strict-mode crossings",
                    status.crossings
                )));
            }
            if status.slope_unsettled || status.simplify_rounds_capped {
                return Err(ClumpError::Gpu(
                    "clump did not converge within its pass budget".into(),
                ));
            }
            let range = batch.ranges[0];
            if status.vertex_count > range.vertex_capacity
                || status.index_count > range.index_capacity
                || !status.index_count.is_multiple_of(3)
            {
                return Err(ClumpError::Gpu("invalid GPU clump range".into()));
            }
            let encoder = gpu.device().create_command_encoder(&Default::default());
            let bytes = gpu
                .read_slices(
                    encoder,
                    &[
                        (
                            &batch.vertices,
                            u64::from(range.vertex_base) * GPU_VERTEX_SIZE,
                            u64::from(status.vertex_count) * GPU_VERTEX_SIZE,
                        ),
                        (
                            &batch.indices,
                            u64::from(range.index_base) * 4,
                            u64::from(status.index_count) * 4,
                        ),
                    ],
                )
                .map_err(ClumpError::Gpu)?;
            let mut mesh = ClumpMesh::default();
            for vertex in bytes[0].as_chunks::<28>().0 {
                let words = vertex.as_chunks::<4>().0;
                mesh.positions
                    .push(std::array::from_fn(|i| f32::from_le_bytes(words[i])));
                mesh.normals
                    .push(std::array::from_fn(|i| f32::from_le_bytes(words[i + 3])));
                mesh.fade.push(f32::from_le_bytes(words[6]));
            }
            mesh.indices = bytes[1]
                .as_chunks::<4>()
                .0
                .iter()
                .copied()
                .map(u32::from_le_bytes)
                .collect();
            if !mesh.is_empty() {
                Surface::new(&mesh.positions, &mesh.normals, &mesh.indices)?;
            }
            return Ok(Self {
                options: options.clone(),
                mesh,
                stats: BuildStats {
                    clumps: status.clumps as usize,
                    folded: status.folded as usize,
                    thinned: status.thinned as usize,
                    crossings: status.crossings as usize,
                },
            });
        }
        Err(ClumpError::Gpu("clump work capacity exhausted".into()))
    }

    /// Import a validated tagged or external surface into the generator's
    /// position/normal input format. All growth and topology run on device.
    pub fn with_compute(
        gpu: &Compute,
        surface: Surface<'_>,
        options: &ClumpOptions,
    ) -> Result<Self, ClumpError> {
        options.validate()?;
        let upload = |label, bytes: &[u8]| {
            gpu.device().create_buffer_init(&BufferInitDescriptor {
                label: Some(label),
                contents: bytes,
                usage: wgpu::BufferUsages::STORAGE,
            })
        };
        let limit = gpu.device().limits().max_storage_buffer_binding_size;
        if surface.positions().len() as u64 * 24 > limit
            || surface.indices().len() as u64 * 4 > limit
        {
            return Err(ClumpError::Gpu(
                "clump host exceeds the device buffer limit".into(),
            ));
        }
        let vertex_bytes: Vec<_> = surface
            .positions()
            .iter()
            .zip(surface.normals())
            .flat_map(|(p, n)| p.iter().chain(n))
            .flat_map(|x| x.to_le_bytes())
            .collect();
        let index_bytes: Vec<_> = surface
            .indices()
            .iter()
            .flat_map(|x| x.to_le_bytes())
            .collect();
        let args = [surface.indices().len() as u32, 1, 0, 0, 0];
        let draw_bytes: Vec<_> = args.into_iter().flat_map(u32::to_le_bytes).collect();
        let input = GpuSurfaceInput {
            vertices: &upload("Clump host vertices", &vertex_bytes),
            indices: &upload("Clump host indices", &index_bytes),
            draw_args: &upload("Clump host draw", &draw_bytes),
            draw_args_offset: 0,
            format: GpuVertexFormat::POSITION_NORMAL,
            transform: Affine3A::IDENTITY,
            vertex_capacity: surface.positions().len() as u32,
            triangle_capacity: surface.triangle_count() as u32,
            closed: None,
        };
        let (lo, hi) = surface.bounds();
        let size = hi - lo;
        let area = (size.x * size.z).max(size.y * size.x).max(size.y * size.z);
        Self::on_gpu(gpu, input, options, area)
    }
}
