//! Keep Procgena Stone's own marching cubes and dual contouring pipelines.
use super::*;
use procgena_stone::{
    StonePreset, TextureCompression, TextureMap, TextureSize,
    gpu::{GpuStoneGenerator, GpuStoneRequest, GpuStoneStatus},
    texture_path,
};
use wgpu::BufferUsages as U;
pub struct Stones {
    native: GpuStoneGenerator,
    expand: wgpu::ComputePipeline,
}
impl Stones {
    pub fn new(d: &wgpu::Device) -> Self {
        Self {
            native: GpuStoneGenerator::new(d),
            expand: pipeline(d, "expand"),
        }
    }
    pub fn encode(
        &self,
        d: &wgpu::Device,
        e: &mut wgpu::CommandEncoder,
        s: &Specimen,
    ) -> Result<GpuMesh, String> {
        let o = s.options::<StonePreset>()?;
        let resolution = o.mesh.game_level.resolution;
        let m = &o.material;
        let materials = Materials {
            roughness: Some(m.roughness),
            metallic: m.metallic,
            projection: [m.texture_size, 0.],
            surface: Some(format!(
                "stone/{}",
                texture_path(
                    &m.texture,
                    TextureSize::Size512,
                    TextureMap::Color,
                    TextureCompression::Bc7
                )
            )),
            ..Default::default()
        };
        let tint = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Stone material"),
            contents: bytemuck::bytes_of(&plan::rgb(m.color, m.texture_size)),
            usage: U::UNIFORM,
        });
        let request = GpuStoneRequest::new(o, resolution);
        let count = request.index_capacity;
        let size = u64::from(count) * size_of::<Vertex>() as u64;
        if size > d.limits().max_storage_buffer_binding_size
            || count.div_ceil(LANES) > d.limits().max_compute_workgroups_per_dimension
        {
            return Err("Reduce the stone resolution for this GPU".into());
        }
        let batch = self
            .native
            .encode(d, e, &[request])
            .map_err(|e| e.to_string())?;
        let buffer = |size, usage| {
            d.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Stone"),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let vertices = buffer(size, U::STORAGE | U::VERTEX | U::COPY_SRC);
        let range = &batch.ranges[0];
        let bounds = Bounds {
            embed_scale: range.scale,
            ..Default::default()
        }
        .buffer(d);
        e.copy_buffer_to_buffer(
            &batch.status,
            range.status_offset + GpuStoneStatus::EMBED_DEPTH_OFFSET,
            &bounds,
            std::mem::offset_of!(Bounds, embed_depth) as u64,
            size_of::<f32>() as u64,
        );
        let entries = [
            &vertices,
            &bounds,
            &batch.vertices,
            &batch.indices,
            &batch.draw_args,
            &tint,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, b)| wgpu::BindGroupEntry {
            binding: i as u32 + 2,
            resource: b.as_entire_binding(),
        })
        .collect::<Vec<_>>();
        let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Expand stone"),
            layout: &self.expand.get_bind_group_layout(0),
            entries: &entries,
        });
        let mut pass = e.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        pass.set_pipeline(&self.expand);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(count.div_ceil(LANES), 1, 1);
        Ok(GpuMesh {
            vertices,
            vertex_count: count,
            indirect: Some(batch.draw_args),
            bounds,
            materials,
        })
    }
}
