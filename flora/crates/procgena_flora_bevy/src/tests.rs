use super::*;
use bevy::{
    asset::AssetPlugin,
    shader::{Shader, ShaderLoader},
};
use procgena_core::chain::Step;
use procgena_flora::FloraPreset;

#[test]
fn patches_share_levels_and_promote_one_address() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Shader>()
        .init_asset_loader::<ShaderLoader>()
        .init_asset::<Mesh>()
        .init_asset::<Image>()
        .add_plugins(FloraPlugin);
    let options = FloraPreset::named("tg_english_oak").unwrap().flora.clone();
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
        let options = FloraPreset::named(key).unwrap().flora.clone();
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
