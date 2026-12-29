use super::*;
use bevy::{
    asset::AssetPlugin,
    shader::{Shader, ShaderLoader},
};
use procgena_core::chain::Step;
use procgena_flora::{FloraOptions, FloraRecipe};

/// The settings of the built-in flora recipe `key`, from the assets folder.
fn flora(key: &str) -> FloraOptions {
    static LIBRARY: std::sync::LazyLock<procgena_core::library::Library> =
        std::sync::LazyLock::new(|| {
            let mut library = procgena_core::library::Library::new();
            library.register::<FloraRecipe>();
            library
                .load_assets(&procgena_core::library::assets_dir())
                .expect("the assets folder reads");
            library
        });
    LIBRARY.resolve::<FloraRecipe>(key).unwrap().flora.clone()
}

#[test]
fn patches_share_levels_and_promote_one_address() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Shader>()
        .init_asset_loader::<ShaderLoader>()
        .init_asset::<Mesh>()
        .init_asset::<Image>()
        .add_plugins(FloraPlugin);
    let options = flora("tg_english_oak");
    let address = CopyAddress {
        index: 3,
        ..default()
    };
    let transform = Affine3A::from_scale_rotation_translation(
        Vec3::splat(2.),
        Quat::IDENTITY,
        Vec3::new(7., 1., 4.),
    );
    let patch = || FloraBatch {
        specimen: options.specimen_id(9, 1),
        options: options.clone(),
        copies: vec![
            (CopyAddress::default(), Affine3A::IDENTITY),
            (address, transform),
        ]
        .into(),
    };
    let first = app.world_mut().spawn(patch()).id();
    let second = app.world_mut().spawn(patch()).id();
    app.update();
    let batch = app.world().get::<InstanceBatch>(first).unwrap();
    let slot = &batch.slots[0];
    assert_eq!(batch.copies.len(), 2);
    // A ten-metre oak with spread 0.615 has a projected diameter near 16m.
    let copies = batch.copies.listed().unwrap();
    assert!((15.0..17.0).contains(&copies[0].size));
    assert_eq!(copies[1].size, 2. * copies[0].size);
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
            transform,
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
    let drawn = app.world().get::<InstanceBatch>(promoted).unwrap();
    assert_eq!(
        drawn.copies.listed().unwrap()[0].transform,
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
        linked_wgsl!("split"),
        linked_wgsl!("bake"),
        linked_wgsl!("atlas"),
        linked_wgsl!("sphere"),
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

/// Test-only readback of the split draw counts (bark, leaves, cut ends) and
/// the source count.
fn read_counts(world: &World, mesh: &ExternalMesh) -> [u32; 4] {
    use bevy::render::renderer::{RenderDevice, RenderQueue};
    let device = world.resource::<RenderDevice>();
    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(&mesh.args, 0, &staging, 0, 64);
    world.resource::<RenderQueue>().submit([encoder.finish()]);
    staging
        .slice(..)
        .map_async(wgpu::MapMode::Read, |res| res.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let bytes = staging.slice(..).get_mapped_range().unwrap();
    [0, 20, 40, 60].map(|offset| u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()))
}

/// A headless app with a GPU and the flora plugin.
fn gpu_app() -> App {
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
    app
}

/// Spawn one copy of recipe `key` and update until its impostor is drawn.
/// Panics if generation fails or the impostor never turns on.
fn spawn_baked(app: &mut App, key: &str) -> Entity {
    let options = flora(key);
    spawn_options(app, key, options)
}

/// Spawn one copy of a plant made from `options` and update until its
/// impostor is drawn. Panics, naming it `key`, if generation fails or the
/// impostor never turns on.
fn spawn_options(app: &mut App, key: &str, options: FloraOptions) -> Entity {
    use bevy::render::renderer::RenderDevice;
    let entity = app
        .world_mut()
        .spawn(FloraBatch {
            specimen: options.specimen_id(22, 0),
            options,
            copies: vec![(CopyAddress::default(), Affine3A::IDENTITY)].into(),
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
            return entity;
        }

        // Frames without a window take less time than the GPU needs to grow a plant.
        let device = app.world().resource::<RenderDevice>();
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    }
    panic!("{key}: no impostor");
}

#[test]
#[ignore = "requires a GPU"]
fn gpu_copies_placed_on_the_gpu_can_be_promoted() {
    use bevy::render::render_resource::BufferUsages;
    use procgena_core::CellId;

    // A batch of the last two of three copies in a buffer.
    let mut app = gpu_app();
    app.update();
    let compute = app
        .world()
        .resource::<procgena_core_bevy::RenderCompute>()
        .clone();
    let buffer = compute.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("Test copies"),
        size: 3 * PlacedBuffer::COPY_SIZE,
        usage: BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    let options = flora("tg_salal");
    let parent = app
        .world_mut()
        .spawn(FloraBatch {
            specimen: options.specimen_id(9, 1),
            options: options.clone(),
            copies: FloraCopies::Placed {
                source: PlacedBuffer {
                    compute: (*compute).clone(),
                    buffer: buffer.clone(),
                },
                copies: 1..3,
            },
        })
        .id();
    app.update();
    let drawn = |app: &App| match &app.world().get::<InstanceBatch>(parent).unwrap().copies {
        InstancedCopies::Placed(placed) => placed.clone(),
        InstancedCopies::Listed(_) => panic!("the copies are listed on the CPU"),
    };
    assert_eq!(drawn(&app).source.buffer, buffer);
    assert_eq!(drawn(&app).groups[0].copies, 1..3);
    assert!(drawn(&app).hidden.is_empty());

    // A promoted copy is drawn by its own entity, and not by the batch.
    let transform = Affine3A::from_scale_rotation_translation(
        Vec3::splat(2.),
        Quat::from_rotation_y(1.),
        Vec3::new(7., 1., 4.),
    );
    let address = CopyAddress {
        cell: CellId::new(-3, 5),
        ..default()
    };
    let promoted = app
        .world_mut()
        .spawn(PromotedFlora {
            batch: parent,
            address,
            transform,
        })
        .id();
    app.update();
    assert_eq!(drawn(&app).hidden, [[-3, 5]]);
    let at = app.world().get::<Transform>(promoted).unwrap();
    assert!(at.compute_affine().abs_diff_eq(transform, 1e-5));
    let own = app.world().get::<InstanceBatch>(promoted).unwrap();
    let own = own.copies.listed().unwrap();
    assert_eq!(own[0].transform, Affine3A::IDENTITY);
    // The renderer multiplies its size by the entity's scale.
    let size = own[0].size * largest_scale(&at.compute_affine());
    assert!((size - 2. * visible_diameter(&options)).abs() < 1e-3);

    // Despawning the entity returns the copy to the batch.
    app.world_mut().despawn(promoted);
    app.update();
    assert!(drawn(&app).hidden.is_empty());
}

#[test]
#[ignore = "requires a GPU"]
fn gpu_bake_frames_fit_each_plant() {
    use surface::TILE;
    let mut app = gpu_app();
    for key in ["tg_english_oak", "tg_douglas_fir", "tg_western_sword_fern"] {
        let entity = spawn_baked(&mut app, key);
        let world = app.sub_app(RenderApp).world();
        let job = &app.world().get::<Job>(entity).unwrap().0;

        // The sphere holds every drawn vertex, centred on their bounds,
        // with at most 1% to spare.
        let sphere = job.measured.get().unwrap().clone().unwrap();
        let positions =
            read_positions(world, &world.resource::<ExternalMeshes>().0[&job.ids[0][0]]);
        let (lo, hi) = positions
            .iter()
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), &p| {
                (lo.min(p), hi.max(p))
            });
        let farthest = positions
            .iter()
            .map(|p| p.distance(sphere.center))
            .fold(0., f32::max);
        assert!(
            sphere.center.distance((lo + hi) / 2.) < 1e-4 * sphere.radius,
            "{key}: centre {} is not the bounds' centre {}",
            sphere.center,
            (lo + hi) / 2.
        );
        assert!(
            farthest <= sphere.radius * (1. + 1e-6) && sphere.radius <= 1.01 * farthest,
            "{key}: radius {} for a farthest vertex at {farthest}",
            sphere.radius
        );
        let drawn = app.world().get::<InstanceBatch>(entity).unwrap();
        let size = drawn.copies.listed().unwrap()[0].size;
        println!(
            "{key}: measured diameter {:.2} m, copy size {size:.2} m",
            2. * sphere.radius
        );

        let views = atlas_views(world, &job.bake.as_ref().unwrap().atlas[0]);
        // The share of each view's area inside the box around the plant.
        let mut shares = Vec::new();
        for (i, view) in views.iter().enumerate() {
            let [x0, y0, x1, y1] = view.bounds.expect("every view shows the plant");
            assert!(
                x0 > 0 && y0 > 0 && x1 < TILE - 1 && y1 < TILE - 1,
                "{key}: view {i} touches its edge: {:?}",
                view.bounds
            );
            shares.push(((x1 - x0 + 1) * (y1 - y0 + 1)) as f32 / (TILE * TILE) as f32);
        }
        let mean = shares.iter().sum::<f32>() / shares.len() as f32;
        let least = shares.iter().copied().fold(1., f32::min);
        let most = shares.iter().copied().fold(0., f32::max);
        println!("{key}: frame share used: mean {mean:.3}, least {least:.3}, most {most:.3}");
        app.world_mut().despawn(entity);
    }
}

#[test]
#[ignore = "requires a GPU"]
fn gpu_splits_game_and_lower_draws_without_losing_triangles() {
    let mut app = gpu_app();
    for key in [
        "tg_english_oak",
        "tg_douglas_fir",
        "tg_salal",
        "tg_western_sword_fern",
    ] {
        let entity = spawn_baked(&mut app, key);
        let world = app.sub_app(RenderApp).world();
        let external = world.resource::<ExternalMeshes>();
        let job = &app.world().get::<Job>(entity).unwrap().0;
        let counts = job.ids.each_ref().map(|ids| {
            let [wood, leaf] = ids[..] else {
                panic!("{key}: {} surfaces", ids.len())
            };
            let [x, y, _, total] = read_counts(world, &external.0[&wood]);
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
            check_coverage(world, &job.bake.as_ref().unwrap().atlas[0]);
        }
        app.world_mut().despawn(entity);
    }
}

/// The cut ends of a sawn tree are drawn on their own, with maps that show
/// their wood, at both levels.
#[test]
#[ignore = "requires a GPU"]
fn gpu_cut_ends_have_a_surface_of_their_own() {
    let mut app = gpu_app();
    let mut options = flora("tg_english_oak");
    options.recipe.cut_height = 1.;
    options.recipe.regrowth_years = 3.;
    let entity = spawn_options(&mut app, "a cut oak", options);
    let world = app.sub_app(RenderApp).world();
    let external = world.resource::<ExternalMeshes>();
    let job = &app.world().get::<Job>(entity).unwrap().0;

    // No triangle is lost or drawn with two surfaces.
    for ids in &job.ids {
        let meshes: Vec<_> = ids.iter().map(|id| &external.0[id]).collect();
        let offsets: Vec<_> = meshes.iter().map(|mesh| mesh.args_offset).collect();
        assert_eq!(offsets, [0, 20, 40]);
        let [wood, leaf, cut, total] = read_counts(world, meshes[0]);
        assert!(wood > 0 && leaf > 0 && cut > 0);
        assert_eq!(wood + leaf + cut, total);
    }

    // The middle of the trunk's slice, in the lower left of the atlas, is bright bare wood.
    let slot = &job.slot;
    assert_eq!(slot.parts.len(), 6);
    let maps = &job.maps[2];
    let side = procgena_gpu::flora_maps::cut_size(&job.options).unwrap() as usize;
    let albedo = read_image(world, &maps[0]);
    assert_eq!(albedo.len(), side * side * 4);
    let at = 4 * (side * 3 / 8 * side + side * 3 / 8 + side / 8);
    let [red, _, blue, _] = albedo[at..at + 4].try_into().unwrap();
    assert!(red > 90 && red > blue, "{red}, {blue}");
}

/// Test-only readback of the positions of a split mesh's live vertices.
fn read_positions(world: &World, mesh: &ExternalMesh) -> Vec<Vec3> {
    use bevy::render::renderer::{RenderDevice, RenderQueue};
    let [.., live] = read_counts(world, mesh);
    let device = world.resource::<RenderDevice>();
    let size = u64::from(live) * 64;
    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(&mesh.vertices, 0, &staging, 0, size);
    world.resource::<RenderQueue>().submit([encoder.finish()]);
    staging
        .slice(..)
        .map_async(wgpu::MapMode::Read, |res| res.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let bytes = staging.slice(..).get_mapped_range().unwrap();
    let floats: &[[f32; 16]] = bytemuck::cast_slice(&bytes);
    floats.iter().map(|v| Vec3::new(v[0], v[1], v[2])).collect()
}

/// Check each baked view includes both the crown and transparent sky.
fn check_coverage(world: &World, handle: &Handle<Image>) {
    use surface::TILE;
    for view in atlas_views(world, handle) {
        assert!(
            view.covered > TILE && view.covered < TILE * TILE / 2,
            "{} covered texels",
            view.covered
        );
    }
}

/// The covered texels of one view of a baked albedo atlas.
struct AtlasView {
    /// How many texels are covered.
    covered: u32,
    /// The first and last covered column and row, within the view.
    bounds: Option<[u32; 4]>,
}

/// Read back the top level of an albedo atlas and describe each view's
/// covered texels, in atlas order.
fn atlas_views(world: &World, handle: &Handle<Image>) -> Vec<AtlasView> {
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
    let mut views: Vec<_> = (0..FRAMES * FRAMES)
        .map(|_| AtlasView {
            covered: 0,
            bounds: None,
        })
        .collect();
    for (i, pixel) in bytes.as_chunks::<4>().0.iter().enumerate() {
        if pixel[3] <= 127 {
            continue;
        }
        let (x, y) = (i as u32 % side, i as u32 / side);
        let view = &mut views[(y / TILE * FRAMES + x / TILE) as usize];
        let (x, y) = (x % TILE, y % TILE);
        view.covered += 1;
        view.bounds = Some(match view.bounds {
            None => [x, y, x, y],
            Some([x0, y0, x1, y1]) => [x0.min(x), y0.min(y), x1.max(x), y1.max(y)],
        });
    }
    views
}

#[test]
fn materials_and_bake_share_each_surfaces_shading() {
    use surface::Shading;
    let options = flora("tg_english_oak");
    for card in [None, Some(vec![Handle::default()])] {
        let authored = card.is_some();
        let mut materials = Assets::<InstancedStandardMaterial>::default();
        let mut images = Assets::<Image>::default();
        let request = Request::new(
            options.specimen_id(1, 0),
            options.clone(),
            Ok(None),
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
        texture_binding_view_dimension: None,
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
            texture_binding_view_dimension: None,
        })
    });
    let views = targets
        .each_ref()
        .map(|t| t.create_view(&Default::default()));

    // Bake and read both targets back.
    let pipeline = bake::pipeline(&device);
    let sphere = buffer(
        bytemuck::cast_slice(&[0f32, 0., 0., 1.]),
        wgpu::BufferUsages::UNIFORM,
    );
    let mut encoder = device.create_command_encoder(&Default::default());
    bake::encode(
        &device,
        &mut encoder,
        &pipeline,
        &sphere,
        &parts,
        views.each_ref(),
        &[true, false].map(|bark| bake::Surface {
            repeat: [bark; 2],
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
    // A two-channel texel longer than 1, as compression can store, gets a
    // zero Z rather than an undefined normal. The bitangent here is -Z.
    let flat = Vec3::new(1., 0., -1.).normalize();
    let views = bake_quad(1, 255, Some((Rg8Unorm, &[255, 255])), leaf, 1.);
    assert_normals(&views, flat, -flat);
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

#[test]
fn an_empty_measurement_fails_instead_of_framing_nothing() {
    use surface::Sphere;
    let sphere = Sphere::from_measured([1., 2., 3., 4.]).unwrap();
    assert_eq!(sphere.center, Vec3::new(1., 2., 3.));
    assert!(sphere.frame_radius() > 4. && sphere.frame_radius() < 4.04);
    // No vertices drawn: the radius stays zero and the bounds are unset.
    for values in [
        [0.; 4],
        [f32::NAN, f32::NAN, f32::NAN, 0.],
        [0., 0., 0., f32::NAN],
    ] {
        let error = Sphere::from_measured(values).unwrap_err();
        assert!(error.contains("empty"), "{error}");
    }
}

#[test]
fn meshes_are_drawn_before_the_impostor_is_measured() {
    use surface::{FRAME_MARGIN, Sphere};
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Shader>()
        .init_asset_loader::<ShaderLoader>()
        .init_asset::<Mesh>()
        .init_asset::<Image>()
        .init_asset::<ImpostorMaterial>()
        .insert_resource(ImpostorQuad(Handle::default()))
        .add_plugins(FloraPlugin);
    let options = flora("tg_english_oak");
    let spawn = |app: &mut App, seed| {
        let entity = app
            .world_mut()
            .spawn(FloraBatch {
                specimen: options.specimen_id(seed, 0),
                options: options.clone(),
                copies: vec![(CopyAddress::default(), Affine3A::IDENTITY)].into(),
            })
            .id();
        app.update();
        let job = app.world().get::<Job>(entity).unwrap().0.clone();
        (entity, job)
    };
    let slot =
        |app: &App, entity| app.world().get::<InstanceBatch>(entity).unwrap().slots[0].clone();

    // Nothing is drawn as an impostor until the GPU has submitted the work.
    let (entity, job) = spawn(&mut app, 1);
    assert!(app.world().get::<FloraGenerating>(entity).is_some());
    assert!(!slot(&app, entity).impostor);

    // Once submitted, the meshes are drawn while the frame is measured.
    job.submitted.set(Ok(())).unwrap();
    app.update();
    assert!(app.world().get::<FloraGenerating>(entity).is_none());
    let meshes = slot(&app, entity);
    assert!(!meshes.impostor);
    assert_eq!(meshes.parts.len(), 4);
    assert!(meshes.parts.iter().all(|p| p.step.is_mesh()));
    app.update();
    assert!(!slot(&app, entity).impostor);

    // The measurement turns the impostor on, framed around its sphere.
    let sphere = Sphere {
        center: Vec3::new(0.5, 4., -0.25),
        radius: 4.,
    };
    job.measured.set(Ok(sphere)).unwrap();
    app.update();
    let drawn = slot(&app, entity);
    assert!(drawn.impostor);
    assert_eq!(drawn.parts[..4], meshes.parts[..]);
    let impostor = &drawn.parts[4];
    assert_eq!(impostor.step, Step::Impostor);
    let material = app
        .world()
        .resource::<Assets<ImpostorMaterial>>()
        .get(&impostor.material.clone().typed::<ImpostorMaterial>())
        .unwrap();
    assert_eq!(material.extension.params.center, sphere.center);
    assert_eq!(material.extension.params.radius, 4. * FRAME_MARGIN);

    // A specimen that measures as empty fails.
    let (empty, job) = spawn(&mut app, 2);
    job.submitted.set(Ok(())).unwrap();
    app.update();
    job.measured.set(Sphere::from_measured([0.; 4])).unwrap();
    app.update();
    let failed = app.world().get::<FloraFailed>(empty).unwrap();
    assert!(failed.0.contains("empty"), "{}", failed.0);
    assert!(app.world().get::<InstanceBatch>(empty).is_none());
}

/// A project texture named `project_bark`, distinct from the species bark,
/// and a library holding it, as an app would set it.
fn project_bark() -> (TextureOptions, procgena_core::library::Library) {
    let mut texture = TextureOptions::find(
        &project_library(&TextureOptions::default()),
        "builtin:silver_furrowed_bark",
    )
    .unwrap();
    texture.resolution = 256;
    texture.relief = 2.;
    texture.cracks = 1.;
    texture.scale = 0.5;
    let library = project_library(&texture);
    (texture, library)
}

/// A library of the built-in textures in the assets folder whose project
/// has `texture` named `project_bark`.
fn project_library(texture: &TextureOptions) -> procgena_core::library::Library {
    let json = texture.reference();
    let json = json.strip_prefix("texture:").unwrap();
    let mut library = procgena_core::library::Library::new();
    library.register::<TextureRecipe>();
    library
        .load_assets(&procgena_core::library::assets_dir())
        .expect("the assets folder reads");
    library
        .add(
            "texture",
            "project_bark",
            &format!("name: Project Bark\ntexture: {json}\n"),
            None,
        )
        .unwrap();
    library
}

#[test]
fn a_requests_bark_texture_comes_from_the_apps_library() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Shader>()
        .init_asset_loader::<ShaderLoader>()
        .init_asset::<Mesh>()
        .init_asset::<Image>()
        .add_plugins(FloraPlugin);
    let (texture, library) = project_bark();
    app.world_mut().resource_mut::<AssetLibrary>().set(library);
    let mut options = flora("tg_english_oak");
    options.bark_texture = "project_bark".into();
    let entity = app
        .world_mut()
        .spawn(FloraBatch {
            specimen: options.specimen_id(3, 0),
            options,
            copies: vec![(CopyAddress::default(), Affine3A::IDENTITY)].into(),
        })
        .id();
    app.update();
    let job = &app.world().get::<Job>(entity).unwrap().0;
    assert_eq!(job.bark, Ok(Some(texture)));
    // The bark maps are made at the texture's own size.
    let images = app.world().resource::<Assets<Image>>();
    let albedo = images.get(&job.maps[0][0]).unwrap();
    assert_eq!(albedo.texture_descriptor.size.width, 256);
}

/// Read back the top level of a square RGBA8 image from the render world.
fn read_image(world: &World, handle: &Handle<Image>) -> Vec<u8> {
    use bevy::render::{
        render_asset::RenderAssets,
        renderer::{RenderDevice, RenderQueue},
        texture::GpuImage,
    };
    let image = &world
        .resource::<RenderAssets<GpuImage>>()
        .get(handle)
        .unwrap()
        .texture;
    let side = image.width();
    let device = world.resource::<RenderDevice>();
    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(side * side * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        image.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &staging,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(side * 4),
                rows_per_image: None,
            },
        },
        wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
    );
    world.resource::<RenderQueue>().submit([encoder.finish()]);
    staging
        .slice(..)
        .map_async(wgpu::MapMode::Read, |result| result.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    staging.slice(..).get_mapped_range().unwrap().to_vec()
}

#[test]
#[ignore = "requires a GPU"]
fn gpu_a_project_bark_texture_shapes_the_relief_and_the_paint() {
    // The same oak, naming `project_bark`, grown in apps whose libraries
    // give that name one texture, another, and the first again.
    let (texture, _) = project_bark();
    let mut other = texture.clone();
    other.relief = 0.2;
    other.cracks = 0.1;
    other.color = [0.8, 0.2, 0.1];
    let mut oak = flora("tg_english_oak");
    oak.bark_texture = "project_bark".into();
    let grow = |texture: &TextureOptions| {
        let mut app = gpu_app();
        app.world_mut()
            .resource_mut::<AssetLibrary>()
            .set(project_library(texture));
        let entity = spawn_options(&mut app, "project_bark", oak.clone());
        let world = app.sub_app(RenderApp).world();
        let job = &app.world().get::<Job>(entity).unwrap().0;
        assert_eq!(job.bark.as_ref().unwrap().as_ref(), Some(texture));
        // Only the wood has bark relief. Growth may write the same
        // vertices in another order.
        let mesh = &world.resource::<ExternalMeshes>().0[&job.ids[0][0]];
        let [wood, ..] = read_counts(world, mesh);
        let mut positions: Vec<[u32; 3]> = read_positions(world, mesh)
            .iter()
            .take(wood as usize)
            .map(|p| p.to_array().map(f32::to_bits))
            .collect();
        positions.sort_unstable();
        (positions, read_image(world, &job.maps[0][0]))
    };
    let first = grow(&texture);
    let second = grow(&other);
    let again = grow(&texture);
    assert!(first.0 == again.0, "the same texture gives the same relief");
    assert!(first.1 == again.1, "the same texture gives the same paint");
    assert!(first.0 != second.0, "the relief comes from the library");
    assert!(first.1 != second.1, "the paint comes from the library");
}
