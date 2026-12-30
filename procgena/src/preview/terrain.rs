//! A GPU terrain study on Studio's render device. Only changes to the
//! graph, recipes or extent rebuild the resident chunks.
mod cache;
mod export;
mod hover;
pub(super) use hover::Hover;
mod land;
mod outlines;
mod pivot;
mod refinement;
mod selection;
pub(super) use pivot::{PivotHeight, PivotPick};
pub use selection::Label;
pub(crate) use selection::TRIANGLE_CAP;
#[cfg(test)]
mod tests;
use super::{
    biome::Region,
    develop::{Developer, LIGHT},
    eye::Eye,
    render::{CameraUniform, DEPTH, Mode, Target, View},
};
use crate::recipes;
use bevy::render::{render_resource::TextureId, texture::GpuImage};
use glam::{DVec2, Vec2, Vec3, Vec4};
use land::Land;
pub(super) use land::{Outline, outline, regions};
use procgena_gpu::Specimen;
use procgena_terrain::{BorderWarp, ChunkKey, lookup::BlendSource};
use procgena_terrain_gpu::{Chunk, Field, Generator, Grid, Info};
use refinement::Job;
use std::{sync::Arc, time::Instant};
use wgpu::{util::DeviceExt, *};

/// The shader that draws terrain in the preview.
pub(super) const TERRAIN_WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/terrain.wgsl"));

/// How the Terrain view lights and colours the ground. Must match `tile.w` in
/// `shaders/terrain.wesl`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TerrainMode {
    /// As lifelike as possible: outdoors under a clear sky.
    #[default]
    Beautiful,
    /// Even white light on a plain background.
    Reference,
    /// Lines of equal height over colours for the height.
    Contours,
    /// The edges of all triangles.
    Wire,
}

impl TerrainMode {
    /// How to develop its picture.
    fn develops_as(self) -> Mode {
        match self {
            Self::Beautiful => Mode::Beautiful,
            Self::Reference | Self::Contours | Self::Wire => Mode::Reference,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct TerrainView {
    pub provisional: bool,
    // A Biome keeps the finest visible cut the terrain budget permits.
    biome: bool,
    // The perspective camera of a Biome, and the world position it counts from.
    // Without one, the camera sees parallel rays.
    eye: Option<(Eye, Vec3)>,
    pub swap: bool,
    pub extent: u8,
    pub mode: TerrainMode,
    pub show_tags: bool,
    // 0 shows all, 1..=11 pick a tag, 12..=15 select a local measure.
    pub tag_filter: usize,
    pub tag_scope: usize,
    pub tag_opacity: u8,
    pub edges: bool,
    pub detail: bool,
    pub metre_grid: bool,
    pub sea_level: bool,
    pub borders: bool,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    // Screen-space displacement in fractions of the viewport.
    pan: Vec2,
    // World XYZ and magnification at the click. When pinned, pan is
    // the screen position of this point relative to the viewport centre.
    pivot: Option<Vec4>,
    pending_pick: Option<u64>,
    /// Whether to draw a 1.75 m person silhouette for scale.
    pub figure: bool,
    /// Where the silhouette stands, in world metres: the last ground point
    /// clicked, which is also where the orbit pivot was set. `None` until
    /// the first click; Fit keeps it.
    pub figure_at: Option<Vec3>,
    /// Controls the shape of ground borders in Terrain and Biome previews.
    pub warp: BorderWarp,
}

// Use the shared settings themselves. A single key can represent many
// unsaved edits, and project recipes can shadow built-in keys.
#[derive(Clone)]
pub(super) struct TerrainKey {
    recipe: Specimen,
    neighbours: Specimen,
    /// The region a Biome preview shows, whose ground is drawn then.
    region: Option<Arc<Region>>,
    warp: BorderWarp,
    seed: u32,
    extent: u8,
}

impl Default for TerrainView {
    fn default() -> Self {
        Self {
            provisional: false,
            biome: false,
            eye: None,
            swap: false,
            extent: Self::REGION,
            mode: TerrainMode::default(),
            show_tags: false,
            tag_filter: 0,
            tag_scope: 0,
            tag_opacity: 65,
            edges: false,
            detail: false,
            metre_grid: true,
            sea_level: true,
            borders: true,
            yaw: -0.55,
            pitch: 0.61,
            zoom: 1.,
            pan: Vec2::ZERO,
            pivot: None,
            pending_pick: None,
            figure: false,
            figure_at: None,
            warp: BorderWarp::default(),
        }
    }
}

impl TerrainView {
    pub const REGION: u8 = 5;
    pub const WIDE: u8 = 6;
    pub(super) fn key(self, active: &Specimen, neighbour: Option<&Specimen>) -> TerrainKey {
        let other = neighbour.unwrap_or(active);
        let (centre, outside) = if self.swap {
            (other, active)
        } else {
            (active, other)
        };
        TerrainKey {
            recipe: centre.clone(),
            neighbours: outside.clone(),
            region: None,
            warp: self.warp,
            seed: active.seed(),
            extent: self.extent,
        }
    }

    // Keep the resolved source alive across refinement jobs. The mesh,
    // camera and placement must all see the same ground.
    fn biome_key(self, region: &Arc<Region>) -> TerrainKey {
        let [centre, around] = &region.recipes;
        TerrainKey {
            region: Some(region.clone()),
            ..self.key(centre, Some(around))
        }
    }

    // Match View::uniform. The pivot holds the Biome's fixed world origin
    // and scale, while pan in the asset viewer is in short-side units.
    fn biome(view: View, eye: Option<Eye>, size: [u32; 2], region: &Region) -> Self {
        let dim = Vec2::from_array(size.map(|n| n.max(1) as f32));
        let mut terrain = Self {
            yaw: view.yaw,
            pitch: view.pitch,
            zoom: view.zoom,
            pan: Vec2::from_array(view.pan) * (0.5 * dim.min_element()) / dim,
            warp: region.ground.graph().options().warp,
            biome: true,
            eye: eye.map(|eye| (eye, region.anchor())),
            ..Self::default()
        };
        let scale = terrain.span() as f32 / (1.44 * region.span as f32);
        terrain.pivot = Some(region.anchor().extend(scale));
        terrain
    }

    pub fn fit(&mut self) {
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
        self.pivot = None;
        self.pending_pick = None;
    }

    pub fn is_map(self) -> bool {
        self.pitch == std::f32::consts::FRAC_PI_2
    }

    pub fn set_map(&mut self, map: bool) {
        (self.yaw, self.pitch) = if map {
            (0., std::f32::consts::FRAC_PI_2)
        } else {
            let orbit = Self::default();
            (orbit.yaw, orbit.pitch)
        };
        if self.pivot.is_none() {
            self.fit();
        }
    }

    pub fn pan(&mut self, delta: [f32; 2]) {
        let limit = Vec2::splat(self.zoom * if self.pivot.is_some() { 1.5 } else { 0.5 });
        self.pan = (self.pan + Vec2::from(delta)).clamp(-limit, limit);
    }

    // Keep the point under the pointer still. Scrolling out at the edge
    // of a patch adds land around it at the same horizontal scale.
    pub fn zoom_at(&mut self, factor: f32, point: [f32; 2]) {
        // A whole region and its neighbours can zoom to the same
        // metre-scale view without changing the export extent.
        let max_zoom = self.span() as f32 / 4.;
        let mut zoom = (self.zoom * factor).clamp(0.05, max_zoom);
        let old = self.zoom;
        let mut ratio = 1.;
        while zoom < 0.96 && self.extent < Self::WIDE {
            self.extent += 1;
            zoom *= 2.;
            ratio *= 2.;
        }
        self.zoom = zoom.max(0.72);
        let p = Vec2::from(point);
        self.pan(((p - self.pan) * (1. - self.zoom / (old * ratio))).to_array());
    }

    pub fn span(self) -> u32 {
        128 << self.extent
    }

    fn grid(self, outline: &Outline) -> Grid {
        let radius = if self.extent >= 4 { 2 } else { 1 };
        // A warped cell can cross the nominal square even with the
        // default spacing. Add only the rows or columns it needs.
        let centre = (self.extent >= Self::REGION).then_some(&outline.centre);
        let others = (self.extent > Self::REGION).then_some(&outline.others);
        let points = centre.into_iter().chain(others).flatten().flatten();
        self.grid_around(radius, points.copied())
    }

    /// The tiles of the square a Biome preview shows of `region`.
    fn biome_grid(self, region: &Region) -> Grid {
        let half = DVec2::splat(region.span * 0.5);
        self.grid_around(0, [region.centre - half, region.centre + half])
    }

    /// The tiles within `radius` tiles of the World's origin, and as many
    /// more rows and columns as it takes to hold `points`, with a margin.
    fn grid_around(self, radius: i64, points: impl IntoIterator<Item = DVec2>) -> Grid {
        let level = self.extent - u8::from(self.extent >= 4);
        let mut lo = glam::I64Vec2::splat(-radius);
        let mut hi = glam::I64Vec2::splat(radius);
        let tile = ChunkKey::new(0, 0, level).size();
        let margin = DVec2::splat(0.0625 * tile);
        for p in points {
            lo = lo.min(((p - margin) / tile).floor().as_i64vec2());
            hi = hi.max(((p + margin) / tile).ceil().as_i64vec2());
        }
        Grid {
            first: ChunkKey::new(lo.x, lo.y, level),
            width: (hi.x - lo.x) as u32,
            depth: (hi.y - lo.y) as u32,
        }
    }
}

impl PartialEq for TerrainKey {
    fn eq(&self, other: &Self) -> bool {
        self.extent == other.extent && self.same_source(other)
    }
}

impl TerrainKey {
    fn same_source(&self, other: &Self) -> bool {
        self.seed == other.seed
            && self.warp == other.warp
            && self.region.is_some() == other.region.is_some()
            && self.recipe == other.recipe
            && self.neighbours == other.neighbours
    }

    fn ground(&self) -> Result<Ground, String> {
        Ok(match &self.region {
            Some(region) => Ground::Biome(region.clone()),
            None => Ground::Terrain(Box::new(Land::new(
                self.warp,
                self.seed,
                recipes::terrain(&self.recipe)?,
                recipes::terrain(&self.neighbours)?,
            )?)),
        })
    }
}

/// The source of ground heights for the preview: a centre region blended
/// into its neighbours.
enum Ground {
    /// The land a Biome preview places its cover on.
    Biome(Arc<Region>),
    /// The land of two Terrain recipes.
    Terrain(Box<Land>),
}

impl Ground {
    fn sample(
        &self,
        generator: &Generator,
        encoder: &mut CommandEncoder,
        grid: Grid,
    ) -> Result<Field, String> {
        match self {
            Self::Biome(region) => generator.sample_blended(encoder, grid, &region.ground),
            Self::Terrain(land) => generator.sample_blended(encoder, grid, land.as_ref()),
        }
    }

    fn outline(&self) -> Result<Outline, String> {
        match self {
            Self::Biome(region) => Ok(region.outline.clone()),
            Self::Terrain(land) => land.outline(),
        }
    }

    /// The tiles `view` shows, given this ground's `outline`.
    fn grid(&self, view: TerrainView, outline: &Outline) -> Grid {
        match self {
            Self::Biome(region) => view.biome_grid(region),
            Self::Terrain(_) => view.grid(outline),
        }
    }
}

struct Pipelines {
    shaded: RenderPipeline,
    shadow: RenderPipeline,
    pick: RenderPipeline,
}

enum Pass<'a> {
    Shadow,
    Viewport(&'a TextureView),
    Water,
    Pick(Vec2),
    Inspect(Vec2),
}

pub(super) struct Stage {
    generator: Generator,
    worker: refinement::Worker,
    // Completed tiles waiting for the new extent's base coverage.
    retained: Option<Box<cache::Cache>>,
    mesh: Pipelines,
    water: RenderPipeline,
    field_water: RenderPipeline,
    tagged: RenderPipeline,
    figure: RenderPipeline,
    inspect_face: RenderPipeline,
    inspect_join: RenderPipeline,
    field: Pipelines,
    measure_field: ComputePipeline,
    boundary: ComputePipeline,
    join: Pipelines,
    export: ComputePipeline,
    shadow: TextureView,
    thumbnail_shadow: TextureView,
    sampler: Sampler,
    developer: Developer,
    scene: Option<Scene>,
    job: Option<Job>,
    planned: Option<(TerrainView, [u32; 2])>,
    drawn: Option<(TerrainView, TextureId)>,
}

#[derive(Clone, Default)]
pub struct Detail {
    pub faces: u32,
    pub labels: Vec<Label>,
    // Some(false) is visible refinement, Some(true) is look-ahead.
    pub preparing: Option<bool>,
    pub failed: usize,
}

/// The fixed export extent, independent of the camera and cache.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct MeshStats {
    pub status: u32,
    pub faces: u32,
    pub max_error: f32,
    pub relief: f32,
}

#[derive(Clone, Copy)]
pub struct TerrainStats {
    pub mesh: MeshStats,
    pub region: RegionStats,
}

#[derive(Clone, Copy)]
pub struct RegionStats {
    pub grid: Grid,
    pub area_km2: f64,
    pub neighbours: usize,
}

pub(super) struct Scene {
    key: TerrainKey,
    ground: Ground,
    region: RegionStats,
    pub centre: Vec2,
    pub half: Vec2,
    surface: Surface,
    pub outlines: Buffer,
}

enum Surface {
    Mesh(Box<cache::Cache>),
    Field { field: Field, range: Buffer },
}

impl Stage {
    pub fn new(d: &Device, q: &Queue) -> Result<Self, String> {
        let generator = Generator::new(d)?;
        let module = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Terrain"),
            source: ShaderSource::Wgsl(TERRAIN_WGSL.into()),
        });
        let compute = |entry| {
            d.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(entry),
                module: &module,
                entry_point: Some(entry),
                layout: None,
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let shadow = |size| {
            d.create_texture(&TextureDescriptor {
                label: Some("Terrain shadow map"),
                size: Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: DEPTH,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default())
        };
        let sampler = d.create_sampler(&SamplerDescriptor {
            compare: Some(CompareFunction::LessEqual),
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            ..Default::default()
        });
        // Without a format, the fragment shader returns light for a picture.
        let pipeline = |entry, cast: bool, fragment: &str, format: Option<TextureFormat>| {
            let water = fragment == "water";
            let formats = format.map_or(LIGHT.to_vec(), |format| vec![format]);
            let targets = formats.into_iter().map(|format| {
                Some(ColorTargetState {
                    blend: water.then_some(BlendState::ALPHA_BLENDING),
                    ..format.into()
                })
            });
            let targets: Vec<_> = targets.collect();
            d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(entry),
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: Some(entry),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: (!cast).then_some(FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    targets: &targets,
                    compilation_options: Default::default(),
                }),
                primitive: PrimitiveState::default(),
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(!water),
                    // Depth is reversed, except in shadows.
                    depth_compare: Some(if cast {
                        CompareFunction::LessEqual
                    } else {
                        CompareFunction::GreaterEqual
                    }),
                    stencil: Default::default(),
                    bias: if cast {
                        DepthBiasState {
                            constant: 2,
                            slope_scale: 1.5,
                            clamp: 0.,
                        }
                    } else {
                        Default::default()
                    },
                }),
                multisample: MultisampleState {
                    count: if cast || format.is_some() { 1 } else { 4 },
                    // The figure's soft edge becomes partial coverage.
                    alpha_to_coverage_enabled: fragment == "figure_pixel",
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            })
        };
        let pipelines = |vertex, shadow| Pipelines {
            shaded: pipeline(vertex, false, "shade", None),
            shadow: pipeline(shadow, true, "shade", None),
            pick: pipeline(vertex, false, "pick_ground", Some(pivot::FORMAT)),
        };
        Ok(Self {
            generator,
            worker: refinement::Worker::new(d, q)?,
            retained: None,
            mesh: pipelines("vertex", "shadow_vertex"),
            water: pipeline("water_vertex", false, "water", None),
            field_water: pipeline("field_water_vertex", false, "water", None),
            tagged: pipeline("tag_vertex", false, "shade", None),
            figure: pipeline("figure_vertex", false, "figure_pixel", None),
            inspect_face: pipeline("tag_vertex", false, "inspect_ground", Some(hover::FORMAT)),
            inspect_join: pipeline("join_vertex", false, "inspect_ground", Some(hover::FORMAT)),
            field: pipelines("field_vertex", "field_shadow"),
            measure_field: compute("measure_field"),
            shadow: shadow(2048),
            thumbnail_shadow: shadow(256),
            sampler,
            developer: Developer::multisampled(d),
            boundary: compute("boundary"),
            join: pipelines("join_vertex", "join_shadow"),
            export: compute("export_mesh"),
            scene: None,
            job: None,
            planned: None,
            drawn: None,
        })
    }

    pub fn invalidate(&mut self) {
        self.drawn = None;
    }

    fn sample(
        &self,
        d: &Device,
        encoder: &mut CommandEncoder,
        ground: &Ground,
        grid: Grid,
    ) -> Result<Surface, String> {
        let field = ground.sample(&self.generator, encoder, grid)?;
        let range = d.create_buffer(&BufferDescriptor {
            label: Some("Terrain sample range"),
            size: 8,
            usage: BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &self.measure_field.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 10,
                    resource: field.heights().as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 11,
                    resource: range.as_entire_binding(),
                },
            ],
        });
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.measure_field);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        drop(pass);
        Ok(Surface::Field { field, range })
    }

    fn build(
        &self,
        d: &Device,
        encoder: &mut CommandEncoder,
        view: TerrainView,
        key: TerrainKey,
    ) -> Result<Scene, String> {
        let ground = key.ground()?;
        let outline = ground.outline()?;
        let grid = ground.grid(view, &outline);
        let half =
            Vec2::new(grid.width as f32, grid.depth as f32) * (0.5 * grid.first.size() as f32);
        let centre = grid.first.min_corner().as_vec2() + half;
        let surface = self.sample(d, encoder, &ground, grid)?;
        Ok(Scene {
            key,
            surface,
            centre,
            half,
            outlines: outlines::upload(d, &outline, centre, half.max_element()),
            region: RegionStats {
                grid,
                area_km2: outline.area_km2,
                neighbours: outline.neighbours,
            },
            ground,
        })
    }

    // Every edit immediately replaces the old job. Its outstanding GPU
    // commands own their buffers and cannot publish into the new scene.
    fn update(
        &mut self,
        d: &Device,
        encoder: &mut CommandEncoder,
        preview: &super::Preview,
        now: Instant,
        size: [u32; 2],
        land: Option<(&Arc<Region>, Option<Eye>)>,
    ) -> Result<bool, String> {
        let region = land.map(|(region, _)| region);
        let (view, key) = if let Some((region, eye)) = land {
            let view = TerrainView::biome(preview.view, eye, size, region);
            (view, view.biome_key(region))
        } else {
            (preview.terrain, preview.terrain_key())
        };
        if self.scene.as_ref().is_none_or(|s| s.key != key) {
            // Zooming out can cross an extent boundary. Show the new
            // field now, but finish the submitted batch on its own buffers.
            if self.scene.as_ref().is_some_and(|s| s.key.same_source(&key)) {
                if let Some(Scene {
                    surface: Surface::Mesh(cache),
                    ..
                }) = self.scene.take()
                {
                    self.retained = Some(cache);
                }
                self.job = self.job.take().filter(Job::started);
                if let Some(job) = &mut self.job {
                    job.previous_extent = true;
                    job.promote();
                }
            } else {
                self.retained = None;
                self.job = None;
            }
            self.planned = None;
            self.drawn = None;
            let scene = if let Some(mut scene) = self.scene.take().filter(|s| {
                s.key.seed == key.seed
                    && s.key.warp == key.warp
                    && s.key.extent == key.extent
                    && s.key.region.is_some() == key.region.is_some()
            }) {
                // The world graph, visible tiles and outline index are
                // independent of both recipes, including their borders.
                scene.ground = key.ground()?;
                scene.surface = self.sample(d, encoder, &scene.ground, scene.region.grid)?;
                scene.key = key;
                scene
            } else {
                self.build(d, encoder, view, key)?
            };
            let grid = scene.region.grid;
            preview.feedback.lock().unwrap().terrain =
                region.is_none().then(|| super::TerrainFeedback {
                    key: scene.key.clone(),
                    progress: (0, grid.width * grid.depth),
                    detail: None,
                    pivot_height: None,
                    hover: None,
                    result: None,
                });
            self.scene = Some(scene);
            self.job.get_or_insert_with(|| Job::new(now, None));
            return Ok(true);
        }

        let scene = self.scene.as_mut().unwrap();
        let mut dirty = self.planned != Some((view, size));
        if let Some(result) = self.job.as_ref().and_then(Job::result) {
            let job = self.job.take().unwrap();
            if job.previous_extent {
                // Never interpret the old extent's reports as the new
                // export. Keep compatible sibling groups for its cache.
                if let Ok(reports) = result {
                    let cache = self
                        .retained
                        .get_or_insert_with(|| Box::new(cache::Cache::new([0.; 2], job.level())));
                    job.publish(cache, reports);
                }
                self.job = Some(Job::new(now, None));
            } else if let Some(request) = job.request {
                let Surface::Mesh(cache) = &mut scene.surface else {
                    unreachable!()
                };
                match result {
                    Ok(reports) => job.publish(cache, reports),
                    _ => {
                        cache.fail(request);
                    }
                }
            } else {
                let stats = result.map(|reports| {
                    let (mesh, range) = cache::summary(&reports);
                    if mesh.status == 2 {
                        let mut cache = cache::Cache::new(range, scene.region.grid.first.level);
                        job.publish(&mut cache, reports);
                        if let Some(old) = self.retained.take() {
                            cache.inherit(*old);
                        }
                        scene.surface = Surface::Mesh(Box::new(cache));
                        self.drawn = None;
                    }
                    TerrainStats {
                        mesh,
                        region: scene.region,
                    }
                });
                if let Some(f) = &mut preview.feedback.lock().unwrap().terrain {
                    f.result = Some(stats);
                }
            }
            dirty = true;
        }
        self.planned = Some((view, size));
        if dirty && let Surface::Mesh(cache) = &mut scene.surface {
            let running = self.job.as_ref().is_some_and(Job::started);
            if cache.select(view, size, scene.region.grid) {
                self.drawn = None;
            }
            let next = cache.plan.next;
            if !running {
                self.job = next.map(|r| Job::new(now, Some(r)));
            } else if next.is_some_and(|r| !r.speculative) {
                // Even an off-screen batch is now ahead of visible work.
                self.job.as_mut().unwrap().promote();
            }
        }
        let ready = self
            .job
            .as_mut()
            .is_some_and(|job| job.ready(now, view.provisional));
        if let Surface::Mesh(cache) = &mut scene.surface {
            if ready
                && let Some(job) = &self.job
                && !job.started()
                && let Some(request) = job.request
                && !cache.make_room(request)
            {
                self.job = None;
                cache.plan.next = None;
                dirty = true;
            }
            if dirty && let Some(f) = &mut preview.feedback.lock().unwrap().terrain {
                let active = self.job.as_ref().and_then(|j| j.request);
                f.detail = Some(std::sync::Arc::new(cache.detail(active)));
            }
        }
        let classified = if view.show_tags
            && let Surface::Mesh(cache) = &mut scene.surface
        {
            cache.classify(&self.generator, encoder)?
        } else {
            false
        };
        if classified {
            self.drawn = None;
        }
        let Some(job) = self.job.as_mut().filter(|_| ready) else {
            return Ok(classified);
        };
        let recorded = match job.step(
            d,
            encoder,
            &self.worker,
            &self.generator,
            &self.boundary,
            scene,
        ) {
            Ok(recorded) => recorded,
            Err(error) => {
                if job.previous_extent {
                    self.job = Some(Job::new(now, None));
                    return Ok(classified);
                }
                let Some(request) = job.request else {
                    return Err(error);
                };
                let Surface::Mesh(cache) = &mut scene.surface else {
                    unreachable!()
                };
                cache.fail(request);
                self.job = None;
                self.planned = None;
                return Ok(classified);
            }
        };
        if job.request.is_none()
            && !job.previous_extent
            && let Some(f) = &mut preview.feedback.lock().unwrap().terrain
        {
            f.progress.0 = job.completed();
        }
        Ok(recorded || classified)
    }

    pub fn active(&self) -> bool {
        self.job.is_some()
    }

    pub fn scene(&self) -> Option<&Scene> {
        self.scene.as_ref()
    }

    pub fn biome_thumbnail(
        &self,
        d: &Device,
        encoder: &mut CommandEncoder,
        region: &Arc<Region>,
    ) -> Result<Scene, String> {
        let view = TerrainView::biome(View::default(), None, [1; 2], region);
        self.build(d, encoder, view, view.biome_key(region))
    }

    // A stationary camera must still advance the worker. A completed
    // offscreen batch need not redraw the assets or rebuild their atlases.
    // Without a perspective camera, the tiles are for parallel rays.
    pub fn prepare_biome(
        &mut self,
        d: &Device,
        q: &Queue,
        preview: &super::Preview,
        (region, eye): (&Arc<Region>, Option<Eye>),
        size: [u32; 2],
        target: TextureId,
    ) -> Result<bool, String> {
        let mut encoder = d.create_command_encoder(&Default::default());
        let land = Some((region, eye));
        if self.update(d, &mut encoder, preview, Instant::now(), size, land)? {
            q.submit([encoder.finish()]);
        }
        let stamp = (TerrainView::biome(preview.view, eye, size, region), target);
        let changed = self.drawn != Some(stamp);
        self.drawn = Some(stamp);
        Ok(changed)
    }

    pub fn draw(
        &mut self,
        d: &Device,
        q: &Queue,
        target: &Target,
        image: &GpuImage,
        preview: &super::Preview,
    ) -> Result<(), String> {
        let view = preview.terrain;
        let stamp = (view, image.texture.id());
        if self.job.is_none()
            && !preview.needs_terrain_hover()
            && self.planned == Some((view, target.size))
            && self.drawn == Some(stamp)
            && self
                .scene
                .as_ref()
                .is_some_and(|s| s.key == preview.terrain_key())
        {
            return Ok(());
        }
        let mut encoder = d.create_command_encoder(&Default::default());
        // Resolve a click against the image the user saw, before a
        // completed refinement can replace any of its triangles.
        let picked = self.pick(d, &mut encoder, preview, target.size);
        let recorded = self.update(d, &mut encoder, preview, Instant::now(), target.size, None)?;
        let redraw = self.drawn != Some(stamp);
        if redraw {
            self.track_pivot(d, &mut encoder, preview)?;
            self.render(
                d,
                &mut encoder,
                self.scene.as_ref().unwrap(),
                Frame {
                    target,
                    output: &image.texture_view,
                    view,
                    shadow: &self.shadow,
                    rebuild: self.drawn.is_none(),
                },
            );
            self.drawn = Some(stamp);
        }
        let inspected = self.inspect(d, &mut encoder, preview, target.size, redraw);
        if !redraw && !recorded && !picked && !inspected {
            return Ok(());
        }
        q.submit([encoder.finish()]);
        Ok(())
    }

    // A thumbnail shows this recipe on its own at a fixed scale. It must
    // never replace the editor's resident chunks, shadows or diagnostics.
    pub fn thumbnail(
        &self,
        d: &Device,
        encoder: &mut CommandEncoder,
        target: &Target,
        output: &TextureView,
        spec: &Specimen,
    ) -> Result<(), String> {
        let view = TerrainView {
            extent: 3,
            provisional: true,
            borders: false,
            sea_level: false,
            ..TerrainView::default()
        };
        let scene = self.build(d, encoder, view, view.key(spec, None))?;
        self.render(
            d,
            encoder,
            &scene,
            Frame {
                target,
                output,
                view,
                shadow: &self.thumbnail_shadow,
                rebuild: true,
            },
        );
        Ok(())
    }

    // Draws the scale figure where the view places it, if it is on.
    fn draw_figure(
        &self,
        d: &Device,
        pass: &mut RenderPass<'_>,
        scene: &Scene,
        view: TerrainView,
        size: [u32; 2],
    ) {
        if !view.figure || view.figure_at.is_none() {
            return;
        }
        let params = camera_rows(
            scene,
            view,
            size.map(|x| x as f32),
            view.pan,
            scene.height_range(),
            false,
            [0.; 3],
            [0.; 3],
        );
        let uniform = d.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Terrain figure camera"),
            contents: bytemuck::cast_slice(&params),
            usage: BufferUsages::UNIFORM,
        });
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: Some("Terrain figure"),
            layout: &self.figure.get_bind_group_layout(0),
            entries: &[BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        pass.set_pipeline(&self.figure);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..6, 0..1);
    }

    // All passes pull the same vertices, including the provisional
    // height field and joins between differently refined tiles.
    fn draw_tiles(
        &self,
        d: &Device,
        pass: &mut RenderPass<'_>,
        scene: &Scene,
        view: TerrainView,
        size: [u32; 2],
        mode: Pass<'_>,
    ) {
        let [w, h] = size.map(|x| x as f32);
        let cast = matches!(mode, Pass::Shadow);
        let pan = match mode {
            Pass::Pick(at) | Pass::Inspect(at) => view.pan - at,
            _ => view.pan,
        };
        let range = scene.height_range();
        scene.tiles(cast, matches!(mode, Pass::Water), |tile| {
            let Tile {
                key,
                buffers,
                indirect,
                join,
                ..
            } = tile;
            let pipelines = match (join, &scene.surface) {
                (Some(_), _) => &self.join,
                (_, Surface::Mesh(_)) => &self.mesh,
                (_, Surface::Field { .. }) => &self.field,
            };
            let tags = match (&scene.surface, &mode) {
                (Surface::Mesh(cache), Pass::Viewport(_) | Pass::Inspect(_))
                    if indirect.is_some() && view.show_tags =>
                {
                    cache.tiles[&key].tags.as_ref()
                }
                _ => None,
            };
            let pipeline = match mode {
                Pass::Viewport(_) if tags.is_some() => &self.tagged,
                Pass::Shadow => &pipelines.shadow,
                Pass::Viewport(_) => &pipelines.shaded,
                Pass::Water if indirect.is_some() => &self.water,
                Pass::Water => &self.field_water,
                Pass::Pick(_) => &pipelines.pick,
                Pass::Inspect(_) if join.is_some() => &self.inspect_join,
                Pass::Inspect(_) => &self.inspect_face,
            };
            pass.set_pipeline(pipeline);
            let origin = key.min_corner();
            let params = camera_rows(
                scene,
                view,
                [w, h],
                pan,
                range,
                matches!(mode, Pass::Pick(_) | Pass::Inspect(_)),
                [origin.x as f32, origin.y as f32, key.size() as f32],
                join.unwrap_or_default(),
            );
            let uniform = d.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Terrain camera"),
                contents: bytemuck::cast_slice(&params),
                usage: BufferUsages::UNIFORM,
            });
            let mut entries = vec![BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }];
            entries.extend(buffers.iter().map(|&(binding, b)| BindGroupEntry {
                binding,
                resource: b.as_entire_binding(),
            }));
            if let (Pass::Water, Surface::Mesh(cache)) = (&mode, &scene.surface) {
                entries.push(BindGroupEntry {
                    binding: 13,
                    resource: cache.tiles[&key].edge.as_entire_binding(),
                });
            }
            if let Some(tags) = tags {
                entries.push(BindGroupEntry {
                    binding: 15,
                    resource: tags.faces().as_entire_binding(),
                });
                entries.push(BindGroupEntry {
                    binding: 16,
                    resource: tags.measures().as_entire_binding(),
                });
            }
            if let Pass::Viewport(shadow) = mode {
                entries.extend([
                    BindGroupEntry {
                        binding: 4,
                        resource: BindingResource::TextureView(shadow),
                    },
                    BindGroupEntry {
                        binding: 5,
                        resource: BindingResource::Sampler(&self.sampler),
                    },
                    BindGroupEntry {
                        binding: 7,
                        resource: scene.outlines.as_entire_binding(),
                    },
                ]);
            }
            let group = d.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(0),
                entries: &entries,
            });
            pass.set_bind_group(0, &group, &[]);
            tile.draw(pass);
            if matches!(mode, Pass::Water) && !view.is_map() {
                // Instance zero is the top. Close just the two camera-facing
                // sides of the extent, using the same side order as joins.
                let size = if indirect.is_some() {
                    Vec2::splat(key.size() as f32)
                } else {
                    scene.half * 2.
                };
                let lo = origin.as_vec2();
                let hi = lo + size;
                let min = scene.centre - scene.half;
                let max = scene.centre + scene.half;
                let (x, z) = view.yaw.sin_cos();
                for (side, visible, length) in [
                    (1, z < 0. && lo.y == min.y, size.x),
                    (2, x > 0. && hi.x == max.x, size.y),
                    (3, z > 0. && hi.y == max.y, size.x),
                    (4, x < 0. && lo.x == min.x, size.y),
                ] {
                    if visible {
                        let steps = length as u32 / key.step() as u32;
                        pass.draw(0..6 * steps, side..side + 1);
                    }
                }
            }
        });
    }

    fn render(&self, d: &Device, encoder: &mut CommandEncoder, scene: &Scene, frame: Frame<'_>) {
        let Frame {
            target,
            output,
            view,
            shadow,
            rebuild,
        } = frame;
        if rebuild {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Terrain shadows"),
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: shadow,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            self.draw_tiles(d, &mut pass, scene, view, target.size, Pass::Shadow);
        }
        // Haze surrounds the land in the Beautiful view, and grey in the others.
        let [r, g, b] = match view.mode {
            TerrainMode::Beautiful => [0.52, 0.64, 0.79],
            _ => [0.115; 3],
        };
        let behind = LoadOp::Clear(Color { r, g, b, a: 1. });
        let exposure = &target.exposure;
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("GPU terrain viewport"),
            color_attachments: &exposure.targets([behind, LoadOp::Clear(Color::BLACK)]),
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &exposure.depth,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(0.),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        self.draw_tiles(
            d,
            &mut pass,
            scene,
            view,
            target.size,
            Pass::Viewport(shadow),
        );
        // Drawn before the water, so the sea covers a figure below its level.
        self.draw_figure(d, &mut pass, scene, view, target.size);
        if view.sea_level {
            self.draw_tiles(d, &mut pass, scene, view, target.size, Pass::Water);
        }
        drop(pass);

        // Turn the light into a picture.
        let mode = view.mode.develops_as();
        let from_clip = selection::from_clip(view, target.size, scene);
        let camera = CameraUniform::parallel(target.size, mode, from_clip);
        let camera = d.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Terrain camera"),
            contents: bytemuck::bytes_of(&camera),
            usage: BufferUsages::UNIFORM,
        });
        let camera = BufferBinding {
            buffer: &camera,
            offset: 0,
            size: BufferSize::new(camera.size()),
        };
        self.developer
            .record(d, encoder, camera, mode, exposure, output);
    }
}

struct Frame<'a> {
    target: &'a Target,
    output: &'a TextureView,
    view: TerrainView,
    shadow: &'a TextureView,
    rebuild: bool,
}

/// The same committed triangles, transition strips and provisional field
/// feed both viewers. Only their cameras and materials differ.
pub(super) struct Tile<'a> {
    pub key: ChunkKey,
    pub buffers: [(u32, &'a Buffer); 2],
    pub indirect: Option<&'a Buffer>,
    pub join: Option<[f32; 3]>,
    field_vertices: u32,
}

impl Tile<'_> {
    pub fn draw(&self, pass: &mut RenderPass<'_>) {
        // Pull by corner to obtain barycentrics without polygon line
        // mode. Both draw layouts have a zero first instance.
        if let Some(info) = self.indirect {
            pass.draw_indirect(info, 0);
        } else if self.join.is_some() {
            pass.draw(0..selection::JOIN_FACES * 3, 0..1);
        } else {
            pass.draw(0..self.field_vertices, 0..1);
        }
    }
}

/// Returns the Terrain camera uniform's rows, in the order of `Camera` in
/// `shaders/terrain.wesl`. `pan` is the screen offset to draw with,
/// `picking` is true for one-pixel pick and inspect passes, `tile` is the
/// tile's west and north corner and its size in metres, and `join` is
/// the side, start and scale of a join strip (zeros for other tiles).
#[allow(clippy::too_many_arguments)]
fn camera_rows(
    scene: &Scene,
    view: TerrainView,
    [w, h]: [f32; 2],
    pan: Vec2,
    range: [f32; 2],
    picking: bool,
    [west, north, tile_size]: [f32; 3],
    [side, start, scale]: [f32; 3],
) -> [[f32; 4]; 10] {
    [
        [west, north, tile_size, f32::from(view.mode as u8)],
        [
            view.yaw,
            view.pitch,
            view.zoom,
            f32::from(view.edges || view.detail),
        ],
        [w, h, scene.half.max_element(), f32::from(view.borders)],
        [pan.x * 2., -pan.y * 2., scene.centre.x, scene.centre.y],
        [
            scene.half.x,
            scene.half.y,
            view.span() as f32 * 0.5,
            f32::from(picking),
        ],
        [
            range[0],
            range[1],
            scene.region.grid.first.size() as f32,
            f32::from(view.metre_grid),
        ],
        [side, start, scale, f32::from(view.sea_level)],
        view.pivot.unwrap_or_default().to_array(),
        [
            f32::from(view.show_tags),
            view.tag_filter as f32,
            view.tag_scope as f32,
            f32::from(view.tag_opacity) / 100.,
        ],
        view.figure_at.unwrap_or_default().extend(1.).to_array(),
    ]
}

impl Scene {
    /// Returns the lowest and highest ground in metres that the camera
    /// frames, or zeros while only the provisional field is drawn.
    fn height_range(&self) -> [f32; 2] {
        match &self.surface {
            Surface::Mesh(cache) => cache.range,
            _ => [0., 0.],
        }
    }

    pub fn tiles(&self, cast: bool, water: bool, mut draw: impl FnMut(Tile<'_>)) {
        let grid = self.region.grid;
        let mut emit = |key, buffers, indirect, join| {
            draw(Tile {
                key,
                buffers,
                indirect,
                join,
                field_vertices: 6 * 64 * 64 * grid.width * grid.depth,
            })
        };
        match &self.surface {
            Surface::Mesh(cache) => {
                let draw = &cache.plan.draw;
                // A tile's seabed can be offscreen while the water above
                // it is visible. Include the other leaves of the same cut.
                let extra = (cast || water)
                    .then_some(&draw.casters)
                    .into_iter()
                    .flatten();
                for &key in draw.tiles.iter().chain(extra) {
                    if water && !cache.below_sea_level(key) {
                        continue;
                    }
                    let chunk = &cache.tiles[&key].chunk;
                    emit(
                        key,
                        [(1, chunk.vertices()), (2, chunk.indices())],
                        Some(chunk.info()),
                        None,
                    );
                }
                // Vertical joins have zero area when projected onto sea level.
                if water {
                    return;
                }
                let extra = cast.then_some(&draw.caster_joins).into_iter().flatten();
                for join in draw.joins.iter().chain(extra) {
                    let delta =
                        (join.fine.min_corner() - join.coarse.min_corner()) / join.coarse.step();
                    let start = if join.side % 2 == 0 { delta.x } else { delta.y };
                    let scale = join.fine.step() / join.coarse.step();
                    emit(
                        join.fine,
                        [
                            (13, &cache.tiles[&join.fine].edge),
                            (14, &cache.tiles[&join.coarse].edge),
                        ],
                        None,
                        Some([join.side as f32, start as f32, scale as f32]),
                    );
                }
            }
            Surface::Field { field, range } => {
                emit(grid.first, [(10, field.heights()), (12, range)], None, None);
            }
        }
    }
}
