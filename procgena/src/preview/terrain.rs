//! A GPU terrain study on Studio's render device. Only changes to the
//! graph, presets or extent rebuild the resident chunks.
mod cache;
mod export;
mod outlines;
mod pivot;
mod refinement;
mod selection;
pub(super) use pivot::{PivotHeight, PivotPick};
pub use selection::Label;
pub(crate) use selection::TRIANGLE_CAP;
#[cfg(test)]
mod tests;
use super::render::{DEPTH, FORMAT, Target};
use crate::presets;
use bevy::render::{render_resource::TextureId, texture::GpuImage};
use glam::{DVec2, Vec2, Vec4};
use procgena_gpu::Specimen;
use procgena_terrain::{Boundary, ChunkKey, RegionGraph};
use procgena_terrain_gpu::{Chunk, Field, Generator, Grid, Info, Neighbourhood, Source};
use refinement::Job;
use std::time::Instant;
use wgpu::{util::DeviceExt, *};

#[derive(Clone, Copy, PartialEq)]
pub struct TerrainView {
    pub provisional: bool,
    pub swap: bool,
    pub extent: u8,
    pub mode: usize,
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
}

// Use the shared settings themselves. A single key can represent many
// unsaved edits, and project presets can shadow built-in keys.
#[derive(Clone, PartialEq)]
pub(super) struct TerrainKey {
    preset: Specimen,
    neighbours: Specimen,
    seed: u32,
    extent: u8,
}

impl Default for TerrainView {
    fn default() -> Self {
        Self {
            provisional: false,
            swap: false,
            extent: Self::REGION,
            mode: 0,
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
            preset: centre.clone(),
            neighbours: outside.clone(),
            seed: active.seed(),
            extent: self.extent,
        }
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

    fn grid(self, ring: &Neighbourhood) -> Grid {
        let radius = if self.extent >= 4 { 2 } else { 1 };
        let level = self.extent - u8::from(radius == 2);
        let mut lo = glam::I64Vec2::splat(-radius);
        let mut hi = glam::I64Vec2::splat(radius);
        if self.extent >= Self::REGION {
            // A warped cell can cross the nominal square even with the
            // default spacing. Add only the rows or columns it needs.
            let count = if self.extent == Self::REGION {
                1
            } else {
                ring.regions().len()
            };
            let tile = ChunkKey::new(0, 0, level).size();
            let margin = DVec2::splat(0.0625 * tile);
            for region in &ring.regions()[..count] {
                for &p in region.edges.iter().flat_map(|e| &e.polyline) {
                    lo = lo.min(((p - margin) / tile).floor().as_i64vec2());
                    hi = hi.max(((p + margin) / tile).ceil().as_i64vec2());
                }
            }
        }
        Grid {
            first: ChunkKey::new(lo.x, lo.y, level),
            width: (hi.x - lo.x) as u32,
            depth: (hi.y - lo.y) as u32,
        }
    }
}

impl TerrainKey {
    fn same_source(&self, other: &Self) -> bool {
        self.seed == other.seed
            && self.preset == other.preset
            && self.neighbours == other.neighbours
    }

    fn neighbourhood(&self) -> Result<Neighbourhood, String> {
        let graph = RegionGraph::new(Default::default(), self.seed).map_err(|e| e.to_string())?;
        Ok(Neighbourhood::new(
            &graph,
            graph.region_at(DVec2::ZERO),
            presets::terrain(&self.neighbours)?,
        ))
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
    Pick(Vec2),
}

pub(super) struct Stage {
    generator: Generator,
    worker: refinement::Worker,
    // Completed tiles waiting for the new extent's base coverage.
    retained: Option<Box<cache::Cache>>,
    mesh: Pipelines,
    field: Pipelines,
    measure_field: ComputePipeline,
    boundary: ComputePipeline,
    join: Pipelines,
    export: ComputePipeline,
    shadow: TextureView,
    thumbnail_shadow: TextureView,
    sampler: Sampler,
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
    pub edges: usize,
}

struct Scene {
    key: TerrainKey,
    neighbourhood: Neighbourhood,
    region: RegionStats,
    centre: Vec2,
    half: Vec2,
    surface: Surface,
    outlines: Buffer,
}

enum Surface {
    Mesh(Box<cache::Cache>),
    Field { field: Field, range: Buffer },
}

fn area_km2(points: &[DVec2]) -> f64 {
    let twice = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(a, b)| a.perp_dot(*b))
        .sum::<f64>();
    twice.abs() / 2_000_000.
}

impl Stage {
    pub fn new(d: &Device, q: &Queue) -> Result<Self, String> {
        let generator = Generator::new(d)?;
        let module = d.create_shader_module(include_wgsl!("terrain.wgsl"));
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
            })
            .create_view(&Default::default())
        };
        let sampler = d.create_sampler(&SamplerDescriptor {
            compare: Some(CompareFunction::LessEqual),
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            ..Default::default()
        });
        let pipeline = |entry, cast: bool, pick: bool| {
            let format = if pick { pivot::FORMAT } else { FORMAT };
            d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("Terrain"),
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: Some(entry),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: (!cast).then_some(FragmentState {
                    module: &module,
                    entry_point: Some(if pick { "pick_ground" } else { "shade" }),
                    targets: &[Some(format.into())],
                    compilation_options: Default::default(),
                }),
                primitive: PrimitiveState::default(),
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(CompareFunction::LessEqual),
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
                    count: if cast || pick { 1 } else { 4 },
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            })
        };
        let pipelines = |vertex, shadow| Pipelines {
            shaded: pipeline(vertex, false, false),
            shadow: pipeline(shadow, true, false),
            pick: pipeline(vertex, false, true),
        };
        Ok(Self {
            generator,
            worker: refinement::Worker::new(d, q)?,
            retained: None,
            mesh: pipelines("vertex", "shadow_vertex"),
            field: pipelines("field_vertex", "field_shadow"),
            measure_field: compute("measure_field"),
            shadow: shadow(2048),
            thumbnail_shadow: shadow(256),
            sampler,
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
        key: &TerrainKey,
        grid: Grid,
        region: &Neighbourhood,
    ) -> Result<Surface, String> {
        let source = Source::new(presets::terrain(&key.preset)?, key.seed);
        let field = self
            .generator
            .sample_region(encoder, grid, &source, region)?;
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
        let region = key.neighbourhood()?;
        let grid = view.grid(&region);
        let half =
            Vec2::new(grid.width as f32, grid.depth as f32) * (0.5 * grid.first.size() as f32);
        let centre = grid.first.min_corner().as_vec2() + half;
        let surface = self.sample(d, encoder, &key, grid, &region)?;
        let Boundary::Polygon(points) = &region.centre().boundary else {
            return Err("Expected a finite world region".into());
        };
        Ok(Scene {
            key,
            surface,
            centre,
            half,
            outlines: outlines::upload(d, &region, centre, half.max_element()),
            region: RegionStats {
                grid,
                area_km2: area_km2(points),
                neighbours: region.regions().len() - 1,
                edges: region
                    .centre()
                    .edges
                    .iter()
                    .filter_map(|edge| edge.neighbor)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len(),
            },
            neighbourhood: region,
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
    ) -> Result<bool, String> {
        let key = preview.terrain_key();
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
            let scene = if let Some(mut scene) = self
                .scene
                .take()
                .filter(|s| s.key.seed == key.seed && s.key.extent == key.extent)
            {
                // The world graph, visible tiles and outline index are
                // independent of both presets, including their borders.
                scene.neighbourhood.neighbours = presets::terrain(&key.neighbours)?;
                scene.surface =
                    self.sample(d, encoder, &key, scene.region.grid, &scene.neighbourhood)?;
                scene.key = key;
                scene
            } else {
                self.build(d, encoder, preview.terrain, key)?
            };
            let grid = scene.region.grid;
            preview.feedback.lock().unwrap().terrain = Some(super::TerrainFeedback {
                key: scene.key.clone(),
                progress: (0, grid.width * grid.depth),
                detail: None,
                pivot_height: None,
                result: None,
            });
            self.scene = Some(scene);
            self.job.get_or_insert_with(|| Job::new(now, None));
            return Ok(true);
        }

        let scene = self.scene.as_mut().unwrap();
        let view = preview.terrain;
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
                        cache.failed.extend(request.parents());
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
        let Some(job) = self.job.as_mut().filter(|_| ready) else {
            return Ok(false);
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
                    return Ok(false);
                }
                let Some(request) = job.request else {
                    return Err(error);
                };
                let Surface::Mesh(cache) = &mut scene.surface else {
                    unreachable!()
                };
                cache.failed.extend(request.parents());
                self.job = None;
                self.planned = None;
                return Ok(false);
            }
        };
        if job.request.is_none()
            && !job.previous_extent
            && let Some(f) = &mut preview.feedback.lock().unwrap().terrain
        {
            f.progress.0 = job.completed();
        }
        Ok(recorded)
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
        let recorded = self.update(d, &mut encoder, preview, Instant::now(), target.size)?;
        if self.drawn != Some(stamp) {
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
        } else if !recorded && !picked {
            return Ok(());
        }
        q.submit([encoder.finish()]);
        Ok(())
    }

    // A thumbnail shows this preset on its own at a fixed scale. It must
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

    // All three passes pull the same vertices, including the provisional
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
        let grid = scene.region.grid;
        let cast = matches!(mode, Pass::Shadow);
        let pan = match mode {
            Pass::Pick(at) => view.pan - at,
            _ => view.pan,
        };
        let range = match &scene.surface {
            Surface::Mesh(cache) => cache.range,
            _ => [0., 0.],
        };
        let mut draw_tile = |key: ChunkKey,
                             buffers: &[(u32, &Buffer)],
                             indirect: Option<&Buffer>,
                             join: Option<[f32; 3]>| {
            let pipelines = match (join, &scene.surface) {
                (Some(_), _) => &self.join,
                (_, Surface::Mesh(_)) => &self.mesh,
                (_, Surface::Field { .. }) => &self.field,
            };
            let pipeline = match mode {
                Pass::Shadow => &pipelines.shadow,
                Pass::Viewport(_) => &pipelines.shaded,
                Pass::Pick(_) => &pipelines.pick,
            };
            pass.set_pipeline(pipeline);
            let origin = key.min_corner();
            let [side, start, scale] = join.unwrap_or_default();
            let params = [
                [
                    origin.x as f32,
                    origin.y as f32,
                    key.size() as f32,
                    view.mode as f32,
                ],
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
                    f32::from(matches!(mode, Pass::Pick(_))),
                ],
                [
                    range[0],
                    range[1],
                    grid.first.size() as f32,
                    f32::from(view.metre_grid),
                ],
                [side, start, scale, f32::from(view.sea_level)],
                view.pivot.unwrap_or_default().to_array(),
            ];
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
            // Pull by corner to obtain barycentrics without polygon line
            // mode. Both draw layouts have a zero first instance.
            if let Some(info) = indirect {
                pass.draw_indirect(info, 0);
            } else if join.is_some() {
                pass.draw(0..selection::JOIN_FACES * 3, 0..1);
            } else {
                pass.draw(0..6 * 64 * 64 * grid.width * grid.depth, 0..1);
            }
        };
        match &scene.surface {
            Surface::Mesh(cache) => {
                let draw = &cache.plan.draw;
                let extra = cast.then_some(&draw.casters).into_iter().flatten();
                for &key in draw.tiles.iter().chain(extra) {
                    let chunk = &cache.tiles[&key].chunk;
                    draw_tile(
                        key,
                        &[(1, chunk.vertices()), (2, chunk.indices())],
                        Some(chunk.info()),
                        None,
                    );
                }
                let extra = cast.then_some(&draw.caster_joins).into_iter().flatten();
                for join in draw.joins.iter().chain(extra) {
                    let delta =
                        (join.fine.min_corner() - join.coarse.min_corner()) / join.coarse.step();
                    let start = if join.side % 2 == 0 { delta.x } else { delta.y };
                    let scale = join.fine.step() / join.coarse.step();
                    draw_tile(
                        join.fine,
                        &[
                            (13, &cache.tiles[&join.fine].edge),
                            (14, &cache.tiles[&join.coarse].edge),
                        ],
                        None,
                        Some([join.side as f32, start as f32, scale as f32]),
                    );
                }
            }
            Surface::Field { field, range } => {
                draw_tile(
                    grid.first,
                    &[(10, field.heights()), (12, range)],
                    None,
                    None,
                );
            }
        }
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
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("GPU terrain viewport"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &target.colour,
                depth_slice: None,
                resolve_target: Some(output),
                ops: Operations {
                    load: LoadOp::Clear(Color {
                        r: 0.039,
                        g: 0.059,
                        b: 0.070,
                        a: 1.,
                    }),
                    store: StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &target.depth,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(1.),
                    store: StoreOp::Discard,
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
    }
}

struct Frame<'a> {
    target: &'a Target,
    output: &'a TextureView,
    view: TerrainView,
    shadow: &'a TextureView,
    rebuild: bool,
}
