//! Grows one fruit or vegetable: a closed mesh that rests on the ground, and the maps of its
//! skin, stalk, leaves and flesh. The shaders are `produce_*.wesl`. After ProcThreeTree
//! 2.31.0, `nature/produce.js`; see `fruit/LICENSE-TreeGen`.

mod figure;
mod maps;
mod marks;
mod parts;
mod shapes;
#[cfg(test)]
mod tests;

pub use maps::Painter;

use crate::{Bounds, GpuMesh, Materials, Specimen, Vertex};
use bytemuck::{Pod, Zeroable};
use figure::Figure;
use parts::{Kind, Look, Part, Totals, colour, parts};
use procgena_core::chain::LowerDetail;
use procgena_fruit::{
    CutKind, ProduceCut, ProduceDetail, ProduceOptions, ProduceRecipe, ProduceShape,
};
use std::sync::OnceLock;
use wgpu::util::DeviceExt;

const RINGS: &str = include_str!(concat!(env!("OUT_DIR"), "/produce_rings.wgsl"));
const MESH: &str = include_str!(concat!(env!("OUT_DIR"), "/produce_mesh.wgsl"));
const SETTLE: &str = include_str!(concat!(env!("OUT_DIR"), "/produce_settle.wgsl"));
const EMIT: &str = include_str!(concat!(env!("OUT_DIR"), "/produce_emit.wgsl"));

/// The shaders that build the mesh of a piece and paint its maps.
pub(crate) fn shaders() -> Vec<&'static str> {
    [&[RINGS, MESH, SETTLE, EMIT][..], &maps::SHADERS].concat()
}

/// Invocations in a workgroup of the passes over vertices and triangles.
const LANES: u32 = 64;

/// `State` in `produce_parts.wesl`.
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
#[repr(C)]
struct State {
    pose: [f32; 4],
    knives: [[f32; 4]; 2],
    knife_count: u32,
    given_scale: f32,
    scale: f32,
    ground: f32,
    low: [f32; 4],
    high: [f32; 4],
}
const GIVEN_SCALE: u64 = std::mem::offset_of!(State, given_scale) as u64;
const SCALE: u64 = std::mem::offset_of!(State, scale) as u64;

/// The compiled passes. Each is compiled the first time that a piece needs it.
#[derive(Default)]
pub(crate) struct Produce {
    passes: [OnceLock<wgpu::ComputePipeline>; 12],
}

#[derive(Clone, Copy)]
enum Pass {
    Prepare,
    Lay,
    Skin,
    Solids,
    Sheets,
    Orient,
    Count,
    Trim,
    Settle,
    Normals,
    Weld,
    Emit,
}
impl Pass {
    /// Its shader, its entry point and the bindings that it uses.
    fn source(self) -> (&'static str, &'static str, &'static [u32]) {
        match self {
            Self::Prepare => (RINGS, "prepare", &[0, 2]),
            Self::Lay => (RINGS, "lay", &[0, 1, 2, 4, 5]),
            Self::Skin => (MESH, "fill_skin", &[0, 1, 3, 4]),
            Self::Solids => (MESH, "fill_solids", &[0, 1, 3, 5]),
            Self::Sheets => (MESH, "fill_sheets", &[0, 1, 2, 3, 4]),
            Self::Orient => (SETTLE, "orient", &[1, 3, 4]),
            Self::Count => (SETTLE, "count", &[1, 4, 6]),
            Self::Trim => (SETTLE, "trim", &[1, 2, 3, 4]),
            Self::Settle => (SETTLE, "settle", &[0, 1, 2, 3, 4]),
            Self::Normals => (EMIT, "normals", &[1, 3, 6]),
            Self::Weld => (EMIT, "weld", &[0, 1, 3, 6, 7]),
            Self::Emit => (EMIT, "emit", &[1, 2, 3, 4, 7, 8, 9]),
        }
    }
}

/// A piece on its way through the passes.
struct Job {
    totals: Totals,
    parts: u32,
    has_solids: bool,
    has_sheets: bool,
    /// The buffers of bindings 0 to 5, in order.
    shared: [wgpu::Buffer; 6],
    draw: wgpu::Buffer,
}

impl Produce {
    /// Records the commands that build the piece `spec`, at its lower level when `lower` is set.
    ///
    /// # Errors
    ///
    /// Fails when the options are invalid, or when the piece is too large for the device.
    pub fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        spec: &Specimen,
        lower: bool,
    ) -> Result<GpuMesh, String> {
        let options = spec.options::<ProduceRecipe>()?.resolved();
        let detail = if lower {
            options.game_level.lower()
        } else {
            options.game_level
        };
        let job = Job::new(device, &options, detail)?;

        // A piece that was cut or stretched keeps the scale of the whole one, as it grew.
        if let Some(whole) = grown(&options) {
            let draft = Job::new(device, &whole, ProduceDetail::Full)?;
            self.shape(device, encoder, &draft);
            let [from, to] = [&draft, &job].map(|job| &job.shared[2]);
            encoder.copy_buffer_to_buffer(from, SCALE, to, GIVEN_SCALE, 4);
        }
        self.shape(device, encoder, &job);
        let mesh = self.finish(device, encoder, &job);
        Ok(GpuMesh {
            materials: materials(options),
            ..mesh
        })
    }

    fn run(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        pass: Pass,
        buffer: impl Fn(u32) -> wgpu::Buffer,
        groups: u32,
    ) {
        let (source, entry, bindings) = pass.source();
        let pipeline = self.passes[pass as usize].get_or_init(|| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(entry),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: None,
                module: &module,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            })
        });
        let buffers: Vec<_> = bindings.iter().map(|i| (*i, buffer(*i))).collect();
        let entries: Vec<_> = buffers
            .iter()
            .map(|(binding, buffer)| wgpu::BindGroupEntry {
                binding: *binding,
                resource: buffer.as_entire_binding(),
            })
            .collect();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(entry),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        let mut compute = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        compute.set_pipeline(pipeline);
        compute.set_bind_group(0, &group, &[]);
        compute.dispatch_workgroups(groups, 1, 1);
    }

    /// Places the vertices of a piece and lets it settle.
    fn shape(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, job: &Job) {
        let vertices = job.totals.vertices.div_ceil(LANES);
        let mut run = |pass, groups| {
            let buffer = |i: u32| job.shared.get(i as usize).unwrap_or(&job.draw).clone();
            self.run(device, encoder, pass, buffer, groups);
        };
        run(Pass::Prepare, 1);
        if job.has_solids {
            run(Pass::Lay, job.parts);
        }
        run(Pass::Skin, vertices);
        if job.has_solids {
            run(Pass::Solids, vertices);
        }
        if job.has_sheets {
            run(Pass::Sheets, vertices);
            run(Pass::Orient, job.parts);
        }
        run(Pass::Count, 1);
        run(Pass::Trim, vertices);
        run(Pass::Settle, 1);
    }

    /// Writes the triangles of a settled piece.
    fn finish(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        job: &Job,
    ) -> GpuMesh {
        use wgpu::BufferUsages as U;
        let Totals {
            vertices,
            triangles,
            ..
        } = job.totals;
        let normals = [(); 2].map(|()| empty(device, u64::from(vertices) * 16, U::empty()));
        let size = u64::from(triangles) * 3 * size_of::<Vertex>() as u64;
        let output = empty(device, size, U::VERTEX | U::COPY_SRC);
        let bounds = Bounds::default().buffer(device);
        let buffer = |i: u32| match i {
            6 => normals[0].clone(),
            7 => normals[1].clone(),
            8 => output.clone(),
            9 => bounds.clone(),
            i => job.shared[i as usize].clone(),
        };
        for (pass, count) in [
            (Pass::Normals, vertices),
            (Pass::Weld, vertices),
            (Pass::Emit, triangles),
        ] {
            self.run(device, encoder, pass, buffer, count.div_ceil(LANES));
        }
        GpuMesh {
            vertices: output,
            vertex_count: triangles * 3,
            indirect: Some(job.draw.clone()),
            bounds,
            materials: Materials::default(),
            sprigs: None,
        }
    }
}

impl Job {
    /// Lists the parts of a piece and makes room for them. `options` must be
    /// [resolved](ProduceOptions::resolved).
    fn new(
        device: &wgpu::Device,
        options: &ProduceOptions,
        detail: ProduceDetail,
    ) -> Result<Self, String> {
        use wgpu::BufferUsages as U;
        let mut figure = Figure::new(options);
        figure.closeup = detail == ProduceDetail::Closeup;
        let look = Look {
            base: colour(options.color),
            accent: colour(options.accent),
            factor: match detail {
                ProduceDetail::Closeup | ProduceDetail::Full => 1.0,
                ProduceDetail::Game => 0.12,
                ProduceDetail::Mobile => 0.028,
            },
        };
        let (parts, totals) = parts(&figure, &look);

        // Every count is known here, so nothing can run past the end of a buffer.
        let limits = device.limits();
        let largest = u64::from(totals.triangles) * 3 * size_of::<Vertex>() as u64;
        if largest
            > limits
                .max_storage_buffer_binding_size
                .min(limits.max_buffer_size)
            || totals.triangles.div_ceil(LANES) > limits.max_compute_workgroups_per_dimension
        {
            return Err(format!(
                "The piece needs {} triangles. Reduce its detail.",
                totals.triangles
            ));
        }

        let input = |contents: &[u8]| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Produce"),
                contents,
                usage: U::STORAGE | U::COPY_SRC | U::COPY_DST,
            })
        };
        let words = figure.words(
            look.base.map(|x| x as f32),
            look.accent.map(|x| x as f32),
            options.height,
        );
        let room =
            |count: u32, size: u64| empty(device, u64::from(count.max(1)) * size, U::COPY_SRC);
        let count = parts.len() as u32;
        Ok(Self {
            totals,
            parts: count,
            has_solids: totals.rings > 0,
            has_sheets: parts.iter().any(|p| p.kind > Kind::Solid as u32),
            shared: [
                input(bytemuck::cast_slice(&words)),
                input(bytemuck::cast_slice::<Part, u8>(&parts)),
                input(bytemuck::bytes_of(&State::default())),
                room(totals.vertices, 48),
                room(count, 16),
                room(totals.rings, 48),
            ],
            draw: empty(device, 16, U::INDIRECT | U::COPY_SRC),
        })
    }
}

/// What every map key of a piece starts with.
const MAP_KEY: &str = "produce/";

/// The materials of a piece. One set of maps covers all of it, at every level.
fn materials(options: ProduceOptions) -> Materials {
    let roughness = Some(options.roughness);
    let painted = ProduceOptions {
        game_level: ProduceDetail::default(),
        ..options
    };
    let settings = serde_json::to_string(&painted).expect("settings are plain numbers and names");
    Materials {
        roughness,
        leaf_roughness: roughness,
        // A negative scale marks maps with normals along the surface.
        projection: [-1.0, 0.0],
        leaf: Some(format!("{MAP_KEY}{settings}")),
        ..Materials::default()
    }
}

/// The settings to paint the maps with that `key`, a material's
/// [`leaf`](Materials::leaf), names. `None` when the key names other maps
/// than those of a fruit or vegetable.
pub fn map_options(key: &str) -> Option<ProduceOptions> {
    serde_json::from_str(key.strip_prefix(MAP_KEY)?).ok()
}

fn empty(device: &wgpu::Device, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Produce"),
        size,
        usage: usage | wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    })
}

/// The piece as it grew, if `options` cut, stretch or age it.
fn grown(options: &ProduceOptions) -> Option<ProduceOptions> {
    let shape = ProduceShape {
        hairs: options.shape.hairs,
        ..ProduceShape::default()
    };
    if options.cut.kind == CutKind::Whole && options.ageing == 0.0 && options.shape == shape {
        return None;
    }
    Some(ProduceOptions {
        shape: ProduceShape::default(),
        cut: ProduceCut::default(),
        ageing: 0.0,
        ..options.clone()
    })
}
