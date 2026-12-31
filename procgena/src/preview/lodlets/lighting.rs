//! Trace sky and sun visibility for every receiver, including the ground.
//! Keep these estimates separate until Studio combines them with local shadows.
use super::bakes::Model;
use crate::preview::{
    develop::{Exposure, VISIBILITY, bind, onto},
    render::LodletsView,
};
use glam::{Mat4, Vec3};
use lodlets_wgpu::{
    draw::{Camera, Scene},
    lighting::{LIGHT_GRID, LightGrid, LightScene},
};
use std::sync::Arc;
use wgpu::{util::DeviceExt, *};

/// One grid shared by both effects. Only the camera moves between updates.
#[derive(Default)]
pub(super) struct Lighting {
    pipeline: Option<RenderPipeline>,
    grid: Option<LightGrid>,
    /// Uploaded density samples and the camera's grid, shared by both effects.
    bytes: u64,
    failed: bool,
    effects: [f32; 2],
}

impl Lighting {
    /// Call when the specimens or their placements change.
    pub fn invalidate(&mut self) {
        self.grid = None;
        self.bytes = 0;
        self.failed = false;
    }

    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    pub fn active(&self) -> bool {
        self.grid.is_some()
    }

    /// The complete scene casts shadows, including offscreen instances and
    /// those for which the loader has only the coarsest level.
    pub fn prepare(
        &mut self,
        device: &Device,
        scene: &Scene,
        models: &[Option<Arc<Model>>],
        options: LodletsView,
    ) {
        if scene.is_empty() || (!options.sky_occlusion && !options.voxel_shadows) {
            self.invalidate();
            return;
        }
        self.effects = [options.sky_occlusion, options.voxel_shadows].map(f32::from);
        if self.active() || self.failed {
            return;
        }
        self.pipeline.get_or_insert_with(|| pipeline(device));
        let mut worlds = vec![vec![]; models.len()];
        for (_, entry) in scene.iter() {
            if let Some(i) = entry.object.look {
                worlds[i].push(entry.object.world);
            }
        }
        let mut lights = LightScene::default();
        let mut bytes = 0;
        for (model, placements) in models.iter().zip(worlds) {
            let Some(light) = model
                .as_ref()
                .and_then(|m| m.ready())
                .and_then(|m| m.light.as_ref())
            else {
                continue;
            };
            if let Err(error) = lights.add(light.clone(), placements) {
                bevy::log::warn!("Can't place a specimen in the light grid: {error:#}");
                continue;
            }
            for field in light.fields() {
                bytes += size_of_val(field.samples()) as u64;
            }
        }
        match LightGrid::new(device, &lights, 0.5) {
            Ok(grid) => {
                for binding in grid.bindings() {
                    if let BindingResource::Buffer(b) = binding.resource {
                        bytes += b.buffer.size();
                    }
                }
                self.bytes = bytes;
                self.grid = Some(grid);
            }
            Err(error) => {
                self.failed = true;
                bevy::log::warn!("Can't create the light grid: {error:#}");
            }
        }
    }

    pub fn apply(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        exposure: &Exposure,
        camera: Camera,
        sun: Vec3,
        frame: u32,
    ) {
        let (Some(grid), Some(pipeline)) = (&mut self.grid, &self.pipeline) else {
            return;
        };
        let world = camera.view_from_world.inverse();
        let from_clip = (world * camera.clip_from_view.as_dmat4().inverse()).as_mat4();
        // The eye of a parallel camera can be far outside the picture.
        let centre = if camera.clip_from_view.w_axis.w == 0. {
            world.w_axis.truncate().as_vec3()
        } else {
            let inverse = camera.clip_from_world.as_dmat4().inverse().as_mat4();
            inverse.project_point3(Vec3::Z * 0.5)
        };
        grid.update(device, encoder, centre);
        let cells = device.create_bind_group(&BindGroupDescriptor {
            label: Some("Lighting densities"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &grid.bindings(),
        });
        let uniform = parameters(device, from_clip, sun, self.effects, frame);
        let inputs = [
            uniform.as_entire_binding(),
            BindingResource::TextureView(&exposure.depth),
        ];
        let screen = bind(
            device,
            &pipeline.get_bind_group_layout(1),
            inputs.into_iter(),
        );
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Sky occlusion and voxel shadows"),
            color_attachments: &[Some(onto(&exposure.share, LoadOp::Load))],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &cells, &[]);
        pass.set_bind_group(1, &screen, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn parameters(d: &Device, from_clip: Mat4, sun: Vec3, effects: [f32; 2], frame: u32) -> Buffer {
    let mut data = [0f32; 24];
    data[..16].copy_from_slice(&from_clip.to_cols_array());
    data[16..19].copy_from_slice(&sun.to_array());
    data[20..22].copy_from_slice(&effects);
    data[22] = (frame % 32) as f32;
    d.create_buffer_init(&util::BufferInitDescriptor {
        label: Some("Light grid view"),
        contents: bytemuck::cast_slice(&data),
        usage: BufferUsages::UNIFORM,
    })
}

fn pipeline(d: &Device) -> RenderPipeline {
    let shader = include_str!("../shaders/lodlets/visibility.wgsl");
    let label = Some("Visibility of the sky and sun");
    let module = &d.create_shader_module(ShaderModuleDescriptor {
        label,
        source: ShaderSource::Wgsl([LIGHT_GRID, shader].join("\n").into()),
    });
    // Keep screen-space visibility in red for the final shading step.
    let targets = [Some(ColorTargetState {
        format: VISIBILITY,
        blend: None,
        write_mask: ColorWrites::GREEN | ColorWrites::BLUE,
    })];
    d.create_render_pipeline(&RenderPipelineDescriptor {
        label,
        layout: None,
        vertex: VertexState {
            module,
            entry_point: Some("whole_view"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(FragmentState {
            module,
            entry_point: Some("visibility"),
            targets: &targets,
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}
