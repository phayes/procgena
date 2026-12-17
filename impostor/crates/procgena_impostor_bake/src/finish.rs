use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;
use wgpu::{
    BindGroup, BindGroupEntry, BindGroupLayout, BindingResource, Buffer, BufferDescriptor,
    BufferUsages, Color, CommandEncoder, ComputePipeline, ComputePipelineDescriptor, Device,
    FragmentState, LoadOp, Operations, RenderPassColorAttachment, RenderPassDescriptor,
    RenderPipeline, RenderPipelineDescriptor, ShaderModule, ShaderModuleDescriptor, ShaderSource,
    StoreOp, Texture, TextureDescriptor, TextureView, TextureViewDescriptor, VertexState,
};

use crate::config::{BakeConfig, COLOUR_FORMAT, Coverage, DETAIL_FORMAT};
use crate::error::BakeError;
use crate::shader_constants::LINE;

/// Finishes impostor atlases for one [`BakeConfig`]: resolves the drawn
/// first level, fills the empty texels around the object, and makes the
/// smaller levels.
///
/// Build one per configuration and device, and reuse it: it holds the
/// pipelines and scratch buffers. Bakes recorded with the same finisher
/// share its scratch buffers, so they must run one after another, as they
/// do when submitted to one queue.
pub struct Finisher {
    config: BakeConfig,
    search: [ComputePipeline; 2],
    fill: RenderPipeline,
    coverage: ComputePipeline,
    reduce: RenderPipeline,
    /// The full-size layout, for the search and fill passes.
    atlas: Buffer,
    /// Each smaller level's layout, from level 1.
    levels: Vec<Buffer>,
    /// Each byte's share of 255.
    shares: Buffer,
    scratch: Scratch,
}

/// Buffers the passes hand to each other.
struct Scratch {
    /// Per full-size texel: the covered texel it takes its values from.
    sources: Buffer,
    /// Per texel of every smaller level: its unscaled alpha byte.
    alpha: Buffer,
    /// Per view: the full-size texels at or above the cut-off.
    targets: Buffer,
    /// Per smaller level and view: the alpha scale.
    scales: Buffer,
}

/// The full-size layout, as `atlas.wesl`'s `Atlas`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct AtlasUniform {
    views: u32,
    view: u32,
    size: u32,
    padding: u32,
}

/// One smaller level, as `atlas.wesl`'s `Level`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LevelUniform {
    views: u32,
    view: u32,
    size: u32,
    level: u32,
    alpha_offset: u32,
    previous_offset: u32,
    scale_offset: u32,
    kept: u32,
    cutoff: f32,
    padding: [u32; 3],
}

impl Finisher {
    /// Builds the finisher for `config` on `device`.
    ///
    /// # Errors
    ///
    /// Whatever [`BakeConfig::validate`] returns for the device's limits.
    pub fn new(device: &Device, config: BakeConfig) -> Result<Self, BakeError> {
        config.validate(&device.limits())?;
        let multisampled = config.samples > 1;

        // Pipelines.
        let module = |label, source: &'static str| {
            device.create_shader_module(ShaderModuleDescriptor {
                label: Some(label),
                source: ShaderSource::Wgsl(source.into()),
            })
        };
        let search = if multisampled {
            module("Impostor search", linked_wgsl!("search_multisampled"))
        } else {
            module("Impostor search", linked_wgsl!("search"))
        };
        let fill = if multisampled {
            module("Impostor fill", linked_wgsl!("fill_multisampled"))
        } else {
            module("Impostor fill", linked_wgsl!("fill"))
        };
        let coverage = module("Impostor coverage", linked_wgsl!("coverage"));
        let reduce = module("Impostor smaller levels", linked_wgsl!("reduce"));

        // Uniforms.
        let atlas = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Impostor atlas layout"),
            contents: bytemuck::bytes_of(&AtlasUniform {
                views: config.views_per_side,
                view: config.texels_per_view,
                size: config.atlas_size(),
                padding: 0,
            }),
            usage: BufferUsages::UNIFORM,
        });
        let (kept, cutoff) = match config.coverage {
            Coverage::Averaged => (0, 0.0),
            Coverage::Kept { cutoff } => (1, cutoff),
        };
        let views = config.views_per_side * config.views_per_side;
        let mut alpha_words = 0u64;
        let levels = (1..config.levels())
            .map(|level| {
                let size = config.level_size(level);
                let previous_offset = alpha_words - u64::from(size * 2).pow(2).min(alpha_words);
                let uniform = LevelUniform {
                    views: config.views_per_side,
                    view: config.view_size(level),
                    size,
                    level,
                    alpha_offset: alpha_words as u32,
                    previous_offset: previous_offset as u32,
                    scale_offset: level * views,
                    kept,
                    cutoff,
                    padding: [0; 3],
                };
                alpha_words += u64::from(size).pow(2);
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Impostor level layout"),
                    contents: bytemuck::bytes_of(&uniform),
                    usage: BufferUsages::UNIFORM,
                })
            })
            .collect();
        let shares: Vec<f32> = (0..=255u8).map(|byte| f32::from(byte) / 255.0).collect();
        let shares = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Impostor byte shares"),
            contents: bytemuck::cast_slice(&shares),
            usage: BufferUsages::UNIFORM,
        });

        // Scratch buffers. Each is at least one word, since bindings can't
        // be empty.
        let storage = |label, words: u64| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size: words.max(1) * 4,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST | BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            })
        };
        let texels = u64::from(config.atlas_size()).pow(2);
        let scratch = Scratch {
            sources: storage("Impostor fill sources", texels),
            alpha: storage("Impostor unscaled alpha", alpha_words),
            targets: storage("Impostor coverage targets", views.into()),
            scales: storage(
                "Impostor coverage scales",
                u64::from(config.levels()) * u64::from(views),
            ),
        };

        Ok(Self {
            config,
            search: ["rows_pass", "columns_pass"].map(|entry| compute(device, &search, entry)),
            fill: render(device, &fill, "fill"),
            coverage: compute(device, &coverage, "coverage"),
            reduce: render(device, &reduce, "reduce"),
            atlas,
            levels,
            shares,
            scratch,
        })
    }

    /// The configuration this finisher bakes.
    pub fn config(&self) -> &BakeConfig {
        &self.config
    }

    /// Records the finishing of one impostor into `encoder`.
    ///
    /// `first` is the drawn first level, colour then normal and depth,
    /// created from [`BakeConfig::first_level_descriptors`].
    /// `destination` receives every level, colour then normal and depth,
    /// created from [`BakeConfig::destination_descriptors`]. Extra usages
    /// are fine. Both of `first` are only read.
    ///
    /// In the destination:
    ///
    /// - Colour and normals are those drawn, with several samples per texel
    ///   averaged over the covered samples only, and alpha the share of
    ///   covered samples. Normals are unit length.
    /// - A texel is covered when its alpha is above 0, however little, and
    ///   empty when its alpha is 0. Covered texels keep their own values.
    ///   Each empty texel of a view with anything in it takes the colour,
    ///   normal and depth of a nearest covered texel of the same view,
    ///   counting diagonal steps as one, and keeps alpha 0. Views with
    ///   nothing in them are left as drawn.
    /// - Each smaller level halves the views of the one above, with colour,
    ///   normal and depth weighted by coverage, and coverage carried as the
    ///   configuration's [`Coverage`] says.
    ///
    /// # Errors
    ///
    /// [`BakeError::Texture`] if a texture doesn't match its descriptor,
    /// lacks a usage it needs, or is used both as first level and
    /// destination. Nothing is recorded then.
    pub fn encode(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        first: [&Texture; 2],
        destination: [&Texture; 2],
    ) -> Result<(), BakeError> {
        // Check the textures before recording anything.
        let [first_colour, first_detail] = self.config.first_level_descriptors();
        let [colour, detail] = self.config.destination_descriptors();
        check("first level colour", first[0], &first_colour)?;
        check("first level normal and depth", first[1], &first_detail)?;
        check("destination colour", destination[0], &colour)?;
        check("destination normal and depth", destination[1], &detail)?;
        if first.iter().any(|texture| destination.contains(texture))
            || first[0] == first[1]
            || destination[0] == destination[1]
        {
            return Err(BakeError::Texture {
                which: "first level and destination",
                reason: "each of the four textures must be a different texture".into(),
            });
        }

        self.encode_fill(device, encoder, first, destination);
        for level in 1..self.config.levels() {
            self.encode_level(device, encoder, destination, level);
        }
        Ok(())
    }

    /// Records the search and fill passes, which write level 0 of
    /// `destination`.
    fn encode_fill(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        first: [&Texture; 2],
        destination: [&Texture; 2],
    ) {
        let drawn = first.map(|texture| texture.create_view(&Default::default()));
        let size = self.config.atlas_size();
        let scratch = &self.scratch;

        // Find each texel's nearest covered texel: first in its row, then
        // in its view.
        let rows = bind(
            device,
            &self.search[0].get_bind_group_layout(0),
            &[
                (0, self.atlas.as_entire_binding()),
                (1, BindingResource::TextureView(&drawn[0])),
                (4, scratch.sources.as_entire_binding()),
            ],
        );
        let columns = bind(
            device,
            &self.search[1].get_bind_group_layout(0),
            &[
                (0, self.atlas.as_entire_binding()),
                (4, scratch.sources.as_entire_binding()),
            ],
        );
        let views = self.config.views_per_side;
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.search[0]);
        pass.set_bind_group(0, &rows, &[]);
        pass.dispatch_workgroups((views * size).div_ceil(LINE), 1, 1);
        pass.set_pipeline(&self.search[1]);
        pass.set_bind_group(0, &columns, &[]);
        pass.dispatch_workgroups(views, views, 1);
        drop(pass);

        // Write the full-size level.
        let fill = bind(
            device,
            &self.fill.get_bind_group_layout(0),
            &[
                (0, self.atlas.as_entire_binding()),
                (1, BindingResource::TextureView(&drawn[0])),
                (2, BindingResource::TextureView(&drawn[1])),
                (4, scratch.sources.as_entire_binding()),
            ],
        );
        draw(
            encoder,
            &self.fill,
            &fill,
            destination.map(|texture| mip(texture, 0)),
        );
    }

    /// Records the coverage and reduce passes that write level `level` of
    /// `destination` from the level above.
    fn encode_level(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        destination: [&Texture; 2],
        level: u32,
    ) {
        let uniform = self.levels[level as usize - 1].as_entire_binding();
        let previous = destination.map(|texture| mip(texture, level - 1));
        let scratch = &self.scratch;

        // This level's unscaled alpha and each view's scale.
        let coverage = bind(
            device,
            &self.coverage.get_bind_group_layout(0),
            &[
                (0, uniform.clone()),
                (1, BindingResource::TextureView(&previous[0])),
                (3, scratch.alpha.as_entire_binding()),
                (4, scratch.targets.as_entire_binding()),
                (5, scratch.scales.as_entire_binding()),
                (6, self.shares.as_entire_binding()),
            ],
        );
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.coverage);
        pass.set_bind_group(0, &coverage, &[]);
        let views = self.config.views_per_side;
        pass.dispatch_workgroups(views, views, 1);
        drop(pass);

        // The level itself.
        let reduce = bind(
            device,
            &self.reduce.get_bind_group_layout(0),
            &[
                (0, uniform),
                (1, BindingResource::TextureView(&previous[0])),
                (2, BindingResource::TextureView(&previous[1])),
                (3, scratch.alpha.as_entire_binding()),
                (5, scratch.scales.as_entire_binding()),
                (6, self.shares.as_entire_binding()),
            ],
        );
        draw(
            encoder,
            &self.reduce,
            &reduce,
            destination.map(|texture| mip(texture, level)),
        );
    }

    /// The buffer of fill sources the last finish left: per full-size
    /// texel, `y << 16 | x` within its view, or `u32::MAX`.
    #[cfg(test)]
    pub(crate) fn sources(&self) -> &Buffer {
        &self.scratch.sources
    }
}

/// `Ok` if `texture` matches `expected` in everything but its label and
/// has at least its usages.
fn check(
    which: &'static str,
    texture: &Texture,
    expected: &TextureDescriptor,
) -> Result<(), BakeError> {
    let mismatch = |reason: String| Err(BakeError::Texture { which, reason });
    if texture.size() != expected.size {
        return mismatch(format!(
            "size {:?}, expected {:?}",
            texture.size(),
            expected.size
        ));
    }
    if texture.format() != expected.format {
        return mismatch(format!(
            "format {:?}, expected {:?}",
            texture.format(),
            expected.format
        ));
    }
    if texture.dimension() != expected.dimension {
        return mismatch(format!(
            "dimension {:?}, expected {:?}",
            texture.dimension(),
            expected.dimension
        ));
    }
    if texture.mip_level_count() != expected.mip_level_count {
        return mismatch(format!(
            "{} mip levels, expected {}",
            texture.mip_level_count(),
            expected.mip_level_count
        ));
    }
    if texture.sample_count() != expected.sample_count {
        return mismatch(format!(
            "{} samples per texel, expected {}",
            texture.sample_count(),
            expected.sample_count
        ));
    }
    if !texture.usage().contains(expected.usage) {
        return mismatch(format!(
            "usage {:?} lacks {:?}",
            texture.usage(),
            expected.usage
        ));
    }
    Ok(())
}

/// A view of mip level `level` of `texture` alone.
fn mip(texture: &Texture, level: u32) -> TextureView {
    texture.create_view(&TextureViewDescriptor {
        base_mip_level: level,
        mip_level_count: Some(1),
        ..Default::default()
    })
}

/// A compute pipeline for `entry` in `module`, with its layout taken from
/// the shader.
fn compute(device: &Device, module: &ShaderModule, entry: &str) -> ComputePipeline {
    device.create_compute_pipeline(&ComputePipelineDescriptor {
        label: Some(entry),
        layout: None,
        module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    })
}

/// A full-screen render pipeline that writes colour and detail with the
/// fragment entry `entry` in `module`.
fn render(device: &Device, module: &ShaderModule, entry: &str) -> RenderPipeline {
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(entry),
        layout: None,
        vertex: VertexState {
            module,
            entry_point: Some("screen"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(FragmentState {
            module,
            entry_point: Some(entry),
            targets: &[Some(COLOUR_FORMAT.into()), Some(DETAIL_FORMAT.into())],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// Group 0 with `layout`, bound to `entries` by binding number.
fn bind(
    device: &Device,
    layout: &BindGroupLayout,
    entries: &[(u32, BindingResource)],
) -> BindGroup {
    let entries: Vec<BindGroupEntry> = entries
        .iter()
        .map(|(binding, resource)| BindGroupEntry {
            binding: *binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &entries,
    })
}

/// Draws the full-screen triangle with `pipeline` into `targets`.
fn draw(
    encoder: &mut CommandEncoder,
    pipeline: &RenderPipeline,
    group: &BindGroup,
    targets: [TextureView; 2],
) {
    let attachments = targets.each_ref().map(|view| {
        Some(RenderPassColorAttachment {
            view,
            resolve_target: None,
            depth_slice: None,
            ops: Operations {
                load: LoadOp::Clear(Color::TRANSPARENT),
                store: StoreOp::Store,
            },
        })
    });
    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("Impostor finishing"),
        color_attachments: &attachments,
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}
