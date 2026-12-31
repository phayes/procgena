//! Draws the models of a scene, and averages its frames into a smooth picture.
use super::{
    bakes::{Model, Models},
    lighting::Lighting,
};
use crate::preview::{
    develop::{Developer, Exposure, LIGHT, bind, onto, whole_view},
    eye::Eye,
    render::{DEPTH, FORMAT, LodletsView, Mode, SHADOW_SIZE, Sample, View},
};
use ::lodlets::{
    ViewQuality,
    budget::{Memory, Timing},
};
use glam::{DMat4, Mat4, UVec2, Vec2};
use lodlets_wgpu::draw::{
    self, Bindings, Camera, Counts, Formats, FrameSettings, FrameView, HandoffMode, Loader, Look,
    Material, Object, ObjectId, Pattern, PreviousUniform, Program, Programs, Renderer,
    ShadowProgram, Streaming, Targets, Totals, ViewId, ViewUniform, VoxelProgram, seed,
};
use procgena_gpu::Generator;
use std::{
    collections::{BTreeSet, HashSet},
    sync::Arc,
};
use wgpu::{util::DeviceExt, *};

/// The colours of a frame, before it is averaged.
const COLOUR: TextureFormat = TextureFormat::Rgba16Float;
/// The two targets of `Stored` in `lodlets/gbuffer.wesl`.
const STORED: [TextureFormat; 2] = [TextureFormat::Rgba8UnormSrgb, TextureFormat::Rgba16Float];
/// Bytes from one [`ViewUniform`] to the next.
const VIEW: u32 = 512;
/// Default streaming allowance when the shared memory target is off.
const MODEL_BYTES: u64 = 1 << 30;
/// Studio's cached Depth32Float shadow map is separate from the renderer's lists.
const CAST_BYTES: u64 = (SHADOW_SIZE as u64).pow(2) * 4;
/// How many frames of a still view to average.
const SETTLED: u32 = 32;
/// How many frames to average while the view moves.
const MOVING: f32 = 8.;

const MESHLETS_WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/lodlets_meshlets.wgsl"));
const VOXELS_WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/lodlets_voxels.wgsl"));
/// The same for GPUs with [`Features::SHADER_EARLY_DEPTH_TEST`].
const VOXELS_EARLY_WGSL: &str =
    include_str!(concat!(env!("OUT_DIR"), "/lodlets_voxels_early_depth.wgsl"));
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

/// The camera of a frame, and how detailed models are in it.
#[derive(Clone, Copy)]
pub struct Shot {
    /// The matrix from metres into the camera's own space, then the one from
    /// there into clip space. Depth is reversed. Rays may be parallel.
    pub camera: (DMat4, Mat4),
    /// The matrix from stage units to clip space, for the same camera.
    pub stage: Mat4,
    pub settings: LodletsView,
}

/// What the shadows of a scene depend on, apart from its objects. The camera and
/// the voxels loaded so far only decide how detailed the models that cast them
/// are.
#[derive(Clone, Copy, PartialEq)]
struct Cast {
    sun: (DMat4, Mat4),
    detail: [f32; 3],
}

/// Draws one picture of a scene, frame after frame.
pub struct Viewer {
    pub models: Models,
    /// When parts that can turn into voxels do so. By default, once they are
    /// far enough from the camera. Call [`show`](Self::show) after changing it.
    pub mode: HandoffMode,
    loader: Arc<Loader>,
    renderer: Renderer,
    budget: draw::FrameBudget,
    timing: Timing,
    /// Hold the view open while waiting for Sharpen or changing detail.
    waiting: bool,
    /// Frames since the last change to streamed detail or adaptive quality.
    detail_age: u32,
    light: Lighting,
    /// Everything to draw.
    scene: draw::Scene,
    /// The models in `scene`, which refers to them by their place here. A place
    /// is empty once nothing uses it.
    shown: Vec<Option<Arc<Model>>>,
    /// See [`pick_ids`](Self::pick_ids).
    pick_ids: BTreeSet<u32>,
    images: Images,
    /// The camera, then the shadow map.
    views: Buffer,
    previous: Buffer,
    /// The shadows of the models alone, kept while only the camera moves.
    cast: Texture,
    /// What those were drawn for. `None` if they are out of date.
    cast_for: Option<Cast>,
    /// Adds the shadows of the models to the shadow map.
    shadowing: RenderPipeline,
    lighting: RenderPipeline,
    developer: Developer,
    averaging: RenderPipeline,
    smooth: Sampler,
    /// Counts the frames, to show another part of each pixel every time.
    frame: u32,
    /// Counts the frames since the camera or view settings last changed.
    still: u32,
    /// What the last frame showed. `None` before the first.
    last: Option<(View, Option<Eye>)>,
    /// The camera of the last frame, and its matrix from the stage to clip space.
    seen: Option<(Camera, Mat4)>,
    /// Whether some voxels were still loading in the last frame.
    loading: bool,
    /// How many frames the GPU hasn't reported on yet.
    unreported: usize,
    /// How many more reports must arrive until one is about the current models
    /// and voxels.
    outdated: usize,
    /// Levels and pages loaded at the last refresh.
    loaded: u64,
    /// How much a recent frame drew.
    drawn: Option<Totals>,
    /// How much work the last frame was.
    counts: Counts,
    /// Frame settings that override the selected quality preset during a
    /// benchmark.
    #[cfg(test)]
    pub tuning: Option<FrameSettings>,
    /// Redraw shadows every frame to include their cost in the timings.
    #[cfg(test)]
    pub recast: bool,
    /// Optional GPU timer for the passes that draw models.
    #[cfg(test)]
    pub timer: Option<super::timer::Timer>,
    /// CPU time spent on each stage of model preparation in the last frame.
    #[cfg(test)]
    pub stages: Vec<(&'static str, std::time::Duration)>,
}

impl Viewer {
    pub fn new(device: &Device, queue: &Queue, generator: Arc<Generator>) -> Self {
        let meshlets = Program {
            source: MESHLETS_WGSL.into(),
            vertex: "vertex",
            solid: "solid",
            tested: "tested",
            shadow: Some(ShadowProgram {
                vertex: "shadow",
                holes: "shadow_tested",
                clamped_vertex: "shadow_clamped",
                clamped_depth: "shadow_depth",
            }),
            always_fades: false,
            resources: None,
        };
        let patterned = Program {
            solid: "patterned_solid",
            tested: "patterned_tested",
            ..meshlets.clone()
        };
        let programs = Programs {
            placements: None,
            meshlets,
            far: Program {
                // One pixel shader does for both, because `always_fades` is set.
                source: FAR_WGSL.into(),
                vertex: "vertex",
                solid: "camera",
                tested: "camera",
                shadow: None,
                always_fades: true,
                resources: None,
            },
            voxels: VoxelProgram {
                source: VOXELS_WGSL.into(),
                early_depth: Some(VOXELS_EARLY_WGSL.into()),
                vertex: "vertex",
                clipped: "clipped",
                camera: "camera",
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
            models: Models::new((device, queue), generator, loader.clone(), patterned),
            mode: HandoffMode::Auto,
            loader,
            renderer: Renderer::default(),
            budget: draw::FrameBudget::default(),
            timing: Timing::default(),
            waiting: false,
            detail_age: 0,
            light: Lighting::default(),
            scene: draw::Scene::default(),
            shown: vec![],
            pick_ids: BTreeSet::new(),
            images: Images::new(device, [1, 1]),
            views: uniform(2 * u64::from(VIEW)),
            previous: uniform(size_of::<PreviousUniform>() as u64),
            cast: device.create_texture(&TextureDescriptor {
                label: Some("Shadows of models"),
                size: Extent3d {
                    width: SHADOW_SIZE,
                    height: SHADOW_SIZE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: DEPTH,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            }),
            cast_for: None,
            shadowing: whole_view(device, SHADOWS_WGSL, "add", &[], Some(nearest)),
            lighting: whole_view(device, LIT_WGSL, "light", &LIGHT, None),
            developer: Developer::new(device, COLOUR),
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
            unreported: 0,
            outdated: 0,
            loaded: 0,
            drawn: None,
            counts: Counts::default(),
            #[cfg(test)]
            tuning: None,
            #[cfg(test)]
            recast: false,
            #[cfg(test)]
            timer: None,
            #[cfg(test)]
            stages: vec![],
        }
    }

    /// How many triangles and boxes of voxels a recent frame drew. Triangles
    /// include those in shadows if that frame drew them again, which it doesn't
    /// once the view is [settled](Self::settled). `None` before the GPU has
    /// reported any.
    pub fn drawn(&self) -> Option<Totals> {
        self.drawn
    }

    /// Estimated working set, excluding the stage and its fixed render targets.
    pub fn report(&self) -> (Timing, Memory) {
        let memory = Memory {
            models: self.loader.resident_bytes(),
            lists: self.renderer.list_bytes(),
            shadows: self.renderer.shadow_bytes() + CAST_BYTES,
            extra: self.renderer.hidden_bytes()
                + self.renderer.auxiliary_bytes()
                + self.light.bytes(),
            ..Default::default()
        };
        (self.timing, memory)
    }

    /// How much work the last frame was, such as how many objects the CPU
    /// handled one by one.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only tests report how much a scene draws")
    )]
    pub fn counts(&self) -> Counts {
        self.counts
    }

    /// The groups that have objects, by [`Placed::pick_id`].
    pub fn pick_ids(&self) -> &BTreeSet<u32> {
        &self.pick_ids
    }

    /// Draws these objects from now on, and none of the earlier ones. Leaves
    /// out those whose model isn't ready, so call this again once it is.
    ///
    /// Drawing the same objects again needs no other call. Call
    /// [`refresh`](Self::refresh) too if the picture changes.
    pub fn show(&mut self, objects: &[Placed]) {
        let mut kept = HashSet::with_capacity(objects.len());
        let mut used = vec![false; self.shown.len()];
        self.pick_ids.clear();
        for object in objects {
            let Some(_) = object.model.ready() else {
                continue;
            };

            // Models keep their place for as long as something uses them.
            let same = |own: &Option<Arc<Model>>| {
                own.as_ref()
                    .is_some_and(|own| Arc::ptr_eq(own, &object.model))
            };
            let look = self.shown.iter().position(same).unwrap_or_else(|| {
                self.shown.push(Some(object.model.clone()));
                used.push(false);
                self.shown.len() - 1
            });
            used[look] = true;

            let id = u64::from(object.pick_id) << 32 | u64::from(object.copy);
            kept.insert(ObjectId(id));
            self.pick_ids.insert(object.pick_id);
            self.scene.insert(Object {
                id: ObjectId(id),
                look: Some(look),
                world: object.transform,
                mode: self.mode,
                seed: seed(id),
                shadows: true,
                error_scale: 1.,
                voxel_scale: 1.,
                reach: 0.,
                strength: 0.,
                custom: [0; 2],
            });
        }

        // Forget objects and models that are gone.
        let all = self.scene.iter().map(|(_, own)| own.object.id);
        let gone: Vec<_> = all.filter(|id| !kept.contains(id)).collect();
        for id in gone {
            self.scene.remove(id);
        }
        for (own, used) in self.shown.iter_mut().zip(used) {
            if !used {
                *own = None;
            }
        }
        if self.scene.pending() {
            self.light.invalidate();
        }
        if self.scene.is_empty() {
            self.shown.clear();
            // Don't carry motion or GPU feedback to another scene.
            self.budget = draw::FrameBudget::default();
            self.timing = Timing::default();
            self.waiting = false;
        }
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

    /// Start a different scene or comparison from scratch.
    pub fn refresh(&mut self) {
        self.last = None;
        self.detail_arrived();
    }

    /// Allow another full settling period without discarding the average of
    /// unchanged pixels. A page may arrive after advance(), during record().
    pub fn detail_arrived(&mut self) {
        self.detail_age = 0;
        // Reports come in the order of their frames, so the first to count is that
        // of the next frame.
        self.outdated = self.unreported + 1;
    }

    /// Whether more frames of the same view would look the same.
    pub fn settled(&self) -> bool {
        self.last.is_some()
            && self.still >= SETTLED
            && self.is_complete()
            && self.detail_age >= SETTLED
            && (self.scene.is_empty() || !self.waiting)
    }

    /// Whether the last frame had all the detail that fits. After new detail
    /// arrives, keep drawing until the GPU reports which pages it needs.
    pub fn is_complete(&self) -> bool {
        self.outdated == 0 && !self.loading
    }

    /// Starts a frame, and returns which part of each pixel it shows. Pass the
    /// view and its perspective camera, if it has one.
    pub fn advance(&mut self, view: (View, Option<Eye>)) -> Sample {
        // Terrain and temporary meshes also accumulate while the first model bakes.
        self.detail_age = self.detail_age.saturating_add(1);
        self.still = match self.last.replace(view) {
            Some(last) if last == view => self.still.saturating_add(1),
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
    /// keeps what is on it already. `sun` is what [`View::sunlight`] returns for
    /// the shadow map.
    ///
    /// # Errors
    ///
    /// When there are more objects than the device can draw.
    pub fn record(
        &mut self,
        (device, queue): (&Device, &Queue),
        encoder: &mut CommandEncoder,
        (shot, sample): (Shot, Sample),
        (sun, shadow): ((DMat4, Mat4), &TextureView),
    ) -> Result<(), String> {
        let options = shot.settings;
        let budget = options.budget;
        let paint = options.paint;
        self.images.clear(encoder);

        // Load the triangle pages, texture levels and voxels earlier frames wanted.
        let mut reports = self.renderer.collect(|_| true);
        self.unreported = self.unreported.saturating_sub(reports.len());
        self.outdated = self.outdated.saturating_sub(reports.len());
        self.drawn = reports.pop().or(self.drawn);
        self.light
            .prepare(device, &self.scene, &self.shown, options);
        let available = budget.memory_bytes.map(|n| {
            n.saturating_sub(self.loader.pinned_bytes())
                .saturating_sub(CAST_BYTES)
                .saturating_sub(self.light.bytes())
        });
        self.renderer.set_working_memory(available);
        let limits = Streaming {
            memory_bytes: budget
                .memory_bytes
                .map_or(MODEL_BYTES, |limit| self.report().1.for_models(limit)),
            ..Default::default()
        };
        let wants = &mut self.renderer.wants;
        let streamed = self.loader.update(device, wants, &limits);
        // Some may never load, because they don't fit.
        self.loading = streamed.jobs > 0;
        // Refresh on new detail. Discarding pages no longer used by a cached
        // shadow doesn't change the image. Recasting here would request the
        // same pages again before the temporal average can finish.
        if self.loaded != streamed.loaded {
            self.loaded = streamed.loaded;
            self.detail_arrived();
        }

        // Describe the camera and the shadow map, in metres.
        let size = UVec2::from(self.images.size);
        let (from_world, lens) = shot.camera;
        let shifted = Mat4::from_translation(sample.shift.extend(0.)) * lens;
        let camera = Camera {
            clip_from_world: lens * from_world.as_mat4(),
            ..Camera::new(from_world, shifted, size)
        };
        let view = FrameView {
            pattern: Pattern::Frame(self.frame),
            ..FrameView::new(ViewId([0, 0, 0]), camera)
        };
        if self.scene.pending() {
            self.cast_for = None;
        }
        self.scene.advance();
        let before = self.seen.replace((camera, shot.stage));
        self.images.before = before.map(|(_, clip)| clip);
        if self.scene.is_empty() {
            // No report will arrive.
            self.outdated = 0;
            return Ok(());
        }
        let Some(pipelines) = self.loader.pipelines() else {
            return Ok(());
        };

        // One camera owns the budget. Pixel jitter and shadow maps don't move it.
        let work = size.as_vec2().element_product() * (1. + (self.scene.len() as f32).ln_1p());
        let timing = self.budget.begin_frame_with_views(
            device,
            queue,
            budget,
            work,
            [view],
            Some(&self.scene),
        );
        // Entering Sharpen clears the last measurement even if detail hasn't
        // changed yet. Keep rendering until feedback from the new target arrives.
        if self.timing.pressure() != timing.pressure()
            || self.timing.sharpen_step.is_some() != timing.sharpen_step.is_some()
        {
            self.detail_age = 0;
        }
        self.waiting = timing.step > 0
            && budget.sharpen.enabled
            && budget.sharpen.extra_percent > 0
            && timing.measured_ms.is_some()
            && timing.sharpen_step.is_none();
        self.timing = timing;
        let quality = timing.quality(options.quality, budget.minimum).checked();
        let floor = budget.minimum.unwrap_or(ViewQuality::LOW).checked();
        self.renderer.crowd_scale = (1. + timing.pressure())
            .min(floor.voxel_size / quality.voxel_size.max(1e-6))
            .max(1.);
        let cast_for = Cast {
            sun,
            detail: [
                quality.shadow_switch,
                quality.shadow_voxel_size,
                quality.shadow_triangle_error,
            ],
        };
        let sun = Camera::shadow(sun.0, sun.1, UVec2::splat(SHADOW_SIZE));
        let last = before.map_or(camera, |(camera, _)| camera);
        let views = [ViewUniform::new(&camera), ViewUniform::new(&sun)];
        queue.write_buffer(&self.views, 0, bytemuck::cast_slice(&views));
        let previous = PreviousUniform::new(&last);
        queue.write_buffer(&self.previous, 0, bytemuck::bytes_of(&previous));

        // Shadows barely change with the camera, so draw them again only once it
        // stops, or if anything else changes. While voxels load, draw them in
        // every frame of a camera at rest: they may need voxels of their own,
        // which only load if each frame asks for them.
        let rests = self.images.before == Some(shot.stage);
        let casts =
            self.cast_for != Some(cast_for) || rests && (self.still <= 1 || !self.is_complete());
        #[cfg(test)]
        let casts = casts || self.recast;
        // List every model once, with the shaders of its meshes.
        let looks = self.shown.iter().map(|model| {
            let ready = model.as_ref()?.ready()?;
            // Debug colours come from the plain shader.
            let shaders = ready.shaders.iter().map(|shader| {
                let shader = shader.as_ref().filter(|_| !paint);
                Material::Shader(shader.unwrap_or(&pipelines.meshlets.matte).clone())
            });
            Some(Look {
                model: ready.model.clone(),
                materials: shaders.collect(),
                version: 0,
            })
        });
        let looks = looks.collect();

        let settings = FrameSettings {
            quality,
            sharpness: 0.,
            skip_hidden: true,
            paint,
            store_shadows: false,
            crowds: true,
            // More passes only help where trees stand about ten deep.
            voxel_passes: Some(1),
            list_bytes: 64 << 20,
        };
        #[cfg(test)]
        let settings = self.tuning.unwrap_or(settings);
        let views = [view, FrameView::new(ViewId([1, 0, 0]), sun)];
        let depth = &self.images.depth_copy.create_view(&Default::default());
        let frame = self.renderer.prepare(
            (device, queue),
            pipelines,
            &views[..1 + usize::from(casts)],
            &settings,
            (looks, &self.scene),
            Targets {
                view: &self.views,
                previous: &self.previous,
                depth,
            },
        );
        let mut frame = frame.map_err(|error| {
            self.budget.skip_frame();
            format!("{error:#}")
        })?;
        self.counts = frame.counts();
        #[cfg(test)]
        {
            self.stages = frame.stages().to_vec();
        }

        let target = &self.images.exposure.depth;
        self.budget.begin(device, encoder, target);
        let cast = &self.cast.create_view(&Default::default());
        if casts {
            drop(cast_onto(encoder, cast, LoadOp::Clear(0.), None));
            self.cast_for = Some(cast_for);
        }
        let bindings = Bindings {
            offsets: [0, 0],
            lights: &[VIEW][..usize::from(casts)],
            materials: None,
        };
        let canvas = Canvas {
            images: &self.images,
            shadow: cast,
            #[cfg(test)]
            timer: self.timer.as_ref(),
        };
        let gpu = (device, &**pipelines);
        self.renderer
            .record(gpu, encoder, &mut frame, (bindings, true), &canvas);
        self.unreported += 1;

        // Add the shadows to those of everything else.
        let stored = [BindingResource::TextureView(cast)];
        let layout = self.shadowing.get_bind_group_layout(0);
        let stored = bind(device, &layout, stored.into_iter());
        let mut pass = cast_onto(encoder, shadow, LoadOp::Load, None);
        pass.set_pipeline(&self.shadowing);
        pass.set_bind_group(0, &stored, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        self.budget.end(device, encoder, target);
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
        &mut self,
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

        let clear = LoadOp::Clear(Color::TRANSPARENT);
        self.budget
            .begin_hdr(device, encoder, &images.exposure.direct);
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Light models"),
            color_attachments: &images.exposure.targets([clear; 2]),
            ..Default::default()
        });
        pass.set_pipeline(&self.lighting);
        pass.set_bind_group(0, light, &[]);
        pass.set_bind_group(1, &stored, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        self.budget
            .end_hdr(device, encoder, &images.exposure.direct);

        encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Scene around the models"),
            color_attachments: &images.exposure.targets([LoadOp::Load; 2]),
            depth_stencil_attachment: Some(depth(&images.exposure.depth, LoadOp::Load)),
            ..Default::default()
        })
    }

    /// Turns the light of the frame into colours. `camera` holds the stage's
    /// camera, and `mode` is that of the view.
    pub fn develop(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        camera: BufferBinding<'_>,
        mode: Mode,
    ) {
        let colour = self.images.colour.create_view(&Default::default());
        let exposure = &self.images.exposure;
        self.developer.record_with(
            (device, encoder),
            camera,
            mode,
            exposure,
            &colour,
            |encoder| {
                if self.light.active()
                    && let (Some((eye, _)), Some(cast)) = (self.seen, self.cast_for)
                {
                    self.budget.begin_hdr(device, encoder, &exposure.share);
                    let sun = cast.sun.0.row(2).truncate().as_vec3();
                    self.light
                        .apply(device, encoder, exposure, eye, sun, self.frame);
                    self.budget.end_hdr(device, encoder, &exposure.share);
                }
            },
        );
    }

    /// Averages the [developed](Self::develop) frame with earlier ones, and writes the result to `output`.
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
            // The same spot with different settings must show only this choice.
            (Some(before), 0) if before == now => [0., 0.],
            (_, 0) => [MOVING, 1.],
            _ if self.detail_age <= 1 => [MOVING, 1.],
            // Let the frames of a moving view fade out quickly once it stops,
            // and leave no trace of the shadows from before then.
            (_, 1) => [0.5 * MOVING, 1.],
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
    /// The light of the frame, around `depth`.
    exposure: Exposure,
    /// The colours of the frame.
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
        let depth = texture(DEPTH);
        let near = depth.create_view(&Default::default());
        Self {
            size,
            stored: STORED.map(texture),
            exposure: Exposure::with_depth(device, size, 1, near),
            depth,
            depth_copy: texture(DEPTH),
            colour: texture(COLOUR),
            averages: [COLOUR; 2].map(texture),
            before: None,
        }
    }

    /// Starts a pass that stores models, on top of those already there or
    /// instead of them.
    fn store<'e>(
        &self,
        encoder: &'e mut CommandEncoder,
        clear: bool,
        times: Option<RenderPassTimestampWrites>,
    ) -> RenderPass<'e> {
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
            timestamp_writes: times,
            ..Default::default()
        })
    }

    fn clear(&self, encoder: &mut CommandEncoder) {
        drop(self.store(encoder, true, None));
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
    #[cfg(test)]
    timer: Option<&'a super::timer::Timer>,
}

impl draw::Canvas for Canvas<'_> {
    #[cfg(test)]
    fn begin<'e>(&self, encoder: &'e mut CommandEncoder, view: usize) -> RenderPass<'e> {
        let name = ["camera", "shadow"][usize::from(view > 0)];
        let times = self.timer.and_then(|timer| timer.pass(name));
        if view == 0 {
            return self.images.store(encoder, false, times);
        }
        cast_onto(encoder, self.shadow, LoadOp::Load, times)
    }

    #[cfg(not(test))]
    fn begin<'e>(&self, encoder: &'e mut CommandEncoder, view: usize) -> RenderPass<'e> {
        if view == 0 {
            return self.images.store(encoder, false, None);
        }
        cast_onto(encoder, self.shadow, LoadOp::Load, None)
    }

    fn copy_depth(&self, encoder: &mut CommandEncoder) {
        self.images.copy_depth(encoder);
    }

    #[cfg(test)]
    fn mark(&self, _: &mut CommandEncoder, done: &'static str) {
        if let Some(timer) = self.timer {
            timer.name(match done {
                "choose and draw meshlets" => ["camera meshlets", "shadow meshlets"],
                "draw meshlets that were hidden" => ["camera meshlets, late", "shadow meshlets"],
                _ => ["camera voxels", "shadow voxels"],
            });
        }
    }
}

/// Starts a pass that casts shadows on a shadow map.
fn cast_onto<'e>(
    encoder: &'e mut CommandEncoder,
    shadow: &TextureView,
    load: LoadOp<f32>,
    times: Option<RenderPassTimestampWrites>,
) -> RenderPass<'e> {
    encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("Cast the shadows of models"),
        depth_stencil_attachment: Some(depth(shadow, load)),
        timestamp_writes: times,
        ..Default::default()
    })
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

/// A subpixel leaf covers one of two neighbouring pixels on alternating frames.
/// A new page must not turn the smooth pair back into a single bright dot.
#[test]
#[ignore = "requires a GPU"]
fn streamed_detail_preserves_the_average_but_a_lighting_toggle_clears_it() {
    use super::tests::{device, read};
    use crate::preview::tests::readable_output;

    let (d, q) = device();
    let mut viewer = Viewer::new(&d, &q, Arc::new(Generator::new(&d)));
    let size = [2, 1];
    viewer.resize(&d, size);
    let output = readable_output(&d, size);
    let target = output.create_view(&Default::default());
    let shadow = viewer.cast.create_view(&Default::default());
    let draw = |viewer: &mut Viewer, view: View, bright: usize| {
        let sample = viewer.advance((view, None));
        let shot = Shot {
            camera: (DMat4::IDENTITY, Mat4::IDENTITY),
            stage: Mat4::IDENTITY,
            settings: view.scene,
        };
        let mut encoder = d.create_command_encoder(&Default::default());
        viewer
            .record(
                (&d, &q),
                &mut encoder,
                (shot, sample),
                (shot.camera, &shadow),
            )
            .unwrap();
        let mut pixels = [[0u16; 4]; 2];
        pixels[bright] = [0x3c00; 4]; // 1.0 in Rgba16Float
        q.write_texture(
            viewer.images.colour.as_image_copy(),
            bytemuck::bytes_of(&pixels),
            TexelCopyBufferLayout::default(),
            viewer.images.colour.size(),
        );
        viewer.finish(&d, &mut encoder, sample, &target);
        q.submit([encoder.finish()]);
    };
    let mut view = View::default();
    for frame in 0..=SETTLED {
        draw(&mut viewer, view, (frame % 2) as usize);
    }
    assert!(viewer.settled());
    for _ in 0..5 {
        viewer.detail_arrived();
        assert!(!viewer.settled());
        draw(&mut viewer, view, 0);
        let image = read(&d, &q, &output);
        let pair = [image[(0, 0)][0], image[(1, 0)][0]];
        assert!(pair[0].abs_diff(pair[1]) < 32, "{pair:?}");
        for i in 1..16 {
            draw(&mut viewer, view, i % 2);
        }
        assert!(!viewer.settled());
    }
    for i in 16..SETTLED {
        draw(&mut viewer, view, (i % 2) as usize);
    }
    assert!(viewer.settled());
    viewer.detail_arrived();
    view.scene.sky_occlusion = true;
    draw(&mut viewer, view, 1);
    let image = read(&d, &q, &output);
    assert_eq!([image[(0, 0)][0], image[(1, 0)][0]], [0, 255]);
}
