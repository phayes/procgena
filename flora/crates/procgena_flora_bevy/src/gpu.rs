//! Submit generated buffers directly to the shared renderer. A single
//! command buffer orders painting and both levels before any camera can
//! use the resulting draw calls. When the impostor plugin waits for a
//! specimen's impostor, a later command buffer measures the game level
//! and draws the impostor's first level from it.
use super::{
    Job, Request,
    bake::{Drawer, Surface},
    shader_constants::{DRAW_WORDS, LIVE_COUNT, WORKGROUP},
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
use procgena_impostor::{BakeError, Bounds, LiveCount, Measurer, Vertices};
use procgena_impostor_bevy::{FirstLevelToDraw, FirstLevelsToDraw};
use std::{collections::HashMap, sync::Arc};
use wgpu::{BufferUsages as U, util::DeviceExt};

#[derive(Resource, Default)]
struct Jobs(HashMap<ExternalMeshId, Job>);

#[derive(Default)]
struct Resident {
    jobs: HashMap<ExternalMeshId, Job>,
    /// The bounds of each generated request's game level, which its
    /// impostor is framed by.
    bounds: HashMap<ExternalMeshId, wgpu::Buffer>,
    pipelines: Option<Pipelines>,
}

struct Pipelines {
    generator: Generator,
    painter: Painter,
    split: wgpu::ComputePipeline,
    /// Measures the sphere an impostor is framed by, or why the device
    /// can't.
    measurer: Result<Measurer, BakeError>,
    drawer: Drawer,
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

#[expect(clippy::too_many_arguments, reason = "one Bevy system")]
fn prepare(
    jobs: Res<Jobs>,
    mut resident: Local<Resident>,
    mut external: ResMut<ExternalMeshes>,
    mut to_draw: ResMut<FirstLevelsToDraw>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    images: Res<RenderAssets<GpuImage>>,
    mut layouts: ResMut<MeshVertexBufferLayouts>,
) {
    let Resident {
        jobs: ready,
        bounds,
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
        for part in job.0.ids.into_iter().flatten() {
            external.0.remove(&part);
        }
        bounds.remove(id);
        false
    });

    // Generate and paint every new request whose maps are on the GPU.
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
            .any(|h| images.get(h).is_none())
        {
            continue;
        }
        let pipelines = pipelines.get_or_insert_with(|| Pipelines::new(d, &mut layouts));
        let mut encoder = d.create_command_encoder(&Default::default());
        match pipelines.encode(d, &mut encoder, request, &images) {
            Ok((parts, game_bounds)) => {
                queue.submit([encoder.finish()]);
                let _ = request.submitted.set(Ok(()));
                external.0.extend(
                    request
                        .ids
                        .into_iter()
                        .flatten()
                        .zip(parts.into_iter().flatten()),
                );
                bounds.insert(*id, game_bounds);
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

    // Draw the first level of every impostor the impostor plugin is
    // waiting for, once its meshes are generated.
    for (id, job) in ready.iter() {
        let request = &job.0;
        let Some(bake) = &request.bake else {
            continue;
        };
        let Some(first) = to_draw.get(bake.key).cloned() else {
            continue;
        };
        if let Some(Err(message)) = request.submitted.get() {
            to_draw.fail(bake.key, message.clone());
            continue;
        }
        let (Some(pipelines), Some(game_bounds)) = (pipelines.as_ref(), bounds.get(id)) else {
            continue;
        };
        let parts = request.ids[0].map(|part| external.0.get(&part));
        let [Some(wood), Some(leaves)] = parts else {
            continue;
        };
        let mut encoder = d.create_command_encoder(&Default::default());
        let parts = [wood.clone(), leaves.clone()];
        match pipelines.draw_impostor(
            d,
            &mut encoder,
            request,
            &first,
            &parts,
            game_bounds,
            &images,
        ) {
            Ok(Some(sphere)) => {
                queue.submit([encoder.finish()]);
                to_draw.drawn(bake.key, sphere);
            }
            // Its textures aren't on the GPU yet.
            Ok(None) => {}
            Err(message) => to_draw.fail(bake.key, message),
        }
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
        Self {
            generator: Generator::new(d),
            painter: Painter::default(),
            split,
            measurer: Measurer::new(d),
            drawer: Drawer::new(d),
            layout: vertex_layout(layouts),
        }
    }

    fn encode(
        &self,
        d: &wgpu::Device,
        e: &mut wgpu::CommandEncoder,
        r: &Arc<Request>,
        images: &RenderAssets<GpuImage>,
    ) -> Result<([[ExternalMesh; 2]; 2], wgpu::Buffer), String> {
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
            let maps = self.painter.encode(d, e, &r.options, found, i == 1)?;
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
        let levels = [self.parts(d, e, &game)?, self.parts(d, e, &lower)?];
        Ok((levels, game.bounds))
    }

    /// Records the measuring of the game level `parts` (wood, then leaves,
    /// sharing one vertex buffer), whose bounds are in `game_bounds`, and
    /// the drawing of `first`, its impostor's first level, framed around
    /// the measured sphere. Returns the sphere's buffer, or `None` while
    /// `first`'s textures aren't on the GPU yet.
    ///
    /// Returns an error if the device can't measure the mesh, or the
    /// impostor's settings have no material texture.
    #[expect(clippy::too_many_arguments, reason = "one bake's inputs")]
    fn draw_impostor(
        &self,
        d: &wgpu::Device,
        e: &mut wgpu::CommandEncoder,
        r: &Request,
        first: &FirstLevelToDraw,
        parts: &[ExternalMesh; 2],
        game_bounds: &wgpu::Buffer,
        images: &RenderAssets<GpuImage>,
    ) -> Result<Option<wgpu::Buffer>, String> {
        // The textures to draw, once the GPU has them.
        let Some(material) = first.material else {
            return Err("tree impostors are baked with a material texture".into());
        };
        let view = |id| images.get(id).map(|image| &*image.texture_view);
        let (Some(colour), Some(detail), Some(material)) =
            (view(first.colour), view(first.detail), view(material))
        else {
            return Ok(None);
        };

        // The sphere, from the split vertices the main pass draws.
        let measurer = self.measurer.as_ref().map_err(ToString::to_string)?;
        let sphere = measurer
            .encode(
                d,
                e,
                Vertices {
                    buffer: &parts[0].vertices,
                    stride: 64,
                    position_offset: 0,
                },
                Bounds::Ordered {
                    buffer: game_bounds,
                    offset: 0,
                },
                Some(LiveCount {
                    buffer: &parts[0].args,
                    offset: u64::from(LIVE_COUNT * 4),
                }),
            )
            .map_err(|error| error.to_string())?;

        // Each part's maps.
        let map = |h: &Handle<Image>| {
            images
                .get(h)
                .map(|image| (&*image.texture_view, image.texture_descriptor.format))
        };
        let mut surfaces = Vec::new();
        for (maps, shading) in r.maps.iter().zip(r.shading) {
            let [albedo, normal, orm] = [0, 1, 2].map(|i| maps.get(i).and_then(map));
            let Some((albedo, _)) = albedo else {
                return Ok(None);
            };
            surfaces.push(Surface {
                albedo,
                normal,
                orm: orm.map(|(orm, _)| orm),
                shading,
            });
        }
        let surfaces: [Surface; 2] = surfaces.try_into().ok().expect("bark and leaves");

        self.drawer.encode(
            d,
            e,
            &first.config,
            &sphere,
            parts,
            [colour, detail, material],
            surfaces,
        );
        Ok(Some(sphere))
    }

    fn parts(
        &self,
        d: &wgpu::Device,
        e: &mut wgpu::CommandEncoder,
        mesh: &GpuMesh,
    ) -> Result<[ExternalMesh; 2], String> {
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
        let indices = allocate(u64::from(n) * 8, U::STORAGE | U::INDEX);
        // Two indexed indirect draws followed by the live source vertex count.
        let args = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Flora indexed draws"),
            contents: bytemuck::cast_slice(&[0, 1, 0, 0, 0, 0, 1, n, 0, 0, n]),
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
        Ok([
            part.clone(),
            ExternalMesh {
                args_offset: u64::from(DRAW_WORDS * 4),
                ..part
            },
        ])
    }
}

/// The workgroups that the split and sphere passes dispatch for a mesh of
/// `vertices` vertices: one invocation per triangle.
fn workgroups(vertices: u32) -> u32 {
    vertices.div_ceil(3 * WORKGROUP)
}
