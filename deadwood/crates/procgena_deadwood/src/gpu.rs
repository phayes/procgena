//! Deadwood growth, contact analysis and mesh generation on a shared device.
//! A native piece retains its settled frames so changing LOD never resamples
//! the shape. Studio can encode the entire sequence without reading it back.

mod decode;
mod request;

use crate::{DeadwoodDetail, DeadwoodMesh, DeadwoodOptions, PieceKind};
pub use procgena_specimen::gpu::Compute;
use request::Reservation;
use wgpu::{Buffer, BufferUsages as U, CommandEncoder, ComputePipeline, Device, util::DeviceExt};

/// Native indexed vertex stride in bytes. The first 64 bytes are the
/// renderer vertex, followed by tangent, wood, pivot and axis.
const STRIDE: u64 = 128;

const GROWTH: &str = include_str!(concat!(env!("OUT_DIR"), "/growth.wgsl"));
const SETTLE: &str = include_str!(concat!(env!("OUT_DIR"), "/settle.wgsl"));
const LAYOUT: &str = include_str!(concat!(env!("OUT_DIR"), "/layout.wgsl"));
const MESH: &str = include_str!(concat!(env!("OUT_DIR"), "/mesh.wgsl"));

/// The text of every shader that grows and meshes deadwood on the GPU.
/// Hash it into the key of anything made from those shaders, so that
/// editing one makes the old result stale.
pub const SHADERS: [&str; 4] = [GROWTH, SETTLE, LAYOUT, MESH];

/// Pipelines cached on a particular device.
pub struct Planner {
    grow: ComputePipeline,
    measure: ComputePipeline,
    sample: ComputePipeline,
    heights: ComputePipeline,
    choose: ComputePipeline,
    transform: ComputePipeline,
    gaps: ComputePipeline,
    sag: ComputePipeline,
    lift: ComputePipeline,
    sprays: ComputePipeline,
    layout: ComputePipeline,
    emit: ComputePipeline,
    weld: ComputePipeline,
    expand: ComputePipeline,
}

/// Device-resident triangle list with the standard specimen preview layout.
pub struct Preview {
    /// Non-indexed 64-byte vertices.
    pub vertices: Buffer,
    /// Reserved number of vertices, including any unused tail.
    pub capacity: u32,
    /// DrawIndirect arguments computed from visible patches.
    pub indirect: Buffer,
    /// Ordered position extrema and embed information.
    pub bounds: Buffer,
}

struct Layout {
    headers: Buffer,
    draw: Buffer,
}

fn dispatch(
    d: &Device,
    e: &mut CommandEncoder,
    p: &ComputePipeline,
    args: &[(u32, &Buffer)],
    groups: [u32; 2],
) {
    let entries: Vec<_> = args
        .iter()
        .map(|&(binding, b)| wgpu::BindGroupEntry {
            binding,
            resource: b.as_entire_binding(),
        })
        .collect();
    let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Deadwood"),
        layout: &p.get_bind_group_layout(0),
        entries: &entries,
    });
    let mut pass = e.begin_compute_pass(&Default::default());
    pass.set_pipeline(p);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(groups[0], groups[1], 1);
}

fn storage(d: &Device, size: u64, usage: U) -> Buffer {
    d.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Deadwood"),
        size,
        usage: usage | U::STORAGE,
        mapped_at_creation: false,
    })
}

fn limit(d: &Device) -> u64 {
    let l = d.limits();
    l.max_buffer_size.min(l.max_storage_buffer_binding_size)
}

impl Planner {
    /// Compile all stages for the supplied device.
    pub fn new(d: &Device) -> Self {
        let module = |name, source: &'static str| {
            d.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(name),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let growth = module("Deadwood growth", GROWTH);
        let settle = module("Deadwood contact", SETTLE);
        let layout = module("Deadwood layout", LAYOUT);
        let mesh = module("Deadwood mesh", MESH);
        let compile = |module, name| {
            d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                module,
                entry_point: Some(name),
                layout: None,
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            grow: compile(&growth, "grow_axes"),
            measure: compile(&settle, "measure"),
            sample: compile(&settle, "sample_support"),
            heights: compile(&settle, "support_heights"),
            choose: compile(&settle, "choose"),
            transform: compile(&settle, "transform_axes"),
            gaps: compile(&settle, "gaps"),
            sag: compile(&settle, "sag"),
            lift: compile(&settle, "lift"),
            sprays: compile(&layout, "sprays"),
            layout: compile(&layout, "layout_mesh"),
            emit: compile(&mesh, "emit"),
            weld: compile(&mesh, "weld"),
            expand: compile(&mesh, "expand"),
        }
    }

    fn grow(
        &self,
        d: &Device,
        e: &mut CommandEncoder,
        controls: &Buffer,
        r: Reservation,
    ) -> Buffer {
        let data = storage(d, r.bytes, U::COPY_SRC);
        let mut run = |p, x, y| dispatch(d, e, p, &[(0, controls), (2, &data)], [x, y]);
        run(&self.grow, 1, 1);
        if !r.stump {
            run(&self.measure, 1, 1);
            run(&self.sample, 83, r.limbs);
            run(&self.heights, 512, 1);
            run(&self.choose, 1, 1);
            run(&self.transform, r.limbs.div_ceil(64), 1);
            run(&self.gaps, 8, r.limbs);
            run(&self.sag, 1, 1);
            run(&self.measure, 1, 1);
            run(&self.sample, 83, r.limbs);
            run(&self.lift, 1, 1);
        }
        run(&self.sprays, 1, 1);
        data
    }

    fn plan(
        &self,
        d: &Device,
        e: &mut CommandEncoder,
        controls: &Buffer,
        data: &Buffer,
        patches: u32,
        limits: [u32; 3],
    ) -> Layout {
        let headers = storage(d, 32 * u64::from(patches + 1), U::COPY_SRC);
        let draw = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Deadwood draw limits"),
            contents: bytemuck::cast_slice(&[limits[0], limits[1], limits[2], 0, 0, 0, 0, 0]),
            usage: U::STORAGE | U::INDIRECT | U::COPY_SRC,
        });
        dispatch(
            d,
            e,
            &self.layout,
            &[(0, controls), (1, &headers), (2, data), (3, &draw)],
            [1, 1],
        );
        Layout { headers, draw }
    }

    #[allow(clippy::too_many_arguments)]
    fn indexed(
        &self,
        d: &Device,
        e: &mut CommandEncoder,
        controls: &Buffer,
        data: &Buffer,
        layout: &Layout,
        [vertex_count, index_count, patches]: [u32; 3],
    ) -> (Buffer, Buffer) {
        let vertices = storage(d, STRIDE * u64::from(vertex_count), U::COPY_SRC);
        let indices = storage(d, 4 * u64::from(index_count), U::COPY_SRC);
        dispatch(
            d,
            e,
            &self.emit,
            &[
                (0, controls),
                (1, &layout.headers),
                (2, data),
                (3, &layout.draw),
                (4, &vertices),
                (5, &indices),
            ],
            [8, patches],
        );

        // Join the end caps to the walls they meet.
        dispatch(
            d,
            e,
            &self.weld,
            &[
                (1, &layout.headers),
                (2, data),
                (3, &layout.draw),
                (4, &vertices),
            ],
            [1, patches],
        );
        (vertices, indices)
    }

    /// Record growth through final triangle expansion. All host-side sizes
    /// are reservations, with the final draw count set by the layout stage.
    pub fn encode_preview(
        &self,
        d: &Device,
        e: &mut CommandEncoder,
        o: &DeadwoodOptions,
        detail: &DeadwoodDetail,
    ) -> Result<Preview, String> {
        o.validate().map_err(|err| err.to_string())?;
        detail.validate().map_err(|err| err.to_string())?;
        let r = Reservation::new(d, o)?;
        let controls = r.controls(d, o, detail);
        let (native, capacity) = r.preview_capacity(d, detail)?;
        let data = self.grow(d, e, &controls, r);
        let layout = self.plan(d, e, &controls, &data, r.patches, [capacity, native, 0]);
        let (v, i) = self.indexed(
            d,
            e,
            &controls,
            &data,
            &layout,
            [native, capacity, r.patches],
        );
        let vertices = storage(d, 64 * u64::from(capacity), U::VERTEX | U::COPY_SRC);
        let bounds = storage(d, 32, U::COPY_SRC);
        dispatch(
            d,
            e,
            &self.expand,
            &[
                (2, &data),
                (3, &layout.draw),
                (4, &v),
                (5, &i),
                (6, &vertices),
                (7, &bounds),
            ],
            [capacity.div_ceil(64), 1],
        );
        Ok(Preview {
            vertices,
            capacity,
            indirect: layout.draw,
            bounds,
        })
    }
}

/// The frame buffer outlives all workspaces used to compute the pose.
#[derive(Clone)]
pub(crate) struct Settled {
    gpu: Compute,
    reservation: Reservation,
    data: Buffer,
}

impl std::fmt::Debug for Settled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Settled")
            .field("bytes", &self.data.size())
            .finish_non_exhaustive()
    }
}

impl Settled {
    pub(crate) fn grow(gpu: &Compute, options: DeadwoodOptions) -> Result<crate::Piece, String> {
        let d = gpu.device();
        let planner = gpu.pipeline(Planner::new);
        let r = Reservation::new(d, &options)?;
        let controls = r.controls(d, &options, &options.game_level);
        let mut e = d.create_command_encoder(&Default::default());
        let full = planner.grow(d, &mut e, &controls, r);
        // Contact samples are scratch. Retain only the settled frames and cards.
        let data = if full.size() == r.retained {
            full
        } else {
            let data = storage(d, r.retained, U::COPY_DST | U::COPY_SRC);
            e.copy_buffer_to_buffer(&full, 0, &data, 0, r.retained);
            data
        };
        let bytes = gpu.read(e, &[&data])?;
        let settled = Self {
            gpu: gpu.clone(),
            reservation: r,
            data,
        };
        decode::piece(options, settled, bytemuck::cast_slice(&bytes[0]))
    }

    pub(crate) fn mesh(
        &self,
        o: &DeadwoodOptions,
        detail: &DeadwoodDetail,
    ) -> Result<DeadwoodMesh, String> {
        let d = self.gpu.device();
        let planner = self.gpu.pipeline(Planner::new);
        let controls = self.reservation.controls(d, o, detail);
        let mut e = d.create_command_encoder(&Default::default());
        let max_bytes = limit(d).min(u32::MAX as u64);
        let layout = planner.plan(
            d,
            &mut e,
            &controls,
            &self.data,
            self.reservation.patches,
            [(max_bytes / 4) as u32, (max_bytes / STRIDE) as u32, 1],
        );
        let state = self.gpu.read(e, &[&layout.draw])?;
        let args: &[u32] = bytemuck::cast_slice(&state[0]);
        if args[6] != 0 || args[0] == 0 {
            return Err("deadwood mesh exceeds device capacity".into());
        }
        let mut e = d.create_command_encoder(&Default::default());
        let (v, i) = planner.indexed(
            d,
            &mut e,
            &controls,
            &self.data,
            &layout,
            [args[4], args[7], args[5]],
        );
        let bytes = self.gpu.read_slices(
            e,
            &[
                (&layout.headers, 0, 32 * u64::from(args[5] + 1)),
                (&v, 0, v.size()),
                (&i, 0, i.size()),
            ],
        )?;
        Ok(decode::mesh(
            bytemuck::cast_slice(&bytes[0]),
            bytemuck::cast_slice(&bytes[1]),
            bytemuck::cast_slice(&bytes[2]),
        ))
    }
}
