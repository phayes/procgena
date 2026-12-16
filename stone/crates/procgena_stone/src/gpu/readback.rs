//! Host copies for queries, tagged specimens and file encoders.
//! Read status first so an overflow never publishes a partial mesh.

use glam::{Mat3, Vec3};
use procgena_specimen::gpu::Compute;

use super::{GPU_VERTEX_SIZE, GpuMeshRange, GpuStoneGenerator, GpuStoneRequest, GpuStoneStatus};
use crate::{CarveSphere, OptionsError, StoneField, StoneMesh, StoneOptions, StonePlacement};

fn decode_cuts(bytes: &[u8]) -> Vec<CarveSphere> {
    bytes
        .as_chunks::<16>()
        .0
        .iter()
        .map(|c| {
            let words = c.as_chunks::<4>().0;
            CarveSphere {
                center: Vec3::from_array(std::array::from_fn(|i| f32::from_le_bytes(words[i]))),
                radius: f32::from_le_bytes(words[3]),
            }
        })
        .collect()
}

/// Standalone analytic queries only need the first pass. Use the same
/// controls and cutting table as the meshing and contact pipelines.
pub(crate) fn cuts(
    gpu: &Compute,
    options: &StoneOptions,
) -> Result<Vec<CarveSphere>, OptionsError> {
    use wgpu::util::DeviceExt;
    let d = gpu.device();
    let generator = gpu.pipeline(GpuStoneGenerator::new);
    let controls = super::pack_controls(options, crate::MIN_RESOLUTION, &Default::default());
    let buffer = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Stone field cuts"),
        contents: &controls,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
    });
    let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Stone field cuts"),
        layout: &generator.layouts.cuts,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    });
    let mut e = d.create_command_encoder(&Default::default());
    {
        let mut pass = e.begin_compute_pass(&Default::default());
        pass.set_pipeline(&generator.pipelines.cuts);
        pass.set_bind_group(0, &group, &[0]);
        pass.dispatch_workgroups(crate::MAX_CARVE_STEPS.div_ceil(64), 1, 1);
    }
    let bytes = gpu
        .read_slices(e, &[(&buffer, 96, u64::from(options.carve.steps) * 16)])
        .map_err(OptionsError::Gpu)?;
    Ok(decode_cuts(&bytes[0]))
}

impl GpuMeshRange {
    /// Copy this mesh's committed range. Positions remain in pool units.
    /// Apply `scale` once for a specimen in metres. The status must come
    /// from the same submitted batch as the two buffers.
    pub fn read_mesh(
        &self,
        gpu: &Compute,
        vertices: &wgpu::Buffer,
        indices: &wgpu::Buffer,
        status: GpuStoneStatus,
    ) -> Result<StoneMesh, String> {
        if !status.fits()
            || status.vertex_count > self.vertex_capacity
            || status.index_count > self.index_capacity
            || !status.index_count.is_multiple_of(3)
        {
            return Err("stone GPU mesh has incomplete ranges".into());
        }
        let encoder = gpu.device().create_command_encoder(&Default::default());
        let bytes = gpu.read_slices(
            encoder,
            &[
                (
                    vertices,
                    u64::from(self.vertex_base) * GPU_VERTEX_SIZE,
                    u64::from(status.vertex_count) * GPU_VERTEX_SIZE,
                ),
                (
                    indices,
                    u64::from(self.index_base) * 4,
                    u64::from(status.index_count) * 4,
                ),
            ],
        )?;
        let mut mesh = StoneMesh::default();
        for v in bytes[0].as_chunks::<24>().0 {
            let words = v.as_chunks::<4>().0;
            mesh.positions
                .push(std::array::from_fn(|i| f32::from_le_bytes(words[i])));
            mesh.normals
                .push(std::array::from_fn(|i| f32::from_le_bytes(words[i + 3])));
        }
        mesh.indices = bytes[1]
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(u32::from_le_bytes)
            .collect();
        if mesh.indices.iter().any(|&i| i >= status.vertex_count)
            || !mesh
                .positions
                .iter()
                .chain(&mesh.normals)
                .flatten()
                .all(|v| v.is_finite())
        {
            return Err("invalid stone GPU surface".into());
        }
        Ok(mesh)
    }
}

/// All requests in this private path describe levels of a single shape.
pub(crate) fn levels<const N: usize>(
    gpu: &Compute,
    options: &StoneOptions,
    resolutions: [u32; N],
) -> Result<(StoneField, StonePlacement, [StoneMesh; N]), OptionsError> {
    levels_in(gpu, options, resolutions, options.scale)
}

/// A field-space query bypasses placement and scaling at vertex emission.
pub(crate) fn unplaced(
    gpu: &Compute,
    options: &StoneOptions,
    resolution: u32,
) -> Result<StoneMesh, OptionsError> {
    let (_, _, [mesh]) = levels_in(gpu, options, [resolution], -1.0)?;
    Ok(mesh)
}

fn levels_in<const N: usize>(
    gpu: &Compute,
    options: &StoneOptions,
    resolutions: [u32; N],
    output_scale: f32,
) -> Result<(StoneField, StonePlacement, [StoneMesh; N]), OptionsError> {
    options.validate()?;
    let generator = gpu.pipeline(GpuStoneGenerator::new);
    let mut requests = resolutions.map(|r| GpuStoneRequest::new(options.clone(), r));
    for _ in 0..4 {
        let mut encoder = gpu.device().create_command_encoder(&Default::default());
        let (batch, scratch) = generator
            .encode_output(gpu.device(), &mut encoder, &requests, output_scale)
            .map_err(|e| OptionsError::Gpu(e.to_string()))?;
        let bytes = gpu
            .read_slices(
                encoder,
                &[
                    (&batch.status, 0, batch.status.size()),
                    (&scratch.controls, 96, 16 * u64::from(options.carve.steps)),
                ],
            )
            .map_err(OptionsError::Gpu)?;
        let statuses = GpuStoneStatus::decode(&bytes[0]);
        if statuses.iter().any(|s| !s.fits()) {
            for (r, status) in requests.iter_mut().zip(&statuses) {
                r.grow_to_fit(status);
            }
            continue;
        }
        let words = bytes[0].as_chunks::<4>().0;
        let vec =
            |k: usize| Vec3::from_array(std::array::from_fn(|i| f32::from_le_bytes(words[k + i])));
        let placement = StonePlacement::from_gpu(
            Mat3::from_cols(vec(4), vec(8), vec(12)),
            vec(16),
            statuses[0].embed_depth,
        );
        let cuts = decode_cuts(&bytes[1]);
        let field = StoneField::from_gpu(options, cuts);
        let mut meshes = std::array::from_fn(|_| StoneMesh::default());
        for ((range, status), mesh) in batch.ranges.iter().zip(statuses).zip(&mut meshes) {
            *mesh = range
                .read_mesh(gpu, &batch.vertices, &batch.indices, status)
                .map_err(OptionsError::Gpu)?;
        }
        return Ok((field, placement, meshes));
    }
    Err(OptionsError::Gpu(
        "stone capacity exhausted after four attempts".into(),
    ))
}
