use bytemuck::Pod;
use wgpu::{Buffer, BufferUsages as U, ComputePass, Device, util::DeviceExt};

pub(crate) fn upload<T: Pod>(d: &Device, label: &str, data: &[T]) -> Buffer {
    if data.is_empty() {
        return storage(d, label, size_of::<T>() as u64, U::empty());
    }
    d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        usage: U::STORAGE,
        contents: bytemuck::cast_slice(data),
    })
}

pub(crate) fn storage(d: &Device, label: &str, size: u64, usage: U) -> Buffer {
    d.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | U::STORAGE,
        mapped_at_creation: false,
    })
}

#[derive(Clone)]
pub(crate) struct Kernel(wgpu::ComputePipeline);
impl Kernel {
    pub(crate) fn new(d: &Device, name: &'static str, src: &'static str) -> Self {
        let label = Some(name);
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label,
            source: wgpu::ShaderSource::Wgsl(src.into()),
        });
        Self(d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label,
            module: &module,
            entry_point: None,
            layout: None,
            cache: None,
            compilation_options: wgpu::PipelineCompilationOptions {
                zero_initialize_workgroup_memory: true,
                ..Default::default()
            },
        }))
    }

    pub(crate) fn bind(&self, d: &Device, bindings: &[(u32, &Buffer)]) -> Dispatch {
        let whole = bindings
            .iter()
            .map(|&(i, buffer)| (i, buffer, buffer.size()));
        self.bind_sized(d, &whole.collect::<Vec<_>>())
    }

    /// Binds each buffer from its start up to the supplied byte count.
    /// Shader array lengths reflect only the bound range.
    pub(crate) fn bind_sized(&self, d: &Device, bindings: &[(u32, &Buffer, u64)]) -> Dispatch {
        let entries: Vec<_> = bindings
            .iter()
            .map(|&(binding, buffer, bytes)| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(bytes),
                }),
            })
            .collect();
        let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.0.get_bind_group_layout(0),
            entries: &entries,
        });
        Dispatch(self.0.clone(), group)
    }
}

pub(crate) struct Dispatch(wgpu::ComputePipeline, wgpu::BindGroup);
impl Dispatch {
    pub(crate) fn run(&self, pass: &mut ComputePass<'_>, groups: u32) {
        pass.set_pipeline(&self.0);
        pass.set_bind_group(0, &self.1, &[]);
        pass.dispatch_workgroups(groups, 1, 1);
    }
}

/// Everything in `buffer`, waiting for the GPU.
#[cfg(test)]
pub(crate) fn read_all<T: Pod>(d: &Device, queue: &wgpu::Queue, buffer: &Buffer) -> Vec<T> {
    let staging = d.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: buffer.size(),
        usage: U::COPY_DST | U::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = d.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(buffer, 0, &staging, 0, buffer.size());
    queue.submit([encoder.finish()]);
    staging
        .slice(..)
        .map_async(wgpu::MapMode::Read, |mapped| mapped.unwrap());
    d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    bytemuck::cast_slice(&staging.get_mapped_range(..).unwrap()).to_vec()
}

macro_rules! kernels {
    ($($entry:ident),+ $(,)?) => {
        /// The text of every shader that builds terrain on the GPU. Hash it
        /// into the key of anything made from those shaders, so that
        /// editing one makes the old result stale.
        pub const SHADERS: &[&str] =
            &[$(include_str!(concat!(env!("OUT_DIR"), "/", stringify!($entry), ".wgsl")),)+];
        pub(crate) struct Kernels { $(pub $entry: Kernel,)+ }
        impl Kernels {
            pub(crate) fn new(device: &Device) -> Self {
                Self {
                    $($entry: Kernel::new(device, stringify!($entry),
                        include_str!(concat!(env!("OUT_DIR"), "/", stringify!($entry), ".wgsl"))),)+
                }
            }
        }
        #[cfg(test)]
        #[test]
        fn linked_kernels_validate_on_renderer_naga() {
            $({
                let src=include_str!(concat!(env!("OUT_DIR"), "/", stringify!($entry), ".wgsl"));
                let m=naga::front::wgsl::parse_str(src)
                    .unwrap_or_else(|e|panic!("{}\n{}",stringify!($entry),e.emit_to_string(src)));
                assert_eq!(m.entry_points.len(),1);
                naga::valid::Validator::new(naga::valid::ValidationFlags::all(),naga::valid::Capabilities::empty())
                    .validate(&m).unwrap_or_else(|e|panic!("{}\n{}",stringify!($entry),e.emit_to_string(src)));
            })+
        }
    }
}
kernels!(
    edge_ends,
    edge_profile,
    sample_field,
    sample_blended,
    carve,
    survey_labels,
    survey_natural,
    pick_mapped,
    claim_mapped,
    capture_stream,
    contracts,
    gather,
    seed_grid,
    build,
    validate,
    validate_slot,
    begin_tile,
    advance,
    audit,
    publish,
    index_ground,
    query,
    query_run,
    project_landform,
    classify_cells,
    tag_faces,
    tag_vertices,
    tag_points
);
