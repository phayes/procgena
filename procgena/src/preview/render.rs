use bevy::math::Vec3;
use procgena_gpu::{GpuMesh, Vertex};
use wgpu::{util::DeviceExt, *};

pub const FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;
pub(super) const DEPTH: TextureFormat = TextureFormat::Depth32Float;

#[derive(Clone, Copy, PartialEq)]
pub struct View {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub pan: [f32; 2],
    pub sun: f32,
    pub power: f32,
    pub mode: usize,
    pub focus: u32,
    pub isolate: bool,
    pub paper: bool,
    pub grid: bool,
}

impl Default for View {
    fn default() -> Self {
        Self {
            yaw: 0.48,
            pitch: 0.32,
            zoom: 1.,
            pan: [0., 0.],
            sun: -0.49,
            power: 1.18,
            mode: 0,
            focus: 0,
            isolate: false,
            paper: false,
            grid: true,
        }
    }
}

impl View {
    pub fn fit(&mut self) {
        self.zoom = 1.;
        self.pan = [0., 0.];
    }

    fn uniform(self, [w, h]: [u32; 2], m: &procgena_gpu::Materials, at: [f32; 2]) -> Vec<[f32; 4]> {
        let (w, h) = (w as f32, h as f32);
        let direction = |yaw: f32, pitch: f32| {
            Vec3::new(
                yaw.sin() * pitch.cos(),
                pitch.sin(),
                yaw.cos() * pitch.cos(),
            )
        };
        let eye = direction(self.yaw, self.pitch);
        let sun = direction(self.sun, 0.87);
        let half = 0.72 / self.zoom;
        let x = half * w / w.min(h);
        let y = half * h / w.min(h);
        let dx = self.pan[0] * half;
        let dy = self.pan[1] * half;
        let view = glam::camera::rh::proj::directx::orthographic(
            -x - dx,
            x - dx,
            -y + dy,
            y + dy,
            0.1,
            6.,
        ) * glam::camera::rh::view::look_at_mat4(eye * 3., Vec3::ZERO, Vec3::Y);
        let light =
            glam::camera::rh::proj::directx::orthographic(-0.91, 0.91, -0.91, 0.91, 0.1, 6.)
                * glam::camera::rh::view::look_at_mat4(sun * 3., Vec3::ZERO, Vec3::Y);
        let mut words = Vec::with_capacity(20);
        for m in [view, view.inverse(), light] {
            words.extend(m.to_cols_array_2d());
        }
        words.push(eye.extend(f32::from(self.paper)).to_array());
        words.push(sun.extend(self.power).to_array());
        words.push([w, h, self.mode as f32, f32::from(self.grid)]);
        words.push([
            m.cutoff,
            self.focus as f32 * if self.isolate { -1. } else { 1. },
            at[0] * 2. - 1.,
            1. - at[1] * 2.,
        ]);
        words.push(m.pattern_colour);
        words.push(m.pattern);
        words.push([
            m.projection[0],
            m.projection[1],
            m.roughness.unwrap_or(0.7),
            m.metallic,
        ]);
        words.push([
            m.stem_average[0],
            m.stem_average[1],
            m.stem_average[2],
            m.translucency,
        ]);
        words
    }
}

pub struct Stage {
    cast: RenderPipeline,
    pick: RenderPipeline,
    pub(super) maps: super::maps::Maps,
    repeat: Sampler,
    floor: RenderPipeline,
    shade: RenderPipeline,
    shadow: TextureView,
    sampler: Sampler,
}

/// Size-dependent attachments are shared between draws of the same size.
pub struct Target {
    pub size: [u32; 2],
    pub(super) depth: TextureView,
    pub(super) colour: TextureView,
}

pub(super) fn attachment(
    device: &Device,
    [width, height]: [u32; 2],
    format: TextureFormat,
    sample_count: u32,
) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some("Studio attachment"),
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            format,
            mip_level_count: 1,
            sample_count,
            dimension: TextureDimension::D2,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

impl Target {
    pub fn new(device: &Device, size: [u32; 2]) -> Self {
        Self {
            size,
            depth: attachment(device, size, DEPTH, 4),
            colour: attachment(device, size, FORMAT, 4),
        }
    }
}

impl Stage {
    pub fn new(device: &Device) -> Self {
        let module = device.create_shader_module(include_wgsl!("stage.wgsl"));
        let buffers = [Some(VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: VertexStepMode::Vertex,
            attributes: &[
                VertexAttribute {
                    format: VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                },
                VertexAttribute {
                    format: VertexFormat::Uint32,
                    offset: 12,
                    shader_location: 1,
                },
                VertexAttribute {
                    format: VertexFormat::Float32x3,
                    offset: 16,
                    shader_location: 2,
                },
                VertexAttribute {
                    format: VertexFormat::Float32x3,
                    offset: 32,
                    shader_location: 3,
                },
                VertexAttribute {
                    format: VertexFormat::Uint32,
                    offset: 44,
                    shader_location: 4,
                },
                VertexAttribute {
                    format: VertexFormat::Float32x2,
                    offset: 48,
                    shader_location: 5,
                },
                VertexAttribute {
                    format: VertexFormat::Uint32,
                    offset: 28,
                    shader_location: 6,
                },
            ],
        })];
        let pipeline = |vertex: &str, fragment: Option<&str>| {
            let floor = vertex == "stage";
            let pick = vertex == "pick_vertex";
            let cast = vertex == "shadow_vertex";
            let targets = [Some(
                if pick { TextureFormat::R32Uint } else { FORMAT }.into(),
            )];
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(vertex),
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    buffers: if floor { &[] } else { &buffers },
                    compilation_options: Default::default(),
                },
                fragment: fragment.map(|name| FragmentState {
                    module: &module,
                    entry_point: Some(name),
                    targets: if cast { &[] } else { &targets },
                    compilation_options: Default::default(),
                }),
                primitive: PrimitiveState::default(),
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(!floor),
                    depth_compare: Some(CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: MultisampleState {
                    count: if pick || cast { 1 } else { 4 },
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            cast: pipeline("shadow_vertex", Some("mask")),
            pick: pipeline("pick_vertex", Some("id_at")),
            maps: Default::default(),
            repeat: device.create_sampler(&SamplerDescriptor {
                address_mode_u: AddressMode::Repeat,
                address_mode_v: AddressMode::Repeat,
                min_filter: FilterMode::Linear,
                mag_filter: FilterMode::Linear,
                ..Default::default()
            }),
            floor: pipeline("stage", Some("backdrop")),
            shade: pipeline("model", Some("shade")),
            shadow: attachment(device, [1536, 1536], DEPTH, 1),
            sampler: device.create_sampler(&SamplerDescriptor {
                compare: Some(CompareFunction::LessEqual),
                min_filter: FilterMode::Linear,
                mag_filter: FilterMode::Linear,
                ..Default::default()
            }),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        queue: &Queue,
        device: &Device,
        encoder: &mut CommandEncoder,
        mesh: &GpuMesh,
        target: &Target,
        output: &TextureView,
        view: View,
        pick: Option<Pick>,
    ) {
        let maps = &mesh.materials;
        let base = self.maps.get(device, queue, maps.surface.as_deref());
        let leaf = self.maps.get(device, queue, maps.leaf.as_deref());
        let other = self.maps.get(device, queue, maps.secondary.as_deref());
        let camera = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Studio camera"),
            contents: bytemuck::cast_slice(&view.uniform(
                target.size,
                maps,
                pick.as_ref().map_or([0.; 2], |p| p.at),
            )),
            usage: BufferUsages::UNIFORM,
        });
        let entries = [
            BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            },
            BindGroupEntry {
                binding: 1,
                resource: mesh.bounds.as_entire_binding(),
            },
            BindGroupEntry {
                binding: 2,
                resource: BindingResource::TextureView(&self.shadow),
            },
            BindGroupEntry {
                binding: 3,
                resource: BindingResource::Sampler(&self.sampler),
            },
            BindGroupEntry {
                binding: 4,
                resource: BindingResource::TextureView(&base),
            },
            BindGroupEntry {
                binding: 5,
                resource: BindingResource::TextureView(&leaf),
            },
            BindGroupEntry {
                binding: 6,
                resource: BindingResource::TextureView(&other),
            },
            BindGroupEntry {
                binding: 7,
                resource: BindingResource::Sampler(&self.repeat),
            },
        ];
        let group = |pipeline: &RenderPipeline, bindings: &[usize]| {
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("Studio scene"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &bindings
                    .iter()
                    .map(|i| entries[*i].clone())
                    .collect::<Vec<_>>(),
            })
        };
        fn depth(view: &TextureView) -> RenderPassDepthStencilAttachment<'_> {
            RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(1.),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }
        }
        if let Some(pick) = pick {
            let color = device.create_texture(&TextureDescriptor {
                label: Some("Part at cursor"),
                size: Extent3d::default(),
                dimension: TextureDimension::D2,
                format: TextureFormat::R32Uint,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
                mip_level_count: 1,
                sample_count: 1,
                view_formats: &[],
            });
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Pick visible part"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &color.create_view(&Default::default()),
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(depth(&attachment(device, [1, 1], DEPTH, 1))),
                ..Default::default()
            });
            pass.set_pipeline(&self.pick);
            pass.set_bind_group(0, &group(&self.pick, &[0, 1, 5, 7]), &[]);
            pass.set_vertex_buffer(0, mesh.vertices.slice(..));
            draw_mesh(&mut pass, mesh);
            drop(pass);
            let word = device.create_buffer(&BufferDescriptor {
                label: Some("Part ID"),
                size: 4,
                usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            encoder.copy_texture_to_buffer(
                color.as_image_copy(),
                TexelCopyBufferInfo {
                    buffer: &word,
                    layout: Default::default(),
                },
                Extent3d::default(),
            );
            encoder.map_buffer_on_submit(&word.clone(), MapMode::Read, .., move |result| {
                if result.is_ok()
                    && let Ok(bytes) = word.get_mapped_range(..)
                {
                    (pick.done)(u32::from_ne_bytes(bytes[..4].try_into().unwrap()));
                }
            });
        }
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Cast shadows"),
                depth_stencil_attachment: Some(depth(&self.shadow)),
                ..Default::default()
            });
            pass.set_pipeline(&self.cast);
            pass.set_bind_group(0, &group(&self.cast, &[0, 1, 5, 7]), &[]);
            pass.set_vertex_buffer(0, mesh.vertices.slice(..));
            draw_mesh(&mut pass, mesh);
        }
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Specimen stage"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &target.colour,
                depth_slice: None,
                resolve_target: Some(output),
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(depth(&target.depth)),
            ..Default::default()
        });
        pass.set_pipeline(&self.floor);
        pass.set_bind_group(0, &group(&self.floor, &[0, 1, 2, 3]), &[]);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&self.shade);
        pass.set_bind_group(0, &group(&self.shade, &[0, 1, 2, 3, 4, 5, 6, 7]), &[]);
        pass.set_vertex_buffer(0, mesh.vertices.slice(..));
        draw_mesh(&mut pass, mesh);
    }
}
pub struct Pick {
    pub at: [f32; 2],
    pub done: Box<dyn FnOnce(u32) + Send>,
}
fn draw_mesh(pass: &mut RenderPass<'_>, mesh: &GpuMesh) {
    if let Some(args) = &mesh.indirect {
        pass.draw_indirect(args, 0)
    } else {
        pass.draw(0..mesh.vertex_count, 0..1)
    }
}
