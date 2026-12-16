//! Host callbacks supply only their raw values. Each GPU submission owns
//! whole rows, keeping even the largest bake inside a bounded allocation.

use super::{CoverBuffer, MAX_BAKE_TEXELS, PlacementInput, PlantBake};
use glam::Vec2;
use procgena_core::placement::lattice::to_metres;
use procgena_specimen::gpu::Compute;
use wgpu::{Buffer, BufferUsages as U, CommandEncoder, ComputePipeline, Device, util::DeviceExt};

struct Bake {
    sample: ComputePipeline,
    exclude: ComputePipeline,
}

impl Bake {
    fn new(d: &Device) -> Self {
        // This standalone WESL module uses only core WGSL constructs.
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Cover masks"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../shaders/bake.wesl").into()),
        });
        let stage = |name| {
            d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                module: &module,
                layout: None,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            sample: stage("bake"),
            exclude: stage("exclude"),
        }
    }
}

fn dispatch(
    d: &Device,
    e: &mut CommandEncoder,
    p: &ComputePipeline,
    bindings: &[(u32, &Buffer)],
    groups: [u32; 2],
) {
    let entries: Vec<_> = bindings
        .iter()
        .map(|&(binding, b)| wgpu::BindGroupEntry {
            binding,
            resource: b.as_entire_binding(),
        })
        .collect();
    let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Cover grid"),
        layout: &p.get_bind_group_layout(0),
        entries: &entries,
    });
    let mut pass = e.begin_compute_pass(&Default::default());
    pass.set_pipeline(p);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(groups[0], groups[1], 1);
}

impl CoverBuffer {
    /// Bake using an existing renderer or worker device. The supplied
    /// callbacks are read at each texel centre in double-precision world
    /// space. Compute evaluates coverage, slope rejection and exclusions.
    ///
    /// # Errors
    ///
    /// Reports insufficient storage or a GPU submission or mapping failure.
    pub fn bake_with_compute(
        &self,
        gpu: &Compute,
        input: &PlacementInput<'_>,
        cell_size: f32,
    ) -> Result<PlantBake, String> {
        let size = input.area.size.max(Vec2::ZERO);
        let count =
            |length: f32| ((length / cell_size.max(1e-3)).ceil() as u32).clamp(1, MAX_BAKE_TEXELS);
        let texels = [count(size.x), count(size.y)];
        let [columns, rows] = texels;
        let mut output = PlantBake {
            texels,
            size,
            heights: Vec::with_capacity((columns * rows) as usize),
            density: Vec::with_capacity((columns * rows) as usize),
        };
        let d = gpu.device();
        let limit = d
            .limits()
            .max_storage_buffer_binding_size
            .min(d.limits().max_buffer_size);
        let max_groups = d.limits().max_compute_workgroups_per_dimension;
        let stripe = (limit.min(16 << 20) / (16 * u64::from(columns))) as u32;
        if stripe == 0 {
            return Err("GPU cannot hold a row of cover samples".into());
        }
        let pipelines = gpu.pipeline(Bake::new);
        let upload = |contents: &[u8], usage| {
            d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Cover bake inputs"),
                contents,
                usage,
            })
        };
        let mut footprints = Vec::new();
        if let Some(exclude) = input.exclude {
            for disc in exclude.discs() {
                let local = (disc.centre.to_world() - input.area.centre).as_vec2();
                footprints.push([local.x, local.y, to_metres(disc.radius) as f32, 0.]);
            }
        }
        if footprints.len() as u64 * 16 > limit {
            return Err("Too many cover exclusions for this device".into());
        }
        let discs =
            (!footprints.is_empty()).then(|| upload(bytemuck::cast_slice(&footprints), U::STORAGE));
        for first in (0..rows).step_by(stripe as usize) {
            let height = stripe.min(rows - first);
            let len = columns * height;
            let mut samples = Vec::with_capacity(len as usize);
            for z in first..first + height {
                for x in 0..columns {
                    let world = input.area.world(output.texel_centre(x, z));
                    let ground = input.ground.sample(world);
                    let mask = input.mask.map_or(1., |m| m.density(world));
                    samples.push([ground.height, ground.gradient.x, ground.gradient.y, mask]);
                }
            }
            let grid = upload(
                bytemuck::cast_slice(&[
                    size.x.to_bits(),
                    size.y.to_bits(),
                    columns,
                    rows,
                    first,
                    height,
                    self.max_slope.to_bits(),
                    0,
                ]),
                U::UNIFORM,
            );
            let source = upload(bytemuck::cast_slice(&samples), U::STORAGE);
            let result = d.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Cover heights and densities"),
                size: 8 * u64::from(len),
                usage: U::STORAGE | U::COPY_SRC,
                mapped_at_creation: false,
            });
            let mut e = d.create_command_encoder(&Default::default());
            dispatch(
                d,
                &mut e,
                &pipelines.sample,
                &[(0, &grid), (1, &source), (2, &result)],
                [columns.div_ceil(64), height],
            );
            if let Some(discs) = &discs {
                dispatch(
                    d,
                    &mut e,
                    &pipelines.exclude,
                    &[(0, &grid), (2, &result), (3, discs)],
                    [(footprints.len() as u32).min(max_groups), 1],
                );
            }
            let bytes = gpu.read(e, &[&result])?;
            for &[h, coverage] in bytemuck::cast_slice::<_, [f32; 2]>(&bytes[0]) {
                output.heights.push(h);
                output.density.push(coverage);
            }
        }
        Ok(output)
    }
}
