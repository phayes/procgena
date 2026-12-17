use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;
use wgpu::{
    BindGroup, BindGroupEntry, BindGroupLayout, BindingResource, Buffer, BufferDescriptor,
    BufferUsages, Color, ColorTargetState, CommandEncoder, ComputePipeline,
    ComputePipelineDescriptor, Device, FragmentState, LoadOp, Operations,
    RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline, RenderPipelineDescriptor,
    ShaderModule, ShaderModuleDescriptor, ShaderSource, StoreOp, Texture, TextureDescriptor,
    TextureFormat, TextureView, TextureViewDescriptor, VertexState,
};

use crate::config::{BakeConfig, COLOUR_FORMAT, Coverage, DETAIL_FORMAT, MATERIAL_FORMAT};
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
    options: FinishOptions,
    search: [ComputePipeline; 2],
    fill: RenderPipeline,
    coverage: ComputePipeline,
    reduce: RenderPipeline,
    /// The material's first and later levels, when asked for.
    material: Option<[RenderPipeline; 2]>,
    /// The full-size layout, for the search and fill passes.
    atlas: Buffer,
    /// Each smaller level's layout, from level 1.
    levels: Vec<Buffer>,
    /// Each byte's share of 255.
    shares: Buffer,
    scratch: Scratch,
}

/// Choices about finishing beyond the atlas's layout, for
/// [`Finisher::with_options`]. The default is what [`Finisher::new`]
/// finishes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FinishOptions {
    /// Whether bakes also finish a material texture, with
    /// [`Finisher::encode_with_material`]. Needs views that can be halved
    /// at least once (see [`BakeConfig::material_levels`]).
    pub material: bool,
    /// How normals are stored where several are averaged into one.
    pub normals: Normals,
}

/// How an impostor stores a normal averaged from several: from the samples
/// of one texel when the first level is drawn with several, and from the
/// texels each texel of a smaller level replaces. With one sample per
/// texel, the full-size level keeps its normals as drawn either way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Normals {
    /// Unit length, as a normal is usually stored.
    #[default]
    Unit,
    /// As long as the average, weighted by coverage: shorter where the
    /// normals averaged point different ways, which a shader can read as a
    /// rougher surface.
    Averaged,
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
    /// Builds the finisher for `config` on `device`, with the default
    /// [`FinishOptions`]: no material texture, and unit normals.
    ///
    /// # Errors
    ///
    /// Whatever [`BakeConfig::validate`] returns for the device's limits.
    pub fn new(device: &Device, config: BakeConfig) -> Result<Self, BakeError> {
        Self::with_options(device, config, FinishOptions::default())
    }

    /// Builds the finisher for `config` on `device`, finishing as `options`
    /// says.
    ///
    /// # Errors
    ///
    /// Whatever [`BakeConfig::validate`] returns for the device's limits,
    /// and [`BakeError::Config`] if `options` asks for a material texture
    /// but the views can't be halved.
    pub fn with_options(
        device: &Device,
        config: BakeConfig,
        options: FinishOptions,
    ) -> Result<Self, BakeError> {
        config.validate(&device.limits())?;
        if options.material && config.material_levels() == 0 {
            return Err(BakeError::Config(
                "a material texture needs views that can be halved at least once: \
                 an even number of texels per view, with half at least the smallest view"
                    .into(),
            ));
        }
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
        let fill = match (multisampled, options.normals) {
            (false, _) => module("Impostor fill", linked_wgsl!("fill")),
            (true, Normals::Unit) => module("Impostor fill", linked_wgsl!("fill_multisampled")),
            (true, Normals::Averaged) => module(
                "Impostor fill",
                linked_wgsl!("fill_multisampled_keep_length"),
            ),
        };
        let coverage = module("Impostor coverage", linked_wgsl!("coverage"));
        let reduce = match options.normals {
            Normals::Unit => module("Impostor smaller levels", linked_wgsl!("reduce")),
            Normals::Averaged => module(
                "Impostor smaller levels",
                linked_wgsl!("reduce_keep_length"),
            ),
        };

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

        // The material's passes, only when asked for.
        let material = options.material.then(|| {
            let material = if multisampled {
                module("Impostor material", linked_wgsl!("material_multisampled"))
            } else {
                module("Impostor material", linked_wgsl!("material"))
            };
            ["first_material", "smaller_material"]
                .map(|entry| render(device, &material, entry, &[MATERIAL_FORMAT]))
        });

        Ok(Self {
            config,
            options,
            search: ["rows_pass", "columns_pass"].map(|entry| compute(device, &search, entry)),
            fill: render(device, &fill, "fill", &[COLOUR_FORMAT, DETAIL_FORMAT]),
            coverage: compute(device, &coverage, "coverage"),
            reduce: render(device, &reduce, "reduce", &[COLOUR_FORMAT, DETAIL_FORMAT]),
            material,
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

    /// The options this finisher bakes with.
    pub fn options(&self) -> &FinishOptions {
        &self.options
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
    ///   covered samples. Normals averaged over samples are stored as the
    ///   options' [`Normals`] say.
    /// - A texel is covered when its alpha is above 0, however little, and
    ///   empty when its alpha is 0. Covered texels keep their own values.
    ///   Each empty texel of a view with anything in it takes the colour,
    ///   normal (with its length) and depth of a nearest covered texel of
    ///   the same view, counting diagonal steps as one, and keeps alpha 0.
    ///   Views with nothing in them are left as drawn.
    /// - Each smaller level halves the views of the one above, with colour,
    ///   normal and depth weighted by coverage, normals stored as the
    ///   options' [`Normals`] say, and coverage carried as the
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
        self.check_textures(first, destination)?;
        self.encode_atlas(device, encoder, first, destination);
        Ok(())
    }

    /// Records the finishing of one impostor with its material into
    /// `encoder`. The finisher must have been built with
    /// [`FinishOptions::material`].
    ///
    /// `first` and `destination` are as for [`encode`](Self::encode), each
    /// followed by the material's texture, created from
    /// [`BakeConfig::material_descriptors`]. The caller draws the material
    /// into its first level at full size, over the same texels as the
    /// colour, and the colour's alpha says where it is covered.
    ///
    /// Colour, normal and depth finish as with [`encode`](Self::encode).
    /// The finished material's level `m` lines up with colour level
    /// `m + 1`: each texel averages the full-size texels it covers,
    /// weighted by the colour's coverage, without the coverage scaling
    /// [`Coverage::Kept`] adds to the colour. Samples are averaged over the
    /// covered samples, and empty texels take the material of the texel
    /// their colour was filled from, so material and colour change in the
    /// same places.
    ///
    /// # Errors
    ///
    /// [`BakeError::Config`] if the finisher was built without a material,
    /// and [`BakeError::Texture`] as for [`encode`](Self::encode), for any
    /// of the six textures. Nothing is recorded then.
    pub fn encode_with_material(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        first: [&Texture; 3],
        destination: [&Texture; 3],
    ) -> Result<(), BakeError> {
        // Check the textures before recording anything.
        let Some(pipelines) = &self.material else {
            return Err(BakeError::Config(
                "this finisher was built without a material texture".into(),
            ));
        };
        let [first_colour, first_detail, first_material] = first;
        let [colour, detail, material] = destination;
        self.check_textures([first_colour, first_detail], [colour, detail])?;
        let [first_expected, expected] = self
            .config
            .material_descriptors()
            .expect("a finisher with a material has views that halve");
        check("first level material", first_material, &first_expected)?;
        check("destination material", material, &expected)?;
        let others = [first_colour, first_detail, colour, detail];
        if others.contains(&first_material)
            || others.contains(&material)
            || first_material == material
        {
            return Err(BakeError::Texture {
                which: "material",
                reason: "each of the six textures must be a different texture".into(),
            });
        }

        self.encode_atlas(
            device,
            encoder,
            [first_colour, first_detail],
            [colour, detail],
        );
        self.encode_material(device, encoder, pipelines, first, colour, material);
        Ok(())
    }

    /// `Ok` if `first` and `destination` match their descriptors and are
    /// four different textures.
    fn check_textures(
        &self,
        first: [&Texture; 2],
        destination: [&Texture; 2],
    ) -> Result<(), BakeError> {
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
        Ok(())
    }

    /// Records every level of colour, normal and depth.
    fn encode_atlas(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        first: [&Texture; 2],
        destination: [&Texture; 2],
    ) {
        self.encode_fill(device, encoder, first, destination);
        for level in 1..self.config.levels() {
            self.encode_level(device, encoder, destination, level);
        }
    }

    /// Records every level of `material` from the drawn first level in
    /// `first`, once [`encode_atlas`](Self::encode_atlas) has recorded the
    /// colour's levels into `colour`.
    fn encode_material(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        pipelines: &[RenderPipeline; 2],
        first: [&Texture; 3],
        colour: &Texture,
        material: &Texture,
    ) {
        let drawn = first.map(|texture| texture.create_view(&Default::default()));
        let scratch = &self.scratch;
        for level in 0..self.config.material_levels() {
            // Material level `level` lines up with colour level `level + 1`
            // and is weighted by the colour level above it.
            let uniform = self.levels[level as usize].as_entire_binding();
            let previous = mip(colour, level);
            let group = if level == 0 {
                // Only resolving several samples reads the drawn colour.
                let mut entries = vec![
                    (0, uniform),
                    (3, scratch.alpha.as_entire_binding()),
                    (4, scratch.sources.as_entire_binding()),
                    (6, self.shares.as_entire_binding()),
                    (7, BindingResource::TextureView(&drawn[2])),
                    (8, self.atlas.as_entire_binding()),
                    (10, BindingResource::TextureView(&previous)),
                ];
                if self.config.samples > 1 {
                    entries.push((1, BindingResource::TextureView(&drawn[0])));
                }
                bind(device, &pipelines[0].get_bind_group_layout(0), &entries)
            } else {
                let above = mip(material, level - 1);
                bind(
                    device,
                    &pipelines[1].get_bind_group_layout(0),
                    &[
                        (0, uniform),
                        (3, scratch.alpha.as_entire_binding()),
                        (6, self.shares.as_entire_binding()),
                        (9, BindingResource::TextureView(&above)),
                        (10, BindingResource::TextureView(&previous)),
                    ],
                )
            };
            let pipeline = &pipelines[usize::from(level > 0)];
            draw(encoder, pipeline, &group, &[mip(material, level)]);
        }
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
            &destination.map(|texture| mip(texture, 0)),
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
            &destination.map(|texture| mip(texture, level)),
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

/// A full-screen render pipeline that writes targets of `formats` with the
/// fragment entry `entry` in `module`.
fn render(
    device: &Device,
    module: &ShaderModule,
    entry: &str,
    formats: &[TextureFormat],
) -> RenderPipeline {
    let targets: Vec<Option<ColorTargetState>> =
        formats.iter().map(|&format| Some(format.into())).collect();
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
    targets: &[TextureView],
) {
    let attachments: Vec<Option<RenderPassColorAttachment>> = targets
        .iter()
        .map(|view| {
            Some(RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::TRANSPARENT),
                    store: StoreOp::Store,
                },
            })
        })
        .collect();
    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("Impostor finishing"),
        color_attachments: &attachments,
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}
