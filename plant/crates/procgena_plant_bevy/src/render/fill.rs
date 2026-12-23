//! Sorts copies that are in GPU buffers into their fields' chunks in the scene
//! buffer, once after each upload of the tables, and reads back the ground
//! under them for the main world. The passes are in `shaders/fill.wesl`.

use std::sync::Arc;

use bevy::ecs::prelude::*;
use bevy::log::warn;
use bevy::math::{IVec2, UVec2, Vec2, Vec3, Vec4};
use bevy::render::render_resource::binding_types::{
    storage_buffer_read_only_sized, storage_buffer_sized, uniform_buffer,
};
use bevy::render::render_resource::{
    BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, Buffer,
    BufferDescriptor, BufferInitDescriptor, BufferUsages, CachedComputePipelineId,
    ComputePassDescriptor, ComputePipelineDescriptor, MapMode, PipelineCache, ShaderStages,
    ShaderType, UniformBuffer,
};
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue};
use procgena_plant::Compute;

use super::resources::{PlantShaders, PlantShared};
use crate::covers::{CHUNK_SIZE, Fill, PlacedFill};

/// Copies in one workgroup.
const WORKGROUP: u32 = 64;

/// Mirrors `Fill` in `fill.wesl`.
#[derive(Debug, Clone, Copy, ShaderType)]
struct FillUniform {
    origin: Vec3,
    largest: f32,
    axis: Vec2,
    scale: Vec2,
    specimen: Vec4,
    first_chunk: IVec2,
    grid: UVec2,
    chunk_size: f32,
    turned: f32,
    headers: u32,
    copies: u32,
    start: u32,
    count: u32,
    seed: u32,
}

/// Mirrors `Bin` in `fill.wesl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Bin {
    count: u32,
    low: i32,
    high: i32,
    margin: i32,
    next: u32,
}

impl Bin {
    /// A chunk before any copy is counted.
    const EMPTY: Self = Self {
        count: 0,
        low: i32::MAX,
        high: i32::MIN,
        margin: 0,
        next: 0,
    };

    /// The lowest and highest ground, unless there are no copies.
    fn ground(&self) -> Option<[f32; 2]> {
        // The inverse of `ordered` in the shader.
        let height = |bits: i32| f32::from_bits((bits ^ ((bits >> 31) & i32::MAX)) as u32);
        (self.count > 0).then(|| [height(self.low), height(self.high)])
    }
}

/// The pipelines, in the order they run, and the layout they share.
#[derive(Resource, Debug)]
pub(crate) struct FillPipelines {
    layout: BindGroupLayoutDescriptor,
    count: CachedComputePipelineId,
    arrange: CachedComputePipelineId,
    scatter: CachedComputePipelineId,
}

pub(crate) fn init_fill_pipelines(
    mut commands: Commands,
    pipeline_cache: Res<PipelineCache>,
    shaders: Res<PlantShaders>,
) {
    // Binding numbers match `fill.wesl`.
    let layout = BindGroupLayoutDescriptor::new(
        "plant_fill",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                uniform_buffer::<FillUniform>(false),
                storage_buffer_read_only_sized(false, None),
                storage_buffer_sized(false, None),
                storage_buffer_sized(false, None),
            ),
        ),
    );
    let queue = |entry: &'static str| {
        pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some(format!("plant_fill_{entry}").into()),
            layout: vec![layout.clone()],
            shader: shaders.fill.clone(),
            entry_point: Some(entry.into()),
            ..Default::default()
        })
    };
    commands.insert_resource(FillPipelines {
        count: queue("count"),
        arrange: queue("arrange"),
        scatter: queue("scatter"),
        layout,
    });
}

/// One field's copies, ready to sort.
struct Work {
    fill: Arc<Fill>,
    bins: Buffer,
    /// Each dispatch's settings, and how many copies it sorts. Never empty.
    parts: Vec<(UniformBuffer<FillUniform>, u32)>,
    bind_groups: Vec<BindGroup>,
    /// Where the ground is copied to, while the main world lacks it.
    readback: Option<Buffer>,
}

/// The work that the last upload of the tables left.
#[derive(Default)]
pub(crate) struct Filling {
    /// To do once the pipelines are ready.
    waiting: Vec<Work>,
    /// Ground that was copied last frame and can be mapped now.
    copied: Vec<(Arc<Fill>, Buffer)>,
}

impl Filling {
    /// Replaces the work with that for `fills`. `headers` and `copies` are the
    /// words of the scene buffer that the fills' own offsets count from.
    /// Skips fills unless their buffers belong to the current GPU context
    /// (`compute`).
    pub(super) fn set(
        &mut self,
        fills: &[PlacedFill],
        (headers, copies): (u32, u32),
        compute: Option<&Compute>,
        device: &RenderDevice,
        queue: &RenderQueue,
    ) {
        self.waiting.clear();
        let most = device.limits().max_storage_buffer_binding_size;
        for placed in fills {
            // Binding either of these is an error that stops the renderer.
            let source = &placed.fill.copies().source;
            if !compute.is_some_and(|compute| compute.is_same(&source.compute)) {
                warn!(
                    "procgena_plant: the placed copies of a PlantCover weren't placed with the \
                     renderer's RenderCompute, so they aren't drawn"
                );
                continue;
            }
            if source.buffer.size() > most {
                warn!(
                    "procgena_plant: the placed copies of a PlantCover are in a buffer of {} \
                     bytes, and a storage binding on this GPU holds {most}, so they aren't drawn",
                    source.buffer.size()
                );
                continue;
            }
            let offsets = (headers + placed.headers, copies + placed.copies);
            self.waiting
                .push(Work::new(placed.fill.clone(), offsets, device, queue));
        }
    }

    /// Hands the ground that was copied last frame to the main world, once it
    /// has reached the CPU.
    pub(super) fn read_ground(&mut self) {
        for (fill, buffer) in self.copied.drain(..) {
            let mapped = buffer.clone();
            buffer.slice(..).map_async(MapMode::Read, move |result| {
                if result.is_err() {
                    return;
                }
                if let Ok(bytes) = mapped.slice(..).get_mapped_range() {
                    let bins: &[Bin] = bytemuck::cast_slice(&bytes);
                    // Set already if the same copies were sorted twice.
                    let _ = fill.ground.set(bins.iter().map(Bin::ground).collect());
                }
                mapped.unmap();
            });
        }
    }
}

impl Work {
    /// `headers` and `copies` are where the chunks' headers and the copies
    /// start in the scene buffer, in words.
    fn new(
        fill: Arc<Fill>,
        (headers, copies): (u32, u32),
        device: &RenderDevice,
        queue: &RenderQueue,
    ) -> Self {
        // One part per group, or more where a dispatch can't hold it.
        let most = device
            .limits()
            .max_compute_workgroups_per_dimension
            .saturating_mul(WORKGROUP);
        let (clumps, frame, (first_chunk, grid)) = (&fill.clumps, fill.frame, fill.grid);
        let source = fill.copies();
        let mut parts = Vec::new();
        for group in source.groups.iter() {
            for start in group.copies.clone().step_by(most as usize) {
                let count = (group.copies.end - start).min(most);
                let mut uniform = UniformBuffer::from(FillUniform {
                    origin: frame.origin,
                    largest: source.largest,
                    axis: frame.axis,
                    scale: frame.scale,
                    specimen: Vec4::new(
                        clumps.crowns as f32,
                        clumps.radius,
                        clumps.tufts,
                        clumps.tuft_size,
                    ),
                    first_chunk,
                    grid,
                    chunk_size: CHUNK_SIZE,
                    turned: frame.axis.to_angle() / std::f32::consts::TAU,
                    headers,
                    copies,
                    start,
                    count,
                    seed: group.seed,
                });
                uniform.set_label(Some("plant_fill"));
                uniform.write_buffer(device, queue);
                parts.push((uniform, count));
            }
        }

        // The count of copies given room, then every chunk.
        let bins = vec![Bin::EMPTY; fill.chunks() as usize];
        let mut contents = 0u32.to_le_bytes().to_vec();
        contents.extend_from_slice(bytemuck::cast_slice(&bins));
        let bins = device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("plant_fill_bins"),
            contents: &contents,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC,
        });
        let readback = fill.ground.get().is_none().then(|| {
            device.create_buffer(&BufferDescriptor {
                label: Some("plant_fill_ground"),
                size: contents.len() as u64 - 4,
                usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        Self {
            fill,
            bins,
            parts,
            bind_groups: Vec::new(),
            readback,
        }
    }
}

/// Makes the bind groups of work that is still to do.
pub(crate) fn prepare_fills(
    mut shared: ResMut<PlantShared>,
    pipelines: Res<FillPipelines>,
    pipeline_cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
) {
    let PlantShared { scene, filling, .. } = &mut *shared;
    let layout = pipeline_cache.get_bind_group_layout(&pipelines.layout);
    for work in &mut filling.waiting {
        if !work.bind_groups.is_empty() {
            continue;
        }
        let uniforms = work.parts.iter().filter_map(|(part, _)| part.binding());
        work.bind_groups = uniforms
            .map(|uniform| {
                device.create_bind_group(
                    "plant_fill",
                    &layout,
                    &BindGroupEntries::sequential((
                        uniform,
                        work.fill.copies().source.buffer.as_entire_binding(),
                        work.bins.as_entire_binding(),
                        scene.as_entire_binding(),
                    )),
                )
            })
            .collect();
    }
}

/// Sorts the copies that are waiting, unless the pipelines are still being
/// built. Until then their chunks count as empty.
pub(crate) fn run_fills(
    mut ctx: RenderContext,
    mut shared: ResMut<PlantShared>,
    pipelines: Res<FillPipelines>,
    pipeline_cache: Res<PipelineCache>,
) {
    let filling = &mut shared.bypass_change_detection().filling;
    if filling.waiting.is_empty() {
        return;
    }
    let get = |id| pipeline_cache.get_compute_pipeline(id);
    let (Some(count), Some(arrange), Some(scatter)) = (
        get(pipelines.count),
        get(pipelines.arrange),
        get(pipelines.scatter),
    ) else {
        return;
    };

    let encoder = ctx.command_encoder();
    let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
        label: Some("plant_fill"),
        ..Default::default()
    });
    for work in &filling.waiting {
        // Each copy is counted before any chunk gets its room, and each chunk
        // has its room before any copy is written.
        for (pipeline, per_copy) in [(count, true), (arrange, false), (scatter, true)] {
            pass.set_pipeline(pipeline);
            let parts = if per_copy { work.parts.len() } else { 1 };
            for ((_, copies), bind_group) in work.parts.iter().zip(&work.bind_groups).take(parts) {
                let items = if per_copy {
                    *copies
                } else {
                    work.fill.chunks()
                };
                pass.set_bind_group(0, bind_group, &[]);
                pass.dispatch_workgroups(items.div_ceil(WORKGROUP), 1, 1);
            }
        }
    }
    drop(pass);
    for work in filling.waiting.drain(..) {
        if let Some(readback) = work.readback {
            encoder.copy_buffer_to_buffer(&work.bins, 4, &readback, 0, readback.size());
            filling.copied.push((work.fill, readback));
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::MinimalPlugins;
    use bevy::app::App;
    use bevy::asset::{AssetApp, AssetPlugin};
    use bevy::camera::visibility::InheritedVisibility;
    use bevy::image::Image;
    use bevy::mesh::Mesh;
    use bevy::render::renderer::initialize_renderer;
    use bevy::render::settings::{Backends, RenderResources, WgpuSettings};
    use bevy::tasks::block_on;
    use bevy::transform::components::GlobalTransform;
    use procgena_core_bevy::instanced::PlacedBuffer;

    use super::*;
    use crate::covers::FieldTables;
    use crate::{ClumpCopies, ClumpGroup, PlacedClumpBuffer, PlacedClumps, PlantCover};

    /// Creates a fresh GPU device and queue for each simulated renderer.
    fn open_renderer() -> (RenderDevice, RenderQueue) {
        let RenderResources(device, queue, ..) = block_on(initialize_renderer(
            Backends::all(),
            None,
            &WgpuSettings::default(),
        ));
        (device, queue)
    }

    #[test]
    fn copies_of_an_earlier_renderer_are_not_sorted() {
        // Place one copy with the first renderer.
        let (device, queue) = open_renderer();
        let old = Compute::new(device.wgpu_device(), &queue);
        let buffer = old.device().create_buffer(&BufferDescriptor {
            label: None,
            size: PlacedBuffer::COPY_SIZE,
            usage: BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let copies = ClumpCopies::Placed(PlacedClumpBuffer {
            source: PlacedBuffer {
                compute: old.clone(),
                buffer,
            },
            groups: [ClumpGroup {
                copies: 0..1,
                seed: 1,
            }]
            .into(),
            largest: 1.0,
            overhang: 0.0,
        });

        // Build the field tables for a cover containing that copy.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .add_plugins(crate::covers::plugin);
        app.world_mut().spawn((
            PlantCover::default(),
            PlacedClumps {
                copies,
                crowns: 1,
                radius: 0.4,
                tufts: 0.3,
                tuft_size: 0.5,
            },
            GlobalTransform::default(),
            InheritedVisibility::VISIBLE,
        ));
        app.update();
        let tables = app.world().resource::<FieldTables>();
        assert_eq!(tables.fills.len(), 1);

        // Count the fills queued for sorting with this GPU context.
        let sorted = |compute: Option<&Compute>, device: &RenderDevice, queue: &RenderQueue| {
            let mut filling = Filling::default();
            filling.set(&tables.fills, (0, 0), compute, device, queue);
            filling.waiting.len()
        };
        assert_eq!(sorted(Some(&old), &device, &queue), 1);

        // The devices compare equal in wgpu, but the new renderer must skip
        // the old buffer.
        let (new_device, new_queue) = open_renderer();
        assert_eq!(new_device.wgpu_device(), device.wgpu_device());
        let new = Compute::new(new_device.wgpu_device(), &new_queue);
        assert_eq!(sorted(Some(&new), &new_device, &new_queue), 0);
        assert_eq!(sorted(None, &new_device, &new_queue), 0);
    }
}
