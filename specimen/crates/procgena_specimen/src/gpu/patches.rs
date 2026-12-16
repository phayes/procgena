//! Common native transport for generators using the Studio patch format.
//! Growth owns all live counts. Native clients read a query prefix, or
//! request a second pass with exactly the live indexed mesh capacities.
use super::Compute;
use wgpu::{Buffer, BufferUsages as U, CommandEncoder, ComputePipeline, Device, util::DeviceExt};

/// Device-specific pipelines are cached by the generator's program type.
pub trait Program: Send + Sync + 'static {
    /// The shader containing the patch planner.
    const GROWTH: &'static str;
    /// The planning entry point.
    const PLAN: &'static str;
    /// The shader producing indexed geometry.
    const MESH: &'static str;
    /// The geometry entry point.
    const EMIT: &'static str;
    /// Vertex stride in bytes.
    const STRIDE: u64;
    /// Whether a final pass named `compact` removes degenerate faces.
    const COMPACT: bool = false;
    /// Number of geometry invocations, dispatched in groups of 64.
    fn invocations(patches: u32, vertices: u32) -> u32;
}

/// Device reservations for one call to a planner.
pub struct Request<'a> {
    /// Packed authored data and seed.
    pub controls: &'a [[f32; 4]],
    /// Maximum number of patches.
    pub patches: u32,
    /// Maximum number of vec4 profile words.
    pub words: u32,
    /// Maximum number of emitted triangles.
    pub triangles: u32,
    /// Number of query words to return without tessellation.
    pub prefix_words: u32,
}

/// The committed output, in the generator's own vertex layout.
#[derive(Default)]
pub struct Output {
    /// The query data, or its first word for a geometry request.
    pub prefix: Vec<u8>,
    /// Active surface patches, in emission order.
    pub headers: Vec<[u32; 8]>,
    /// Live vertex bytes.
    pub vertices: Vec<u8>,
    /// Live triangle indices.
    pub indices: Vec<u32>,
}

struct Pipelines<S> {
    shader: std::marker::PhantomData<S>,
    growth: ComputePipeline,
    mesh: ComputePipeline,
    compact: Option<ComputePipeline>,
}

impl<S: Program> Pipelines<S> {
    fn new(device: &Device) -> Self {
        let pipeline = |code: &'static str, name: &str| {
            let label = Some(name);
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label,
                source: wgpu::ShaderSource::Wgsl(code.into()),
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label,
                module: &module,
                layout: None,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            shader: std::marker::PhantomData,
            growth: pipeline(S::GROWTH, S::PLAN),
            mesh: pipeline(S::MESH, S::EMIT),
            compact: S::COMPACT.then(|| pipeline(S::MESH, "compact")),
        }
    }
}

fn dispatch(
    device: &Device,
    encoder: &mut CommandEncoder,
    pipeline: &ComputePipeline,
    buffers: &[(u32, &Buffer)],
    groups: u32,
) {
    let entries = buffers
        .iter()
        .map(|&(binding, buffer)| wgpu::BindGroupEntry {
            binding,
            resource: buffer.as_entire_binding(),
        })
        .collect::<Vec<_>>();
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Cluster"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    });
    let mut pass = encoder.begin_compute_pass(&Default::default());
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(groups, 1, 1);
}

/// Dispatch the growth pass, optionally followed by an indexed mesh.
///
/// # Errors
/// Returns capacity, address or readback failures.
pub fn run<S: Program>(gpu: &Compute, req: Request<'_>, geometry: bool) -> Result<Output, String> {
    let d = gpu.device();
    let limit = d
        .limits()
        .max_storage_buffer_binding_size
        .min(d.limits().max_buffer_size);
    let reserve = |size: u64| {
        if size > limit {
            return Err("Surface exceeds GPU buffer capacity".to_string());
        }
        Ok(d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Surface"),
            size: size.max(16),
            usage: U::STORAGE | U::COPY_SRC,
            mapped_at_creation: false,
        }))
    };
    let input = |bytes: &[u8]| {
        d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Surface"),
            contents: bytes,
            usage: U::STORAGE | U::COPY_SRC,
        })
    };
    if req.triangles > u32::MAX / 3 || std::mem::size_of_val(req.controls) as u64 > limit {
        return Err("Surface controls or index reservation exceed GPU capacity".into());
    }
    let controls = input(bytemuck::cast_slice(req.controls));
    let headers = reserve((u64::from(req.patches) + 1) * 32)?;
    let profiles = reserve(u64::from(req.words) * 16)?;
    let args = input(bytemuck::cast_slice(&[req.triangles * 3, 1, 0, 0]));
    let pipes = gpu.pipeline(Pipelines::<S>::new);
    let mut encoder = d.create_command_encoder(&Default::default());
    dispatch(
        d,
        &mut encoder,
        &pipes.growth,
        &[(0, &controls), (1, &headers), (2, &profiles), (3, &args)],
        1,
    );
    let prefix = if geometry {
        16
    } else {
        u64::from(req.prefix_words) * 16
    };
    let mut result = gpu.read_slices(
        encoder,
        &[(&profiles, 0, prefix), (&args, 0, 4), (&headers, 4, 4)],
    )?;
    let rows = bytemuck::cast_slice::<_, [f32; 4]>(&result[0]);
    if !geometry {
        return Ok(Output {
            prefix: result.swap_remove(0),
            ..Default::default()
        });
    }
    let scalar = |v: &[u8]| bytemuck::pod_read_unaligned::<u32>(&v[..4]);
    let ni = scalar(&result[1]);
    let np = scalar(&result[2]);
    let nv = rows[0][3] as u32;
    if ni == 0 && nv == 0 {
        return Ok(Output::default());
    }
    if ni == 0
        || np == 0
        || np > req.patches
        || ni > req.triangles * 3
        || S::invocations(np, nv).div_ceil(64) > d.limits().max_compute_workgroups_per_dimension
    {
        return Err("Surface patch reservation exceeded".into());
    }
    let vertices = reserve(u64::from(nv) * S::STRIDE)?;
    let indices = reserve(u64::from(ni) * 4)?;
    let mut encoder = d.create_command_encoder(&Default::default());
    dispatch(
        d,
        &mut encoder,
        &pipes.mesh,
        &[(0, &headers), (1, &profiles), (2, &vertices), (3, &indices)],
        S::invocations(np, nv).div_ceil(64),
    );
    if let Some(compact) = &pipes.compact {
        dispatch(d, &mut encoder, compact, &[(3, &indices), (4, &args)], 1);
    }
    let mut bytes = gpu.read_slices(
        encoder,
        &[
            (&vertices, 0, vertices.size()),
            (&indices, 0, indices.size()),
            (&args, 0, 4),
            (&headers, 32, u64::from(np) * 32),
        ],
    )?;
    let n = scalar(&bytes[2]) as usize;
    if n > ni as usize {
        return Err("Invalid surface index count".into());
    }
    let headers = bytemuck::cast_slice(&bytes[3]).to_vec();
    let indices = bytemuck::cast_slice(&bytes[1][..n * 4]).to_vec();
    Ok(Output {
        headers,
        vertices: bytes.swap_remove(0),
        indices,
        prefix: result.swap_remove(0),
    })
}
