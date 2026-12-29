//! The last steps of painting maps: from colour and relief to the maps that a renderer reads, with
//! their smaller levels, and reading them back. After ProcThreeTree 2.31.0, `maps.js`; see
//! `fruit/LICENSE-TreeGen`.

use crate::flora_maps::GpuMaps;
use procgena_flora::Maps;
use std::sync::OnceLock;
use wgpu::*;

/// The shader of the last steps.
pub(crate) const FINISH: &str = include_str!(concat!(env!("OUT_DIR"), "/map_finish.wgsl"));

/// The formats of the paint that [`Finisher::finish`] takes: the colour in sRGB from 0 to 1, then
/// the height with roughness and occlusion.
pub(crate) const PAINT: [TextureFormat; 2] = [TextureFormat::Rgba16Float; 2];
/// The finished maps: albedo, normal, ORM and detail.
const FINISHED: [TextureFormat; 4] = [
    TextureFormat::Rgba8UnormSrgb,
    TextureFormat::Rgba8Unorm,
    TextureFormat::Rgba8Unorm,
    TextureFormat::Rgba8Unorm,
];

/// Compiles a pipeline that covers its targets with the fragment entry point `fragment` of
/// `module`, whose vertex entry point must be called `cover`. Its layout comes from the shader.
pub(crate) fn cover_pipeline(
    d: &Device,
    module: &ShaderModule,
    fragment: &str,
    formats: &[TextureFormat],
) -> RenderPipeline {
    let targets: Vec<_> = formats
        .iter()
        .map(|format| Some((*format).into()))
        .collect();
    d.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(fragment),
        layout: None,
        vertex: VertexState {
            module,
            entry_point: Some("cover"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Covers `targets` with a pipeline from [`cover_pipeline`], which reads `entries`.
pub(crate) fn cover(
    d: &Device,
    e: &mut CommandEncoder,
    pipeline: &RenderPipeline,
    targets: &[&TextureView],
    entries: &[BindGroupEntry],
) {
    let group = d.create_bind_group(&BindGroupDescriptor {
        label: Some("Map painter"),
        layout: &pipeline.get_bind_group_layout(0),
        entries,
    });
    let attachments: Vec<_> = targets
        .iter()
        .map(|view| {
            Some(RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Store,
                },
            })
        })
        .collect();
    let mut pass = e.begin_render_pass(&RenderPassDescriptor {
        label: Some("Map painter"),
        color_attachments: &attachments,
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.draw(0..3, 0..1);
}

/// Turns paint into finished maps. Keep one for each device.
#[derive(Default)]
pub(crate) struct Finisher {
    /// The full size, then the smaller levels of the albedo and of the detail.
    pipelines: OnceLock<[RenderPipeline; 3]>,
}

impl Finisher {
    /// Records the commands that turn paint in the formats of [`PAINT`] into
    /// maps of `n` by `n` texels. `n` must be a power of two.
    ///
    /// The albedo and detail maps have all their smaller levels, the others
    /// have none.
    pub(crate) fn finish(
        &self,
        d: &Device,
        e: &mut CommandEncoder,
        n: u32,
        painted: &[TextureView; 2],
    ) -> GpuMaps {
        let [last, halve_albedo, halve_detail] = self.pipelines.get_or_init(|| {
            let module = d.create_shader_module(ShaderModuleDescriptor {
                label: Some("Map finish"),
                source: ShaderSource::Wgsl(FINISH.into()),
            });
            [
                cover_pipeline(d, &module, "finish", &FINISHED),
                cover_pipeline(d, &module, "halve", &FINISHED[..1]),
                cover_pipeline(d, &module, "halve", &FINISHED[3..]),
            ]
        });
        let usage = TextureUsages::RENDER_ATTACHMENT
            | TextureUsages::TEXTURE_BINDING
            | TextureUsages::COPY_SRC;
        let levels = n.ilog2() + 1;
        let [albedo, normal, orm, detail] = std::array::from_fn(|i| {
            // The maps that a renderer draws with get smaller levels.
            let levels = if i % 3 == 0 { levels } else { 1 };
            texture(d, n, levels, FINISHED[i], usage)
        });
        let level = |map: &Texture, base_mip_level| {
            map.create_view(&TextureViewDescriptor {
                base_mip_level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };

        // The full size.
        let views = [&albedo, &normal, &orm, &detail].map(|map| level(map, 0));
        let entries = [view(0, &painted[0]), view(1, &painted[1])];
        cover(d, e, last, &views.each_ref(), &entries);

        // Each smaller level from the one before.
        for (map, halve) in [(&albedo, halve_albedo), (&detail, halve_detail)] {
            for i in 1..levels {
                let above = level(map, i - 1);
                cover(d, e, halve, &[&level(map, i)], &[view(0, &above)]);
            }
        }
        GpuMaps {
            size: n,
            albedo,
            normal,
            orm,
            detail,
        }
    }
}

/// A texture to paint on, `n` by `n` texels.
pub(crate) fn canvas(d: &Device, n: u32, format: TextureFormat) -> TextureView {
    let usage = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;
    texture(d, n, 1, format, usage).create_view(&Default::default())
}

pub(crate) fn view(binding: u32, view: &TextureView) -> BindGroupEntry<'_> {
    BindGroupEntry {
        binding,
        resource: BindingResource::TextureView(view),
    }
}

fn texture(
    d: &Device,
    n: u32,
    mip_level_count: u32,
    format: TextureFormat,
    usage: TextureUsages,
) -> Texture {
    d.create_texture(&TextureDescriptor {
        label: Some("Painted maps"),
        dimension: TextureDimension::D2,
        size: Extent3d {
            width: n,
            height: n,
            depth_or_array_layers: 1,
        },
        mip_level_count,
        sample_count: 1,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// Submits `e` and reads `maps` back, with the smaller levels of the albedo.
///
/// # Errors
///
/// When the device is lost.
pub(crate) fn download(
    d: &Device,
    q: &Queue,
    mut e: CommandEncoder,
    maps: &GpuMaps,
) -> Result<Maps, String> {
    // Every level goes into one buffer.
    let levels = (0..maps.albedo.mip_level_count()).map(|level| (&maps.albedo, level));
    let mut copies = vec![];
    let mut size = 0;
    for (map, level) in levels.chain([(&maps.normal, 0), (&maps.orm, 0)]) {
        let width = maps.size >> level;
        let row = (width * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
        copies.push((map, level, width, row, size));
        size += u64::from(row) * u64::from(width);
    }
    let staging = d.create_buffer(&BufferDescriptor {
        label: Some("Painted maps"),
        size,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    for &(map, mip_level, width, row, offset) in &copies {
        e.copy_texture_to_buffer(
            TexelCopyTextureInfo {
                mip_level,
                ..map.as_image_copy()
            },
            TexelCopyBufferInfo {
                buffer: &staging,
                layout: TexelCopyBufferLayout {
                    offset,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            Extent3d {
                width,
                height: width,
                depth_or_array_layers: 1,
            },
        );
    }
    q.submit([e.finish()]);

    // Wait for the copies.
    let (send, receive) = std::sync::mpsc::channel();
    staging.map_async(MapMode::Read, .., move |result| {
        let _ = send.send(result);
    });
    d.poll(PollType::wait_indefinitely())
        .map_err(|e| e.to_string())?;
    receive
        .recv()
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let bytes = staging.get_mapped_range(..).map_err(|e| e.to_string())?;

    // Take the padding out of the rows.
    let mut read = copies.iter().map(|&(_, _, width, row, offset)| {
        bytes[offset as usize..]
            .chunks_exact(row as usize)
            .take(width as usize)
            .flat_map(|line| line[..4 * width as usize].iter().copied())
            .collect::<Vec<u8>>()
    });
    let albedo = read.next().unwrap_or_default();
    let mips = read.by_ref().take(copies.len() - 3).collect();
    let normal = read.next().unwrap_or_default();
    let orm = read.next().unwrap_or_default();
    Ok(Maps {
        size: maps.size,
        albedo,
        normal,
        orm,
        mips,
    })
}
