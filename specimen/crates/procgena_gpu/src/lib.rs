//! GPU growth and meshing from authored generator options.
//! Only export and conformance tests request a vertex readback.
mod recipe;
pub use recipe::{KINDS, Specimen, asset_library, family, metadata, part, picks_texture};
mod deadwood;
mod flora;
pub mod flora_maps;
pub mod flora_rig;
pub use flora::flora_limits;
mod fruit;
mod mulberry;
mod mushroom;
mod painting;
mod plan;
mod plant;
mod produce;
pub use procgena_flora::Maps;
pub use procgena_fruit::PRODUCE_NOTICE;
pub use produce::{Painter as ProducePainter, map_options as produce_map_options};
mod stone;
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;
include!(concat!(env!("OUT_DIR"), "/dispatch.rs"));
const SHADER: &str = include_str!(concat!(env!("OUT_DIR"), "/generate.wgsl"));
const PLANT_GROWTH: &str = include_str!(concat!(env!("OUT_DIR"), "/plant_growth.wgsl"));
mod shaders;
pub use shaders::kind_shaders;
mod sprigs;
pub use sprigs::{PlacedSprig, Placement, Sprigs};
mod vine;
pub use vine::{
    MAX_VINE_DISCS, MAX_VINE_ROOTS, Painter as VinePainter, VineDisc, VineHost, VineInput,
    VineRoot, map_options as vine_map_options,
};

/// Three successive vertices make one triangle in metres. Part codes are
/// family-local and instance is the ordinal within the original skeleton.
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable, Default)]
#[repr(C)]
pub struct Vertex {
    pub position: [f32; 3],
    pub part: u32,
    pub normal: [f32; 3],
    pub instance: u32,
    pub colour: [f32; 3],
    pub material: u32,
    pub uv: [f32; 2],
    pub padding: [u32; 2],
}
#[derive(Default, Debug, Clone)]
pub struct Materials {
    pub roughness: Option<f32>,
    /// The average roughness of leaves, if they differ from the rest.
    pub leaf_roughness: Option<f32>,
    pub metallic: f32,
    pub translucency: f32,
    pub projection: [f32; 2],
    pub pattern_colour: [f32; 4],
    pub pattern: [f32; 4],
    pub stem_average: [f32; 3],
    pub secondary: Option<String>,
    pub surface: Option<String>,
    pub leaf: Option<String>,
    pub cutoff: f32,
    /// Whether some leaves, flowers or fruit of a tree, shrub or other plant are cards: flat
    /// surfaces that show a picture with its background cut out. Always false for vines and
    /// everything that isn't a plant.
    pub cards: bool,
}

// Shared with generate.wesl and Studio's stage.wgsl. Keep the placement
// separate from the vertices so exports and impostor bakes stay complete.
#[derive(Clone, Copy, Default, Pod, Zeroable)]
#[repr(C)]
struct Bounds {
    extrema: [u32; 6],
    embed_depth: f32,
    /// Metres per native unit, or zero for a specimen without a resting plane.
    embed_scale: f32,
}

impl Bounds {
    fn buffer(self, device: &wgpu::Device) -> wgpu::Buffer {
        use wgpu::BufferUsages as U;
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Specimen bounds and placement"),
            contents: bytemuck::bytes_of(&self),
            usage: U::STORAGE | U::COPY_SRC | U::COPY_DST,
        })
    }
}

pub struct GpuMesh {
    pub vertices: wgpu::Buffer,
    /// Vertex capacity for indirect draws, live count otherwise.
    pub vertex_count: u32,
    pub indirect: Option<wgpu::Buffer>,
    /// Six ordered extrema in metres, then native embed depth and its scale
    /// in metres per unit (two `f32` values). A zero scale means no ground plane.
    pub bounds: wgpu::Buffer,
    pub materials: Materials,
    /// Twigs and leaves stored separately from `vertices`. When present, draw
    /// these sprigs as well as the main mesh to show the whole tree.
    pub sprigs: Option<Sprigs>,
}
/// Local bounds, placement depth and triangle count of a generated mesh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measured {
    /// Minimum x, y and z coordinates in metres relative to the mesh origin.
    pub min: [f32; 3],
    /// Maximum x, y and z coordinates in metres relative to the mesh origin.
    pub max: [f32; 3],
    /// Distance in metres to lower an instance at scale 1 when placing it on the ground.
    /// Zero for specimens without a resting plane. The bounds exclude this offset.
    pub embed: f32,
    /// Total triangles drawn, counting each copy of a sprig and excluding unused space.
    pub triangles: u32,
}

impl Measured {
    /// Returns the axis-aligned dimensions in metres, in x, y, z order.
    pub fn size(&self) -> [f32; 3] {
        std::array::from_fn(|i| self.max[i] - self.min[i])
    }
}

impl GpuMesh {
    /// Requests the mesh bounds, placement depth and triangle count from the GPU.
    /// Record the request after mesh generation, submit `encoder` and poll `device` to
    /// run `done` with the result.
    ///
    /// # Errors
    ///
    /// `done` receives an error if the GPU readback fails, the mesh is empty or generation
    /// exceeded the output capacity.
    pub fn measure(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        done: impl FnOnce(Result<Measured, String>) + Send + 'static,
    ) {
        // For indirect draws, copy the actual vertex count after the bounds.
        // The sprig draw commands come after the main mesh's vertex count.
        const BOUNDS: u64 = size_of::<Bounds>() as u64;
        const DRAWS: u64 = BOUNDS + 4;
        let draws = self.sprigs.as_ref().map(|s| &s.draws);
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Specimen dimensions"),
            size: DRAWS + draws.map_or(0, wgpu::Buffer::size),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_buffer_to_buffer(&self.bounds, 0, &staging, 0, BOUNDS);
        let count = self.vertex_count;
        let indirect = self.indirect.is_some();
        if let Some(args) = &self.indirect {
            encoder.copy_buffer_to_buffer(args, 0, &staging, BOUNDS, 4);
        }
        if let Some(draws) = draws {
            encoder.copy_buffer_to_buffer(draws, 0, &staging, DRAWS, draws.size());
        }
        encoder.map_buffer_on_submit(&staging.clone(), wgpu::MapMode::Read, .., move |result| {
            done(result.map_err(|e| e.to_string()).and_then(|()| {
                let bytes = staging.get_mapped_range(..).map_err(|e| e.to_string())?;
                let bounds: Bounds = bytemuck::pod_read_unaligned(&bytes[..BOUNDS as usize]);
                let live = if indirect {
                    bytemuck::pod_read_unaligned(&bytes[BOUNDS as usize..DRAWS as usize])
                } else {
                    count
                };
                if live == 0 {
                    return Err(
                        "Output exceeded capacity or is empty. Reduce detail or check density."
                            .into(),
                    );
                }
                let sprig_draws: Vec<[u32; 4]> =
                    bytemuck::pod_collect_to_vec(&bytes[DRAWS as usize..]);
                // The first three values encode the negatives of the minima. The last three
                // encode the maxima.
                let decode = |key: u32| {
                    let sign = 1 << 31;
                    f32::from_bits(if key & sign == 0 { !key } else { key ^ sign })
                };
                Ok(Measured {
                    min: std::array::from_fn(|i| -decode(bounds.extrema[i])),
                    max: std::array::from_fn(|i| decode(bounds.extrema[i + 3])),
                    embed: bounds.embed_depth * bounds.embed_scale,
                    triangles: live / 3 + sprigs::triangles(&sprig_draws),
                })
            }));
        });
    }

    /// Returns the mesh vertices for export. Submit the generation commands first.
    /// This call blocks until the GPU finishes copying the data.
    ///
    /// For trees with sprigs, the list starts with the main mesh and includes a
    /// separate copy of the vertices for each placed sprig. Large trees can use
    /// substantial memory.
    ///
    /// # Errors
    ///
    /// Returns an error if the main mesh is empty or the GPU readback fails.
    pub fn read_vertices(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<Vec<Vertex>, String> {
        let (mut vertices, sprigs) = self.read_parts(device, queue)?;
        sprigs::flatten(&sprigs, &mut vertices);
        Ok(vertices)
    }

    /// Returns the vertices of the main mesh, then every kind of sprig with its
    /// places on the tree. Use it to keep the sprigs as shared meshes. The second
    /// list is empty for specimens without sprigs, and a kind that the tree doesn't
    /// use has no placements.
    ///
    /// Submit the generation commands first. This call blocks until the GPU
    /// finishes copying the data.
    ///
    /// # Errors
    ///
    /// Returns an error if the main mesh is empty or the GPU readback fails.
    pub fn read_parts(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<(Vec<Vertex>, Vec<PlacedSprig>), String> {
        // Read back the main mesh and its vertex count before the optional sprig data.
        let sprigs = self.sprigs.as_ref();
        let extra = sprigs.map(|s| [&s.vertices, &s.placements, &s.draws]);
        let mut size = self.vertices.size() + 4;
        let extra = extra.map(|buffers| {
            buffers.map(|buffer| {
                let start = size;
                size += buffer.size();
                (buffer, start)
            })
        });
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Specimen export"),
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(&self.vertices, 0, &staging, 0, self.vertices.size());
        if let Some(args) = &self.indirect {
            encoder.copy_buffer_to_buffer(args, 0, &staging, self.vertices.size(), 4);
        }
        for (buffer, start) in extra.iter().flatten() {
            encoder.copy_buffer_to_buffer(buffer, 0, &staging, *start, buffer.size());
        }
        queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        staging.map_async(wgpu::MapMode::Read, .., move |result| {
            let _ = tx.send(result);
        });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        rx.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let bytes = staging.get_mapped_range(..).map_err(|e| e.to_string())?;
        let part = |start: u64, size: u64| &bytes[start as usize..(start + size) as usize];
        let n = if self.indirect.is_some() {
            bytemuck::pod_read_unaligned(part(self.vertices.size(), 4))
        } else {
            self.vertex_count
        };
        if n == 0 {
            return Err("No surface was generated".into());
        }
        let vertices = bytemuck::cast_slice(&bytes[..n as usize * size_of::<Vertex>()]).to_vec();
        let sprigs = extra.map_or(vec![], |buffers| {
            let [sprig, places, draws] = buffers.map(|(buffer, start)| part(start, buffer.size()));
            sprigs::split(
                &bytemuck::pod_collect_to_vec(sprig),
                &bytemuck::pod_collect_to_vec(places),
                &bytemuck::pod_collect_to_vec(draws),
            )
        });
        Ok((vertices, sprigs))
    }
}

pub struct Generator(
    wgpu::ComputePipeline,
    std::sync::OnceLock<stone::Stones>,
    std::sync::OnceLock<flora::Flora>,
    std::sync::OnceLock<wgpu::ComputePipeline>,
    std::sync::OnceLock<wgpu::ComputePipeline>,
    std::sync::OnceLock<wgpu::ComputePipeline>,
    std::sync::OnceLock<procgena_deadwood::gpu::Planner>,
    produce::Produce,
    std::sync::OnceLock<vine::Vines>,
);

/// Why a vine can't be grown by itself.
const WITHOUT_HOST: &str =
    "A vine needs an object to grow on: grow it over one with Generator::grow_vine";

/// Fails when the flora specimen `spec` names a bark texture, which only
/// [`Generator::encode_flora`] can be given.
fn without_bark_texture(spec: &Specimen) -> Result<(), String> {
    match spec.value["bark_texture"].as_str() {
        Some(name) if !name.is_empty() => Err(format!(
            "This plant names the bark texture {name}: look it up and grow the plant \
             with Generator::encode_flora"
        )),
        _ => Ok(()),
    }
}

fn pipeline(device: &wgpu::Device, entry: &str) -> wgpu::ComputePipeline {
    let label = Some("Procgena specimen");
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label,
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label,
        module: &module,
        layout: None,
        entry_point: Some(entry),
        compilation_options: wgpu::PipelineCompilationOptions {
            constants: CONSTANTS,
            ..Default::default()
        },
        cache: None,
    })
}
impl Generator {
    pub fn new(device: &wgpu::Device) -> Self {
        Self(
            pipeline(device, "generate"),
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
        )
    }

    /// Records the commands that grow `spec` at full detail.
    ///
    /// # Errors
    ///
    /// Fails when `spec`'s options are invalid or its kind is unknown, and
    /// for a flora specimen that names a bark texture: grow that with
    /// [`encode_flora`](Self::encode_flora) and the texture. Fails for a vine
    /// too, which needs an object to grow on: see
    /// [`grow_vine`](Self::grow_vine).
    pub fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        spec: &Specimen,
    ) -> Result<GpuMesh, String> {
        let mut plan = plan::Plan::default();
        match spec.kind {
            "stone" => {
                return self
                    .1
                    .get_or_init(|| stone::Stones::new(device))
                    .encode(device, encoder, spec);
            }
            "flora" => {
                without_bark_texture(spec)?;
                return self.encode_flora(device, encoder, spec, None, false);
            }
            "plant" => plant::plan(spec, &mut plan, false)?,
            "texture" => recipe::texture(spec, &mut plan)?,
            "mushroom" => mushroom::plan(spec, &mut plan, false)?,
            "deadwood" => {
                return deadwood::encode(
                    self.6
                        .get_or_init(|| procgena_deadwood::gpu::Planner::new(device)),
                    device,
                    encoder,
                    spec,
                    false,
                );
            }
            "produce" => return self.7.encode(device, encoder, spec, false),
            "fruit" | "flower" => fruit::plan(spec, &mut plan, false)?,
            "vine" => return Err(WITHOUT_HOST.into()),
            _ => return Err(format!("Unknown kind {}", spec.kind)),
        }
        self.encode_plan(device, encoder, plan)
    }

    /// Records the commands that grow the flora specimen `spec`, at its
    /// lower level when `lower` is set, as [`encode`](Self::encode) and
    /// [`encode_lower`](Self::encode_lower) do.
    ///
    /// `bark` is the texture that the plant's `bark_texture` names, looked
    /// up by the caller, for example in a library; it shapes the trunk's
    /// relief and sets the bark map's size. Pass `None` when it names none
    /// or the texture can't be found; the species bark is used then.
    ///
    /// # Errors
    ///
    /// Fails when `spec` isn't a flora specimen, when its options are
    /// invalid, and when the plant is too large for the device.
    pub fn encode_flora(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        spec: &Specimen,
        bark: Option<&procgena_texture::TextureOptions>,
        lower: bool,
    ) -> Result<GpuMesh, String> {
        self.encode_flora_again(device, encoder, spec, bark, lower, None)
    }

    /// Does the same as [`encode_flora`](Self::encode_flora), in less time if
    /// the plant differs little from `last`, a mesh that was made earlier.
    /// Use it to grow a plant again after a change to its settings.
    ///
    /// The new mesh can share buffers with `last`. Submit the commands that
    /// make `last` first, or record these ones in the same encoder. `last`
    /// must be on the same `device`, and can be of any specimen.
    ///
    /// # Errors
    ///
    /// As for [`encode_flora`](Self::encode_flora).
    pub fn encode_flora_again(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        spec: &Specimen,
        bark: Option<&procgena_texture::TextureOptions>,
        lower: bool,
        last: Option<&GpuMesh>,
    ) -> Result<GpuMesh, String> {
        if spec.kind != "flora" {
            return Err(format!("Expected a flora specimen, not {}", spec.kind));
        }
        let last = last.and_then(|mesh| mesh.sprigs.as_ref());
        self.2
            .get_or_init(|| flora::Flora::new(device))
            .encode(device, encoder, spec, bark, lower, last)
    }

    /// Grows the vine `options` over the host that `input` names, at its lower
    /// level when `lower` is set. The vine is in the host's coordinates, and
    /// grows from the seed in `options`.
    ///
    /// This submits its own commands to `queue`, and blocks until the GPU has
    /// counted the vine's triangles. The mesh can be used at once.
    ///
    /// # Errors
    ///
    /// Fails when `options` or `input` are invalid, when nothing says where
    /// the vine starts, when nothing fits there, when the host is too large
    /// for the device, and when the device is lost.
    pub fn grow_vine(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        options: &procgena_flora::vine::VineOptions,
        input: &VineInput,
        lower: bool,
    ) -> Result<GpuMesh, String> {
        self.8
            .get_or_init(|| vine::Vines::new(device))
            .grow(device, queue, options, input, lower)
    }

    /// Grows a vine as [`grow_vine`](Self::grow_vine) does and returns it as a
    /// specimen on the CPU, for other generators to read: full detail first,
    /// then the lower level. The parts of each level are tagged
    /// [`STEM`](procgena_specimen::tags::STEM),
    /// [`LEAF`](procgena_specimen::tags::LEAF) and
    /// [`FLOWER`](procgena_specimen::tags::FLOWER), and are in the host's
    /// coordinates. A vine without flowers has no flower part.
    ///
    /// The specimen has shapes only. To draw a vine with its colours and
    /// maps, use [`grow_vine`](Self::grow_vine).
    ///
    /// This submits its own commands to `queue`, and blocks until the GPU has
    /// grown and copied both levels.
    ///
    /// # Errors
    ///
    /// Fails as [`grow_vine`](Self::grow_vine) does, and when the vine can't
    /// be copied from the GPU.
    pub fn grow_vine_specimen(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        options: &procgena_flora::vine::VineOptions,
        input: &VineInput,
    ) -> Result<procgena_specimen::Specimen, String> {
        self.8
            .get_or_init(|| vine::Vines::new(device))
            .specimen(device, queue, options, input)
    }

    /// Optional intermediate mesh for instanced scenes. Export and the
    /// individual specimen inspector always use the full resolution mesh.
    ///
    /// # Errors
    ///
    /// As for [`encode`](Self::encode), a flora specimen that names a bark
    /// texture and a vine included.
    pub fn encode_lower(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        spec: &Specimen,
    ) -> Result<Option<GpuMesh>, String> {
        let mut plan = plan::Plan::default();
        match spec.kind {
            "deadwood" => {
                return deadwood::encode(
                    self.6
                        .get_or_init(|| procgena_deadwood::gpu::Planner::new(device)),
                    device,
                    encoder,
                    spec,
                    true,
                )
                .map(Some);
            }
            "plant" => plant::plan(spec, &mut plan, true)?,
            "mushroom" => mushroom::plan(spec, &mut plan, true)?,
            "produce" => return self.7.encode(device, encoder, spec, true).map(Some),
            "fruit" | "flower" => fruit::plan(spec, &mut plan, true)?,
            "flora" => {
                without_bark_texture(spec)?;
                return self
                    .encode_flora(device, encoder, spec, None, true)
                    .map(Some);
            }
            "vine" => return Err(WITHOUT_HOST.into()),
            _ => return Ok(None),
        }
        self.encode_plan(device, encoder, plan).map(Some)
    }

    fn encode_plan(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        plan: plan::Plan,
    ) -> Result<GpuMesh, String> {
        let count = plan.count;
        if count == 0 {
            return Err("There are no visible surfaces at this detail".into());
        }
        let limits = device.limits();
        let limit = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);
        let size = u64::from(count) * 3 * size_of::<Vertex>() as u64;
        if size > limit
            || plan.data.len() as u64 * 16 > limit
            || plan.patches.len() as u64 * 32 > limit
            || count.div_ceil(LANES) > limits.max_compute_workgroups_per_dimension
        {
            return Err(format!(
                "The mesh needs {count} triangles. Reduce its detail or branch count."
            ));
        }
        use wgpu::BufferUsages as U;
        let input = |contents: &[u8]| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Surface profiles"),
                contents,
                usage: U::STORAGE,
            })
        };
        let buffer = |size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Specimen"),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let (headers, params, indirect) = if let Some(growth) = plan.growth {
            let header_size = (u64::from(growth.patches) + 1) * 32;
            let word_size = u64::from(growth.words) * 16;
            if header_size > limit
                || word_size > limit
                || growth.groups > limits.max_compute_workgroups_per_dimension
            {
                return Err("Specimen growth exceeds device capacity".into());
            }
            let (cache, source, entry) = match growth.kernel {
                plan::Kernel::Fruit => (&self.4, procgena_fruit::gpu::GROWTH, "plan_fruit"),
                plan::Kernel::Mushroom => {
                    (&self.5, procgena_mushroom::gpu::GROWTH, "plan_mushroom")
                }
                plan::Kernel::Plant => (&self.3, PLANT_GROWTH, "plan_plant"),
            };
            let pipeline = cache.get_or_init(|| {
                let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some(entry),
                    source: wgpu::ShaderSource::Wgsl(source.into()),
                });
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(entry),
                    module: &module,
                    layout: None,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    cache: None,
                })
            });
            let controls = input(bytemuck::cast_slice(&plan.data));
            let headers = buffer(header_size, U::STORAGE);
            let params = buffer(word_size, U::STORAGE);
            let args = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Specimen live draw"),
                contents: bytemuck::cast_slice(&[count * 3, 1u32, 0, 0]),
                usage: U::INDIRECT | U::STORAGE | U::COPY_SRC,
            });
            let bindings = [&controls, &headers, &params, &args]
                .into_iter()
                .enumerate()
                .map(|(i, b)| wgpu::BindGroupEntry {
                    binding: i as u32,
                    resource: b.as_entire_binding(),
                })
                .collect::<Vec<_>>();
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(entry),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &bindings,
            });
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(growth.groups, 1, 1);
            drop(pass);
            (headers, params, Some(args))
        } else {
            (
                input(bytemuck::cast_slice(&plan.patches)),
                input(bytemuck::cast_slice(&plan.data)),
                None,
            )
        };
        let vertices = buffer(size, U::STORAGE | U::VERTEX | U::COPY_SRC);
        let bounds = Bounds::default().buffer(device);
        let entries = [&headers, &params, &vertices, &bounds]
            .into_iter()
            .enumerate()
            .map(|(i, b)| wgpu::BindGroupEntry {
                binding: i as u32,
                resource: b.as_entire_binding(),
            })
            .collect::<Vec<_>>();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Generate specimen"),
            layout: &self.0.get_bind_group_layout(0),
            entries: &entries,
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        pass.set_pipeline(&self.0);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(count.div_ceil(LANES), 1, 1);
        Ok(GpuMesh {
            vertices,
            vertex_count: count * 3,
            indirect,
            bounds,
            materials: plan.materials,
            sprigs: None,
        })
    }
}
#[cfg(test)]
mod test_library;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod flora_parity;
#[cfg(test)]
mod flora_shapes;
#[cfg(test)]
mod foliage_mips;
