//! Times whole frames on the GPU, and reads the sizes of meshes that other
//! plugins build on the GPU.
//!
//! Each frame gets two timestamps, in the frame's own submission: one
//! before the rest of the frame's GPU work and one after it. They are
//! taken at the start and end of passes of their own, because wgpu offers
//! no timestamps inside passes or encoders on Apple GPUs.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use bevy::prelude::*;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{Buffer, BufferDescriptor, BufferUsages, MapMode, PollType};
use bevy::render::renderer::{
    PendingCommandBuffers, RenderDevice, RenderGraph, RenderGraphSystems, RenderQueue,
    render_system,
};
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp, RenderSystems};
use procgena_core_bevy::instanced::{ExternalMeshId, ExternalMeshes};

/// How many frames can be in flight with their timestamps unread.
const RING: usize = 8;

/// How many earlier frames the GPU may still be working on when a frame is
/// submitted, when frames are not waited for.
const IN_FLIGHT: usize = 2;

/// Adds frame timing to the render app. Control it with [`TimerControl`].
pub struct GpuTimerPlugin;

impl Plugin for GpuTimerPlugin {
    fn build(&self, app: &mut App) {
        let control = TimerControl::default();
        app.insert_resource(control.clone());
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .insert_resource(control)
            .add_systems(
                Render,
                (
                    stamp_start
                        .in_set(RenderSystems::Render)
                        .before(render_system),
                    read_external_meshes.in_set(RenderSystems::Cleanup),
                ),
            )
            .add_systems(
                RenderGraph,
                (
                    stamp_end
                        .after(RenderGraphSystems::Render)
                        .before(RenderGraphSystems::Submit),
                    read_stamps.in_set(RenderGraphSystems::Finish),
                ),
            );
    }

    fn finish(&self, app: &mut App) {
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        let stamps = Stamps::new(
            render_app.world().resource::<RenderDevice>(),
            render_app.world().resource::<RenderQueue>(),
        );
        render_app.insert_resource(stamps);
    }
}

/// One timed frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// The render app's frame number. Consecutive frames have consecutive
    /// numbers.
    pub frame: u64,
    /// When the frame's GPU work started and when the last of it ended, in
    /// nanoseconds on the GPU's own clock.
    pub start_ns: f64,
    pub end_ns: f64,
}

impl Sample {
    /// The frame's GPU time in milliseconds.
    pub fn millis(&self) -> f64 {
        (self.end_ns - self.start_ns) * 1e-6
    }
}

/// The size of a mesh another plugin keeps on the GPU, from
/// [`TimerControl::external`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExternalSize {
    /// The indices the mesh is drawn with.
    pub indices: u64,
    /// The bytes allocated for its vertex buffer and index buffer. Other
    /// meshes may share these buffers.
    pub vertex_buffer: u64,
    pub index_buffer: u64,
    /// Identify the two buffers, so shared buffers can be counted once.
    pub buffers: (u64, u64),
}

/// Shared between the main app and the render app: turns timing on and
/// off, and carries timed frames and mesh sizes back.
#[derive(Resource, Clone, Default)]
pub struct TimerControl(Arc<Shared>);

#[derive(Default)]
struct Shared {
    /// The run of frames being timed; 0 when timing is off.
    generation: AtomicU64,
    /// Whether the CPU waits for each frame's GPU work before going on.
    wait: AtomicBool,
    /// The image the timed camera draws into, which the end of a frame is
    /// stamped on.
    target: Mutex<Option<AssetId<Image>>>,
    /// Timed frames, with the generation they were timed in.
    samples: Mutex<Vec<(u64, Sample)>>,
    /// External meshes whose size has been asked for, and those read.
    wanted: Mutex<Vec<ExternalMeshId>>,
    sizes: Mutex<HashMap<ExternalMeshId, ExternalSize>>,
}

impl TimerControl {
    /// Sets the image the timed camera draws into. A frame counts as ended
    /// once the GPU has finished drawing it; frames are not timed until it
    /// is set.
    pub fn set_target(&self, image: AssetId<Image>) {
        *self.0.target.lock().expect("timer lock") = Some(image);
    }

    /// Starts timing every frame from now on as run `generation` (which
    /// must not be 0), waiting for each frame's GPU work when `wait` is
    /// true. Frames already in flight are not counted.
    pub fn start(&self, generation: u64, wait: bool) {
        assert_ne!(generation, 0, "generation 0 means timing is off");
        self.0.wait.store(wait, Ordering::Release);
        self.0.generation.store(generation, Ordering::Release);
    }

    /// Stops timing.
    pub fn stop(&self) {
        self.0.generation.store(0, Ordering::Release);
    }

    /// The frames of run `generation` read back so far, oldest first.
    pub fn samples(&self, generation: u64) -> Vec<Sample> {
        let samples = self.0.samples.lock().expect("timer lock");
        let mut found: Vec<Sample> = samples
            .iter()
            .filter(|(g, _)| *g == generation)
            .map(|(_, s)| *s)
            .collect();
        found.sort_by_key(|s| s.frame);
        found
    }

    /// Forgets every frame timed so far.
    pub fn clear(&self) {
        self.0.samples.lock().expect("timer lock").clear();
    }

    /// Asks for the sizes of `ids`, which arrive in [`external`](Self::external)
    /// a frame or two later, once their plugins list them.
    pub fn request_external(&self, ids: impl IntoIterator<Item = ExternalMeshId>) {
        self.0.wanted.lock().expect("timer lock").extend(ids);
    }

    /// The size of external mesh `id`, once read.
    pub fn external(&self, id: ExternalMeshId) -> Option<ExternalSize> {
        self.0.sizes.lock().expect("timer lock").get(&id).copied()
    }
}

/// The render app's query set and read-back buffers.
#[derive(Resource)]
struct Stamps {
    /// Two timestamps per ring slot: start, then end.
    queries: wgpu::QuerySet,
    /// A compute pass that does nothing. Metal leaves out passes with no
    /// work, timestamps and all, so each stamping pass runs it once.
    nothing: wgpu::ComputePipeline,
    /// Where the query set is resolved; one aligned stretch per slot.
    resolve: Buffer,
    slots: Vec<Slot>,
    /// Nanoseconds per timestamp tick.
    period: f64,
    /// The render app's frame number.
    frame: u64,
    /// The slot this frame's start was stamped into, and its generation.
    current: Option<(usize, u64)>,
    /// The slot this frame's end was stamped into, until it is read back.
    ending: Option<usize>,
    /// Submissions whose GPU work may still be running.
    in_flight: VecDeque<wgpu::SubmissionIndex>,
}

/// One frame's timestamps on their way back to the CPU.
struct Slot {
    read: Buffer,
    /// One of `FREE`, `COPIED` or `READY`.
    state: Arc<AtomicU8>,
    generation: u64,
    frame: u64,
}

const FREE: u8 = 0;
const COPIED: u8 = 1;
const READY: u8 = 2;

/// The stride between slots in the resolve buffer.
const RESOLVE_STRIDE: u64 = wgpu::QUERY_RESOLVE_BUFFER_ALIGNMENT;

impl Stamps {
    fn new(device: &RenderDevice, queue: &RenderQueue) -> Self {
        let buffer = |label: &'static str, size: u64, usage: BufferUsages| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let wgpu_device = device.wgpu_device();
        let module = wgpu_device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("impostor_compare_nothing"),
            source: wgpu::ShaderSource::Wgsl("@compute @workgroup_size(1) fn main() {}".into()),
        });
        let nothing = wgpu_device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("impostor_compare_nothing"),
            layout: None,
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        Self {
            queries: wgpu_device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("impostor_compare_frame_stamps"),
                ty: wgpu::QueryType::Timestamp,
                count: 2 * RING as u32,
            }),
            nothing,
            resolve: buffer(
                "impostor_compare_frame_stamps_resolve",
                RESOLVE_STRIDE * RING as u64,
                BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC,
            ),
            slots: (0..RING)
                .map(|_| Slot {
                    read: buffer(
                        "impostor_compare_frame_stamps_read",
                        16,
                        BufferUsages::COPY_DST | BufferUsages::MAP_READ,
                    ),
                    state: Arc::new(AtomicU8::new(FREE)),
                    generation: 0,
                    frame: 0,
                })
                .collect(),
            period: f64::from(queue.get_timestamp_period()),
            frame: 0,
            current: None,
            ending: None,
            in_flight: VecDeque::new(),
        }
    }

    /// Moves every slot whose timestamps have arrived into `control`'s
    /// samples and frees it.
    fn collect(&mut self, control: &TimerControl) {
        for slot in &mut self.slots {
            if slot.state.load(Ordering::Acquire) != READY {
                continue;
            }
            let ticks: Vec<u64> = {
                let range = slot
                    .read
                    .slice(..)
                    .get_mapped_range()
                    .expect("a mapped timestamp buffer");
                range
                    .as_chunks::<8>()
                    .0
                    .iter()
                    .map(|&b| u64::from_le_bytes(b))
                    .collect()
            };
            slot.read.unmap();
            slot.state.store(FREE, Ordering::Release);
            let sample = Sample {
                frame: slot.frame,
                start_ns: ticks[0] as f64 * self.period,
                end_ns: ticks[1] as f64 * self.period,
            };
            control
                .0
                .samples
                .lock()
                .expect("timer lock")
                .push((slot.generation, sample));
        }
    }
}

/// Stamps the start of the frame, as the first command buffer the frame
/// submits.
fn stamp_start(
    control: Res<TimerControl>,
    device: Res<RenderDevice>,
    mut stamps: ResMut<Stamps>,
    mut pending: ResMut<PendingCommandBuffers>,
) {
    stamps.frame += 1;
    stamps.current = None;
    let generation = control.0.generation.load(Ordering::Acquire);
    if generation == 0 {
        return;
    }
    let index = (stamps.frame % RING as u64) as usize;
    if stamps.slots[index].state.load(Ordering::Acquire) != FREE {
        return;
    }

    // An empty pass that only takes the start timestamp.
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("impostor_compare_frame_start"),
    });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("impostor_compare_frame_start"),
            timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
                query_set: &stamps.queries,
                beginning_of_pass_write_index: Some(2 * index as u32),
                end_of_pass_write_index: None,
            }),
        });
        pass.set_pipeline(&stamps.nothing);
        pass.dispatch_workgroups(1, 1, 1);
    }

    // Put it ahead of anything queued earlier this frame.
    let earlier: Vec<_> = pending.finish().collect();
    pending.push([encoder.finish()]);
    pending.push(earlier);
    stamps.current = Some((index, generation));
}

/// Stamps the end of the frame, as the last command buffer the frame
/// submits, and copies both timestamps to the slot's read-back buffer.
fn stamp_end(
    control: Res<TimerControl>,
    device: Res<RenderDevice>,
    images: Res<RenderAssets<GpuImage>>,
    mut stamps: ResMut<Stamps>,
    mut pending: ResMut<PendingCommandBuffers>,
) {
    let Some((index, generation)) = stamps.current.take() else {
        return;
    };
    let target = *control.0.target.lock().expect("timer lock");
    let Some(target) = target.and_then(|id| images.get(id)) else {
        return;
    };

    // The end timestamp, taken by a pass that keeps the camera's finished
    // picture. Apple GPUs run a pass with nothing in common with the ones
    // before it alongside them, so a pass of its own would be stamped
    // before the frame is drawn; this one has to wait for the last pass
    // that draws into the picture.
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("impostor_compare_frame_end"),
    });
    drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("impostor_compare_frame_end"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &target.texture_view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: Some(wgpu::RenderPassTimestampWrites {
            query_set: &stamps.queries,
            beginning_of_pass_write_index: None,
            end_of_pass_write_index: Some(2 * index as u32 + 1),
        }),
        occlusion_query_set: None,
        multiview_mask: None,
    }));
    let offset = RESOLVE_STRIDE * index as u64;
    let queries = 2 * index as u32..2 * index as u32 + 2;
    encoder.resolve_query_set(&stamps.queries, queries, &stamps.resolve, offset);
    let frame = stamps.frame;
    let stamps = &mut *stamps;
    let slot = &mut stamps.slots[index];
    encoder.copy_buffer_to_buffer(&stamps.resolve, offset, &slot.read, 0, 16);
    slot.generation = generation;
    slot.frame = frame;
    slot.state.store(COPIED, Ordering::Release);
    pending.push([encoder.finish()]);
    stamps.ending = Some(index);
}

/// After the frame is submitted, starts reading its timestamps back and
/// waits for the GPU as [`TimerControl::start`] asked.
fn read_stamps(
    control: Res<TimerControl>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut stamps: ResMut<Stamps>,
) {
    stamps.collect(&control);
    let Some(index) = stamps.ending.take() else {
        return;
    };

    // Read the timestamps back once the GPU is done with them.
    let slot = &stamps.slots[index];
    let state = slot.state.clone();
    slot.read.slice(..).map_async(MapMode::Read, move |result| {
        if result.is_ok() {
            state.store(READY, Ordering::Release);
        }
    });

    // Wait for this frame, or keep only a few frames in flight. An empty
    // submission finishes once the frame's own work before it has.
    let submission = queue.submit(std::iter::empty());
    if control.0.wait.load(Ordering::Acquire) {
        let _ = device.poll(PollType::Wait {
            submission_index: Some(submission),
            timeout: None,
        });
        stamps.collect(&control);
    } else {
        stamps.in_flight.push_back(submission);
        while stamps.in_flight.len() > IN_FLIGHT {
            let oldest = stamps.in_flight.pop_front().expect("in flight");
            let _ = device.poll(PollType::Wait {
                submission_index: Some(oldest),
                timeout: None,
            });
        }
        let _ = device.poll(PollType::Poll);
    }
}

/// Reads the index count and buffer sizes of each external mesh asked for
/// with [`TimerControl::request_external`], once its plugin lists it.
fn read_external_meshes(
    control: Res<TimerControl>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    meshes: Option<Res<ExternalMeshes>>,
) {
    let Some(meshes) = meshes else {
        return;
    };
    let mut wanted = control.0.wanted.lock().expect("timer lock");
    if wanted.is_empty() {
        return;
    }
    let mut read = Vec::new();
    wanted.retain(|id| match meshes.0.get(id) {
        Some(mesh) => {
            read.push((*id, mesh.clone()));
            false
        }
        None => true,
    });
    drop(wanted);

    // Copy each mesh's draw out of its argument buffer and read it back.
    for (id, mesh) in read {
        let staging = device.create_buffer(&BufferDescriptor {
            label: Some("impostor_compare_external_args"),
            size: 20,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("impostor_compare_external_args"),
        });
        encoder.copy_buffer_to_buffer(&mesh.args, mesh.args_offset, &staging, 0, 20);
        let submission = queue.submit([encoder.finish()]);
        staging.slice(..).map_async(MapMode::Read, |_| {});
        let _ = device.poll(PollType::Wait {
            submission_index: Some(submission),
            timeout: None,
        });
        let indices = {
            let range = staging
                .slice(..)
                .get_mapped_range()
                .expect("a mapped argument buffer");
            u64::from(u32::from_le_bytes(
                range[..4].try_into().expect("four bytes"),
            ))
        };
        staging.unmap();
        let size = ExternalSize {
            indices,
            vertex_buffer: mesh.vertices.size(),
            index_buffer: mesh.indices.size(),
            buffers: (buffer_key(&mesh.vertices), buffer_key(&mesh.indices)),
        };
        control.0.sizes.lock().expect("timer lock").insert(id, size);
    }
}

/// A number that tells buffers apart while they live.
fn buffer_key(buffer: &Buffer) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    buffer.id().hash(&mut hasher);
    hasher.finish()
}
