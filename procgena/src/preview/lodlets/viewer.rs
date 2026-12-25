//! Draws the models of a scene, and averages its frames into a smooth picture.
use super::bakes::{Model, Models};
use crate::preview::{
    ecotope::{FLAT_CENTRE, WIDTH},
    render::{DEPTH, FORMAT, Quality, SHADOW_SIZE, Sample, View},
};
use ::lodlets::{
    ViewQuality,
    draw::{
        Bindings, Camera, Formats, FrameSettings, FrameView, HandoffMode, Loader, Look, Material,
        Object, ObjectId, Pattern, PreviousUniform, Program, Programs, Renderer, ShadowProgram,
        Streaming, Targets, Totals, ViewId, ViewUniform, VoxelProgram, seed,
    },
};
use bevy::math::Vec3;
use glam::{Mat4, UVec2, Vec2};
use procgena_gpu::Generator;
use std::sync::Arc;
use wgpu::{util::DeviceExt, *};

/// What a scene is lit in, before it is averaged.
pub const COLOUR: TextureFormat = TextureFormat::Rgba16Float;
/// The two targets of `Stored` in `lodlets/gbuffer.wesl`.
const STORED: [TextureFormat; 2] = [TextureFormat::Rgba8UnormSrgb, TextureFormat::Rgba16Float];
/// Bytes from one [`ViewUniform`] to the next.
const VIEW: u32 = 512;
/// The most GPU memory for the voxels of saved models.
const VOXEL_BYTES: u64 = 1 << 30;
/// How many frames of a still view to average.
const SETTLED: u32 = 32;
/// How many frames to average while the view moves.
const MOVING: f32 = 8.;

const MESHLETS_WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/lodlets_meshlets.wgsl"));
const VOXELS_WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/lodlets_voxels.wgsl"));
const FAR_WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/lodlets_far.wgsl"));
const LIT_WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/lodlets_lit.wgsl"));
const SHADOWS_WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/lodlets_shadows.wgsl"));
const AVERAGE_WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/average.wgsl"));

/// One copy of a model in a scene.
pub struct Placed {
    pub model: Arc<Model>,
    /// The number of its group, as in [`Batch::pick_id`].
    ///
    /// [`Batch::pick_id`]: crate::preview::render::Batch::pick_id
    pub pick_id: u32,
    /// Its place in the group.
    pub copy: u32,
    /// From the model to the scene, in metres.
    pub transform: Mat4,
}

/// Draws one picture of a scene, frame after frame.
pub struct Viewer {
    pub models: Models,
    /// When parts that can turn into voxels do so. By default, once they are
    /// far enough from the camera.
    pub mode: HandoffMode,
    loader: Arc<Loader>,
    renderer: Renderer,
    images: Images,
    /// The camera, then the shadow map.
    views: Buffer,
    previous: Buffer,
    /// Adds stored shadows to the shadow map.
    shadowing: RenderPipeline,
    lighting: RenderPipeline,
    averaging: RenderPipeline,
    smooth: Sampler,
    /// Counts the frames, to show another part of each pixel every time.
    frame: u32,
    /// Counts the frames since the picture last changed.
    still: u32,
    /// What the last frame showed. `None` before the first.
    last: Option<View>,
    /// The camera of the last frame, and its matrix from the stage to clip space.
    seen: Option<(Camera, Mat4)>,
    /// Whether some voxels were still loading in the last frame.
    loading: bool,
    /// How many sizes of voxels have been loaded so far.
    loaded: u64,
    /// How much a recent frame drew.
    drawn: Option<Totals>,
}

impl Viewer {
    pub fn new(device: &Device, queue: &Queue, generator: Arc<Generator>) -> Self {
        let meshlets = Program {
            source: MESHLETS_WGSL.into(),
            camera: ["vertex", "solid", "tested"],
            shadow: Some(ShadowProgram {
                vertex: "shadow",
                holes: "shadow_tested",
                clamped: ["shadow_clamped", "shadow_depth"],
            }),
            always_fades: false,
            resources: None,
        };
        let patterned = Program {
            camera: ["vertex", "patterned_solid", "patterned_tested"],
            ..meshlets.clone()
        };
        let thin = Program {
            camera: ["vertex", "thin_solid", "thin_tested"],
            ..meshlets.clone()
        };
        let programs = Programs {
            meshlets,
            far: Program {
                source: FAR_WGSL.into(),
                camera: ["vertex", "camera", "camera"],
                shadow: None,
                always_fades: true,
                resources: None,
            },
            voxels: VoxelProgram {
                source: VOXELS_WGSL.into(),
                vertex: "vertex",
                camera: ["clipped", "camera"],
                shadow: "shadow",
                resources: None,
            },
        };
        let formats = Formats {
            colors: STORED.to_vec(),
            depth: DEPTH,
            words: [0; 2],
        };
        let loader = Arc::new(Loader::new(formats, programs, None));

        // Depth is reversed: larger is nearer.
        let nearest = DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(CompareFunction::Greater),
            stencil: Default::default(),
            bias: Default::default(),
        };
        let uniform = |size| {
            device.create_buffer(&BufferDescriptor {
                label: Some("Studio models view"),
                size,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            models: Models::new(
                (device, queue),
                generator,
                loader.clone(),
                [patterned, thin],
            ),
            mode: HandoffMode::Auto,
            loader,
            renderer: Renderer::default(),
            images: Images::new(device, [1, 1]),
            views: uniform(2 * u64::from(VIEW)),
            previous: uniform(size_of::<PreviousUniform>() as u64),
            shadowing: whole_view(device, SHADOWS_WGSL, "add", &[], Some(nearest)),
            lighting: whole_view(device, LIT_WGSL, "light", &[COLOUR], None),
            averaging: whole_view(device, AVERAGE_WGSL, "average", &[COLOUR, FORMAT], None),
            smooth: device.create_sampler(&SamplerDescriptor {
                min_filter: FilterMode::Linear,
                mag_filter: FilterMode::Linear,
                ..Default::default()
            }),
            frame: 0,
            still: 0,
            last: None,
            seen: None,
            loading: false,
            loaded: 0,
            drawn: None,
        }
    }

    /// How many triangles and voxels a recent frame drew. `None` before the GPU
    /// has reported any.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only tests report how much a scene draws")
    )]
    pub fn drawn(&self) -> Option<Totals> {
        self.drawn
    }

    pub fn size(&self) -> [u32; 2] {
        self.images.size
    }

    /// Draws pictures of this size in pixels from now on.
    pub fn resize(&mut self, device: &Device, size: [u32; 2]) {
        if self.images.size != size {
            self.images = Images::new(device, size);
            (self.last, self.seen) = (None, None);
        }
    }

    /// Call this whenever a scene shows something new without the view having
    /// changed, such as another model.
    pub fn refresh(&mut self) {
        self.last = None;
    }

    /// Whether more frames of the same view would look the same.
    pub fn settled(&self) -> bool {
        self.last.is_some() && self.still >= SETTLED && !self.loading
    }

    /// Starts a frame, and returns which part of each pixel it shows.
    pub fn advance(&mut self, view: View) -> Sample {
        self.still = match self.last.replace(view) {
            Some(last) if last == view => self.still + 1,
            _ => 0,
        };
        self.frame = self.frame.wrapping_add(1);
        let index = self.frame % (4 * SETTLED) + 1;
        let place = Vec2::new(halton(index, 2), halton(index, 3)) - 0.5;
        let size = UVec2::from(self.images.size).as_vec2();
        Sample {
            shift: 2. * place / size,
            phase: (0.618_034 * index as f32).fract(),
        }
    }

    /// Draws the models without light, and their shadows on `shadow`, which
    /// keeps what is on it already.
    ///
    /// # Errors
    ///
    /// When there are more objects than the device can draw.
    pub fn record(
        &mut self,
        (device, queue): (&Device, &Queue),
        encoder: &mut CommandEncoder,
        (view, sample): (View, Sample),
        objects: &[Placed],
        shadow: &TextureView,
    ) -> Result<(), String> {
        self.images.clear(encoder);

        // Load the voxels that earlier frames wanted.
        self.drawn = self.renderer.collect(|_| true).pop().or(self.drawn);
        let limits = Streaming {
            memory_bytes: VOXEL_BYTES,
            ..Default::default()
        };
        let wants = &mut self.renderer.wants;
        let streamed = self.loader.update(device, wants, &limits);
        // Some may never load, because they don't fit.
        self.loading = streamed.jobs > 0;
        if streamed.loaded != self.loaded {
            self.loaded = streamed.loaded;
            self.refresh();
        }

        // Describe the camera and the shadow map, in metres.
        let origin = Vec3::Y * FLAT_CENTRE;
        let size = UVec2::from(self.images.size);
        let (from_world, lens) = view.perspective(self.images.size, WIDTH, origin);
        let shifted = Mat4::from_translation(sample.shift.extend(0.)) * lens;
        let camera = Camera {
            clip_from_world: lens * from_world.as_mat4(),
            ..Camera::new(from_world, shifted, size)
        };
        let (from_world, lens) = view.sunlight(WIDTH, origin);
        let sun = Camera::shadow(from_world, lens, UVec2::splat(SHADOW_SIZE));
        let last = self.seen.map_or(camera, |(camera, _)| camera);
        let views = [ViewUniform::new(&camera), ViewUniform::new(&sun)];
        queue.write_buffer(&self.views, 0, bytemuck::cast_slice(&views));
        let previous = PreviousUniform::new(&last);
        queue.write_buffer(&self.previous, 0, bytemuck::bytes_of(&previous));
        let (from_stage, lens) = view.perspective(self.images.size, 1., Vec3::ZERO);
        let before = self.seen.replace((camera, lens * from_stage.as_mat4()));
        self.images.before = before.map(|(_, clip)| clip);

        let Some(pipelines) = self.loader.pipelines().filter(|_| !objects.is_empty()) else {
            return Ok(());
        };

        // List every model once, with the shaders of its meshes.
        let mut looks: Vec<Look> = vec![];
        let mut listed = vec![];
        let mut placed = Vec::with_capacity(objects.len());
        for object in objects {
            let Some(ready) = object.model.ready() else {
                continue;
            };
            let own = Arc::as_ptr(&object.model);
            let look = listed.iter().position(|other| *other == own);
            let look = look.unwrap_or_else(|| {
                // Debug colours come from the plain shader.
                let shaders = ready.shaders.iter().map(|shader| {
                    let shader = shader.as_ref().filter(|_| !view.paint);
                    Material::Shader(shader.unwrap_or(&pipelines.meshlets.matte).clone())
                });
                looks.push(Look {
                    model: ready.model.clone(),
                    materials: shaders.collect(),
                    version: 0,
                });
                listed.push(own);
                looks.len() - 1
            });
            let id = u64::from(object.pick_id) << 32 | u64::from(object.copy);
            placed.push(Object {
                id: ObjectId(id),
                look,
                world: object.transform,
                previous: object.transform,
                mode: self.mode,
                seed: seed(id),
                shadows: true,
                error_scale: 1.,
                voxel_scale: 1.,
                reach: 0.,
                strength: 0.,
                // Read by `transmission` in shaders/lodlets/meshlets.wesl and
                // `stored` in voxels.wesl.
                custom: [ready.transmission, ready.roughness].map(f32::to_bits),
            });
        }

        let quality = match view.quality {
            Quality::High => ViewQuality::HIGH,
            Quality::Medium => ViewQuality::MEDIUM,
            Quality::Low => ViewQuality::LOW,
        };
        let settings = FrameSettings {
            quality: quality.checked(),
            sharpness: 0.,
            skip_hidden: true,
            paint: view.paint,
            store_shadows: true,
            list_bytes: 64 << 20,
        };
        let camera = FrameView {
            pattern: Pattern::Frame(self.frame),
            ..FrameView::new(ViewId([0, 0, 0]), camera)
        };
        let depth = &self.images.depth_copy.create_view(&Default::default());
        let frame = self.renderer.prepare(
            (device, queue),
            pipelines,
            &[camera, FrameView::new(ViewId([1, 0, 0]), sun)],
            &settings,
            (looks, &placed),
            Targets {
                view: &self.views,
                previous: &self.previous,
                depth,
            },
        );
        let mut frame = frame.map_err(|error| format!("{error:#}"))?;

        let bindings = Bindings {
            offsets: [0, 0],
            lights: &[VIEW],
            materials: None,
        };
        let canvas = Canvas {
            images: &self.images,
            shadow,
        };
        let gpu = (device, &**pipelines);
        self.renderer
            .record(gpu, encoder, &mut frame, (bindings, true), &canvas);

        // Models never move, so LODlets draws most of their shadows only once.
        for (_, layer) in frame.layers() {
            let stored = [BindingResource::TextureView(&layer.depth)];
            let layout = self.shadowing.get_bind_group_layout(0);
            let stored = bind(device, &layout, stored.into_iter());
            let mut pass = ::lodlets::draw::Canvas::begin(&canvas, encoder, 1);
            let [x, y, width, height] = layer.scissor;
            pass.set_scissor_rect(x, y, width, height);
            pass.set_pipeline(&self.shadowing);
            pass.set_bind_group(0, &stored, &[]);
            pass.draw(0..3, 0..1);
        }
        Ok(())
    }

    /// The pipeline whose bind group 0 [`begin`](Self::begin) takes: the stage's
    /// camera, shadow map and shadow sampler.
    pub fn lighting(&self) -> &RenderPipeline {
        &self.lighting
    }

    /// Lights the models, and returns a pass that draws behind and in front of
    /// them. `light` is a bind group for [`lighting`](Self::lighting).
    pub fn begin<'e>(
        &self,
        device: &Device,
        encoder: &'e mut CommandEncoder,
        light: &BindGroup,
    ) -> RenderPass<'e> {
        let images = &self.images;
        let [albedo, normal] = &images.stored;
        let views = [albedo, normal, &images.depth];
        let views = views.map(|texture| texture.create_view(&Default::default()));
        let views = views.iter().map(BindingResource::TextureView);
        let layout = self.lighting.get_bind_group_layout(1);
        let stored = bind(device, &layout, views);

        let colour = images.colour.create_view(&Default::default());
        let clear = LoadOp::Clear(Color::TRANSPARENT);
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Light models"),
            color_attachments: &[Some(onto(&colour, clear))],
            ..Default::default()
        });
        pass.set_pipeline(&self.lighting);
        pass.set_bind_group(0, light, &[]);
        pass.set_bind_group(1, &stored, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);

        encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Scene around the models"),
            color_attachments: &[Some(onto(&colour, LoadOp::Load))],
            depth_stencil_attachment: Some(depth(
                &images.depth.create_view(&Default::default()),
                LoadOp::Load,
            )),
            ..Default::default()
        })
    }

    /// Averages the frame with earlier ones, and writes the result to `output`.
    pub fn finish(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        sample: Sample,
        output: &TextureView,
    ) {
        // Must match `Views` in shaders/average.wesl.
        let now = self.seen.map_or(Mat4::IDENTITY, |(_, clip)| clip);
        let shifted = Mat4::from_translation(sample.shift.extend(0.)) * now;
        let limits = match (self.images.before, self.still) {
            (None, _) => [0., 0.],
            (_, 0) => [MOVING, 1.],
            // Let the frames of a moving view fade out quickly once it stops.
            (_, 1) => [0.5 * MOVING, 0.],
            _ => [f32::MAX, 0.],
        };
        let mut views = [0f32; 52];
        let inverse = shifted.as_dmat4().inverse().as_mat4();
        let before = self.images.before.unwrap_or(now);
        for (i, matrix) in [now, before, inverse].iter().enumerate() {
            views[16 * i..16 * (i + 1)].copy_from_slice(&matrix.to_cols_array());
        }
        views[48..50].copy_from_slice(&limits);
        let views = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Average frames"),
            contents: bytemuck::cast_slice(&views),
            usage: BufferUsages::UNIFORM,
        });

        let images = &mut self.images;
        let [old, new] = &images.averages;
        let textures = [&images.colour, &images.depth, old, new];
        let [colour, depth, old, new] = textures.map(|t| t.create_view(&Default::default()));
        let resources = [
            views.as_entire_binding(),
            BindingResource::TextureView(&colour),
            BindingResource::TextureView(&depth),
            BindingResource::TextureView(&old),
            BindingResource::Sampler(&self.smooth),
        ];
        let layout = self.averaging.get_bind_group_layout(0);
        let group = bind(device, &layout, resources.into_iter());
        let clear = LoadOp::Clear(Color::TRANSPARENT);
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Average frames"),
            color_attachments: &[Some(onto(&new, clear)), Some(onto(output, clear))],
            ..Default::default()
        });
        pass.set_pipeline(&self.averaging);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        images.averages.reverse();
    }
}

/// Everything as large as the picture.
struct Images {
    size: [u32; 2],
    stored: [Texture; 2],
    depth: Texture,
    /// Shaders read this copy while they draw to the original.
    depth_copy: Texture,
    colour: Texture,
    /// The average before this frame, then a place for the one after it.
    averages: [Texture; 2],
    /// The matrix from the stage to clip space with which the first average
    /// was drawn. `None` without an average.
    before: Option<Mat4>,
}

impl Images {
    fn new(device: &Device, size: [u32; 2]) -> Self {
        let texture = |format| {
            device.create_texture(&TextureDescriptor {
                label: Some("Studio scene"),
                size: Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::RENDER_ATTACHMENT
                    | TextureUsages::TEXTURE_BINDING
                    | TextureUsages::COPY_SRC
                    | TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        Self {
            size,
            stored: STORED.map(texture),
            depth: texture(DEPTH),
            depth_copy: texture(DEPTH),
            colour: texture(COLOUR),
            averages: [COLOUR; 2].map(texture),
            before: None,
        }
    }

    /// Starts a pass that stores models, on top of those already there or
    /// instead of them.
    fn store<'e>(&self, encoder: &'e mut CommandEncoder, clear: bool) -> RenderPass<'e> {
        let views = self.stored.each_ref();
        let views = views.map(|texture| texture.create_view(&Default::default()));
        let near = self.depth.create_view(&Default::default());
        let (colours, depths) = match clear {
            true => (LoadOp::Clear(Color::TRANSPARENT), LoadOp::Clear(0.)),
            false => (LoadOp::Load, LoadOp::Load),
        };
        encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Draw models"),
            color_attachments: &views.each_ref().map(|view| Some(onto(view, colours))),
            depth_stencil_attachment: Some(depth(&near, depths)),
            ..Default::default()
        })
    }

    fn clear(&self, encoder: &mut CommandEncoder) {
        drop(self.store(encoder, true));
        self.copy_depth(encoder);
    }

    fn copy_depth(&self, encoder: &mut CommandEncoder) {
        let [from, to] = [&self.depth, &self.depth_copy].map(Texture::as_image_copy);
        encoder.copy_texture_to_texture(from, to, self.depth.size());
    }
}

/// Where LODlets draws models and their shadows.
struct Canvas<'a> {
    images: &'a Images,
    shadow: &'a TextureView,
}

impl ::lodlets::draw::Canvas for Canvas<'_> {
    fn begin<'e>(&self, encoder: &'e mut CommandEncoder, view: usize) -> RenderPass<'e> {
        if view == 0 {
            return self.images.store(encoder, false);
        }
        encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Cast the shadows of models"),
            depth_stencil_attachment: Some(depth(self.shadow, LoadOp::Load)),
            ..Default::default()
        })
    }

    fn copy_depth(&self, encoder: &mut CommandEncoder) {
        self.images.copy_depth(encoder);
    }
}

fn onto(view: &TextureView, load: LoadOp<Color>) -> RenderPassColorAttachment<'_> {
    RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: Operations {
            load,
            store: StoreOp::Store,
        },
    }
}

fn depth(view: &TextureView, load: LoadOp<f32>) -> RenderPassDepthStencilAttachment<'_> {
    RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(Operations {
            load,
            store: StoreOp::Store,
        }),
        stencil_ops: None,
    }
}

/// Binds the resources to 0, 1 and so on.
fn bind<'a>(
    device: &Device,
    layout: &BindGroupLayout,
    resources: impl Iterator<Item = BindingResource<'a>>,
) -> BindGroup {
    let entries = (0..).zip(resources);
    let entries = entries.map(|(binding, resource)| BindGroupEntry { binding, resource });
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("Studio scene"),
        layout,
        entries: &entries.collect::<Vec<_>>(),
    })
}

/// A pipeline that runs a pixel shader once for every pixel.
fn whole_view(
    device: &Device,
    source: &'static str,
    fragment: &str,
    formats: &[TextureFormat],
    depth_stencil: Option<DepthStencilState>,
) -> RenderPipeline {
    let module = &device.create_shader_module(ShaderModuleDescriptor {
        label: Some(fragment),
        source: ShaderSource::Wgsl(source.into()),
    });
    let targets = formats.iter().map(|&format| Some(format.into()));
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(fragment),
        layout: None,
        vertex: VertexState {
            module,
            entry_point: Some("whole_view"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(FragmentState {
            module,
            entry_point: Some(fragment),
            targets: &targets.collect::<Vec<_>>(),
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// Number `index` of a sequence that fills the range from 0 to 1 evenly.
/// Sequences for different primes don't repeat each other.
fn halton(mut index: u32, prime: u32) -> f32 {
    let (mut sum, mut share) = (0., 1.);
    while index > 0 {
        share /= prime as f32;
        sum += share * (index % prime) as f32;
        index /= prime;
    }
    sum
}
