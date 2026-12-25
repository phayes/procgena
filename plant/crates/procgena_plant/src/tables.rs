//! Shared placement and wind products. The render path keeps the blue
//! noise, clumps, tuft attractors and gust map resident on its own device.

use procgena_specimen::gpu::Compute;
use wgpu::{
    Buffer, BufferUsages as U, CommandEncoder, ComputePipeline, Device, Queue, util::DeviceExt,
};

/// Gust map dimensions, in texels.
pub const GUST_SIZE: u32 = 256;
const TEXELS: u32 = GUST_SIZE * GUST_SIZE;
const SHADER: &str = concat!(
    include_str!("../../procgena_plant_bevy/src/shaders/crown.wesl"),
    include_str!("../shaders/tables.wesl")
);

fn module(d: &Device) -> wgpu::ShaderModule {
    d.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Plant placement and wind"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    })
}

fn pipeline(d: &Device, m: &wgpu::ShaderModule, name: &str) -> ComputePipeline {
    d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(name),
        module: m,
        layout: None,
        entry_point: Some(name),
        compilation_options: Default::default(),
        cache: None,
    })
}

fn buffer(d: &Device, size: u64) -> Buffer {
    d.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Plant placement and wind"),
        size,
        usage: U::STORAGE | U::COPY_SRC,
        mapped_at_creation: false,
    })
}

fn dispatch(
    d: &Device,
    e: &mut CommandEncoder,
    p: &ComputePipeline,
    bindings: &[(u32, &Buffer)],
    groups: u32,
) {
    let entries: Vec<_> = bindings
        .iter()
        .map(|&(binding, b)| wgpu::BindGroupEntry {
            binding,
            resource: b.as_entire_binding(),
        })
        .collect();
    let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Plant lookup generation"),
        layout: &p.get_bind_group_layout(0),
        entries: &entries,
    });
    let mut pass = e.begin_compute_pass(&Default::default());
    pass.set_pipeline(p);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(groups, 1, 1);
}

fn gust_buffer(d: &Device, e: &mut CommandEncoder, m: &wgpu::ShaderModule) -> Buffer {
    let values = buffer(d, u64::from(TEXELS) * 4);
    let extrema = buffer(d, 8);
    let pixels = buffer(d, u64::from(TEXELS));
    dispatch(
        d,
        e,
        &pipeline(d, m, "gust_values"),
        &[(3, &values), (4, &extrema)],
        TEXELS / 64,
    );
    dispatch(
        d,
        e,
        &pipeline(d, m, "gust_pixels"),
        &[(3, &values), (4, &extrema), (5, &pixels)],
        TEXELS / 256,
    );
    pixels
}

/// Read the same wind map as an R8 image for host asset and mask queries.
///
/// # Errors
/// Reports an unavailable device or a mapping failure.
pub fn gust_pixels() -> Result<Vec<u8>, String> {
    let gpu = Compute::headless()?;
    let d = gpu.device();
    let mut e = d.create_command_encoder(&Default::default());
    let pixels = gust_buffer(d, &mut e, &module(d));
    Ok(gpu.read(e, &[&pixels])?.swap_remove(0))
}

/// Field lookup buffers and the repeating single-channel gust texture.
#[derive(Debug)]
pub struct Tables {
    /// Packed 16-bit coordinates, in progressive blue-noise order.
    pub tile: Buffer,
    /// Four nearest-cell identifiers per word.
    pub clumps: Buffer,
    /// Packed nearest-centre offsets and tuft seed.
    pub tufts: Buffer,
    /// R8 wind noise, ready for linear sampling.
    pub gust: wgpu::TextureView,
}

impl Tables {
    /// Build the shared field data once on the renderer's queue.
    #[must_use]
    pub fn new(d: &Device, q: &Queue) -> Self {
        let m = module(d);
        let mut encoder = d.create_command_encoder(&Default::default());
        let tile = buffer(d, 1024 * 4);
        let clumps = buffer(d, 256 * 256);
        let tufts = buffer(d, 256 * 256 * 4);
        dispatch(
            d,
            &mut encoder,
            &pipeline(d, &m, "blue_noise"),
            &[(0, &tile)],
            1,
        );
        dispatch(
            d,
            &mut encoder,
            &pipeline(d, &m, "features"),
            &[(1, &clumps), (2, &tufts)],
            256,
        );
        let pixels = gust_buffer(d, &mut encoder, &m);
        let size = wgpu::Extent3d {
            width: GUST_SIZE,
            height: GUST_SIZE,
            depth_or_array_layers: 1,
        };
        let texture = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("Plant gust noise"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        encoder.copy_buffer_to_texture(
            wgpu::TexelCopyBufferInfo {
                buffer: &pixels,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(GUST_SIZE),
                    rows_per_image: None,
                },
            },
            texture.as_image_copy(),
            size,
        );
        q.submit([encoder.finish()]);
        let gust = texture.create_view(&Default::default());
        Self {
            tile,
            clumps,
            tufts,
            gust,
        }
    }
}

struct Queries {
    layout: ComputePipeline,
    accent: ComputePipeline,
}

pub(super) fn query(
    gpu: &Compute,
    seed: u32,
    config: [f32; 4],
    accent: Option<f32>,
) -> Result<Vec<[f32; 4]>, String> {
    let count = config[0] as u32;
    if count == 0 {
        return Ok(Vec::new());
    }
    let d = gpu.device();
    if count.div_ceil(64) > d.limits().max_compute_workgroups_per_dimension
        || 16 * u64::from(count) > d.limits().max_storage_buffer_binding_size
    {
        return Err("Plant crown query exceeds the device limit".into());
    }
    let pipes = gpu.pipeline(|device| {
        let m = module(device);
        Queries {
            layout: pipeline(device, &m, "crown_query"),
            accent: pipeline(device, &m, "accent_query"),
        }
    });
    let [n, r, t, s] = config;
    let args = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Crown query"),
        contents: bytemuck::cast_slice(&[
            n,
            r,
            t,
            s,
            f32::from_bits(seed),
            accent.unwrap_or_default(),
            0.,
            0.,
        ]),
        usage: U::UNIFORM,
    });
    let output = buffer(d, 16 * u64::from(count));
    let mut encoder = d.create_command_encoder(&Default::default());
    let pipe = if accent.is_some() {
        &pipes.accent
    } else {
        &pipes.layout
    };
    dispatch(
        d,
        &mut encoder,
        pipe,
        &[(6, &args), (7, &output)],
        count.div_ceil(64),
    );
    let bytes = gpu.read(encoder, &[&output])?;
    Ok(bytemuck::cast_slice(&bytes[0]).to_vec())
}
