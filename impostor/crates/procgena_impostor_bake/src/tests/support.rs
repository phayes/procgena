//! Devices, uploads, readbacks and atlas fixtures for the GPU tests.

use futures_lite::future::block_on;
use wgpu::{
    Buffer, BufferDescriptor, BufferUsages, Device, Extent3d, MapMode, PollType, Queue, Texture,
    TextureUsages,
};

use crate::{BakeConfig, Finisher};

/// A device on the default adapter, with `features` if it has them.
pub fn device(features: wgpu::Features) -> (Device, Queue) {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).expect("a GPU adapter");
    let descriptor = wgpu::DeviceDescriptor {
        required_features: adapter.features() & features,
        ..Default::default()
    };
    block_on(adapter.request_device(&descriptor)).expect("a GPU device")
}

/// Blocks until the device is idle.
pub fn wait(device: &Device) {
    device
        .poll(PollType::wait_indefinitely())
        .expect("device poll");
}

/// The bytes of `buffer`, which must have [`BufferUsages::COPY_SRC`].
pub fn read_buffer(device: &Device, queue: &Queue, buffer: &Buffer) -> Vec<u8> {
    let staging = device.create_buffer(&BufferDescriptor {
        label: Some("Test readback"),
        size: buffer.size(),
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(buffer, 0, &staging, 0, buffer.size());
    queue.submit([encoder.finish()]);
    staging.map_async(MapMode::Read, .., |result| result.expect("map"));
    wait(device);
    let bytes = staging.get_mapped_range(..).expect("mapped").to_vec();
    staging.unmap();
    bytes
}

/// The texels of mip level `level` of `texture`, an RGBA8 texture with
/// [`TextureUsages::COPY_SRC`], row after row with no padding.
pub fn read_texture(device: &Device, queue: &Queue, texture: &Texture, level: u32) -> Vec<u8> {
    let size = texture
        .size()
        .mip_level_size(level, wgpu::TextureDimension::D2);
    let row = size.width * 4;
    let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let staging = device.create_buffer(&BufferDescriptor {
        label: Some("Test texture readback"),
        size: u64::from(padded * size.height),
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut source = texture.as_image_copy();
    source.mip_level = level;
    encoder.copy_texture_to_buffer(
        source,
        wgpu::TexelCopyBufferInfo {
            buffer: &staging,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: None,
            },
        },
        size,
    );
    queue.submit([encoder.finish()]);
    staging.map_async(MapMode::Read, .., |result| result.expect("map"));
    wait(device);
    let mapped = staging.get_mapped_range(..).expect("mapped");
    let texels = mapped
        .chunks(padded as usize)
        .flat_map(|line| &line[..row as usize])
        .copied()
        .collect();
    drop(mapped);
    staging.unmap();
    texels
}

/// The first-level textures of `config`, which must have one sample per
/// texel, filled with `albedo` and `normal`.
pub fn upload_first(
    device: &Device,
    queue: &Queue,
    config: &BakeConfig,
    albedo: &[u8],
    normal: &[u8],
) -> [Texture; 2] {
    let size = config.atlas_size();
    let mut descriptors = config.first_level_descriptors().into_iter();
    [albedo, normal].map(|texels| {
        let mut descriptor = descriptors.next().expect("two descriptors");
        descriptor.usage |= TextureUsages::COPY_DST;
        let texture = device.create_texture(&descriptor);
        queue.write_texture(
            texture.as_image_copy(),
            texels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size * 4),
                rows_per_image: None,
            },
            Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
        );
        texture
    })
}

/// The destination textures of `config`.
pub fn destination(device: &Device, config: &BakeConfig) -> [Texture; 2] {
    config
        .destination_descriptors()
        .map(|descriptor| device.create_texture(&descriptor))
}

/// Every level of a finished impostor, read back.
pub struct Finished {
    /// Colour, then normal and depth, per level, full size first.
    pub levels: Vec<[Vec<u8>; 2]>,
    /// Per full-size texel, where the finisher filled it from: `y << 16 | x`
    /// within its view, or `u32::MAX`.
    pub sources: Vec<u32>,
}

/// Finishes `first` with `finisher` and reads every level back.
pub fn finish(
    device: &Device,
    queue: &Queue,
    finisher: &Finisher,
    first: [&Texture; 2],
) -> Finished {
    let destination = destination(device, finisher.config());
    let mut encoder = device.create_command_encoder(&Default::default());
    finisher
        .encode(device, &mut encoder, first, destination.each_ref())
        .expect("finishing");
    queue.submit([encoder.finish()]);
    let levels = (0..finisher.config().levels())
        .map(|level| {
            destination
                .each_ref()
                .map(|texture| read_texture(device, queue, texture, level))
        })
        .collect();
    let sources = bytemuck::cast_slice(&read_buffer(device, queue, finisher.sources())).to_vec();
    Finished { levels, sources }
}

/// The PCG hash, as `test_pattern.wesl` has it.
pub fn hash(value: u32) -> u32 {
    let state = value.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277_803_737);
    (word >> 22) ^ word
}

/// What one view of a fixture holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Nothing.
    Empty,
    /// Every texel, opaque.
    Full,
    /// Thin lines: a row, a column and a diagonal, one texel wide.
    Lines,
    /// A disc, opaque inside and partly covered at its edge.
    Disc,
    /// One opaque texel near a corner.
    Dot,
    /// Scattered texels, some opaque and some partly covered.
    Scatter,
}

/// The shapes fixtures cycle through, view by view.
pub const SHAPES: [Shape; 6] = [
    Shape::Disc,
    Shape::Empty,
    Shape::Lines,
    Shape::Full,
    Shape::Scatter,
    Shape::Dot,
];

/// A first level of `frames × frames` views of `view` texels, each view
/// holding the next shape of [`SHAPES`], in random colours and normals.
///
/// Partly covered texels have alpha from `faint` up: 128 keeps them at or
/// above a cut-off of 0.5, and 1 lets some fall below it.
pub fn fixture(frames: u32, view: u32, faint: u8) -> (Vec<u8>, Vec<u8>) {
    let size = frames * view;
    let mut albedo = vec![0u8; (size * size * 4) as usize];
    let mut normal = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let cell = (y / view) * frames + x / view;
            let shape = SHAPES[cell as usize % SHAPES.len()];
            let (lx, ly) = (x % view, y % view);
            let random = |salt: u32| hash(x + 4096 * y + (salt << 24));
            let partial = faint + (random(9) % (255 - u32::from(faint))) as u8;
            let alpha = match shape {
                Shape::Empty => 0,
                Shape::Full => 255,
                Shape::Lines => {
                    let on = ly == view / 3 || lx == view / 2 || lx == ly;
                    if on { 255 } else { 0 }
                }
                Shape::Disc => {
                    let centre = view as f32 / 2.0;
                    let radius = view as f32 / 3.0;
                    let distance = (lx as f32 + 0.5 - centre).hypot(ly as f32 + 0.5 - centre);
                    if distance < radius - 1.0 {
                        255
                    } else if distance < radius + 1.0 {
                        partial
                    } else {
                        0
                    }
                }
                Shape::Dot => {
                    if lx == view.saturating_sub(2) && ly == 1.min(view - 1) {
                        255
                    } else {
                        0
                    }
                }
                Shape::Scatter => match random(8) % 23 {
                    0 => 255,
                    1 => partial,
                    _ => 0,
                },
            };
            if alpha == 0 {
                continue;
            }
            let t = ((y * size + x) * 4) as usize;
            albedo[t..t + 4].copy_from_slice(&[
                random(1) as u8,
                random(2) as u8,
                random(3) as u8,
                alpha,
            ]);
            normal[t..t + 4].copy_from_slice(&[
                random(4) as u8,
                random(5) as u8,
                128 + (random(6) % 128) as u8,
                random(7) as u8,
            ]);
        }
    }
    (albedo, normal)
}

/// Draws `test_pattern.wesl`'s two layers into first-level textures for
/// `config`, which must have 4 samples per texel and 4 × 4 views of 16
/// texels: colour, normal and depth, and with `material` the material too.
pub fn draw_pattern(
    device: &Device,
    queue: &Queue,
    config: &BakeConfig,
    material: bool,
) -> Vec<Texture> {
    let mut descriptors = config.first_level_descriptors().to_vec();
    if material {
        let [first, _] = config.material_descriptors().expect("views that halve");
        descriptors.push(first);
    }
    let first: Vec<Texture> = descriptors
        .iter()
        .map(|d| device.create_texture(d))
        .collect();
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Test pattern"),
        source: wgpu::ShaderSource::Wgsl(linked_wgsl!("test_pattern").into()),
    });
    let targets: Vec<Option<wgpu::ColorTargetState>> =
        descriptors.iter().map(|d| Some(d.format.into())).collect();
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Test pattern"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("screen"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some(if material {
                "pattern_with_material"
            } else {
                "pattern"
            }),
            targets: &targets,
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState {
            count: 4,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    });
    let views: Vec<wgpu::TextureView> = first
        .iter()
        .map(|t| t.create_view(&Default::default()))
        .collect();
    let mut encoder = device.create_command_encoder(&Default::default());
    let attachments: Vec<Option<wgpu::RenderPassColorAttachment>> = views
        .iter()
        .map(|view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })
        })
        .collect();
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Test pattern"),
        color_attachments: &attachments,
        ..Default::default()
    });
    pass.set_pipeline(&pipeline);
    pass.draw(0..3, 0..2);
    drop(pass);
    queue.submit([encoder.finish()]);
    first
}

/// A binding of a test entry point: a storage buffer of inputs, a storage
/// buffer for outputs of the given size in bytes, a uniform buffer, a
/// texture or a sampler.
pub enum Binding<'a> {
    Input(&'a [u8]),
    Output(u64),
    Uniform(&'a Buffer),
    Texture(&'a Texture),
    Sampler(&'a wgpu::Sampler),
}

/// Runs entry point `entry` of the `test_surface` module in `workgroups`
/// workgroups, with `bindings` at their binding numbers in group 0, and
/// returns the bytes of the output buffer.
pub fn run_test_surface(
    device: &Device,
    queue: &Queue,
    entry: &str,
    workgroups: u32,
    bindings: &[(u32, Binding)],
) -> Vec<u8> {
    use wgpu::util::DeviceExt;

    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Surface test"),
        source: wgpu::ShaderSource::Wgsl(linked_wgsl!("test_surface").into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("Surface test"),
        layout: None,
        module: &module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    });

    // The buffers and views behind each binding.
    let buffers: Vec<Option<Buffer>> = bindings
        .iter()
        .map(|(_, binding)| match binding {
            Binding::Input(bytes) => Some(device.create_buffer_init(
                &wgpu::util::BufferInitDescriptor {
                    label: Some("Surface test input"),
                    contents: bytes,
                    usage: BufferUsages::STORAGE,
                },
            )),
            Binding::Output(size) => Some(device.create_buffer(&BufferDescriptor {
                label: Some("Surface test output"),
                size: *size,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            })),
            _ => None,
        })
        .collect();
    let views: Vec<Option<wgpu::TextureView>> = bindings
        .iter()
        .map(|(_, binding)| match binding {
            Binding::Texture(texture) => Some(texture.create_view(&Default::default())),
            _ => None,
        })
        .collect();
    let entries: Vec<wgpu::BindGroupEntry> = bindings
        .iter()
        .enumerate()
        .map(|(i, (number, binding))| wgpu::BindGroupEntry {
            binding: *number,
            resource: match binding {
                Binding::Input(_) | Binding::Output(_) => {
                    buffers[i].as_ref().expect("a buffer").as_entire_binding()
                }
                Binding::Uniform(buffer) => buffer.as_entire_binding(),
                Binding::Texture(_) => {
                    wgpu::BindingResource::TextureView(views[i].as_ref().expect("a view"))
                }
                Binding::Sampler(sampler) => wgpu::BindingResource::Sampler(sampler),
            },
        })
        .collect();
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Surface test"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    });

    // Run it and read the output back.
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut pass = encoder.begin_compute_pass(&Default::default());
    pass.set_pipeline(&pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(workgroups, 1, 1);
    drop(pass);
    queue.submit([encoder.finish()]);
    let output = bindings
        .iter()
        .position(|(_, binding)| matches!(binding, Binding::Output(_)))
        .expect("an output binding");
    read_buffer(device, queue, buffers[output].as_ref().expect("a buffer"))
}

/// The largest difference between matching bytes of `a` and `b`.
pub fn max_difference(a: &[u8], b: &[u8]) -> u8 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0)
}
