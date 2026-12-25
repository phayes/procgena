//! Seats a Biome's solid copies and picks their level of detail on the GPU.
use crate::preview::{
    biome::Survey,
    render::Transforms,
    tiles::{Seating, Tiles},
};
use procgena_gpu::GpuMesh;
use std::{
    ops::Range,
    sync::{Arc, OnceLock},
};
use wgpu::{util::DeviceExt, *};

const WGSL: &str = include_str!(concat!(env!("OUT_DIR"), "/solids.wgsl"));

/// Bytes of one indirect draw.
const DRAW: u64 = 16;

/// The pipelines that prepare solid copies.
pub struct Kernels {
    seat: ComputePipeline,
    choose: ComputePipeline,
}

impl Kernels {
    pub fn new(device: &Device) -> Self {
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Studio solid copies"),
            source: ShaderSource::Wgsl(WGSL.into()),
        });
        let [seat, choose] = ["seat", "choose"].map(|entry| {
            device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(entry),
                layout: None,
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        });
        Self { seat, choose }
    }
}

/// `Ground` in `shaders/solids.wesl`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Ground {
    scale: f32,
    origin: f32,
    side: u32,
    runs: u32,
    rows: u32,
    pad: [u32; 3],
}

/// `Look` in `shaders/solids.wesl`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Look {
    right: [f32; 4],
    up: [f32; 4],
    edge: [f32; 2],
    pixels: f32,
    diagonal: f32,
    start: f32,
    reduced: u32,
    first: u32,
    count: u32,
    args: u32,
    pad: [u32; 3],
    eye: [f32; 4],
}

/// How a frame sees a scene, in metres and pixels.
#[derive(Clone, Copy)]
pub struct Sight {
    /// Where a perspective camera stands, and the distance at which the pixels
    /// of a [`Choice`] and the edge of the viewport hold. Zero for parallel rays.
    pub eye: [f32; 4],
    /// The view's right axis, and how far the view is panned along it.
    pub right: [f32; 4],
    /// The view's up axis, and how far the view is panned against it.
    pub up: [f32; 4],
    /// Half of the viewport's width and height.
    pub edge: [f32; 2],
}

/// The copies of one specimen that need a level of detail each.
pub struct Choice<'a> {
    /// Which rows hold the copies.
    pub rows: Range<u32>,
    /// The specimen's longest side in pixels, at scale 1.
    pub pixels: f32,
    /// The specimen's diagonal in metres, at scale 1.
    pub diagonal: f32,
    /// The size in pixels at which meshes start to replace the far level.
    pub start: f32,
    pub mesh: &'a GpuMesh,
    /// The simplified mesh, if it is to be used.
    pub lower: Option<&'a GpuMesh>,
}

/// What to draw of a [`Choice`] at each level.
pub struct Chosen {
    /// One transform for every copy, skipped where only a mesh shows.
    pub far: Transforms,
    pub lower: Option<Transforms>,
    pub full: Transforms,
}

/// The solid copies near a window, seated on its ground.
pub struct Solids {
    kernels: Arc<Kernels>,
    seated: Buffer,
    /// What the last frame drew: far copies, simplified meshes and full ones.
    levels: OnceLock<[Buffer; 3]>,
}

/// The most copies that a device with these limits can seat at once.
fn most_copies(limits: &Limits) -> u64 {
    let bytes = limits
        .max_storage_buffer_binding_size
        .min(limits.max_buffer_size);
    let groups = u64::from(limits.max_compute_workgroups_per_dimension);
    (bytes / Transforms::STRIDE).min(groups * 64)
}

fn storage(device: &Device, label: &str, size: u64) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some(label),
        size,
        usage: BufferUsages::STORAGE | BufferUsages::VERTEX | BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}

fn group(device: &Device, pipeline: &ComputePipeline, buffers: &[(u32, &Buffer)]) -> BindGroup {
    let entries: Vec<_> = buffers
        .iter()
        .map(|(binding, buffer)| BindGroupEntry {
            binding: *binding,
            resource: buffer.as_entire_binding(),
        })
        .collect();
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("Studio solid copies"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    })
}

impl Solids {
    /// Seats copies of `tiles` on the ground of `survey`, with commands in `encoder`. Pass the
    /// `seating` made for both, which must have rows.
    ///
    /// # Errors
    ///
    /// Fails if the region has more copies than the device can seat at once.
    pub fn new(
        device: &Device,
        encoder: &mut CommandEncoder,
        kernels: Arc<Kernels>,
        tiles: &Tiles,
        seating: &Seating,
        survey: &Survey,
    ) -> Result<Self, String> {
        let size = u64::from(seating.rows) * Transforms::STRIDE;
        let limits = device.limits();
        // The device must be able to seat the whole region.
        if tiles.count() as u64 > most_copies(&limits) {
            return Err("The Biome has too many solid copies to show".into());
        }
        let seated = storage(device, "Seated solid copies", size);

        // Upload where each run stands and the heights below it.
        let steps = survey.side() - 1;
        let ground = Ground {
            scale: (f64::from(steps) / survey.span) as f32,
            origin: survey.region.origin,
            side: survey.side(),
            runs: seating.runs.len() as u32,
            rows: seating.rows,
            pad: [0; 3],
        };
        let upload = |label, usage, contents| {
            device.create_buffer_init(&util::BufferInitDescriptor {
                label: Some(label),
                usage,
                contents,
            })
        };
        let ground = upload(
            "Ground below solid copies",
            BufferUsages::UNIFORM,
            bytemuck::bytes_of(&ground),
        );
        let runs = upload(
            "Runs of solid copies",
            BufferUsages::STORAGE,
            bytemuck::cast_slice(&seating.runs),
        );
        let heights = upload(
            "Heights below solid copies",
            BufferUsages::STORAGE,
            bytemuck::cast_slice(&survey.heights()),
        );

        let bindings = group(
            device,
            &kernels.seat,
            &[
                (0, &ground),
                (1, &runs),
                (2, &heights),
                (3, tiles.resident(device)),
                (4, &seated),
            ],
        );
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("Seat solid copies"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&kernels.seat);
        pass.set_bind_group(0, &bindings, &[]);
        pass.dispatch_workgroups(seating.rows.div_ceil(64), 1, 1);
        drop(pass);
        Ok(Self {
            kernels,
            seated,
            levels: OnceLock::new(),
        })
    }

    /// Returns the transforms in `rows`.
    pub fn transforms(&self, rows: &Range<u32>) -> Transforms {
        Transforms::range(&self.seated, bytes(rows))
    }

    /// Picks the level of detail of every copy in `choices` for one frame, with commands in
    /// `encoder`. The result has the order of `choices`, and holds until the next call.
    pub fn choose(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        sight: Sight,
        choices: &[Choice<'_>],
    ) -> Vec<Chosen> {
        if choices.is_empty() {
            return Vec::new();
        }
        let levels = self.levels.get_or_init(|| {
            [
                "Far solid copies",
                "Simplified solid copies",
                "Full solid copies",
            ]
            .map(|label| storage(device, label, self.seated.size()))
        });

        // Two draws for each choice, with no instances yet. A mesh grown on the GPU knows its
        // own number of vertices.
        let meshes = |c: &Choice<'_>| [c.lower.unwrap_or(c.mesh).vertex_count, c.mesh.vertex_count];
        let empty: Vec<[u32; 4]> = choices
            .iter()
            .flat_map(|c| meshes(c).map(|vertices| [vertices, 0, 0, 0]))
            .collect();
        let draws = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Draws of solid copies"),
            usage: BufferUsages::INDIRECT
                | BufferUsages::STORAGE
                | BufferUsages::COPY_DST
                | BufferUsages::COPY_SRC,
            contents: bytemuck::cast_slice(&empty),
        });
        for (i, choice) in choices.iter().enumerate() {
            for (j, mesh) in [choice.lower, Some(choice.mesh)].into_iter().enumerate() {
                if let Some(args) = mesh.and_then(|m| m.indirect.as_ref()) {
                    encoder.copy_buffer_to_buffer(args, 0, &draws, (2 * i + j) as u64 * DRAW, 4);
                }
            }
        }

        // Sort the copies of each choice into its levels.
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("Choose detail of solid copies"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.kernels.choose);
        let mut chosen = Vec::with_capacity(choices.len());
        for (i, choice) in choices.iter().enumerate() {
            let count = choice.rows.end - choice.rows.start;
            let look = Look {
                right: sight.right,
                up: sight.up,
                edge: sight.edge,
                pixels: choice.pixels,
                diagonal: choice.diagonal,
                start: choice.start,
                reduced: u32::from(choice.lower.is_some()),
                first: choice.rows.start,
                count,
                args: 8 * i as u32,
                pad: [0; 3],
                eye: sight.eye,
            };
            let look = device.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("View of solid copies"),
                usage: BufferUsages::UNIFORM,
                contents: bytemuck::bytes_of(&look),
            });
            let bindings = group(
                device,
                &self.kernels.choose,
                &[
                    (5, &look),
                    (6, &self.seated),
                    (7, &levels[0]),
                    (8, &levels[1]),
                    (9, &levels[2]),
                    (10, &draws),
                ],
            );
            pass.set_bind_group(0, &bindings, &[]);
            pass.dispatch_workgroups(count.div_ceil(64), 1, 1);

            let bytes = bytes(&choice.rows);
            let counted = |level: usize| {
                let draw = (2 * i + level - 1) as u64 * DRAW;
                Transforms::counted(&levels[level], bytes.clone(), &draws, draw)
            };
            chosen.push(Chosen {
                far: Transforms::range(&levels[0], bytes.clone()),
                lower: choice.lower.map(|_| counted(1)),
                full: counted(2),
            });
        }
        chosen
    }
}

fn bytes(rows: &Range<u32>) -> Range<u64> {
    u64::from(rows.start) * Transforms::STRIDE..u64::from(rows.end) * Transforms::STRIDE
}

#[cfg(test)]
mod tests;
