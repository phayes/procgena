use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use wgpu::util::DeviceExt;
use wgpu::{
    BindGroupEntry, Buffer, BufferBinding, BufferDescriptor, BufferUsages, CommandEncoder,
    ComputePipeline, ComputePipelineDescriptor, Device, MapMode, ShaderModuleDescriptor,
    ShaderSource,
};

use crate::error::{BakeError, within};
use crate::shader_constants::{LINE, NONE};

/// Bytes in a measured sphere's buffer: the centre's x, y and z, then the
/// radius, each an `f32`.
pub const SPHERE_BYTES: u64 = 16;

/// Measures the sphere an impostor is framed by, on the GPU: centred on the
/// middle of the mesh's bounds, and reaching its farthest live vertex.
///
/// Build one per device and reuse it.
pub struct Measurer {
    pipeline: ComputePipeline,
}

/// The vertex buffer of a mesh to measure.
#[derive(Clone, Copy, Debug)]
pub struct Vertices<'a> {
    /// The vertices, with [`BufferUsages::STORAGE`]. Every whole vertex it
    /// holds counts as stored.
    pub buffer: &'a Buffer,
    /// Bytes from one vertex to the next. A multiple of 4.
    pub stride: u64,
    /// Bytes from a vertex's start to its position, three `f32`. A multiple
    /// of 4, with the position inside the stride.
    pub position_offset: u64,
}

/// A mesh's axis-aligned bounds, whose middle is the sphere's centre.
#[derive(Clone, Copy, Debug)]
pub enum Bounds<'a> {
    /// Bounds known on the CPU.
    Box {
        /// The smallest x, y and z.
        min: Vec3,
        /// The largest x, y and z.
        max: Vec3,
    },
    /// Bounds in a buffer with [`BufferUsages::STORAGE`], as six order-preserving
    /// `u32` keys from `offset` (a multiple of 4): the negated minimum's x,
    /// y and z, then the maximum's. Each key is nibe's ordered encoding of
    /// an `f32`, the encoding `procgena_gpu` writes its bounds with.
    Ordered {
        /// The buffer that holds the keys.
        buffer: &'a Buffer,
        /// Bytes before the first key.
        offset: u64,
    },
}

/// A live vertex count kept on the GPU, such as the count a generator
/// writes into its indirect draw arguments.
#[derive(Clone, Copy, Debug)]
pub struct LiveCount<'a> {
    /// The buffer that holds the count, with [`BufferUsages::STORAGE`].
    pub buffer: &'a Buffer,
    /// Bytes before the count, a `u32`. A multiple of 4.
    pub offset: u64,
}

/// A measured sphere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sphere {
    /// The centre.
    pub centre: Vec3,
    /// The radius, above 0.
    pub radius: f32,
}

impl Sphere {
    /// The sphere in a measured buffer's four values: the centre's x, y and
    /// z, then the radius.
    ///
    /// # Errors
    ///
    /// [`BakeError::Sphere`] if any value isn't finite, or the radius isn't
    /// above 0.
    pub fn from_values(values: [f32; 4]) -> Result<Self, BakeError> {
        let [x, y, z, radius] = values;
        if values.iter().all(|value| value.is_finite()) && radius > 0.0 {
            Ok(Self {
                centre: Vec3::new(x, y, z),
                radius,
            })
        } else {
            Err(BakeError::Sphere(values))
        }
    }
}

/// Where things are in the bound buffers, in words, as `measure.wesl`'s
/// `Layout`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LayoutUniform {
    stride: u32,
    position: u32,
    stored: u32,
    live: u32,
    bounds: u32,
    padding: [u32; 3],
}

impl Measurer {
    /// Builds the measuring pipeline on `device`.
    ///
    /// # Errors
    ///
    /// [`BakeError::OverLimit`] if the device can't bind four storage
    /// buffers to one compute shader.
    pub fn new(device: &Device) -> Result<Self, BakeError> {
        within(
            "storage buffers per shader stage",
            4,
            device.limits().max_storage_buffers_per_shader_stage.into(),
        )?;
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Impostor sphere"),
            source: ShaderSource::Wgsl(linked_wgsl!("measure").into()),
        });
        let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some("Impostor sphere"),
            layout: None,
            module: &module,
            entry_point: Some("measure"),
            compilation_options: Default::default(),
            cache: None,
        });
        Ok(Self { pipeline })
    }

    /// Records the measuring of a mesh into `encoder`, and returns the
    /// buffer the sphere is written to: [`SPHERE_BYTES`] bytes holding the
    /// centre's x, y and z, then the radius, each an `f32`. The buffer can
    /// be bound as a uniform or as storage, and copied from.
    ///
    /// The centre is the middle of `bounds`. The radius reaches the farthest
    /// of the first `live` vertices of `vertices`, or of every stored vertex
    /// without `live`; a live count above the stored count reads only the
    /// stored ones.
    ///
    /// When the mesh has no live vertices the radius is 0, and when a
    /// position or bound isn't finite some value isn't finite either.
    /// [`read_sphere`] reports both as errors.
    ///
    /// # Errors
    ///
    /// [`BakeError::Mesh`] for a stride or offset that isn't a multiple of
    /// 4, a position outside the stride, a buffer without
    /// [`BufferUsages::STORAGE`] or too small for what it should hold, or a
    /// vertex buffer with no whole vertex. [`BakeError::OverLimit`] for a
    /// buffer or dispatch over the device's limits. Nothing is recorded
    /// then.
    pub fn encode(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        vertices: Vertices,
        bounds: Bounds,
        live: Option<LiveCount>,
    ) -> Result<Buffer, BakeError> {
        let limits = device.limits();

        // The vertex layout.
        let mesh = |reason: &str| Err(BakeError::Mesh(reason.into()));
        if vertices.stride == 0
            || !vertices.stride.is_multiple_of(4)
            || !vertices.position_offset.is_multiple_of(4)
        {
            return mesh(
                "the stride must be a positive multiple of 4, and the position offset a multiple of 4",
            );
        }
        if vertices.position_offset + 12 > vertices.stride {
            return mesh("the position must lie inside the stride");
        }
        storage_usage("the vertex buffer", vertices.buffer)?;
        let stored = vertices.buffer.size() / vertices.stride;
        if stored == 0 {
            return mesh("the vertex buffer holds no whole vertex");
        }
        let Ok(stored_words) = u32::try_from(stored) else {
            return mesh("the vertex buffer holds more than 2³² vertices");
        };
        let vertex_bytes = stored * vertices.stride;
        within(
            "the vertex buffer, in bytes",
            vertex_bytes,
            limits.max_storage_buffer_binding_size,
        )?;

        // The bounds, uploaded when they come from the CPU.
        let uploaded;
        let (bounds_buffer, bounds_offset) = match bounds {
            Bounds::Box { min, max } => {
                let keys: Vec<u32> = (-min)
                    .to_array()
                    .into_iter()
                    .chain(max.to_array())
                    .map(ordered_key)
                    .collect();
                uploaded = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Impostor mesh bounds"),
                    contents: bytemuck::cast_slice(&keys),
                    usage: BufferUsages::STORAGE,
                });
                (&uploaded, 0)
            }
            Bounds::Ordered { buffer, offset } => {
                word_inside("the bounds buffer", buffer, offset, 24)?;
                (buffer, offset)
            }
        };
        let bounds_bytes = bounds_offset + 24;
        let (live_buffer, live_bytes, live_word) = match live {
            Some(LiveCount { buffer, offset }) => {
                word_inside("the live count buffer", buffer, offset, 4)?;
                (buffer, offset + 4, (offset / 4) as u32)
            }
            // Bound in place of a live count, which the shader then ignores.
            None => (bounds_buffer, bounds_bytes, NONE),
        };
        within(
            "the bounds buffer up to the bounds, in bytes",
            bounds_bytes,
            limits.max_storage_buffer_binding_size,
        )?;
        within(
            "the live count buffer up to the count, in bytes",
            live_bytes,
            limits.max_storage_buffer_binding_size,
        )?;

        // The dispatch: one invocation per stored vertex, spilling into a
        // second dimension past the limit of the first.
        let max = limits.max_compute_workgroups_per_dimension;
        let groups = stored_words.div_ceil(LINE);
        let width = groups.min(max);
        let height = groups.div_ceil(width);
        within(
            "the measuring pass, in workgroup rows",
            height.into(),
            max.into(),
        )?;

        // Record.
        let sphere = device.create_buffer(&BufferDescriptor {
            label: Some("Impostor sphere"),
            size: SPHERE_BYTES,
            usage: BufferUsages::STORAGE
                | BufferUsages::UNIFORM
                | BufferUsages::COPY_SRC
                | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Impostor mesh layout"),
            contents: bytemuck::bytes_of(&LayoutUniform {
                stride: (vertices.stride / 4) as u32,
                position: (vertices.position_offset / 4) as u32,
                stored: stored_words,
                live: live_word,
                bounds: (bounds_offset / 4) as u32,
                padding: [0; 3],
            }),
            usage: BufferUsages::UNIFORM,
        });
        let entries = [
            uniform.as_entire_binding(),
            words(vertices.buffer, vertex_bytes),
            words(bounds_buffer, bounds_bytes),
            words(live_buffer, live_bytes),
            sphere.as_entire_binding(),
        ];
        let entries: Vec<BindGroupEntry> = entries
            .into_iter()
            .enumerate()
            .map(|(binding, resource)| BindGroupEntry {
                binding: binding as u32,
                resource,
            })
            .collect();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        encoder.clear_buffer(&sphere, 0, None);
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(width, height, 1);
        drop(pass);
        Ok(sphere)
    }
}

/// Records a read of the sphere in `sphere`, a buffer [`Measurer::encode`]
/// returned, into `encoder`. Once the encoder's commands have run and the
/// device has been polled, `done` gets the sphere.
///
/// # Errors
///
/// `done` gets [`BakeError::Sphere`] if the mesh had no live vertices or a
/// value that isn't finite, and [`BakeError::Readback`] if mapping the
/// buffer failed.
pub fn read_sphere(
    device: &Device,
    encoder: &mut CommandEncoder,
    sphere: &Buffer,
    done: impl FnOnce(Result<Sphere, BakeError>) + Send + 'static,
) {
    let staging = device.create_buffer(&BufferDescriptor {
        label: Some("Impostor sphere readback"),
        size: SPHERE_BYTES,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_buffer_to_buffer(sphere, 0, &staging, 0, SPHERE_BYTES);
    encoder.map_buffer_on_submit(&staging.clone(), MapMode::Read, .., move |result| {
        let sphere = result
            .map_err(|error| BakeError::Readback(error.to_string()))
            .and_then(|()| {
                let bytes = staging
                    .get_mapped_range(..)
                    .map_err(|error| BakeError::Readback(error.to_string()))?;
                Sphere::from_values(bytemuck::pod_read_unaligned(&bytes))
            });
        done(sphere);
    });
}

/// The order-preserving key of `value`, as nibe's ordered encoding writes
/// it: keys compare as unsigned integers in the order of their values.
pub(crate) fn ordered_key(value: f32) -> u32 {
    let bits = value.to_bits();
    if bits & (1 << 31) != 0 {
        !bits
    } else {
        bits | (1 << 31)
    }
}

/// `Ok` if `buffer` can be bound as storage.
fn storage_usage(which: &str, buffer: &Buffer) -> Result<(), BakeError> {
    if buffer.usage().contains(BufferUsages::STORAGE) {
        Ok(())
    } else {
        Err(BakeError::Mesh(format!("{which} needs storage usage")))
    }
}

/// `Ok` if `buffer` can be bound as storage and holds `bytes` bytes from
/// `offset`, a multiple of 4.
fn word_inside(which: &str, buffer: &Buffer, offset: u64, bytes: u64) -> Result<(), BakeError> {
    storage_usage(which, buffer)?;
    if !offset.is_multiple_of(4) {
        return Err(BakeError::Mesh(format!(
            "{which}'s offset must be a multiple of 4"
        )));
    }
    if offset.saturating_add(bytes) > buffer.size() {
        return Err(BakeError::Mesh(format!("{which} is too small")));
    }
    Ok(())
}

/// The first `bytes` of `buffer`, rounded down to whole words, as a binding.
fn words(buffer: &Buffer, bytes: u64) -> wgpu::BindingResource<'_> {
    wgpu::BindingResource::Buffer(BufferBinding {
        buffer,
        offset: 0,
        size: std::num::NonZeroU64::new(bytes & !3),
    })
}
