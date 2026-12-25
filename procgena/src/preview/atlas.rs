//! GPU-resident colour/coverage and normal/depth pairs. Filtering both
//! premultiplied images together keeps the empty sky out of the leaf colour.
use super::render::{DEPTH, FORMAT, attachment};
use wgpu::*;

pub const DETAIL: TextureFormat = TextureFormat::Rgba8Unorm;
include!("atlas_size.rs");

pub struct Atlas {
    pub colour: TextureView,
    pub detail: TextureView,
    levels: Vec<[TextureView; 2]>,
    size: [u32; 2],
}

impl Atlas {
    pub fn new(device: &Device, size: [u32; 2], levels: u32) -> Self {
        let [width, height] = size;
        let textures = [FORMAT, DETAIL].map(|format| {
            device.create_texture(&TextureDescriptor {
                label: Some("Impostor atlas"),
                size: Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: levels,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::RENDER_ATTACHMENT
                    | TextureUsages::TEXTURE_BINDING
                    | TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        });
        let levels = (0..levels)
            .map(|base_mip_level| {
                textures.each_ref().map(|t| {
                    t.create_view(&TextureViewDescriptor {
                        base_mip_level,
                        mip_level_count: Some(1),
                        ..Default::default()
                    })
                })
            })
            .collect();
        let [colour, detail] = textures.map(|t| t.create_view(&Default::default()));
        Self {
            colour,
            detail,
            levels,
            size,
        }
    }

    pub fn bytes(&self) -> u64 {
        self.levels
            .iter()
            .enumerate()
            .map(|(n, _)| u64::from(self.size[0] >> n) * u64::from(self.size[1] >> n) * 8)
            .sum()
    }

    pub fn render(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        downsample: &RenderPipeline,
        samples: u32,
        draw: impl FnOnce(&mut RenderPass<'_>),
    ) {
        let depth = attachment(device, self.size, DEPTH, samples);
        let multisample = (samples > 1)
            .then(|| [FORMAT, DETAIL].map(|format| attachment(device, self.size, format, samples)));
        let mut draw = Some(draw);
        for (level, out) in self.levels.iter().enumerate() {
            let msaa = multisample.as_ref().filter(|_| level == 0);
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Impostor level"),
                color_attachments: &[0, 1].map(|i| {
                    Some(RenderPassColorAttachment {
                        view: msaa.map_or(&out[i], |views| &views[i]),
                        resolve_target: msaa.map(|_| &out[i]),
                        depth_slice: None,
                        ops: Operations {
                            load: LoadOp::Clear(Color::TRANSPARENT),
                            store: if msaa.is_some() {
                                StoreOp::Discard
                            } else {
                                StoreOp::Store
                            },
                        },
                    })
                }),
                depth_stencil_attachment: (level == 0).then_some(
                    RenderPassDepthStencilAttachment {
                        view: &depth,
                        depth_ops: Some(Operations {
                            load: LoadOp::Clear(1.),
                            store: StoreOp::Discard,
                        }),
                        stencil_ops: None,
                    },
                ),
                ..Default::default()
            });
            if level == 0 {
                draw.take().unwrap()(&mut pass);
            } else {
                let input = &self.levels[level - 1];
                let bindings = device.create_bind_group(&BindGroupDescriptor {
                    label: Some("Impostor children"),
                    layout: &downsample.get_bind_group_layout(0),
                    entries: &[0, 1].map(|i| BindGroupEntry {
                        binding: i as u32,
                        resource: BindingResource::TextureView(&input[i]),
                    }),
                });
                pass.set_pipeline(downsample);
                pass.set_bind_group(0, &bindings, &[]);
                pass.draw(0..3, 0..1);
            }
        }
    }
}

/// The shader that reduces an impostor or canopy atlas.
pub const DOWNSAMPLE_WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/downsample.wgsl"));

pub fn downsample(device: &Device) -> RenderPipeline {
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("Impostor reduction"),
        source: ShaderSource::Wgsl(DOWNSAMPLE_WGSL.into()),
    });
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("Impostor reduction"),
        layout: None,
        vertex: VertexState {
            module: &module,
            entry_point: Some("cover"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(FragmentState {
            module: &module,
            entry_point: Some("reduce"),
            targets: &[Some(FORMAT.into()), Some(DETAIL.into())],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// Square atlas of 128 m world tiles. A 128-texel page in each subsequent
/// level spans two times as many metres, merging four adjacent children.
/// Baking in region space lets a tree crown overhang another tile.
pub struct Canopy {
    pub atlas: Atlas,
    pub grid: [f32; 4],
}
impl Canopy {
    pub fn new(device: &Device, region: &super::biome::Region) -> Self {
        let side = super::tiles::side();
        let alignment = 4. * side;
        let lo = ((region.centre - region.span * 0.5) / alignment).floor() * alignment;
        let hi = ((region.centre + region.span * 0.5) / alignment).ceil() * alignment;
        let span = (hi - lo).max_element();
        let mut pixels = span as u32;
        // Cap resident texture storage on very large regions.
        while pixels > 4096 || pixels > device.limits().max_texture_dimension_2d {
            pixels /= 2;
        }
        let origin = (lo - region.centre).as_vec2();
        Self {
            atlas: Atlas::new(device, [pixels; 2], 5),
            grid: [origin.x, origin.y, span as f32, pixels as f32 / span as f32],
        }
    }

    pub fn fraction(&self, pixels_per_metre: f32, pitch: f32) -> f32 {
        // Prefer individual profiles at grazing angles. In the overhead
        // view blend over a full octave and keep smaller mips continuously.
        let t = (1.8 - 1.8 * pixels_per_metre / self.grid[3]).clamp(0., 1.);
        t * t * (3. - 2. * t) * ((pitch - 0.3) / 0.35).clamp(0., 1.)
    }
}
