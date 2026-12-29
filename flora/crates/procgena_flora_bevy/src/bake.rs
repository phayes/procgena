//! Bake from the same indirect game draws as the main pass. The ordinary
//! Bevy bake queue takes Mesh assets, which would need a vertex readback.
use super::shader_constants::{DOUBLE_SIDED, NORMAL_MAP, TWO_COMPONENT};
use super::surface::{COVERAGE, FRAME_MARGIN, FRAMES, Shading, TILE};
use bevy::math::UVec2;
use procgena_core_bevy::instanced::ExternalMesh;
use procgena_impostor::{view_basis, view_direction};
use wgpu::{util::DeviceExt, *};

/// The textures and shading of one part, as its material draws it.
pub struct Surface<'a> {
    /// The albedo map; its alpha is tested against the shading's cut-off.
    pub albedo: &'a TextureView,
    /// The tangent-space normal map and its texture format, if the material
    /// has one.
    pub normal: Option<(&'a TextureView, TextureFormat)>,
    pub shading: Shading,
    /// Whether the maps repeat along U and along V.
    pub repeat: [bool; 2],
}

impl Surface<'_> {
    /// The words of the per-part `Part` uniform in the bake shader: the
    /// cut-off, the flags, the frame's margin and padding.
    fn uniform(&self) -> [u32; 4] {
        let mut flags = 0;
        if self.shading.double_sided {
            flags |= DOUBLE_SIDED;
        }
        if let Some((_, format)) = self.normal {
            flags |= NORMAL_MAP;
            if two_component(format) {
                flags |= TWO_COMPONENT;
            }
        }
        [
            self.shading.cutoff().to_bits(),
            flags,
            FRAME_MARGIN.to_bits(),
            0,
        ]
    }
}

/// Whether Bevy's `StandardMaterial` reads a normal map of this format as
/// two components (X and Y), deriving Z. Mirrors the format list in
/// `bevy_pbr`'s `StandardMaterial::as_bind_group_shader_type`, which Bevy
/// does not expose.
fn two_component(format: TextureFormat) -> bool {
    matches!(
        format,
        TextureFormat::Rg8Unorm
            | TextureFormat::Rg16Unorm
            | TextureFormat::Bc5RgUnorm
            | TextureFormat::EacRg11Unorm
            | TextureFormat::Astc {
                channel: AstcChannel::Unorm,
                ..
            }
    )
}

pub fn pipeline(d: &Device) -> RenderPipeline {
    let module = d.create_shader_module(ShaderModuleDescriptor {
        label: Some("Flora bake"),
        source: ShaderSource::Wgsl(linked_wgsl!("bake").into()),
    });
    let attributes = vertex_attr_array![
        0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4, 4 => Float32x4
    ];
    let views = vertex_attr_array![5 => Float32x4, 6 => Float32x4, 7 => Float32x4];
    d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("Flora octahedral bake"),
        layout: None,
        vertex: VertexState {
            module: &module,
            entry_point: Some("vertex"),
            buffers: &[
                Some(VertexBufferLayout {
                    array_stride: 64,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &attributes,
                }),
                Some(VertexBufferLayout {
                    array_stride: VIEW_STRIDE,
                    step_mode: VertexStepMode::Instance,
                    attributes: &views,
                }),
            ],
            compilation_options: Default::default(),
        },
        fragment: Some(FragmentState {
            module: &module,
            entry_point: Some("fragment"),
            targets: &[
                Some(TextureFormat::Rgba8UnormSrgb.into()),
                Some(TextureFormat::Rgba8Unorm.into()),
            ],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: Some(DepthStencilState {
            format: TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// Bytes per view in the bake's instance buffer: its right, up and back
/// axes.
const VIEW_STRIDE: u64 = 48;

/// Bake `parts`, bark first, into `targets`. Each is drawn as the surface at
/// the same place in `surfaces`, framing every view around `sphere`: a
/// uniform buffer of four `f32`, the centre and the radius, which the
/// frame exceeds by [`FRAME_MARGIN`]. A sphere with a zero radius bakes
/// nothing.
pub fn encode(
    d: &Device,
    e: &mut CommandEncoder,
    pipeline: &RenderPipeline,
    sphere: &Buffer,
    parts: &[ExternalMesh],
    targets: [&TextureView; 2],
    surfaces: &[Surface],
) {
    // Bound in place of a missing normal map, which the shader then ignores.
    let flat = d
        .create_texture(&TextureDescriptor {
            label: Some("Flora flat normal"),
            size: Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default());
    let side = FRAMES * TILE;
    let depth = d
        .create_texture(&TextureDescriptor {
            label: Some("Flora depth"),
            size: Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Depth32Float,
            usage: TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default());
    let views = (0..FRAMES * FRAMES)
        .map(|i| {
            let cell = UVec2::new(i % FRAMES, i / FRAMES);
            let basis = view_basis(view_direction(cell, FRAMES, COVERAGE));
            [
                basis.x_axis.extend(0.).to_array(),
                basis.y_axis.extend(0.).to_array(),
                basis.z_axis.extend(0.).to_array(),
            ]
        })
        .collect::<Vec<_>>();
    let frames = d.create_buffer_init(&util::BufferInitDescriptor {
        label: Some("Flora bake views"),
        contents: bytemuck::cast_slice(&views),
        usage: BufferUsages::VERTEX,
    });
    let mut pass = e.begin_render_pass(&RenderPassDescriptor {
        label: Some("Flora bake"),
        color_attachments: &targets.map(|view| {
            Some(RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::TRANSPARENT),
                    store: StoreOp::Store,
                },
            })
        }),
        depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
            view: &depth,
            depth_ops: Some(Operations {
                load: LoadOp::Clear(1.),
                store: StoreOp::Discard,
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    for (part, surface) in parts.iter().zip(surfaces) {
        let [address_mode_u, address_mode_v] = surface.repeat.map(|repeat| {
            if repeat {
                AddressMode::Repeat
            } else {
                AddressMode::ClampToEdge
            }
        });
        let sampler = d.create_sampler(&SamplerDescriptor {
            address_mode_u,
            address_mode_v,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            ..Default::default()
        });
        let params = d.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Flora bake shading"),
            contents: bytemuck::cast_slice(&surface.uniform()),
            usage: BufferUsages::UNIFORM,
        });
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(surface.albedo),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&sampler),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::TextureView(
                        surface.normal.map_or(&flat, |(view, _)| view),
                    ),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: params.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 4,
                    resource: sphere.as_entire_binding(),
                },
            ],
        });
        pass.set_bind_group(0, &group, &[]);
        pass.set_vertex_buffer(0, *part.vertices.slice(..));
        pass.set_index_buffer(*part.indices.slice(..), IndexFormat::Uint32);
        for j in 0..FRAMES * FRAMES {
            let x = j % FRAMES * TILE;
            let y = j / FRAMES * TILE;
            pass.set_viewport(x as f32, y as f32, TILE as f32, TILE as f32, 0., 1.);
            pass.set_scissor_rect(x, y, TILE, TILE);
            pass.set_vertex_buffer(1, frames.slice(u64::from(j) * VIEW_STRIDE..));
            pass.draw_indexed_indirect(&part.args, part.args_offset);
        }
    }
}

/// Pad the base level before filtering so transparent texels retain nearby
/// colour, depth and normal. Each successive level halves every view.
pub struct Filter([RenderPipeline; 2]);

impl Filter {
    pub fn new(d: &Device) -> Self {
        let module = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Flora atlas filtering"),
            source: ShaderSource::Wgsl(linked_wgsl!("atlas").into()),
        });
        Self(["pad", "reduce"].map(|entry| {
            d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("Flora atlas filtering"),
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: Some("screen"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    targets: &[
                        Some(TextureFormat::Rgba8UnormSrgb.into()),
                        Some(TextureFormat::Rgba8Unorm.into()),
                    ],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        }))
    }

    pub fn encode(
        &self,
        d: &Device,
        e: &mut CommandEncoder,
        targets: [&Texture; 2],
        draw: impl FnOnce(&mut CommandEncoder, [&TextureView; 2]),
    ) {
        let mut input = targets.map(|t| {
            d.create_texture(&TextureDescriptor {
                label: Some("Unfiltered flora atlas"),
                size: t.size(),
                format: t.format(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default())
        });
        draw(e, input.each_ref());
        for level in 0..targets[0].mip_level_count() {
            let pipeline = &self.0[usize::from(level != 0)];
            let group = d.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[0, 1].map(|i| BindGroupEntry {
                    binding: i as u32,
                    resource: BindingResource::TextureView(&input[i]),
                }),
            });
            let output = targets.map(|t| {
                t.create_view(&TextureViewDescriptor {
                    base_mip_level: level,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            });
            let mut pass = e.begin_render_pass(&RenderPassDescriptor {
                label: Some("Flora atlas filtering"),
                color_attachments: &output.each_ref().map(|view| {
                    Some(RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: Operations {
                            load: LoadOp::Clear(Color::TRANSPARENT),
                            store: StoreOp::Store,
                        },
                    })
                }),
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
            drop(pass);
            input = output;
        }
    }
}
