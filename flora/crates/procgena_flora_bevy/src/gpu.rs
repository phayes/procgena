//! Submit generated buffers directly to the shared renderer. A single
//! command buffer orders painting, both levels and the game-level bake
//! before any camera can use the resulting draw calls.
use super::{
    Job, Request,
    shader_constants::{DRAW_WORDS, LIVE_COUNT, SURFACES, WORKGROUP},
    surface::Sphere,
};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{MeshVertexBufferLayoutRef, PrimitiveTopology},
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        mesh::MeshVertexBufferLayouts,
        render_asset::RenderAssets,
        renderer::{RenderDevice, RenderQueue},
        texture::GpuImage,
    },
};
use procgena_core_bevy::instanced::*;
use procgena_gpu::{Generator, GpuMesh, Specimen, flora_maps::Painter};
use std::{collections::HashMap, sync::Arc};
use wgpu::{BufferUsages as U, util::DeviceExt};

#[derive(Resource, Default)]
struct Jobs(HashMap<ExternalMeshId, Job>);

#[derive(Default)]
struct Resident {
    jobs: HashMap<ExternalMeshId, Job>,
    pipelines: Option<Pipelines>,
}

struct Pipelines {
    generator: Generator,
    painter: Painter,
    split: wgpu::ComputePipeline,
    measure: wgpu::ComputePipeline,
    bake: wgpu::RenderPipeline,
    filter: super::bake::Filter,
    layout: MeshVertexBufferLayoutRef,
}

pub(super) fn install(app: &mut App) {
    app.sub_app_mut(RenderApp)
        .init_resource::<Jobs>()
        .add_systems(ExtractSchedule, extract)
        .add_systems(
            Render,
            prepare
                .in_set(RenderSystems::Queue)
                .before(InstancedSystems::Prepare),
        );
}

fn extract(mut jobs: ResMut<Jobs>, batches: Extract<Query<&Job>>) {
    jobs.0.clear();
    for job in &batches {
        jobs.0.insert(job.0.ids[0][0], job.clone());
    }
}

fn prepare(
    jobs: Res<Jobs>,
    mut resident: Local<Resident>,
    mut external: ResMut<ExternalMeshes>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    images: Res<RenderAssets<GpuImage>>,
    mut layouts: ResMut<MeshVertexBufferLayouts>,
) {
    let Resident {
        jobs: ready,
        pipelines,
    } = &mut *resident;
    ready.retain(|id, job| {
        if jobs
            .0
            .get(id)
            .is_some_and(|next| Arc::ptr_eq(&next.0, &job.0))
        {
            return true;
        }
        for part in job.0.ids.iter().flatten() {
            external.0.remove(part);
        }
        false
    });
    let d = device.wgpu_device();
    for (id, job) in &jobs.0 {
        if ready.contains_key(id) {
            continue;
        }
        let request = &job.0;
        if request
            .maps
            .iter()
            .flatten()
            .chain(request.bake.iter().flat_map(|bake| &bake.atlas))
            .any(|h| images.get(h).is_none())
        {
            continue;
        }
        let pipelines = pipelines.get_or_insert_with(|| Pipelines::new(d, &mut layouts));
        let mut encoder = d.create_command_encoder(&Default::default());
        match pipelines.encode(d, &mut encoder, request, &images) {
            Ok(parts) => {
                queue.submit([encoder.finish()]);
                let _ = request.submitted.set(Ok(()));
                let ids = request.ids.iter().flatten().copied();
                external.0.extend(ids.zip(parts.into_iter().flatten()));
            }
            Err(message) => {
                error!(
                    "Flora generation failed for {:?}: {message}",
                    request.slot.specimen
                );
                let _ = request.submitted.set(Err(message));
            }
        }
        ready.insert(*id, job.clone());
    }
}

/// The layout of the split vertices: position, normal, UV, tangent and
/// colour, 64 bytes each.
pub(super) fn vertex_layout(layouts: &mut MeshVertexBufferLayouts) -> MeshVertexBufferLayoutRef {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0f32; 3]])
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0f32; 3]])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0f32; 2]])
    .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[0f32; 4]])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0f32; 4]])
    .get_mesh_vertex_buffer_layout(layouts)
}

impl Pipelines {
    fn new(d: &wgpu::Device, layouts: &mut MeshVertexBufferLayouts) -> Self {
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Flora split"),
            source: wgpu::ShaderSource::Wgsl(linked_wgsl!("split").into()),
        });
        let split = d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Flora tangents and draw lists"),
            layout: None,
            module: &shader,
            entry_point: Some("split"),
            compilation_options: Default::default(),
            cache: None,
        });
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Flora bake sphere"),
            source: wgpu::ShaderSource::Wgsl(linked_wgsl!("sphere").into()),
        });
        let measure = d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Flora bake sphere"),
            layout: None,
            module: &shader,
            entry_point: Some("measure"),
            compilation_options: Default::default(),
            cache: None,
        });
        Self {
            generator: Generator::new(d),
            painter: Painter::default(),
            split,
            measure,
            bake: super::bake::pipeline(d),
            filter: super::bake::Filter::new(d),
            layout: vertex_layout(layouts),
        }
    }

    fn encode(
        &self,
        d: &wgpu::Device,
        e: &mut wgpu::CommandEncoder,
        r: &Arc<Request>,
        images: &RenderAssets<GpuImage>,
    ) -> Result<[Vec<ExternalMesh>; 2], String> {
        let spec = Specimen {
            kind: "flora",
            value: procgena_core::recipe::to_value(&r.options).into(),
        };
        // The meshes use the bark texture if it was found.
        let grown = r.bark.as_ref().ok().and_then(Option::as_ref);
        let game = self.generator.encode_flora(d, e, &spec, grown, false)?;
        let lower = self.generator.encode_flora(d, e, &spec, grown, true)?;
        for (i, handles) in r.maps.iter().enumerate() {
            // The asset system has already uploaded both authored card channels.
            if i == 1 && r.options.recipe.uses_card() {
                continue;
            }
            // Bark maps need the texture; foliage uses it only if found.
            let found = match &r.bark {
                Ok(found) => found.as_ref(),
                Err(error) if i == 0 => return Err(error.clone()),
                Err(_) => None,
            };
            let maps = if i == 2 {
                let cut = self.painter.encode_cut_ends(d, e, &r.options)?;
                cut.ok_or("the plant is not cut")?
            } else {
                self.painter.encode(d, e, &r.options, found, i == 1)?
            };
            for (src, h) in [&maps.albedo, &maps.normal, &maps.orm]
                .into_iter()
                .zip(handles)
            {
                let dest = &images.get(h).unwrap().texture;
                if src.size() != dest.size() || src.mip_level_count() != dest.mip_level_count() {
                    return Err("unexpected flora map size".into());
                }
                for mip_level in 0..src.mip_level_count() {
                    let mut from = src.as_image_copy();
                    let mut to = dest.as_image_copy();
                    from.mip_level = mip_level;
                    to.mip_level = mip_level;
                    e.copy_texture_to_texture(
                        from,
                        to,
                        src.size()
                            .mip_level_size(mip_level, wgpu::TextureDimension::D2),
                    );
                }
            }
        }
        let surfaces = r.maps.len();
        let levels = [
            self.parts(d, e, &game, surfaces)?,
            self.parts(d, e, &lower, surfaces)?,
        ];
        if let Some(bake) = &r.bake {
            let sphere = self.measure(d, e, &game, &levels[0][0]);
            let targets = bake
                .atlas
                .each_ref()
                .map(|h| &*images.get(h).unwrap().texture);
            let surface = |(i, (maps, &shading)): (usize, (&Vec<Handle<Image>>, _))| {
                let image = |h| images.get(h).unwrap();
                super::bake::Surface {
                    albedo: &image(&maps[0]).texture_view,
                    normal: maps.get(1).map(|h| {
                        let normal = image(h);
                        (&*normal.texture_view, normal.texture_descriptor.format)
                    }),
                    shading,
                    repeat: super::surface::repeat(&r.options, i),
                }
            };
            let maps = r.maps.iter().zip(&r.shading);
            let surfaces: Vec<_> = maps.enumerate().map(surface).collect();
            self.filter.encode(d, e, targets, |e, targets| {
                super::bake::encode(d, e, &self.bake, &sphere, &levels[0], targets, &surfaces)
            });
            // Hand the sphere to the main world once the GPU has measured it.
            let staging = d.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Flora bake sphere readback"),
                size: 16,
                usage: U::COPY_DST | U::MAP_READ,
                mapped_at_creation: false,
            });
            e.copy_buffer_to_buffer(&sphere, 0, &staging, 0, 16);
            let request = r.clone();
            e.map_buffer_on_submit(&staging.clone(), wgpu::MapMode::Read, .., move |result| {
                let measured = result.map_err(|e| e.to_string()).and_then(|()| {
                    let bytes = staging.get_mapped_range(..).map_err(|e| e.to_string())?;
                    let values: [f32; 4] = bytemuck::pod_read_unaligned(&bytes);
                    Sphere::from_measured(values)
                });
                let _ = request.measured.set(measured);
            });
        }
        Ok(levels)
    }

    /// Measure the sphere the bake of `game` is framed by, from its bounds
    /// and its split vertices `split`. Returns a 16-byte buffer holding the
    /// centre and the radius as four `f32`, usable as a uniform.
    fn measure(
        &self,
        d: &wgpu::Device,
        e: &mut wgpu::CommandEncoder,
        game: &GpuMesh,
        split: &ExternalMesh,
    ) -> wgpu::Buffer {
        let sphere = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Flora bake sphere"),
            contents: &[0; 16],
            usage: U::STORAGE | U::UNIFORM | U::COPY_SRC,
        });
        let entries = [&*split.vertices, &game.bounds, &*split.args, &sphere]
            .into_iter()
            .enumerate()
            .map(|(i, b)| wgpu::BindGroupEntry {
                binding: i as u32,
                resource: b.as_entire_binding(),
            })
            .collect::<Vec<_>>();
        let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &self.measure.get_bind_group_layout(0),
            entries: &entries,
            label: None,
        });
        let mut pass = e.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.measure);
        pass.set_bind_group(0, &group, &[]);
        // `parts` has checked this count against the device's limits.
        pass.dispatch_workgroups(workgroups(game.vertex_count), 1, 1);
        drop(pass);
        sphere
    }

    /// Split `mesh` into the draws of its first `surfaces` surfaces: bark,
    /// leaves and cut ends. Pass all three for a plant whose stems are cut.
    fn parts(
        &self,
        d: &wgpu::Device,
        e: &mut wgpu::CommandEncoder,
        mesh: &GpuMesh,
        surfaces: usize,
    ) -> Result<Vec<ExternalMesh>, String> {
        let n = mesh.vertex_count;
        let groups = workgroups(n);
        if groups > d.limits().max_compute_workgroups_per_dimension
            || mesh.vertices.size() > d.limits().max_storage_buffer_binding_size
        {
            return Err("flora mesh exceeds device limits".into());
        }
        let allocate = |size, usage| {
            d.create_buffer(&wgpu::BufferDescriptor {
                size,
                usage,
                mapped_at_creation: false,
                label: Some("Flora draw buffer"),
            })
        };
        let vertices = allocate(mesh.vertices.size(), U::STORAGE | U::VERTEX | U::COPY_SRC);
        let indices = allocate(u64::from(n) * 4 * surfaces as u64, U::STORAGE | U::INDEX);
        // One indexed indirect draw for each surface, each with its own share
        // of the indices, then the live source vertex count.
        let mut draws: Vec<_> = (0..SURFACES).flat_map(|i| [0, 1, i * n, 0, 0]).collect();
        draws.push(n);
        let args = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Flora indexed draws"),
            contents: bytemuck::cast_slice(&draws),
            usage: U::STORAGE | U::COPY_DST | U::COPY_SRC | U::INDIRECT,
        });
        if let Some(live) = &mesh.indirect {
            e.copy_buffer_to_buffer(live, 0, &args, u64::from(LIVE_COUNT * 4), 4);
        }
        let entries = [&mesh.vertices, &vertices, &indices, &args]
            .into_iter()
            .enumerate()
            .map(|(i, b)| wgpu::BindGroupEntry {
                binding: i as u32,
                resource: b.as_entire_binding(),
            })
            .collect::<Vec<_>>();
        let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &self.split.get_bind_group_layout(0),
            entries: &entries,
            label: None,
        });
        let mut pass = e.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.split);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(groups, 1, 1);
        drop(pass);
        let part = ExternalMesh {
            vertices: vertices.into(),
            indices: indices.into(),
            args: args.into(),
            args_offset: 0,
            index_format: wgpu::IndexFormat::Uint32,
            layout: self.layout.clone(),
        };
        let draw = |i| ExternalMesh {
            args_offset: i as u64 * u64::from(DRAW_WORDS * 4),
            ..part.clone()
        };
        Ok((0..surfaces).map(draw).collect())
    }
}

/// The workgroups that the split and sphere passes dispatch for a mesh of
/// `vertices` vertices: one invocation per triangle.
fn workgroups(vertices: u32) -> u32 {
    vertices.div_ceil(3 * WORKGROUP)
}
