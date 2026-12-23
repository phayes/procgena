//! Device and pipelines shared by native and headless placement. Compute
//! owns the queue and maps only completed buffers for the public host API.
mod blends;
mod coverage;
mod gather;
mod placement;

use bytemuck::{Pod, Zeroable};
use procgena_specimen::gpu::Compute;
use std::sync::{Arc, RwLock};
use wgpu::{util::DeviceExt, *};

pub(crate) use blends::SharedBlends;
pub(crate) use coverage::coverage_grid;
pub use coverage::{SurveyCoverage, SurveyGrid};
pub(crate) use gather::{Gathered, PLACED_SIZE, read_copies};
pub(crate) use placement::{Inputs, LayerPlan, Order, Surface, Transitions, Uploads};

static RENDERER: RwLock<Option<Compute>> = RwLock::new(None);

#[cfg(test)]
thread_local! {
    /// How often placement on this thread has waited for the GPU.
    static WAITS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Sets the GPU context for all subsequent placement in this process.
/// By default, native placement opens a shared device on first use.
/// In a browser, call this function before requesting GPU placement.
///
/// Pass the same [`Compute`] or a clone on each call to avoid recompiling
/// placement shaders, even if the device stays the same. When replacing
/// the renderer, call this again with a new [`Compute`] for its device
/// and queue.
pub fn set_placement_device(renderer: &Compute) {
    *RENDERER.write().unwrap() = Some(renderer.clone());
}

struct Kernels {
    layout: BindGroupLayout,
    vacate: ComputePipeline,
    number: ComputePipeline,
    placement: [ComputePipeline; 5],
    grid: Kernel,
    mask: Kernel,
    link: Kernel,
    exclude: Kernel,
    settle: Kernel,
    count: Kernel,
    scatter: Kernel,
    coverage: ComputePipeline,
}

/// A pipeline and the layout of its only bind group.
struct Kernel {
    pipeline: ComputePipeline,
    layout: BindGroupLayout,
}

impl Kernels {
    fn new(device: &Device) -> Result<Self, String> {
        let limits = device.limits();
        if limits.max_storage_buffers_per_shader_stage < 8
            || limits.max_compute_invocations_per_workgroup < 64
            || limits.max_compute_workgroup_size_x < 64
            || limits
                .max_storage_buffer_binding_size
                .min(limits.max_buffer_size)
                < 16 << 20
        {
            return Err(
                "Placement needs a GPU with 8 storage bindings, 64 lanes and 16 MiB buffers".into(),
            );
        }
        let errors = device.push_error_scope(ErrorFilter::Validation);
        let entries: [_; 9] = std::array::from_fn(|i| BindGroupLayoutEntry {
            binding: i as u32,
            visibility: ShaderStages::COMPUTE,
            ty: BindingType::Buffer {
                ty: if i == 0 {
                    BufferBindingType::Uniform
                } else {
                    BufferBindingType::Storage {
                        read_only: matches!(i, 1 | 2 | 7 | 8),
                    }
                },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        });
        let label = Some("Ecotope placement");
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label,
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = |source: &'static str| {
            device.create_shader_module(ShaderModuleDescriptor {
                label,
                source: ShaderSource::Wgsl(source.into()),
            })
        };
        let kernel = |module: &ShaderModule, name: &str, layout: Option<&PipelineLayout>| {
            device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(name),
                module,
                entry_point: Some(name),
                layout,
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let module = shader(include_str!(concat!(env!("OUT_DIR"), "/placement.wgsl")));
        let placement = ["candidates", "qualify", "space_odd", "space_even", "commit"]
            .map(|name| kernel(&module, name, Some(&pipeline_layout)));
        let [vacate, number] =
            ["vacate", "number"].map(|name| kernel(&module, name, Some(&pipeline_layout)));
        let alone = |module: &ShaderModule, name: &str| {
            let pipeline = kernel(module, name, None);
            let layout = pipeline.get_bind_group_layout(0);
            Kernel { pipeline, layout }
        };
        let module = shader(include_str!(concat!(env!("OUT_DIR"), "/ground.wgsl")));
        let [grid, mask] = ["grid", "mask"].map(|name| alone(&module, name));
        let module = shader(include_str!(concat!(env!("OUT_DIR"), "/exclude.wgsl")));
        let [link, exclude, settle] =
            ["link", "exclude", "settle"].map(|name| alone(&module, name));
        let module = shader(include_str!(concat!(env!("OUT_DIR"), "/gather.wgsl")));
        let [count, scatter] = ["count", "scatter"].map(|name| alone(&module, name));
        let coverage = kernel(
            &shader(include_str!(concat!(env!("OUT_DIR"), "/coverage.wgsl"))),
            "coverage",
            None,
        );
        if let Some(e) = futures_lite::future::block_on(errors.pop()) {
            return Err(format!("Cannot prepare GPU placement: {e}"));
        }
        Ok(Self {
            layout,
            vacate,
            number,
            placement,
            grid,
            mask,
            link,
            exclude,
            settle,
            count,
            scatter,
            coverage,
        })
    }
}

#[derive(Clone)]
pub(crate) struct Engine {
    compute: Compute,
    kernels: Arc<Result<Kernels, String>>,
}

impl Engine {
    pub(crate) fn get() -> Result<Self, String> {
        let renderer = RENDERER.read().unwrap().clone();
        let compute = renderer
            .map_or_else(Compute::headless, Ok)
            .map_err(|e| format!("Cannot place Ecotopes without GPU compute: {e}"))?;
        let kernels = compute.pipeline(Kernels::new);
        kernels.as_ref().as_ref().map_err(Clone::clone)?;
        Ok(Self { compute, kernels })
    }

    fn k(&self) -> &Kernels {
        self.kernels.as_ref().as_ref().unwrap()
    }

    pub(crate) fn compute(&self) -> &Compute {
        &self.compute
    }

    fn device(&self) -> &Device {
        self.compute.device()
    }

    fn terrain(&self) -> Result<Arc<Result<procgena_terrain_gpu::Generator, String>>, String> {
        let terrain = self.compute.pipeline(procgena_terrain_gpu::Generator::new);
        terrain.as_ref().as_ref().map_err(Clone::clone)?;
        Ok(terrain)
    }

    fn encoder(&self) -> CommandEncoder {
        self.device().create_command_encoder(&Default::default())
    }

    /// Submits `encoder`'s commands and reads each of `slices`: a buffer, and
    /// the offset and size in bytes of the part to read.
    fn read(
        &self,
        encoder: CommandEncoder,
        slices: &[(&Buffer, u64, u64)],
    ) -> Result<Vec<Vec<u8>>, String> {
        #[cfg(test)]
        WAITS.set(WAITS.get() + 1);
        self.compute.read_slices(encoder, slices)
    }

    /// Submits `encoder`'s commands, waits for them and starts a new encoder
    /// in its place.
    fn finish(&self, encoder: &mut CommandEncoder) -> Result<(), String> {
        #[cfg(test)]
        WAITS.set(WAITS.get() + 1);
        let commands = std::mem::replace(encoder, self.encoder()).finish();
        let submission = self.compute.queue().submit([commands]);
        self.device()
            .poll(PollType::Wait {
                submission_index: Some(submission),
                timeout: None,
            })
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn uniform<T: Pod>(&self, label: &str, value: &T) -> Buffer {
        self.device()
            .create_buffer_init(&util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::bytes_of(value),
                usage: BufferUsages::UNIFORM,
            })
    }

    /// The most bytes a shader can read from one buffer.
    pub(crate) fn most_bound(&self) -> u64 {
        let limits = self.device().limits();
        limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size)
    }

    fn upload<T: Pod>(&self, label: &str, data: &[T]) -> Result<Buffer, String> {
        if data.is_empty() || size_of_val(data) as u64 > self.most_bound() {
            return Err(format!("{label} outside placement buffer limits"));
        }
        Ok(self
            .device()
            .create_buffer_init(&util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(data),
                usage: BufferUsages::STORAGE,
            }))
    }

    fn output(&self, label: &str, bytes: u64) -> Buffer {
        self.device().create_buffer(&BufferDescriptor {
            label: Some(label),
            size: bytes,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn bind(&self, layout: &BindGroupLayout, buffers: &[&Buffer]) -> BindGroup {
        self.device().create_bind_group(&BindGroupDescriptor {
            label: Some("Placement"),
            layout,
            entries: &buffers
                .iter()
                .enumerate()
                .map(|(i, b)| BindGroupEntry {
                    binding: i as u32,
                    resource: b.as_entire_binding(),
                })
                .collect::<Vec<_>>(),
        })
    }
}
