//! Draw an impostor's first level from the same indirect game draws as the
//! main pass. The ordinary Bevy bake queue takes Mesh assets, which would
//! need a vertex readback. The impostor baker finishes what this draws.
use super::shader_constants::{DOUBLE_SIDED, NORMAL_MAP, ORM_MAP, TWO_COMPONENT};
use super::surface::{COVERAGE, FRAME_MARGIN, Shading};
use bevy::math::UVec2;
use procgena_core_bevy::instanced::ExternalMesh;
use procgena_impostor_bake::{BakeConfig, COLOUR_FORMAT, DETAIL_FORMAT, MATERIAL_FORMAT};
use procgena_impostor_bake::{view_basis, view_direction};
use wgpu::{util::DeviceExt, *};

/// The textures and shading of one part, as its material draws it.
pub struct Surface<'a> {
    /// The albedo map; its alpha is tested against the shading's cut-off.
    pub albedo: &'a TextureView,
    /// The tangent-space normal map and its texture format, if the material
    /// has one.
    pub normal: Option<(&'a TextureView, TextureFormat)>,
    /// The occlusion, roughness and metallic map, if the material has one.
    pub orm: Option<&'a TextureView>,
    pub shading: Shading,
}

/// The per-part `Part` uniform of the bake shader.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PartUniform {
    cutoff: f32,
    flags: u32,
    margin: f32,
    roughness: f32,
    metallic: f32,
    reflectance: f32,
    padding: [u32; 2],
}

impl Surface<'_> {
    /// The bake shader's `Part` uniform for this surface.
    fn uniform(&self) -> PartUniform {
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
        if self.orm.is_some() {
            flags |= ORM_MAP;
        }
        PartUniform {
            cutoff: self.shading.cutoff(),
            flags,
            margin: FRAME_MARGIN,
            roughness: self.shading.roughness,
            metallic: self.shading.metallic,
            reflectance: self.shading.reflectance,
            padding: [0; 2],
        }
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

/// Bytes per view in the bake's instance buffer: its right, up and back
/// axes.
const VIEW_STRIDE: u64 = 48;

/// Draws the first level of a tree's impostor: colour, normal and depth,
/// and material, into textures made from [`BakeConfig::first_level_descriptors`]
/// and [`BakeConfig::material_descriptors`]. Build one per device and
/// reuse it.
pub struct Drawer {
    /// For surfaces drawn from the front only, then for double-sided ones.
    pipelines: [RenderPipeline; 2],
    /// The bark's maps are read repeated, the leaves' clamped at their
    /// edges; both with linear filtering between texels and mip levels and
    /// no anisotropic filtering.
    samplers: [Sampler; 2],
}

impl Drawer {
    pub fn new(d: &Device) -> Self {
        let module = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Flora bake"),
            source: ShaderSource::Wgsl(linked_wgsl!("bake").into()),
        });
        let attributes = vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4, 4 => Float32x4
        ];
        let views = vertex_attr_array![5 => Float32x4, 6 => Float32x4, 7 => Float32x4];
        // Back faces are culled as the mesh's material culls them. The
        // views keep the winding a camera would see.
        let pipelines = [Some(Face::Back), None].map(|cull_mode| {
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
                        Some(COLOUR_FORMAT.into()),
                        Some(DETAIL_FORMAT.into()),
                        Some(MATERIAL_FORMAT.into()),
                    ],
                    compilation_options: Default::default(),
                }),
                primitive: PrimitiveState {
                    cull_mode,
                    ..Default::default()
                },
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
        });
        let samplers = [AddressMode::Repeat, AddressMode::ClampToEdge].map(|mode| {
            d.create_sampler(&SamplerDescriptor {
                label: Some("Flora bake maps"),
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                mipmap_filter: MipmapFilterMode::Linear,
                ..Default::default()
            })
        });
        Self {
            pipelines,
            samplers,
        }
    }

    /// Draw `parts` (bark, then leaves) into `targets` (colour, normal and
    /// depth, material), laid out as `config` says, with one sample per
    /// texel. Every view is framed around `sphere`, a uniform buffer of
    /// four `f32` (the centre, then the radius), and the frame exceeds the
    /// sphere by [`FRAME_MARGIN`]. A sphere with a zero radius draws
    /// nothing.
    #[expect(clippy::too_many_arguments, reason = "one bake's inputs")]
    pub fn encode(
        &self,
        d: &Device,
        e: &mut CommandEncoder,
        config: &BakeConfig,
        sphere: &Buffer,
        parts: &[ExternalMesh; 2],
        targets: [&TextureView; 3],
        surfaces: [Surface; 2],
    ) {
        // Bound in place of a missing map, which the shader then ignores.
        let missing = d
            .create_texture(&TextureDescriptor {
                label: Some("Flora missing map"),
                size: Extent3d::default(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba8Unorm,
                usage: TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());

        // The depth buffer, and each view's axes.
        let frames = config.views_per_side;
        let tile = config.texels_per_view;
        let side = config.atlas_size();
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
            })
            .create_view(&Default::default());
        let views = (0..frames * frames)
            .map(|i| {
                let cell = UVec2::new(i % frames, i / frames);
                let basis = view_basis(view_direction(cell, frames, COVERAGE));
                [
                    basis.x_axis.extend(0.).to_array(),
                    basis.y_axis.extend(0.).to_array(),
                    basis.z_axis.extend(0.).to_array(),
                ]
            })
            .collect::<Vec<_>>();
        let view_axes = d.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Flora bake views"),
            contents: bytemuck::cast_slice(&views),
            usage: BufferUsages::VERTEX,
        });

        // One pass over every view of both parts.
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
        // TEMPORARY EXPERIMENT: FLORA_BAKE_SAMPLER=old (linear, no
        // anisotropy, no clamp) or aniso (anisotropy 8, no clamp); revert.
        for ((part, surface), sampler) in parts.iter().zip(&surfaces).zip(&self.samplers) {
            let pipeline = &self.pipelines[usize::from(surface.shading.double_sided)];
            pass.set_pipeline(pipeline);
            let params = d.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Flora bake shading"),
                contents: bytemuck::bytes_of(&surface.uniform()),
                usage: BufferUsages::UNIFORM,
            });
            let normal = surface.normal.map_or(&missing, |(map, _)| map);
            let orm = surface.orm.unwrap_or(&missing);
            let mut entries = Vec::new();
            for (i, view) in [surface.albedo, normal, orm].into_iter().enumerate() {
                entries.push(BindGroupEntry {
                    binding: 2 * i as u32,
                    resource: BindingResource::TextureView(view),
                });
                entries.push(BindGroupEntry {
                    binding: 2 * i as u32 + 1,
                    resource: BindingResource::Sampler(sampler),
                });
            }
            entries.push(BindGroupEntry {
                binding: 6,
                resource: params.as_entire_binding(),
            });
            entries.push(BindGroupEntry {
                binding: 7,
                resource: sphere.as_entire_binding(),
            });
            let group = d.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(0),
                entries: &entries,
            });
            pass.set_bind_group(0, &group, &[]);
            pass.set_vertex_buffer(0, *part.vertices.slice(..));
            pass.set_index_buffer(*part.indices.slice(..), IndexFormat::Uint32);
            for j in 0..frames * frames {
                let x = j % frames * tile;
                let y = j / frames * tile;
                pass.set_viewport(x as f32, y as f32, tile as f32, tile as f32, 0., 1.);
                pass.set_scissor_rect(x, y, tile, tile);
                pass.set_vertex_buffer(1, view_axes.slice(u64::from(j) * VIEW_STRIDE..));
                pass.draw_indexed_indirect(&part.args, part.args_offset);
            }
        }
    }
}
