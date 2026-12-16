use super::*;
use bevy::{
    asset::AssetPlugin,
    shader::{Shader, ShaderLoader},
};
use procgena_core::chain::Step;
use procgena_flora::FloraRecipe;

#[test]
fn patches_share_levels_and_promote_one_address() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Shader>()
        .init_asset_loader::<ShaderLoader>()
        .init_asset::<Mesh>()
        .init_asset::<Image>()
        .add_plugins(FloraPlugin);
    let options = FloraRecipe::named("tg_english_oak").unwrap().flora.clone();
    let address = CopyAddress {
        index: 3,
        ..default()
    };
    let patch = || FloraBatch {
        specimen: options.specimen_id(9, 1),
        options: options.clone(),
        copies: vec![
            (CopyAddress::default(), Affine3A::IDENTITY),
            (
                address,
                Affine3A::from_scale_rotation_translation(
                    Vec3::splat(2.),
                    Quat::IDENTITY,
                    Vec3::new(7., 1., 4.),
                ),
            ),
        ],
    };
    let first = app.world_mut().spawn(patch()).id();
    let second = app.world_mut().spawn(patch()).id();
    app.update();
    let batch = app.world().get::<InstanceBatch>(first).unwrap();
    let slot = &batch.slots[0];
    assert_eq!(batch.copies.len(), 2);
    // A ten-metre oak with spread 0.615 has a projected diameter near 16m.
    assert!((15.0..17.0).contains(&batch.copies[0].size));
    assert_eq!(batch.copies[1].size, 2. * batch.copies[0].size);
    assert_eq!(
        slot.parts,
        app.world().get::<InstanceBatch>(second).unwrap().slots[0].parts
    );
    assert!(!slot.impostor);
    let parts = |step| {
        let mut ids = Vec::new();
        let mut cutout = false;
        for part in slot.parts.iter().filter(|p| p.step == step) {
            let PartMesh::External(id) = part.mesh else {
                panic!()
            };
            ids.push(id);
            let handle = part.material.clone().typed::<InstancedStandardMaterial>();
            let base = &app
                .world()
                .resource::<Assets<InstancedStandardMaterial>>()
                .get(&handle)
                .unwrap()
                .base;
            assert!(base.normal_map_texture.is_some());
            assert!(base.metallic_roughness_texture.is_some());
            if base.alpha_mode == AlphaMode::Mask(0.43) {
                cutout = true;
                let image = app
                    .world()
                    .resource::<Assets<Image>>()
                    .get(base.base_color_texture.as_ref().unwrap())
                    .unwrap();
                assert!(image.texture_descriptor.mip_level_count > 1);
            }
        }
        assert!(cutout);
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);
        ids
    };
    assert_ne!(parts(Step::Game), parts(Step::Lower));
    let promoted = app
        .world_mut()
        .spawn(PromotedFlora {
            batch: first,
            address,
        })
        .id();
    app.update();
    assert_eq!(
        app.world()
            .get::<InstanceBatch>(first)
            .unwrap()
            .copies
            .len(),
        1
    );
    assert_eq!(
        app.world().get::<Transform>(promoted).unwrap().translation,
        Vec3::new(7., 1., 4.)
    );
    assert_eq!(
        app.world().get::<InstanceBatch>(promoted).unwrap().copies[0].transform,
        Affine3A::IDENTITY
    );
    app.world_mut().despawn(promoted);
    app.update();
    assert_eq!(
        app.world()
            .get::<InstanceBatch>(first)
            .unwrap()
            .copies
            .len(),
        2
    );
    app.world_mut()
        .get_mut::<FloraBatch>(second)
        .unwrap()
        .options
        .recipe
        .resolution = 0;
    app.update();
    assert!(app.world().get::<FloraFailed>(second).is_some());
    assert!(app.world().get::<InstanceBatch>(second).is_none());
    app.world_mut().entity_mut(first).remove::<FloraBatch>();
    app.update();
    assert!(app.world().get::<InstanceBatch>(first).is_none());
}

#[test]
fn shaders_validate() {
    for shader in [
        include_str!("split.wgsl"),
        include_str!("bake.wgsl"),
        include_str!("atlas.wgsl"),
    ] {
        let module = naga::front::wgsl::parse_str(shader)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(shader)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
    }
}

/// Test-only readback of the two split draw counts and the source count.
fn read_counts(world: &World, mesh: &ExternalMesh) -> [u32; 3] {
    use bevy::render::renderer::{RenderDevice, RenderQueue};
    let device = world.resource::<RenderDevice>();
    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 44,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(&mesh.args, 0, &staging, 0, 44);
    world.resource::<RenderQueue>().submit([encoder.finish()]);
    staging
        .slice(..)
        .map_async(wgpu::MapMode::Read, |res| res.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let bytes = staging.slice(..).get_mapped_range().unwrap();
    [0, 20, 40].map(|offset| u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()))
}

#[test]
#[ignore = "requires a GPU"]
fn gpu_splits_game_and_lower_draws_without_losing_triangles() {
    use bevy::{
        render::pipelined_rendering::PipelinedRenderingPlugin, window::ExitCondition,
        winit::WinitPlugin,
    };
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .disable::<WinitPlugin>()
            .disable::<PipelinedRenderingPlugin>(),
    )
    .add_plugins(FloraPlugin);
    app.finish();
    app.cleanup();
    for key in [
        "tg_english_oak",
        "tg_douglas_fir",
        "tg_salal",
        "tg_western_sword_fern",
    ] {
        let options = FloraRecipe::named(key).unwrap().flora.clone();
        let entity = app
            .world_mut()
            .spawn(FloraBatch {
                specimen: options.specimen_id(22, 0),
                options,
                copies: vec![(CopyAddress::default(), Affine3A::IDENTITY)],
            })
            .id();
        for _ in 0..100 {
            app.update();
            if let Some(err) = app.world().get::<FloraFailed>(entity) {
                panic!("{key}: {}", err.0);
            }
            if app
                .world()
                .get::<InstanceBatch>(entity)
                .is_some_and(|b| b.slots[0].impostor)
            {
                break;
            }
        }
        assert!(
            app.world().get::<InstanceBatch>(entity).unwrap().slots[0].impostor,
            "{key}: no impostor"
        );
        let world = app.sub_app(RenderApp).world();
        let external = world.resource::<ExternalMeshes>();
        let job = &app.world().get::<Job>(entity).unwrap().0;
        let counts = job.ids.map(|[wood, leaf]| {
            let [x, y, total] = read_counts(world, &external.0[&wood]);
            assert_eq!(external.0[&leaf].args_offset, 20);
            assert!(total > 0 && y > 0, "{key}: empty flora draw");
            if key != "tg_western_sword_fern" {
                assert!(x > 0, "{key}: missing wood");
            }
            assert_eq!(x + y, total, "{key}: split lost triangles");
            total
        });
        assert!(counts[0] > counts[1], "{key}: {counts:?}");
        if key == "tg_english_oak" {
            check_coverage(world, &job.atlas.as_ref().unwrap()[0]);
        }
        app.world_mut().despawn(entity);
    }
}

/// Check each baked view includes both the crown and transparent sky.
fn check_coverage(world: &World, handle: &Handle<Image>) {
    use bevy::render::{
        render_asset::RenderAssets,
        renderer::{RenderDevice, RenderQueue},
        texture::GpuImage,
    };
    use surface::{FRAMES, TILE};
    let atlas = &world
        .resource::<RenderAssets<GpuImage>>()
        .get(handle)
        .unwrap()
        .texture;
    assert!(atlas.mip_level_count() > 1);
    let device = world.resource::<RenderDevice>();
    let side = FRAMES * TILE;
    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(side * side * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        atlas.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &staging,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(side * 4),
                rows_per_image: None,
            },
        },
        atlas.size(),
    );
    world.resource::<RenderQueue>().submit([encoder.finish()]);
    staging
        .slice(..)
        .map_async(wgpu::MapMode::Read, |result| result.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let bytes = staging.slice(..).get_mapped_range().unwrap();
    let mut counts = [0u32; (FRAMES * FRAMES) as usize];
    for (i, pixel) in bytes.as_chunks::<4>().0.iter().enumerate() {
        let x = i as u32 % side;
        let y = i as u32 / side;
        counts[(y / TILE * FRAMES + x / TILE) as usize] += u32::from(pixel[3] > 127);
    }
    for covered in counts {
        assert!(
            covered > TILE && covered < TILE * TILE / 2,
            "{covered} covered texels"
        );
    }
}

#[test]
fn materials_and_bake_share_each_surfaces_shading() {
    use surface::Shading;
    let options = FloraRecipe::named("tg_english_oak").unwrap().flora.clone();
    for card in [None, Some(vec![Handle::default()])] {
        let authored = card.is_some();
        let mut materials = Assets::<InstancedStandardMaterial>::default();
        let mut images = Assets::<Image>::default();
        let request = Request::new(
            options.specimen_id(1, 0),
            options.clone(),
            &mut materials,
            &mut images,
            card,
            None,
        );
        let game = request.slot.parts.iter().filter(|p| p.step == Step::Game);
        for (i, part) in game.enumerate() {
            let handle = part.material.clone().typed::<InstancedStandardMaterial>();
            let base = &materials.get(&handle).unwrap().base;
            let shading = request.shading[i];
            assert_eq!(shading, Shading::new(i == 1, i == 1 && authored));
            assert_eq!(base.alpha_mode, shading.alpha_mode);
            assert_eq!(base.double_sided, shading.double_sided);
        }
        assert_eq!(request.shading[0].cutoff(), 0.);
        let leaf = if authored { 0.5 } else { 0.43 };
        assert_eq!(request.shading[1].cutoff(), leaf);
    }
}

/// A 1x1 texture holding `texel`.
fn texel(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    texel: &[u8],
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d::default(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        texture.as_image_copy(),
        texel,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(texel.len() as u32),
            rows_per_image: None,
        },
        wgpu::Extent3d::default(),
    );
    texture.create_view(&Default::default())
}

/// What one baked view shows at its centre: the direction towards its
/// viewer and, if the quad covers the centre, the baked normal.
struct View {
    direction: Vec3,
    normal: Option<Vec3>,
}

/// Bake a unit quad in the XZ plane (normal +Y, tangent +X with sign
/// `tangent_w`, all UVs reading the single texel) as part `part`, with the
/// given albedo alpha, normal map texel and shading.
fn bake_quad(
    part: usize,
    alpha: u8,
    normal: Option<(wgpu::TextureFormat, &[u8])>,
    shading: surface::Shading,
    tangent_w: f32,
) -> Vec<View> {
    use bevy::{render::mesh::MeshVertexBufferLayouts, tasks::block_on};
    use surface::{COVERAGE, FRAMES, TILE};
    use wgpu::util::DeviceExt;
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();

    // One quad, drawn by `part` only.
    let vertices = [[-0.5, -0.5], [-0.5, 0.5], [0.5, 0.5], [0.5, -0.5]]
        .map(|[x, z]| {
            // Position, normal, UV, tangent and colour.
            [
                [x, 0., z, 0., 1., 0., 0.5, 0.5],
                [1., 0., 0., tangent_w, 1., 1., 1., 1.],
            ]
        })
        .concat();
    let buffer = |contents: &[u8], usage| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents,
            usage,
        })
    };
    let mut args = [0u32; 10];
    args[part * 5..part * 5 + 2].copy_from_slice(&[6, 1]);
    let mesh = ExternalMesh {
        vertices: buffer(bytemuck::cast_slice(&vertices), wgpu::BufferUsages::VERTEX).into(),
        indices: buffer(
            bytemuck::cast_slice(&[0u32, 1, 2, 0, 2, 3]),
            wgpu::BufferUsages::INDEX,
        )
        .into(),
        args: buffer(bytemuck::cast_slice(&args), wgpu::BufferUsages::INDIRECT).into(),
        args_offset: 0,
        index_format: wgpu::IndexFormat::Uint32,
        layout: gpu::vertex_layout(&mut MeshVertexBufferLayouts::default()),
    };
    let parts = [
        mesh.clone(),
        ExternalMesh {
            args_offset: 20,
            ..mesh
        },
    ];

    // Textures and targets.
    let albedo = texel(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        &[255, 255, 255, alpha],
    );
    let normal = normal.map(|(format, value)| (texel(&device, &queue, format, value), format));
    let side = FRAMES * TILE;
    let targets = [
        wgpu::TextureFormat::Rgba8UnormSrgb,
        wgpu::TextureFormat::Rgba8Unorm,
    ]
    .map(|format| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    });
    let views = targets
        .each_ref()
        .map(|t| t.create_view(&Default::default()));

    // Bake and read both targets back.
    let pipeline = bake::pipeline(&device);
    let mut encoder = device.create_command_encoder(&Default::default());
    bake::encode(
        &device,
        &mut encoder,
        &pipeline,
        (Vec3::ZERO, 1.),
        &parts,
        views.each_ref(),
        std::array::from_fn(|_| bake::Surface {
            albedo: &albedo,
            normal: normal.as_ref().map(|(view, format)| (view, *format)),
            shading,
        }),
    );
    let staging = targets.each_ref().map(|_| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(side * side * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        })
    });
    for (texture, buffer) in targets.iter().zip(&staging) {
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(side * 4),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
    }
    queue.submit([encoder.finish()]);
    for buffer in &staging {
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, |result| result.unwrap());
    }
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let [colour, normals] = staging
        .each_ref()
        .map(|b| b.slice(..).get_mapped_range().unwrap().to_vec());

    // Each view's centre texel.
    (0..FRAMES * FRAMES)
        .map(|i| {
            let cell = UVec2::new(i % FRAMES, i / FRAMES);
            let centre = cell * TILE + TILE / 2;
            let at = (centre.y * side + centre.x) as usize * 4;
            View {
                direction: procgena_impostor::view_direction(cell, FRAMES, COVERAGE),
                normal: (colour[at + 3] > 127).then(|| {
                    Vec3::from_array(std::array::from_fn(|c| {
                        f32::from(normals[at + c]) / 255. * 2. - 1.
                    }))
                }),
            }
        })
        .collect()
}

/// Check every view that faces the quad steeply enough shows it, with
/// `front` baked where the viewer is above and `back` where it is below.
fn assert_normals(views: &[View], front: Vec3, back: Vec3) {
    let (mut above, mut below) = (0, 0);
    for view in views.iter().filter(|v| v.direction.y.abs() > 0.2) {
        let normal = view.normal.expect("the quad covers the view's centre");
        let (expected, count) = if view.direction.y > 0. {
            (front, &mut above)
        } else {
            (back, &mut below)
        };
        *count += 1;
        assert!(
            normal.distance(expected) < 0.03,
            "seen from {}: baked {normal}, expected {expected}",
            view.direction
        );
    }
    assert!(above > 0 && below > 0, "{above} views above, {below} below");
}

#[test]
#[ignore = "requires a GPU"]
fn gpu_bake_decodes_the_normal_map_along_the_tangent() {
    use surface::Shading;
    use wgpu::TextureFormat::*;
    let leaf = Shading::new(true, false);
    let tilted = Vec3::new(1., 1., 0.).normalize();
    // Tilted towards the tangent; back faces of double-sided leaves are
    // lit from behind.
    let views = bake_quad(1, 255, Some((Rgba8Unorm, &[218, 128, 218, 255])), leaf, 1.);
    assert_normals(&views, tilted, -tilted);
    // Two-channel maps derive Z from X and Y.
    let views = bake_quad(1, 255, Some((Rg8Unorm, &[218, 128])), leaf, 1.);
    assert_normals(&views, tilted, -tilted);
    // Tilted towards the bitangent, whose sign is the tangent's W.
    let up = Vec3::new(0., 1., 1.).normalize();
    let views = bake_quad(1, 255, Some((Rgba8Unorm, &[128, 218, 218, 255])), leaf, -1.);
    assert_normals(&views, up, -up);
    let views = bake_quad(1, 255, Some((Rgba8Unorm, &[128, 218, 218, 255])), leaf, 1.);
    assert_normals(
        &views,
        up * Vec3::new(1., 1., -1.),
        -up * Vec3::new(1., 1., -1.),
    );
    // Without a normal map, the vertex normal.
    let views = bake_quad(1, 255, None, leaf, 1.);
    assert_normals(&views, Vec3::Y, Vec3::NEG_Y);
}

#[test]
#[ignore = "requires a GPU"]
fn gpu_bake_cuts_out_leaves_at_the_materials_cutoff() {
    use surface::Shading;
    let flat = Some((
        wgpu::TextureFormat::Rgba8Unorm,
        [128, 128, 255, 255].as_slice(),
    ));
    let covered = |part, alpha, shading| {
        bake_quad(part, alpha, flat, shading, 1.)
            .iter()
            .filter(|v| v.normal.is_some())
            .count()
    };
    // An alpha of 0.47 is kept by generated leaves (0.43), cut out of
    // authored cards (0.5), and ignored by opaque bark.
    assert!(covered(1, 120, Shading::new(true, false)) > 0);
    assert_eq!(covered(1, 120, Shading::new(true, true)), 0);
    assert!(covered(0, 20, Shading::new(false, false)) > 0);
}
