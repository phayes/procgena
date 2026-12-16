//! Resident triangle streams, including tagged Studio and Flora output.
use super::{GpuSurfaceInput, GpuVertexFormat};
use crate::{Clump, ClumpError, ClumpOptions};
use procgena_specimen::{TagSet, gpu::Compute};
use wgpu::{Buffer, BufferUsages as U, ComputePipeline, Device, util::DeviceExt};

/// Tags of a triangle list's part and material. Each absent selector is
/// a wildcard. A matching rule admits the triangle when its tags pass the
/// clump's `grows_on` filter.
#[derive(Clone, Debug)]
pub struct GpuClumpPart {
    /// Part number in the source vertex.
    pub part: Option<u32>,
    /// Material number in the source vertex.
    pub material: Option<u32>,
    /// Tags assigned to this surface.
    pub tags: TagSet,
}

/// A non-indexed triangle stream. Vertex and indirect draw buffers must
/// have STORAGE usage and belong to this compute context.
pub struct GpuTriangleList {
    /// The rendering device and queue.
    pub compute: Compute,
    /// Interleaved vertices.
    pub vertices: Buffer,
    /// One DrawIndirectArgs record, including the live vertex count.
    pub draw_args: Buffer,
    /// Position, normal and stride in bytes.
    pub format: GpuVertexFormat,
    /// Byte offset of the u32 part selector.
    pub part_offset: u32,
    /// Byte offset of the u32 material selector.
    pub material_offset: u32,
    /// Upper bound on vertices, used only to size the scan.
    pub vertex_capacity: u32,
    /// Initial area estimate for clump allocation, in square metres.
    pub covered_area: f32,
    /// Per-part tag rules.
    pub parts: Vec<GpuClumpPart>,
}

struct Selection {
    classify: ComputePipeline,
    prefix: ComputePipeline,
    copy: ComputePipeline,
}

impl Selection {
    fn new(device: &Device) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Clump surface selection"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!(concat!(env!("OUT_DIR"), "/triangle_list.wgsl")).into(),
            ),
        });
        let pipeline = |name| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                module: &module,
                layout: None,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            classify: pipeline("select_triangles"),
            prefix: pipeline("prefix"),
            copy: pipeline("copy_triangles"),
        }
    }
}

impl GpuTriangleList {
    /// Select faces and grow a clump without downloading or re-uploading
    /// host geometry. Only the compacted length crosses back for sizing.
    ///
    /// # Errors
    /// Returns layout, capacity or generation errors.
    pub fn grow(&self, options: &ClumpOptions) -> Result<Clump, ClumpError> {
        options.validate()?;
        let empty = || {
            Ok(Clump {
                options: options.clone(),
                mesh: Default::default(),
                stats: Default::default(),
            })
        };
        let f = self.format;
        let mut words = vec![
            f.stride / 4,
            f.position_offset / 4,
            f.normal_offset / 4,
            0,
            self.part_offset / 4,
            self.material_offset / 4,
            0,
            0,
        ];
        for rule in self
            .parts
            .iter()
            .filter(|r| options.grows_on.matches(&r.tags))
        {
            words.extend([
                rule.part.unwrap_or_default(),
                rule.material.unwrap_or_default(),
                u32::from(rule.part.is_some()),
                u32::from(rule.material.is_some()),
            ]);
        }
        if words.len() == 8 || self.vertex_capacity == 0 {
            return empty();
        }
        let d = self.compute.device();
        let limits = d.limits();
        let limit = limits
            .max_buffer_size
            .min(limits.max_storage_buffer_binding_size);
        let triangles = self.vertex_capacity / 3;
        let groups = triangles.div_ceil(64);
        let valid = |offset: u32, bytes| {
            offset.is_multiple_of(4) && offset.checked_add(bytes).is_some_and(|end| end <= f.stride)
        };
        if !f.stride.is_multiple_of(4)
            || !valid(f.position_offset, 12)
            || !valid(f.normal_offset, 12)
            || !valid(self.part_offset, 4)
            || !valid(self.material_offset, 4)
            || groups == 0
            || groups > limits.max_compute_workgroups_per_dimension
            || self.vertices.size() > limit
            || self.draw_args.size() > limit
            || self.draw_args.size() < 16
            || !self.vertices.usage().contains(U::STORAGE)
            || !self.draw_args.usage().contains(U::STORAGE)
            || u64::from(self.vertex_capacity) * u64::from(f.stride) > self.vertices.size()
        {
            return Err(ClumpError::Gpu(
                "Invalid resident triangle buffer or format".into(),
            ));
        }
        let pipes = self.compute.pipeline(Selection::new);
        let bytes = words
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>();
        let rules = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Clump part rules"),
            contents: &bytes,
            usage: U::STORAGE,
        });
        let buffer = |size| {
            d.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Selected clump host"),
                size,
                usage: U::STORAGE | U::COPY_SRC,
                mapped_at_creation: false,
            })
        };
        let slots = buffer(u64::from(triangles) * 4);
        let blocks = buffer(u64::from(groups) * 4);
        let args = buffer(20);
        let dispatch = |encoder: &mut wgpu::CommandEncoder,
                        pipeline: &ComputePipeline,
                        bindings: &[(u32, &Buffer)],
                        n| {
            let entries: Vec<_> = bindings
                .iter()
                .map(|&(binding, b)| wgpu::BindGroupEntry {
                    binding,
                    resource: b.as_entire_binding(),
                })
                .collect();
            let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Select clump host"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &entries,
            });
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(n, 1, 1);
        };
        let mut encoder = d.create_command_encoder(&Default::default());
        let input = [
            (0, &self.vertices),
            (1, &self.draw_args),
            (2, &rules),
            (3, &slots),
            (4, &blocks),
        ];
        dispatch(&mut encoder, &pipes.classify, &input, groups);
        dispatch(
            &mut encoder,
            &pipes.prefix,
            &[input[0], input[1], input[2], input[3], input[4], (5, &args)],
            1,
        );
        let status = self
            .compute
            .read_slices(encoder, &[(&args, 0, 4)])
            .map_err(ClumpError::Gpu)?;
        let live = u32::from_le_bytes(status[0][..4].try_into().unwrap());
        if live == 0 {
            return empty();
        }
        if live > self.vertex_capacity || u64::from(live) * 24 > limit {
            return Err(ClumpError::Gpu(
                "Resident triangle draw exceeds its declared capacity".into(),
            ));
        }
        let vertices = buffer(u64::from(live) * 24);
        let indices = buffer(u64::from(live) * 4);
        let mut encoder = d.create_command_encoder(&Default::default());
        dispatch(
            &mut encoder,
            &pipes.copy,
            &[
                input[0],
                input[1],
                input[2],
                input[3],
                input[4],
                (6, &vertices),
                (7, &indices),
            ],
            groups,
        );
        self.compute.queue().submit([encoder.finish()]);
        Clump::on_gpu(
            &self.compute,
            GpuSurfaceInput {
                vertices: &vertices,
                indices: &indices,
                draw_args: &args,
                draw_args_offset: 0,
                format: GpuVertexFormat::POSITION_NORMAL,
                transform: glam::Affine3A::IDENTITY,
                vertex_capacity: live,
                triangle_capacity: live / 3,
                closed: None,
            },
            options,
            self.covered_area,
        )
    }
}
