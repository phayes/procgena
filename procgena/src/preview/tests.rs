use super::render::*;
use futures_lite::future::block_on;
use procgena_gpu::{Generator, KINDS, Specimen, asset_library};
use wgpu::*;

/// The built-in flora recipe `key`, as a specimen.
fn flora(key: &str) -> Specimen {
    static LIBRARY: std::sync::LazyLock<procgena_core::library::Library> =
        std::sync::LazyLock::new(asset_library);
    let recipe = LIBRARY.resolve::<procgena_flora::FloraRecipe>(key).unwrap();
    Specimen::of(&*recipe)
}

/// As [`flora`], with leaf cards where the recipe asks for sprigs.
fn flora_with_cards(key: &str) -> Specimen {
    super::without_sprigs(flora(key))
}

/// The bigleaf maple with the authored maple card in place of single leaves.
fn card_maple() -> Specimen {
    let mut maple = flora_with_cards("tg_bigleaf_maple");
    std::sync::Arc::make_mut(&mut maple.value)["recipe"]["leafCard"] = "maple".into();
    maple
}

#[test]
#[ignore = "requires a GPU"]
fn gallery() {
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut stage = Stage::new(&device);
    let generator = Generator::new(&device);
    let n = 320;
    let target = Target::new(&device, [n, n]);
    let size = Extent3d {
        width: n,
        height: n,
        depth_or_array_layers: 1,
    };
    let output = device.create_texture(&TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: FORMAT,
        usage: TextureUsages::COPY_SRC | TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    // Exercise every native rendering family, then the entire studio
    // collection. Only the collection and two original trees go on the sheet.
    let registry = asset_library();
    let mut recipes = Vec::new();
    let studio = |p: &procgena_core::library::Entry| p.group == crate::studio::STUDIO_GROUP;
    for kind in KINDS {
        for p in registry
            .entries(kind)
            .into_iter()
            .filter(|p| !studio(p))
            .take(4)
        {
            let spec = Specimen::resolve(&registry, kind, &p.key, p.layer).unwrap();
            recipes.push((p.key, spec));
        }
    }
    let skip = recipes.len();
    for key in ["tg_english_oak", "tg_douglas_fir"] {
        recipes.push((key.to_owned(), flora(key)));
    }
    for kind in KINDS {
        for p in registry.entries(kind).into_iter().filter(|p| studio(p)) {
            let spec = Specimen::resolve(&registry, kind, &p.key, p.layer).unwrap();
            recipes.push((p.key, spec));
        }
    }
    let mut sheet = image::RgbaImage::new(n * 4, n * (recipes.len() - skip).div_ceil(4) as u32);
    for (ordinal, (key, spec)) in recipes.into_iter().enumerate() {
        let mut encoder = device.create_command_encoder(&Default::default());
        let host = super::SampleHost::default();
        let gpu = (&device, &queue);
        let grown =
            super::grow_to_show(gpu, &generator, &mut encoder, &spec, host, &registry, None);
        let mut mesh = grown.unwrap().shown;
        let count = mesh.vertex_count;
        let mut renders = Vec::new();
        for (vertices, isolate) in [(count, false), (0, false), (count, true)] {
            if isolate && ordinal != 0 {
                break;
            }
            mesh.vertex_count = vertices;
            if vertices == 0 {
                mesh.indirect = None;
            }
            stage.draw(
                &queue,
                &device,
                &mut encoder,
                &mesh,
                &target,
                &output.create_view(&Default::default()),
                // No trellis on the first ash. An isolated view should
                // match the empty backdrop, including the shadow map.
                View {
                    isolate,
                    focus: if isolate { 1 << 8 } else { 0 },
                    ..Default::default()
                },
                None,
            );
            let buffer = device.create_buffer(&BufferDescriptor {
                label: None,
                size: (n * n * 4) as u64,
                usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            encoder.copy_texture_to_buffer(
                output.as_image_copy(),
                TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(n * 4),
                        rows_per_image: None,
                    },
                },
                size,
            );
            queue.submit([encoder.finish()]);
            encoder = device.create_command_encoder(&Default::default());
            buffer.map_async(MapMode::Read, .., |r| r.unwrap());
            device.poll(PollType::wait_indefinitely()).unwrap();
            let pic =
                image::RgbaImage::from_raw(n, n, buffer.get_mapped_range(..).unwrap().to_vec())
                    .unwrap();
            renders.push(pic);
        }
        if ordinal == 0 {
            assert!(
                renders[1] == renders[2],
                "non-selected surfaces or shadows visible"
            );
        }
        let pic = &renders[0];
        let visible = pic
            .pixels()
            .zip(renders[1].pixels())
            .filter(|(p, q)| p != q)
            .count();
        assert!(
            visible > 75 && visible < 85000,
            "{} covers {visible} pixels",
            key
        );
        let Some(i) = ordinal.checked_sub(skip) else {
            continue;
        };
        image::imageops::replace(
            &mut sheet,
            pic,
            (i % 4) as i64 * n as i64,
            (i / 4) as i64 * n as i64,
        );
    }
    if let Some(path) = std::env::var_os("PROCGENA_GALLERY") {
        sheet.save(path).unwrap();
    }
}

// Probe a real tree through the same projection and leaf mask as the UI.
#[test]
#[ignore = "requires a GPU"]
fn pick_oak() {
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut stage = Stage::new(&d);
    let mut e = d.create_command_encoder(&Default::default());
    let s = flora("tg_english_oak");
    let mesh = Generator::new(&d)
        .encode_flora(&d, &mut e, &s, None, false)
        .unwrap();
    let target = Target::new(&d, [256, 256]);
    let output = d.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d {
            width: 256,
            height: 256,
            depth_or_array_layers: 1,
        },
        format: FORMAT,
        sample_count: 1,
        mip_level_count: 1,
        dimension: TextureDimension::D2,
        usage: TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let (tx, rx) = std::sync::mpsc::channel();
    // On the trunk, above the root flare at its base.
    let trunk = [0.525, 0.70];
    for (i, at) in [
        [0.02, 0.05],
        trunk,
        [0.5, 0.44],
        [0.5, 0.42],
        [0.51, 0.36],
        [0.48, 0.40],
        [0.47, 0.42],
        [0.49, 0.46],
        trunk,
    ]
    .into_iter()
    .enumerate()
    {
        let tx = tx.clone();
        stage.draw(
            &q,
            &d,
            &mut e,
            &mesh,
            &target,
            &output.create_view(&Default::default()),
            View {
                isolate: i == 8,
                focus: 1 << 7,
                ..Default::default()
            },
            Some(Pick {
                at,
                done: Box::new(move |id, _| tx.send((at, id)).unwrap()),
            }),
        );
    }
    q.submit([e.finish()]);
    d.poll(PollType::wait_indefinitely()).unwrap();
    let hits = rx.try_iter().collect::<Vec<_>>();
    assert_eq!(hits.len(), 9);
    assert!(
        hits.contains(&(trunk, 0)),
        "isolated leaves still hit the trunk {hits:?}"
    );
    assert!(hits.contains(&([0.02, 0.05], 0)), "sky {hits:?}");
    assert!(hits.contains(&(trunk, 2 << 24)), "trunk {hits:?}");
    assert!(
        hits.iter()
            .any(|(_, id)| id >> 24 == 7 && id & 0xffffff != 0),
        "leaf {hits:?}"
    );
}

#[test]
#[ignore = "requires a GPU"]
fn exported_maple_has_embedded_cutout_foliage() {
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut e = d.create_command_encoder(&Default::default());
    let mesh = super::grow(
        &Generator::new(&d),
        &d,
        &mut e,
        &card_maple(),
        &asset_library(),
    )
    .unwrap();
    q.submit([e.finish()]);
    let verts = mesh.read_vertices(&d, &q).unwrap();
    let path = std::env::temp_dir().join(format!("procgena-maple-{}.glb", std::process::id()));
    super::export::write(
        &path,
        &verts,
        &mesh.materials,
        &asset_library(),
        Some((&d, &q)),
        mesh.indirect.as_ref(),
    )
    .unwrap();
    let doc = gltf::Gltf::open(&path).unwrap();
    let leaf = doc
        .meshes()
        .next()
        .unwrap()
        .primitives()
        .find(|p| p.material().alpha_mode() == gltf::material::AlphaMode::Mask)
        .unwrap();
    assert!(leaf.get(&gltf::Semantic::TexCoords(0)).is_some());
    let texture = leaf
        .material()
        .pbr_metallic_roughness()
        .base_color_texture()
        .unwrap();
    let gltf::image::Source::View { view, .. } = texture.texture().source().source() else {
        panic!("missing embedded PNG")
    };
    let start = view.offset();
    let rgba = image::load_from_memory(&doc.blob.as_ref().unwrap()[start..start + view.length()])
        .unwrap()
        .into_rgba8();
    assert!(rgba.pixels().any(|p| p[3] == 0) && rgba.pixels().any(|p| p[3] > 240));
    std::fs::remove_file(path).unwrap();
}

pub(super) fn readable_output(d: &Device, [width, height]: [u32; 2]) -> Texture {
    d.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        dimension: TextureDimension::D2,
        format: FORMAT,
        sample_count: 1,
        mip_level_count: 1,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

#[test]
#[ignore = "requires a GPU"]
fn recipe_burial_lowers_visible_and_pickable_surfaces() {
    use super::ecotope::buffer;
    use glam::{Mat4, Vec3};
    use procgena_core::library::Layer;
    use std::sync::Arc;

    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut stage = Stage::new(&d);
    let mut e = d.create_command_encoder(&Default::default());
    let generator = Generator::new(&d);
    let target = Target::new(&d, [128, 128]);
    let output = readable_output(&d, target.size);
    let colour = output.create_view(&Default::default());
    const STRIDE: u64 = COPY_BYTES_PER_ROW_ALIGNMENT as u64;
    let pixels = d.create_buffer(&BufferDescriptor {
        label: Some("One RGBA pixel per probe"),
        size: 16 * STRIDE,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let registry = asset_library();
    let mut stone = Specimen::resolve(&registry, "stone", "boulder", Layer::BuiltIn).unwrap();
    let o = Arc::make_mut(&mut stone.value);
    // Smooth sphere 1.6 m across, resting on y = 0 before burial.
    o["scale"] = 2.0.into();
    o["carve"]["steps"] = 0.into();
    o["carve"]["base_radius"] = 0.775.into();
    o["surface"]["displacement_scale"] = 0.0.into();
    o["placement"]["settle"] = false.into();
    o["placement"]["min_embed_fraction"] = 0.25.into();
    o["placement"]["max_embed_fraction"] = 0.25.into();
    let rock = generator.encode(&d, &mut e, &stone).unwrap();
    let atlas = stage.bake(&q, &d, &mut e, &rock);

    let mut wood =
        Specimen::resolve(&registry, "deadwood", "fresh_cut_log", Layer::BuiltIn).unwrap();
    let o = Arc::make_mut(&mut wood.value);
    o["settle"]["burial"] = 0.25.into();
    o["settle"]["settle"] = false.into();
    o["taper"] = 1.0.into();
    o["stubs"]["per_metre"] = 0.0.into();
    for key in ["bend", "wobble", "lumps"] {
        o["shape"][key] = 0.0.into();
    }
    let log = generator.encode(&d, &mut e, &wood).unwrap();

    let mut probes = Vec::new();
    let mut probe = |batch: &Batch<'_>, frame, y, expected| {
        let mut view = View {
            yaw: 0.,
            pitch: 0.,
            zoom: 12.,
            mode: Mode::Reference,
            ..Default::default()
        };
        view.centre_on(Vec3::Y * y);
        let (tx, rx) = std::sync::mpsc::channel();
        stage.draw_batches(
            &q,
            &d,
            &mut e,
            std::slice::from_ref(batch),
            &target,
            &colour,
            view,
            Some(Pick {
                at: [0.5, 0.5],
                done: Box::new(move |id, _| tx.send(id).unwrap()),
            }),
            frame,
        );
        let mut centre = output.as_image_copy();
        centre.origin = Origin3d { x: 64, y: 64, z: 0 };
        e.copy_texture_to_buffer(
            centre,
            TexelCopyBufferInfo {
                buffer: &pixels,
                layout: TexelCopyBufferLayout {
                    offset: STRIDE * probes.len() as u64,
                    bytes_per_row: Some(COPY_BYTES_PER_ROW_ALIGNMENT),
                    ..Default::default()
                },
            },
            Extent3d::default(),
        );
        probes.push((rx, y, expected));
    };
    let mut batch = Batch {
        mesh: &rock,
        transforms: buffer(&d, &[Mat4::IDENTITY.to_cols_array()]).into(),
        cast_shadow: true,
        draw: Draw::Mesh,
        pick_id: 0,
    };
    // At zero pitch the centre of an even backdrop is independent of pan.
    probe(&batch, Frame::Specimen, 0.7, 0);
    // The single specimen is framed by its full height. Its visible
    // interval shrinks from [-0.5, 0.5] to [-0.5, 0.25].
    probe(&batch, Frame::Specimen, 0.2, 1 << 24);
    probe(&batch, Frame::Specimen, 0.3, 0);
    probe(&batch, Frame::Specimen, -0.6, 0);

    // At 1.5x size with a further 10 cm of entry sink the top is at
    // 1.5 * (1.6 - 0.4) - 0.1 = 1.7 m. The patch is centred at y = 5 m.
    let transform = Mat4::from_translation(Vec3::NEG_Y * 0.1) * Mat4::from_scale(Vec3::splat(1.5));
    batch.transforms = buffer(&d, &[transform.to_cols_array()]).into();
    batch.pick_id = 3;
    for (height, id) in [(1.6, 3), (1.8, 0), (-0.3, 0)] {
        probe(&batch, Frame::Ecotope, (height - 5.) / 24., id);
    }
    let biome = Frame::Biome {
        span: 8.,
        centre: Vec3::ZERO,
        scale: 1.,
        ground: None,
        eye: None,
    };
    for card in [None, Some(&atlas)] {
        batch.draw = card.map_or(Draw::Mesh, Draw::Card);
        probe(&batch, biome, 1.55 / 8., 3);
        probe(&batch, biome, 1.85 / 8., 0);
    }

    // A straight 40 cm log with 10 cm of burial reaches 30 cm.
    batch.mesh = &log;
    batch.draw = Draw::Mesh;
    batch.transforms = buffer(&d, &[Mat4::from_translation(-Vec3::X).to_cols_array()]).into();
    probe(&batch, Frame::Ecotope, (0.25 - 5.) / 24., 3);
    probe(&batch, Frame::Ecotope, (0.35 - 5.) / 24., 0);
    q.submit([e.finish()]);
    pixels.map_async(MapMode::Read, .., |r| r.unwrap());
    d.poll(PollType::wait_indefinitely()).unwrap();
    let bytes = pixels.get_mapped_range(..).unwrap();
    let samples = bytes.as_chunks::<{ STRIDE as usize }>().0;
    let backdrop = &samples[0][..4];
    for ((rx, y, expected), sample) in probes.into_iter().zip(samples).skip(1) {
        let pixel = &sample[..4];
        assert_eq!(rx.try_recv().unwrap(), expected, "at y = {y}");
        assert_eq!(
            pixel != backdrop,
            expected != 0,
            "colour {pixel:?} at y = {y}"
        );
    }
}

// The first entry and the first instance of the second entry are offscreen.
// A hit requires the second translation, instance count and batch ID to agree.
#[test]
#[ignore = "requires a GPU"]
fn pick_translated_ecotope_instance() {
    use super::ecotope::buffer;
    use glam::{Mat4, Vec3};
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut stage = Stage::new(&d);
    let mut e = d.create_command_encoder(&Default::default());
    let s = flora("tg_english_oak");
    let mesh = Generator::new(&d)
        .encode_flora(&d, &mut e, &s, None, false)
        .unwrap();
    let target = Target::new(&d, [256, 256]);
    let output = attachment(&d, [256, 256], FORMAT, 1);
    let outside = Mat4::from_translation(100. * Vec3::X).to_cols_array();
    // The Ecotope frame looks at y = 5 m. Aim just above the trunk base.
    let centre = Mat4::from_translation(4.94 * Vec3::Y).to_cols_array();
    let packed = buffer(&d, &[outside, outside, centre]);
    let batches = [
        Batch {
            mesh: &mesh,
            draw: Draw::Mesh,
            cast_shadow: true,
            pick_id: 1,
            transforms: Transforms::range(&packed, 0..64),
        },
        Batch {
            mesh: &mesh,
            draw: Draw::Mesh,
            cast_shadow: true,
            pick_id: 2,
            transforms: Transforms::range(&packed, 64..192),
        },
    ];
    let (tx, rx) = std::sync::mpsc::channel();
    stage.draw_batches(
        &q,
        &d,
        &mut e,
        &batches,
        &target,
        &output,
        View {
            yaw: 0.,
            pitch: 0.,
            ..Default::default()
        },
        Some(Pick {
            at: [0.5, 0.5],
            done: Box::new(move |id, _| tx.send(id).unwrap()),
        }),
        Frame::Ecotope,
    );
    q.submit([e.finish()]);
    d.poll(PollType::wait_indefinitely()).unwrap();
    assert_eq!(rx.try_recv().unwrap(), 2);
}

#[test]
#[ignore = "requires a GPU"]
fn figure_stands_where_the_floor_was_clicked() {
    use glam::Vec2;
    const SIZE: u32 = 256;
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut stage = Stage::new(&d);
    let target = Target::new(&d, [SIZE; 2]);
    let output = readable_output(&d, [SIZE; 2]);
    let view = View {
        zoom: 4.,
        figure: true,
        ..Default::default()
    };
    // Draws an empty Ecotope with `view`, optionally picking `at`, and
    // returns the picture and the pick's result.
    let draw = |stage: &mut Stage, view: View, at: Option<[f32; 2]>| {
        let mut e = d.create_command_encoder(&Default::default());
        let (tx, rx) = std::sync::mpsc::channel();
        let pick = at.map(|at| Pick {
            at,
            done: Box::new(move |id, ground| tx.send((id, ground)).unwrap()),
        });
        stage.draw_batches(
            &q,
            &d,
            &mut e,
            &[],
            &target,
            &output.create_view(&Default::default()),
            view,
            pick,
            Frame::Ecotope,
        );
        let read = d.create_buffer(&BufferDescriptor {
            label: None,
            size: u64::from(SIZE * SIZE * 4),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        e.copy_texture_to_buffer(
            output.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &read,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE * 4),
                    rows_per_image: None,
                },
            },
            output.size(),
        );
        q.submit([e.finish()]);
        read.map_async(MapMode::Read, .., |r| r.unwrap());
        d.poll(PollType::wait_indefinitely()).unwrap();
        let bytes = read.get_mapped_range(..).unwrap().to_vec();
        read.unmap();
        let picture = image::RgbaImage::from_raw(SIZE, SIZE, bytes).unwrap();
        (picture, rx.try_recv().ok())
    };

    // The click lands on the floor where the ray from the camera through the
    // clicked pixel meets it. The Ecotope frame is 24 m per stage unit,
    // centred 5 m up.
    let at = [0.5, 0.62];
    let (hidden, picked) = draw(
        &mut stage,
        View {
            figure: false,
            ..view
        },
        Some(at),
    );
    let (id, ground) = picked.expect("the pick reports back");
    assert_eq!(id, 0, "nothing stands on the empty floor");
    let ground = Vec2::from(ground.expect("the click lands on the floor"));
    let [right, up, eye] = view.axes();
    // The camera sees 45 degrees, and 1.44 stage units at the point it looks at.
    let half = 0.72 / view.zoom;
    let camera = eye * (half / 22.5f32.to_radians().tan());
    let through = (right * (at[0] * 2. - 1.) - up * (at[1] * 2. - 1.)) * half;
    let ray = through - camera;
    let floor = -5. / super::ecotope::WIDTH;
    let hit = (camera + ray * ((floor - camera.y) / ray.y)) * super::ecotope::WIDTH;
    assert!(
        ground.distance(Vec2::new(hit.x, hit.z)) < 0.05,
        "{ground} is not under the click at {hit}"
    );

    // Standing there, the figure changes only a person-sized patch of
    // pixels whose lowest row is the clicked pixel.
    let (shown, _) = draw(
        &mut stage,
        View {
            figure_at: Some(ground.to_array()),
            ..view
        },
        None,
    );
    let changed: Vec<_> = shown
        .enumerate_pixels()
        .filter(|(x, y, p)| {
            let before = hidden.get_pixel(*x, *y);
            (0..3).any(|c| p[c].abs_diff(before[c]) > 24)
        })
        .map(|(x, y, _)| Vec2::new(x as f32, y as f32))
        .collect();
    assert!(!changed.is_empty(), "the figure is drawn");
    let low = changed.iter().copied().reduce(Vec2::min).unwrap();
    let high = changed.iter().copied().reduce(Vec2::max).unwrap();
    // Things look larger the closer they are to the camera.
    let scale = |p: glam::Vec3| {
        let distance = (camera - p / super::ecotope::WIDTH).dot(eye);
        SIZE as f32 / (2. * super::ecotope::WIDTH * distance * 22.5f32.to_radians().tan())
    };
    let row = |p: glam::Vec3| -p.dot(up) * scale(p);
    let pixels_per_metre = scale(hit);
    let tall = row(hit) - row(hit + 1.75 * glam::Vec3::Y);
    let size = high - low;
    assert!(
        (size.y - tall).abs() < 3.,
        "{} px tall, expected {tall}",
        size.y
    );
    assert!(size.x < 0.7 * pixels_per_metre, "{} px wide", size.x);
    let click = Vec2::from(at) * SIZE as f32;
    assert!(
        (high.y - click.y).abs() < 3.,
        "feet at {}, click at {click}",
        high.y
    );
    assert!(((low.x + high.x) * 0.5 - click.x).abs() < 3.);
}

#[test]
#[ignore = "requires a GPU"]
fn draw_biome_at_region_and_specimen_scales() {
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut stage = Stage::new(&d);
    let mut e = d.create_command_encoder(&Default::default());

    let file = crate::recipes::builtin_library()
        .resolve::<procgena_biome::BiomeFile>("pine_glade")
        .unwrap();
    let subject = super::Subject::alone(Specimen::of(&*file));
    use super::ecotope::{Prepared, Scene, Upload};
    let generator = Generator::new(&d);
    let data = Prepared::new(&subject, None, Default::default(), false).unwrap();
    let scene = Scene::upload(
        Upload {
            device: &d,
            queue: &q,
            stage: &mut stage,
            encoder: &mut e,
            generator: &generator,
        },
        &subject,
        None,
        data,
    )
    .unwrap();
    let region = scene.region().unwrap();
    assert!(scene.labels.iter().any(|n| n.starts_with("glade / ")));
    assert!(scene.labels.iter().any(|n| n.starts_with("pines / ")));
    let size = [256, 256];
    let output = attachment(&d, size, FORMAT, 1);
    let target = Target::new(&d, size);
    let mut view = View {
        pitch: 1.4,
        ..Default::default()
    };
    let mut terrain = super::terrain::Stage::new(&d, &q).unwrap();
    let surface = terrain.biome_thumbnail(&d, &mut e, region).unwrap();
    let far = scene.batches(&d, &mut e, view, size);
    assert!(
        far.iter()
            .filter(|b| matches!(b.draw, Draw::Asset(_)))
            .count()
            >= 2
    );
    stage.draw_batches(
        &q,
        &d,
        &mut e,
        &far,
        &target,
        &output,
        view,
        None,
        scene.frame(&d, &q, view, Some(&surface)),
    );
    // Just outside the east side of the square shown but inside the 64 m
    // base tile margin. The full rectangular field must not be pickable here.
    let x = ((0.5 * region.span + 16.) / (1.44 * region.span)) as f32;
    let map = View {
        yaw: 0.,
        coverage: true,
        ..view
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let pick = Pick {
        at: [0.5 + x, 0.5],
        done: Box::new(move |id, _| tx.send(id).unwrap()),
    };
    stage.draw_batches(
        &q,
        &d,
        &mut e,
        &[],
        &target,
        &output,
        map,
        Some(pick),
        scene.frame(&d, &q, map, Some(&surface)),
    );
    q.submit([e.finish()]);
    d.poll(PollType::wait_indefinitely()).unwrap();
    assert_eq!(rx.try_recv().unwrap(), 0);
    let mut e = d.create_command_encoder(&Default::default());
    let origin = glam::Vec3::new(
        -region.centre.x as f32,
        region.height(glam::DVec2::ZERO) - region.origin,
        -region.centre.y as f32,
    ) / region.span as f32;
    view.centre_on(origin);
    terrain.check_biome_cache(&d, &q, region, view, size);
    view.zoom = 360.;
    view.centre_on(origin);
    let window = region.window(view, size);
    assert_ne!(window, Default::default());
    let data = Prepared::new(&subject, Some(region.clone()), window, false).unwrap();
    let near = Scene::upload(
        Upload {
            device: &d,
            queue: &q,
            stage: &mut stage,
            encoder: &mut e,
            generator: &generator,
        },
        &subject,
        Some(&scene),
        data,
    )
    .unwrap();
    let batches = near.batches(&d, &mut e, view, size);
    let (tx, rx) = std::sync::mpsc::channel();
    stage.draw_batches(
        &q,
        &d,
        &mut e,
        &batches,
        &target,
        &output,
        view,
        Some(Pick {
            at: [0.5, 0.5],
            done: Box::new(move |id, _| tx.send(id).unwrap()),
        }),
        near.frame(&d, &q, view, terrain.scene()),
    );
    q.submit([e.finish()]);
    d.poll(PollType::wait_indefinitely()).unwrap();
    let (meshes, triangles) = near.mesh_counts(&d, &q, &batches);
    assert!(meshes > 0 && triangles > 0);
    assert!(rx.try_recv().unwrap() > 0);
    let mut e = d.create_command_encoder(&Default::default());
    let (tx, rx) = std::sync::mpsc::channel();
    for tags in [true, false] {
        view.landforms = tags;
        view.coverage = !tags;
        let batches = near.batches(&d, &mut e, view, size);
        assert!(batches.is_empty());
        let frame = near.frame(&d, &q, view, terrain.scene());
        let tx = tx.clone();
        let pick = Pick {
            at: [0.5, 0.5],
            done: Box::new(move |id, _| tx.send(id).unwrap()),
        };
        stage.draw_batches(
            &q,
            &d,
            &mut e,
            &batches,
            &target,
            &output,
            view,
            Some(pick),
            frame,
        );
    }
    q.submit([e.finish()]);
    d.poll(PollType::wait_indefinitely()).unwrap();
    for _ in 0..2 {
        assert_eq!(rx.try_recv().unwrap(), near.labels.len() as u32 + 1);
    }
}

#[test]
fn zoom_keeps_cursor_over_the_same_position_even_at_limit() {
    let mut view = View {
        zoom: 4.,
        pan: [0.5, -1.],
        ..Default::default()
    };
    view.zoom_at(3., [1., 0.25]);
    assert_eq!(view.pan, [-0.5, -3.5]);
    view.zoom_at(1000., [1., 0.25]);
    assert_eq!(view.zoom, 2048.);
    assert_eq!(view.pan, [-255., -639.75]);
}

#[test]
#[ignore = "benchmarks the full region on a GPU"]
fn measure_regional_drawing() {
    use super::{
        biome::Region,
        ecotope::{Prepared, Scene, Upload},
        tiles::Tiles,
    };
    use std::{
        sync::{Arc, atomic::AtomicBool},
        time::Instant,
    };
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut stage = Stage::new(&d);
    let generator = Generator::new(&d);
    let size = [1024, 1024];
    let target = Target::new(&d, size);
    let output = d
        .create_texture(&TextureDescriptor {
            label: Some("Biome drawing benchmark"),
            size: Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            format: FORMAT,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default());
    let library = crate::recipes::builtin_library();
    for name in ["pine_glade", "rock_garden"] {
        let file = library.resolve::<procgena_biome::BiomeFile>(name).unwrap();
        let subject = super::Subject::alone(Specimen::of(&*file));
        let biomes = subject.biomes().unwrap();
        let region = Region::new(&biomes).unwrap();
        let cache = Arc::new(Tiles::populate(&biomes, &region, &AtomicBool::new(false)).unwrap());
        let started = Instant::now();
        let data = Prepared::regional(
            &biomes,
            Arc::new(
                super::biome::Survey::sample(region, &biomes, Default::default(), false).unwrap(),
            ),
            false,
            Some(cache.clone()),
        )
        .unwrap();
        let gather = started.elapsed();
        let mut e = d.create_command_encoder(&Default::default());
        let now = Instant::now();
        let scene = Scene::upload(
            Upload {
                device: &d,
                queue: &q,
                stage: &mut stage,
                encoder: &mut e,
                generator: &generator,
            },
            &subject,
            None,
            data,
        )
        .unwrap();
        q.submit([e.finish()]);
        d.poll(PollType::wait_indefinitely()).unwrap();
        let bake = now.elapsed();
        // Bake the cards and canopy tiles again once every texture has loaded.
        let deadline = Instant::now() + std::time::Duration::from_secs(90);
        while stage.maps.waiting() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(4));
            assert_eq!(stage.maps.poll(&d, &q).1, None);
        }
        let mut e = d.create_command_encoder(&Default::default());
        scene.refresh_bakes(&d, &q, &mut e, &mut stage, None);
        q.submit([e.finish()]);
        stage.maps.check_paint().unwrap();
        let view = View {
            pitch: 1.05,
            zoom: 0.8,
            ..Default::default()
        };
        let mut e = d.create_command_encoder(&Default::default());
        let batches = scene.batches(&d, &mut e, view, size);
        let terrain = super::terrain::Stage::new(&d, &q).unwrap();
        let surface = terrain
            .biome_thumbnail(&d, &mut e, scene.region().unwrap())
            .unwrap();
        q.submit([e.finish()]);
        let frame = scene.frame(&d, &q, view, Some(&surface));
        let Frame::Biome {
            ground: Some(ground),
            ..
        } = frame
        else {
            unreachable!()
        };
        let canopy = ground.canopy;
        let specimens = batches
            .iter()
            .filter_map(|b| match b.draw {
                Draw::Card(c) | Draw::Asset(c) => Some(c.bytes()),
                Draw::Mesh => None,
            })
            .sum::<u64>();
        let solids = batches
            .iter()
            .zip(&scene.labels)
            .filter(|(_, l)| l.starts_with("pines /") || l.starts_with("stones /"))
            .map(|(b, _)| u64::from(b.transforms.count()))
            .sum::<u64>();
        assert_eq!(solids, cache.count() as u64);
        let pixels = size[1] as f32 * view.zoom / (scene.region().unwrap().span as f32 * 1.44);
        if let Some(c) = canopy {
            assert_eq!(c.fraction(pixels, view.pitch), 1.);
        }
        eprintln!(
            "{name} {solids} solids, gather {gather:?}, GPU generation + bake {bake:?}, specimen {specimens} B, cover tiles {} B",
            canopy.map_or(0, |c| c.atlas.bytes())
        );
        // At the same camera angle compare a complete far-field draw to
        // the identical terrain alone. A blank bake or an unbound texture
        // must fail even when all the correct transforms were uploaded.
        // Then draw the ground and its canopy tiles, alone and after a
        // hidden asset card.
        enum Shown {
            Terrain,
            Everything,
            CloseTerrain,
            Canopy,
            CanopyAfterCard,
        }
        let hidden = super::ecotope::buffer(&d, &[[0.; 16]]);
        let mut pictures = Vec::new();
        for shown in [
            Shown::Terrain,
            Shown::Everything,
            Shown::CloseTerrain,
            Shown::Canopy,
            Shown::CanopyAfterCard,
        ] {
            let mut e = d.create_command_encoder(&Default::default());
            // The canopy tiles show from closer than the whole region.
            let view = match shown {
                Shown::Terrain | Shown::Everything => view,
                _ => View { zoom: 2., ..view },
            };
            let mut draw = scene.batches(&d, &mut e, view, size);
            let mut frame = scene.frame(&d, &q, view, Some(&surface));
            match shown {
                Shown::Terrain | Shown::CloseTerrain => {
                    draw.clear();
                    if let Frame::Biome {
                        ground: Some(ref mut g),
                        ..
                    } = frame
                    {
                        g.canopy = None;
                    }
                }
                Shown::Everything => {}
                Shown::Canopy => draw.clear(),
                Shown::CanopyAfterCard => {
                    draw.retain(|b| matches!(b.draw, Draw::Asset(_)));
                    draw.truncate(1);
                    draw[0].transforms = hidden.clone().into();
                }
            }
            stage.draw_batches(&q, &d, &mut e, &draw, &target, &output, view, None, frame);
            let buffer = d.create_buffer(&BufferDescriptor {
                label: None,
                size: u64::from(size[0] * size[1] * 4),
                usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            e.copy_texture_to_buffer(
                output.texture().as_image_copy(),
                TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(size[0] * 4),
                        rows_per_image: None,
                    },
                },
                output.texture().size(),
            );
            q.submit([e.finish()]);
            buffer.map_async(MapMode::Read, .., |r| r.unwrap());
            d.poll(PollType::wait_indefinitely()).unwrap();
            pictures.push(buffer.get_mapped_range(..).unwrap().to_vec());
        }
        let visible = pictures[0]
            .as_chunks::<4>()
            .0
            .iter()
            .zip(pictures[1].as_chunks::<4>().0)
            .filter(|(a, b)| a[..3].iter().zip(&b[..3]).any(|(x, y)| x.abs_diff(*y) > 2))
            .count();
        eprintln!("{name} canopy changes {visible} pixels");
        assert!(visible > 100, "{name} missing far-field assets");
        // Pine Glade's cover is too thin from above to show on its tiles.
        if name == "rock_garden" {
            assert!(pictures[2] != pictures[3], "{name} canopy tiles not drawn");
        }
        assert!(
            pictures[3] == pictures[4],
            "{name} ground changes with the first batch"
        );
        // Follow the same windows and placement cache as Studio. Keep
        // generation and readback outside the per-draw measurements.
        let region = scene.region().unwrap();
        let mut fine = None;
        for (pitch, zoom, use_tiles) in [
            (60f32, 0.8, false),
            (60., 0.8, true),
            (10., 0.8, true),
            (60., 16., true),
            (60., 24., true),
            (28., 24., true),
            (60., 48., true),
            (10., 48., true),
            (60., 192., true),
        ] {
            let mut view = View {
                pitch: pitch.to_radians(),
                zoom,
                ..Default::default()
            };
            let window = region.window(view, size);
            if window == Default::default() {
                fine = None;
            } else if fine.as_ref().is_none_or(|s: &Scene| s.window() != window) {
                let data = Prepared::regional(
                    &biomes,
                    scene
                        .survey()
                        .unwrap()
                        .clone()
                        .refine(&biomes, window)
                        .unwrap(),
                    false,
                    Some(cache.clone()),
                )
                .unwrap();
                let mut e = d.create_command_encoder(&Default::default());
                let refined = Scene::upload(
                    Upload {
                        device: &d,
                        queue: &q,
                        stage: &mut stage,
                        encoder: &mut e,
                        generator: &generator,
                    },
                    &subject,
                    Some(&scene),
                    data,
                )
                .unwrap();
                q.submit([e.finish()]);
                d.poll(PollType::wait_indefinitely()).unwrap();
                fine = Some(refined);
            }
            let active = fine.as_ref().unwrap_or(&scene);
            assert!(!active.measuring());
            let mut e = d.create_command_encoder(&Default::default());
            let batches = active.batches(&d, &mut e, view, size);
            q.submit([e.finish()]);
            let (meshes, triangles) = active.mesh_counts(&d, &q, &batches);
            if name == "pine_glade" && zoom == 24. {
                // Some trees are cards and others meshes. Only the cards of placed
                // assets count here, which leaves cover out.
                let cards = |b: &&Batch<'_>| matches!(b.draw, Draw::Asset(_));
                let solid: std::collections::BTreeSet<_> =
                    batches.iter().filter(cards).map(|b| b.pick_id).collect();
                let drawn = |far: bool| {
                    let solid = batches.iter().filter(|b| solid.contains(&b.pick_id));
                    let level = solid.filter(|b| cards(b) == far);
                    level.map(|b| b.transforms.drawn(&d, &q)).sum::<u32>()
                };
                assert!(meshes > 0 && drawn(true) > 0 && drawn(false) > 0);
            }
            let mut encoded = Vec::new();
            let mut durations = Vec::new();
            for i in 0..13 {
                view.yaw = View::default().yaw + i as f32 * 0.002;
                let start = Instant::now();
                let mut e = d.create_command_encoder(&Default::default());
                let batches = active.batches(&d, &mut e, view, size);
                let mut frame = active.frame(&d, &q, view, Some(&surface));
                if !use_tiles
                    && let Frame::Biome {
                        ground: Some(ref mut g),
                        ..
                    } = frame
                {
                    g.canopy = None;
                }
                stage.draw_batches(
                    &q, &d, &mut e, &batches, &target, &output, view, None, frame,
                );
                encoded.push(start.elapsed());
                q.submit([e.finish()]);
                d.poll(PollType::wait_indefinitely()).unwrap();
                durations.push(start.elapsed());
            }
            encoded.drain(..2);
            encoded.sort();
            durations.drain(..2);
            durations.sort();
            eprintln!(
                "{name} 1024² zoom={zoom} pitch={pitch} tiles={use_tiles}, {meshes} meshes, {triangles} triangles, median CPU through encoding {:?}, incl. GPU wait {:?}",
                encoded[5], durations[5]
            );
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn biome_pick_and_shadow_survive_card_fades() {
    use super::ecotope::buffer;
    use glam::{Mat4, Vec3};
    use procgena_gpu::{GpuMesh, Vertex};
    use wgpu::util::DeviceExt;

    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut stage = Stage::new(&d);
    let mut e = d.create_command_encoder(&Default::default());
    let quad = [
        [-1., -1.],
        [1., -1.],
        [1., 1.],
        [-1., -1.],
        [1., 1.],
        [-1., 1.],
    ]
    .map(|[x, y]| Vertex {
        position: [x, y, 0.],
        normal: [0., 0., 1.],
        colour: [0.4; 3],
        ..Default::default()
    });
    let mut bounds = [0; 8];
    bounds[..6].copy_from_slice(&[1f32, 1., 0., 1., 1., 0.].map(|x| x.to_bits() ^ 0x80000000));
    let mesh = GpuMesh {
        vertices: d.create_buffer_init(&util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&quad),
            usage: BufferUsages::VERTEX,
        }),
        bounds: d.create_buffer_init(&util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&bounds),
            usage: BufferUsages::STORAGE,
        }),
        vertex_count: 6,
        indirect: None,
        materials: Default::default(),
        sprigs: None,
    };
    let atlas = stage.bake(&q, &d, &mut e, &mesh);
    assert_eq!(atlas.bytes(), 1_092_200); // Two RGBA8 targets, 25 views, 64 through 1 texel.
    let size = [128, 128];
    let target = Target::new(&d, size);
    let output = readable_output(&d, size);
    let view = View {
        yaw: 0.,
        pitch: 0.,
        sun: 0.,
        ..Default::default()
    };
    let frame = Frame::Biome {
        span: 8.,
        centre: Vec3::ZERO,
        scale: 1.,
        ground: None,
        eye: None,
    };
    let receiver = Mat4::from_translation(Vec3::Z * -1.5) * Mat4::from_scale(Vec3::splat(5.));
    let mut picks = Vec::new();
    for far in [Draw::Card(&atlas), Draw::Asset(&atlas)] {
        for weight in [0., 0.5, 1.] {
            let mut m = Mat4::IDENTITY.to_cols_array();
            if weight == 0.5 {
                m[3] = weight;
            }
            let mut batches = vec![Batch {
                mesh: &mesh,
                cast_shadow: true,
                pick_id: 42,
                draw: Draw::Mesh,
                transforms: buffer(&d, &[receiver.to_cols_array()]).into(),
            }];
            for (include, draw) in [(weight < 1., far), (weight > 0., Draw::Mesh)] {
                if include {
                    batches.push(Batch {
                        mesh: &mesh,
                        cast_shadow: true,
                        pick_id: 17,
                        draw,
                        transforms: buffer(&d, &[m]).into(),
                    });
                }
            }
            let (tx, rx) = std::sync::mpsc::channel();
            let pick = Pick {
                at: [0.5, 0.5],
                done: Box::new(move |id, _| tx.send(id).unwrap()),
            };
            stage.draw_batches(
                &q,
                &d,
                &mut e,
                &batches,
                &target,
                &output.create_view(&Default::default()),
                view,
                Some(pick),
                frame,
            );
            let row = d.create_buffer(&BufferDescriptor {
                label: None,
                size: 512,
                usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut from = output.as_image_copy();
            from.origin.y = 84;
            e.copy_texture_to_buffer(
                from,
                TexelCopyBufferInfo {
                    buffer: &row,
                    layout: Default::default(),
                },
                Extent3d {
                    width: 128,
                    height: 1,
                    depth_or_array_layers: 1,
                },
            );
            picks.push((rx, row));
        }
    }
    q.submit([e.finish()]);
    for (rx, row) in picks {
        row.map_async(MapMode::Read, .., |r| r.unwrap());
        d.poll(PollType::wait_indefinitely()).unwrap();
        assert_eq!(rx.try_recv().unwrap(), 17);
        let pixels = row.get_mapped_range(..).unwrap();
        let shade = pixels[64 * 4];
        let lit = pixels[96 * 4];
        assert!(lit.saturating_sub(shade) > 18, "shadow {shade}, lit {lit}");
    }
}

#[test]
#[ignore = "requires a GPU"]
fn flora_preview_bake_and_export() {
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut stage = Stage::new(&d);
    let mut e = d.create_command_encoder(&Default::default());
    let spec = flora("tg_english_oak");
    let mesh = Generator::new(&d)
        .encode_flora(&d, &mut e, &spec, None, false)
        .unwrap();
    let _atlas = stage.bake(&q, &d, &mut e, &mesh);
    let target = Target::new(&d, [256, 256]);
    let output = readable_output(&d, [256, 256]);
    stage.draw(
        &q,
        &d,
        &mut e,
        &mesh,
        &target,
        &output.create_view(&Default::default()),
        View::default(),
        None,
    );
    q.submit([e.finish()]);
    let texture = stage.maps.get(&d, &q, mesh.materials.leaf.as_deref());
    assert!(texture.texture().mip_level_count() > 1);
    stage.maps.check_paint().unwrap();
    let verts = mesh.read_vertices(&d, &q).unwrap();
    let path = std::env::temp_dir().join(format!("procgena-flora-{}.glb", std::process::id()));
    super::export::write(
        &path,
        &verts,
        &mesh.materials,
        &asset_library(),
        Some((&d, &q)),
        mesh.indirect.as_ref(),
    )
    .unwrap();
    let file = gltf::Gltf::open(&path).unwrap();
    assert_eq!(file.images().len(), 6);
    assert_eq!(file.skins().len(), 1);
    let skin = file.skins().next().unwrap();
    let bytes = |_: gltf::Buffer<'_>| file.blob.as_deref();
    let count = skin.joints().len();
    assert!(count > 100);
    assert_eq!(file.nodes().next().unwrap().skin().unwrap().index(), 0);
    let inverse: Vec<_> = skin
        .reader(bytes)
        .read_inverse_bind_matrices()
        .unwrap()
        .map(|m| glam::Mat4::from_cols_array_2d(&m))
        .collect();
    assert_eq!(inverse.len(), count);
    // Compose the exported local transforms independently of the generator.
    // The skin must reproduce the geometry in the bind pose on every branch.
    let mut stack = vec![(skin.skeleton().unwrap(), glam::Mat4::IDENTITY)];
    let mut visited = std::collections::HashMap::new();
    while let Some((node, parent)) = stack.pop() {
        let global = parent * glam::Mat4::from_cols_array_2d(&node.transform().matrix());
        assert!(visited.insert(node.index(), global).is_none());
        stack.extend(node.children().map(|child| (child, global)));
    }
    assert_eq!(visited.len(), count);
    for (joint, inverse) in skin.joints().zip(inverse) {
        let bind = visited[&joint.index()] * inverse;
        assert!(bind.abs_diff_eq(glam::Mat4::IDENTITY, 0.0001));
    }
    let mut affected = 0;
    for primitive in file.meshes().next().unwrap().primitives() {
        let reader = primitive.reader(bytes);
        let part = primitive
            .get(&gltf::Semantic::Extras("PROCGENA_PART".into()))
            .unwrap();
        assert_eq!(part.count(), reader.read_positions().unwrap().len());
        let indices = reader.read_joints(0).unwrap().into_u16();
        let weights = reader.read_weights(0).unwrap().into_f32();
        assert_eq!(indices.len(), reader.read_positions().unwrap().len());
        assert_eq!(indices.len(), weights.len());
        for (group, values) in indices.zip(weights) {
            assert!(group.iter().all(|&id| usize::from(id) < count));
            assert!(values.iter().all(|&w| (0.0..=1.0).contains(&w)));
            assert!((values.iter().sum::<f32>() - 1.).abs() < 1e-5);
            affected += usize::from(group[0] != 0 && values[0] > 0.);
        }
    }
    assert!(affected > verts.len() / 2);
    let leaf = file
        .materials()
        .find(|m| m.alpha_mode() == gltf::material::AlphaMode::Mask)
        .unwrap();
    assert_eq!(leaf.alpha_cutoff(), Some(0.43));
    assert!(leaf.normal_texture().is_some() && leaf.occlusion_texture().is_some());
    let tex = leaf.pbr_metallic_roughness().base_color_texture().unwrap();
    let gltf::image::Source::View { view, .. } = tex.texture().source().source() else {
        panic!("missing atlas")
    };
    let data = &file.blob.as_ref().unwrap()[view.offset()..view.offset() + view.length()];
    let image = image::load_from_memory(data).unwrap().into_rgba8();
    assert!(image.pixels().any(|p| p[3] == 0) && image.pixels().any(|p| p[3] > 240));
    std::fs::remove_file(path).unwrap();
}
mod editing;
mod exports;
mod flora_models;
mod flora_views;
mod flora_year;
mod produce;
mod vines;

/// A sawn tree exports its cut ends with a named material and maps of their own.
#[test]
#[ignore = "requires a GPU"]
fn cut_ends_export_with_their_own_maps() {
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut spec = flora("tg_english_oak");
    let mut value = (*spec.value).clone();
    value["recipe"]["cutHeight"] = 1.into();
    spec.value = value.into();
    let mut e = d.create_command_encoder(&Default::default());
    let mesh = super::grow(&Generator::new(&d), &d, &mut e, &spec, &asset_library()).unwrap();
    q.submit([e.finish()]);
    let vertices = mesh.read_vertices(&d, &q).unwrap();
    let ends = vertices.iter().filter(|v| v.material == 3).count();
    assert!(ends > 0);

    // The GLB has one primitive for them, with a picture that no other material uses.
    let export = |extension: &str| {
        let name = format!("procgena-cut-{}.{extension}", std::process::id());
        let path = std::env::temp_dir().join(name);
        super::export::write(
            &path,
            &vertices,
            &mesh.materials,
            &asset_library(),
            Some((&d, &q)),
            mesh.indirect.as_ref(),
        )
        .unwrap();
        path
    };
    let path = export("glb");
    let file = gltf::Gltf::open(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    let primitives = file.meshes().next().unwrap().primitives();
    let cut: Vec<_> = primitives
        .filter(|p| p.material().name() == Some("cut_end"))
        .collect();
    let [cut] = &cut[..] else {
        panic!("{} primitives", cut.len())
    };
    let reader = cut.reader(|_| file.blob.as_deref());
    assert_eq!(reader.read_positions().unwrap().len(), ends);
    let picture = |m: &gltf::Material<'_>| {
        let texture = m.pbr_metallic_roughness().base_color_texture();
        texture.map(|t| t.texture().source().index())
    };
    let own = picture(&cut.material());
    assert!(own.is_some() && cut.material().normal_texture().is_some());
    assert_eq!(file.materials().filter(|m| picture(m) == own).count(), 1);

    // The OBJ has a group for them.
    let path = export("obj");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(text.lines().any(|line| line == "g cut_end"));
}

/// A palm, a conifer and a fruit tree export with every modelled leaf and fruit.
#[test]
#[ignore = "requires a GPU"]
fn modelled_leaves_export_to_glb() {
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&d);
    for key in ["tg_date_palm", "tg_longleaf_pine", "tg_apple_tree"] {
        let spec = flora(key);
        assert_eq!(spec.value["recipe"]["detail"], "sprigs", "{key}");
        let mut e = d.create_command_encoder(&Default::default());
        let mesh = super::grow(&generator, &d, &mut e, &spec, &asset_library()).unwrap();
        q.submit([e.finish()]);
        let (wood, sprigs) = mesh.read_parts(&d, &q).unwrap();
        let sprigs = sprigs.iter().map(|s| s.vertices.len() * s.placements.len());
        let total = wood.len() + sprigs.sum::<usize>();

        let vertices = mesh.read_vertices(&d, &q).unwrap();
        let name = format!("procgena-{key}-{}.glb", std::process::id());
        let path = std::env::temp_dir().join(name);
        super::export::write(
            &path,
            &vertices,
            &mesh.materials,
            &asset_library(),
            Some((&d, &q)),
            mesh.indirect.as_ref(),
        )
        .unwrap();
        let file = gltf::Gltf::open(&path).unwrap();
        std::fs::remove_file(path).unwrap();

        // Both parts are there, and nothing hides pixels of the leaves.
        let bytes = |_: gltf::Buffer<'_>| file.blob.as_deref();
        let mut count = 0;
        for primitive in file.meshes().next().unwrap().primitives() {
            let positions = primitive.reader(bytes).read_positions().unwrap();
            count += positions.len();
            assert!(positions.flatten().all(f32::is_finite), "{key}");
            let mode = primitive.material().alpha_mode();
            assert_eq!(mode, gltf::material::AlphaMode::Opaque, "{key}");
        }
        assert_eq!(count, total, "{key}");
    }
}

#[test]
fn texture_references_follow_project_changes_and_respect_builtin_scope() {
    use procgena_texture::TextureOptions;
    let mut maps = super::maps::Maps::default();
    let mut library = asset_library();
    let custom = "base: builtin:silver_furrowed_bark\ntexture:\n  default_seed: 7654\n";
    library
        .add("texture", "silver_furrowed_bark", custom, None)
        .unwrap();
    assert!(maps.set_library(&library));
    assert!(!maps.set_library(&library));
    let mut m = procgena_gpu::Materials {
        surface: Some("texture/builtin:silver_furrowed_bark".into()),
        secondary: Some("texture/silver_furrowed_bark".into()),
        leaf: Some("tree/leaves/maple-color-bc7.ktx2".into()),
        ..Default::default()
    };
    maps.freeze(&mut m).unwrap();
    let read = |key: &str| TextureOptions::from_reference(key).unwrap();
    assert_eq!(read(m.secondary.as_deref().unwrap()).default_seed, 7654);
    assert_eq!(
        read(m.surface.as_deref().unwrap()),
        TextureOptions::find(&library, "builtin:silver_furrowed_bark").unwrap()
    );
    assert_eq!(m.leaf.as_deref(), Some("tree/leaves/maple-color-bc7.ktx2"));
    assert!(maps.set_library(&asset_library()));
    m.surface = Some("texture/unknown".into());
    assert!(maps.freeze(&mut m).unwrap_err().contains("unknown"));
}

#[test]
#[ignore = "requires a GPU"]
fn texture_preview_and_project_export() {
    use procgena_core::library::Layer;
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&d);
    let mut e = d.create_command_encoder(&Default::default());
    let mut stage = Stage::new(&d);
    let mut library = asset_library();
    let mut texture =
        Specimen::resolve(&library, "texture", "silver_furrowed_bark", Layer::BuiltIn).unwrap();
    std::sync::Arc::make_mut(&mut texture.value)["resolution"] = 128.into();
    let tile = generator.encode(&d, &mut e, &texture).unwrap();
    let project_bark = "base: builtin:silver_furrowed_bark\ntexture:\n  resolution: 128\n";
    library
        .add("texture", "project_bark", project_bark, None)
        .unwrap();
    let mut maple = card_maple();
    std::sync::Arc::make_mut(&mut maple.value)["bark_texture"] = "project_bark".into();
    let mut tree = super::grow(&generator, &d, &mut e, &maple, &library).unwrap();
    q.submit([e.finish()]);
    assert_eq!(tile.read_vertices(&d, &q).unwrap().len(), 6);
    assert_eq!(
        tree.materials.surface.as_deref(),
        Some("texture/project_bark")
    );
    stage.maps.set_library(&library);
    let picture = stage.maps.get(&d, &q, tree.materials.surface.as_deref());
    stage.maps.check_paint().unwrap();
    assert_eq!(picture.texture().width(), 128);
    stage.maps.freeze(&mut tree.materials).unwrap();
    assert_eq!(tree.materials.surface, tile.materials.leaf);
    let vertices = tree.read_vertices(&d, &q).unwrap();
    let path = std::env::temp_dir().join(format!("procgena-texture-{}.glb", std::process::id()));
    super::export::write(
        &path,
        &vertices,
        &tree.materials,
        stage.maps.library(),
        Some((&d, &q)),
        tree.indirect.as_ref(),
    )
    .unwrap();
    let file = gltf::Gltf::open(&path).unwrap();
    assert_eq!(file.skins().len(), 1);
    assert_eq!(file.images().len(), 4);
    let leaf = file
        .materials()
        .find(|m| m.alpha_mode() == gltf::material::AlphaMode::Mask)
        .unwrap();
    let tex = leaf.pbr_metallic_roughness().base_color_texture().unwrap();
    let gltf::image::Source::View { view, .. } = tex.texture().source().source() else {
        panic!("missing texture")
    };
    let pixels = image::load_from_memory(
        &file.blob.as_ref().unwrap()[view.offset()..view.offset() + view.length()],
    )
    .unwrap()
    .into_rgba8();
    assert_eq!(
        tree.materials.leaf.as_deref(),
        Some("tree/leaves/maple-color-bc7.ktx2")
    );
    // Independently decoded top-level RGBA8 plane from the published maple BC7.
    // A different branch silhouette or colour must fail even at the same size.
    assert_eq!(pixels.dimensions(), (1024, 1024));
    assert_eq!(
        crate::download::hex_sha256(pixels.as_raw()),
        "b3fbc9791bd20e3498b8df63d488e9f5790aebd31aa989311ad6a411c3b0c104"
    );
    assert!(pixels.pixels().any(|p| p[3] == 0) && pixels.pixels().any(|p| p[3] > 240));
    std::fs::remove_file(path).unwrap();
}

/// Draws small Biome scenes headlessly and reads each one back as
/// 128 × 128 RGBA pixels.
struct ShadowBench {
    d: Device,
    q: Queue,
    stage: Stage,
    target: Target,
    output: Texture,
}

impl ShadowBench {
    const SIZE: u32 = 128;

    fn new() -> Self {
        let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
        let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
        let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
        let stage = Stage::new(&d);
        let size = [Self::SIZE; 2];
        let target = Target::new(&d, size);
        let output = readable_output(&d, size);
        Self {
            d,
            q,
            stage,
            target,
            output,
        }
    }

    /// Uploads `triangles` with bounds from `-half` to `half`.
    fn mesh(&self, triangles: &[procgena_gpu::Vertex], half: [f32; 3]) -> procgena_gpu::GpuMesh {
        use wgpu::util::DeviceExt;
        let mut bounds = [0; 8];
        for (i, x) in half.iter().chain(&half).enumerate() {
            bounds[i] = x.to_bits() ^ 0x80000000;
        }
        procgena_gpu::GpuMesh {
            vertices: self.d.create_buffer_init(&util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(triangles),
                usage: BufferUsages::VERTEX,
            }),
            bounds: self.d.create_buffer_init(&util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(&bounds),
                usage: BufferUsages::STORAGE,
            }),
            vertex_count: triangles.len() as u32,
            indirect: None,
            materials: Default::default(),
            sprigs: None,
        }
    }

    fn bake(&mut self, mesh: &procgena_gpu::GpuMesh) -> super::atlas::Atlas {
        let mut e = self.d.create_command_encoder(&Default::default());
        let atlas = self.stage.bake(&self.q, &self.d, &mut e, mesh);
        self.q.submit([e.finish()]);
        atlas
    }

    /// Draws `batches` in a 16 m Biome frame centred on the origin.
    fn draw(&mut self, batches: &[Batch<'_>], view: View) -> Vec<[u8; 4]> {
        let mut e = self.d.create_command_encoder(&Default::default());
        let frame = Frame::Biome {
            span: 8.,
            centre: glam::Vec3::ZERO,
            scale: 1.,
            ground: None,
            eye: None,
        };
        self.stage.draw_batches(
            &self.q,
            &self.d,
            &mut e,
            batches,
            &self.target,
            &self.output.create_view(&Default::default()),
            view,
            None,
            frame,
        );
        let bytes = u64::from(Self::SIZE * Self::SIZE * 4);
        let read = self.d.create_buffer(&BufferDescriptor {
            label: None,
            size: bytes,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        e.copy_texture_to_buffer(
            self.output.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &read,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(Self::SIZE * 4),
                    rows_per_image: None,
                },
            },
            Extent3d {
                width: Self::SIZE,
                height: Self::SIZE,
                depth_or_array_layers: 1,
            },
        );
        self.q.submit([e.finish()]);
        read.map_async(MapMode::Read, .., |r| r.unwrap());
        self.d.poll(PollType::wait_indefinitely()).unwrap();
        let pixels = read.get_mapped_range(..).unwrap();
        bytemuck::cast_slice(&pixels).to_vec()
    }
}

/// A grey cube from -1 to 1 with one flat normal per face.
fn shadow_test_box() -> Vec<procgena_gpu::Vertex> {
    let mut triangles = Vec::new();
    for axis in 0..3 {
        for sign in [-1f32, 1.] {
            let mut n = [0.; 3];
            n[axis] = sign;
            let (mut u, mut v) = ([0.; 3], [0.; 3]);
            u[(axis + 1) % 3] = 1.;
            v[(axis + 2) % 3] = 1.;
            if sign < 0. {
                std::mem::swap(&mut u, &mut v);
            }
            for [a, b] in [
                [-1., -1.],
                [1., -1.],
                [1., 1.],
                [-1., -1.],
                [1., 1.],
                [-1., 1.],
            ] {
                triangles.push(procgena_gpu::Vertex {
                    position: std::array::from_fn(|i| n[i] + a * u[i] + b * v[i]),
                    normal: n,
                    colour: [0.4; 3],
                    ..Default::default()
                });
            }
        }
    }
    triangles
}

/// A grey square from -1 to 1 on the ground, facing up.
fn shadow_test_floor() -> Vec<procgena_gpu::Vertex> {
    [
        [-1., -1.],
        [1., 1.],
        [1., -1.],
        [-1., -1.],
        [-1., 1.],
        [1., 1.],
    ]
    .map(|[x, z]| procgena_gpu::Vertex {
        position: [x, 0., z],
        normal: [0., 1., 0.],
        colour: [0.4; 3],
        ..Default::default()
    })
    .to_vec()
}

fn sun_direction(yaw: f32) -> glam::Vec3 {
    // View::uniform raises the sun to this fixed pitch.
    let pitch = 0.87f32;
    glam::Vec3::new(
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        yaw.cos() * pitch.cos(),
    )
}

fn brightness(p: [u8; 4]) -> i32 {
    p[..3].iter().map(|&c| i32::from(c)).sum()
}

#[test]
#[ignore = "requires a GPU"]
fn impostor_in_another_objects_shadow_gets_darker() {
    use super::ecotope::buffer;
    use glam::{Mat4, Quat, Vec3};

    let mut bench = ShadowBench::new();
    let cube = bench.mesh(&shadow_test_box(), [1.; 3]);
    let roof = bench.mesh(&shadow_test_floor(), [1., 0., 1.]);
    let cards = bench.bake(&cube);
    let receiver = Mat4::from_scale(Vec3::splat(1.5));
    let (mut results, mut failed) = (Vec::new(), false);
    for sun in [0.3f32, 1.9] {
        // A level camera keeps the casters, high up towards the sun, out of view.
        let view = View {
            yaw: sun + 0.5,
            pitch: 0.,
            sun,
            ..Default::default()
        };
        // Both casters stand well clear of the impostor's own depth.
        let high = sun_direction(sun) * 13.;
        let casters = [
            (
                Mat4::from_translation(high) * Mat4::from_scale(Vec3::splat(4.)),
                &roof,
                None,
            ),
            (
                Mat4::from_translation(high)
                    * Mat4::from_quat(Quat::from_rotation_y(0.4))
                    * Mat4::from_scale(Vec3::splat(2.5)),
                &cube,
                Some(&cards),
            ),
        ];
        for (at, mesh, card) in casters {
            let scene = |cast_shadow| {
                vec![
                    Batch {
                        mesh: &cube,
                        cast_shadow: true,
                        pick_id: 1,
                        draw: Draw::Card(&cards),
                        transforms: buffer(&bench.d, &[receiver.to_cols_array()]).into(),
                    },
                    Batch {
                        mesh,
                        cast_shadow,
                        pick_id: 2,
                        draw: card.map_or(Draw::Mesh, Draw::Card),
                        transforms: buffer(&bench.d, &[at.to_cols_array()]).into(),
                    },
                ]
            };
            let (lit, shaded) = (scene(false), scene(true));
            let empty = bench.draw(&[], view);
            let night = bench.draw(&lit, View { power: 0., ..view });
            let lit = bench.draw(&lit, view);
            let shaded = bench.draw(&shaded, view);
            // Measure, over the impostor's own pixels, how much of the
            // sunlight on them the caster leaves.
            let (mut sunlight, mut left, mut count) = (0, 0, 0);
            for (((e, n), l), s) in empty.iter().zip(&night).zip(&lit).zip(&shaded) {
                if (brightness(*e) - brightness(*l)).abs() > 24 {
                    sunlight += brightness(*l) - brightness(*n);
                    left += brightness(*s) - brightness(*n);
                    count += 1;
                }
            }
            assert!(count > 400, "sun {sun}: only {count} impostor pixels");
            let kind = if card.is_some() { "impostor" } else { "mesh" };
            results.push(format!(
                "sun {sun}, {kind} caster: {:.0}% of the sunlight left",
                100. * left as f32 / sunlight.max(1) as f32
            ));
            if left * 4 > sunlight {
                failed = true;
            }
        }
    }
    assert!(!failed, "{results:#?}");
}

#[test]
#[ignore = "requires a GPU"]
fn lone_impostor_does_not_shadow_itself() {
    use super::ecotope::buffer;
    use glam::{Mat4, Quat, Vec3};

    let mut bench = ShadowBench::new();
    let cube = bench.mesh(&shadow_test_box(), [1.; 3]);
    let floor = bench.mesh(&shadow_test_floor(), [1., 0., 1.]);
    let cards = bench.bake(&cube);
    let ground = Mat4::from_scale(Vec3::splat(7.));
    let (mut results, mut failed) = (Vec::new(), false);
    // Sun and camera angles between the baked views, from front to side light.
    for (sun, yaw, pitch) in [
        (0.3f32, 0.45f32, 0.25f32),
        (0.3, 1.6, 0.4),
        (1.9, 1.2, 0.15),
        (1.9, 2.95, 0.55),
        (-2.2, -1.1, 0.3),
    ] {
        let view = View {
            yaw,
            pitch,
            sun,
            ..Default::default()
        };
        // Halfway through the switch, the mesh draws and casts alongside its impostor.
        for weight in [0f32, 0.5] {
            // Lift the cube clear of the floor, so that its outline never
            // borders its own shadow there.
            let mut m = (Mat4::from_translation(Vec3::Y * 2.5)
                * Mat4::from_quat(Quat::from_rotation_y(0.3))
                * Mat4::from_scale(Vec3::splat(1.5)))
            .to_cols_array();
            m[3] = weight;
            let scene = |impostor: bool, mesh: bool, cast_shadow: bool| {
                let mut batches = vec![Batch {
                    mesh: &floor,
                    cast_shadow: true,
                    pick_id: 1,
                    draw: Draw::Mesh,
                    transforms: buffer(&bench.d, &[ground.to_cols_array()]).into(),
                }];
                for (_, card) in [(impostor, Some(&cards)), (mesh, None)]
                    .into_iter()
                    .filter(|d| d.0)
                {
                    batches.push(Batch {
                        mesh: &cube,
                        cast_shadow,
                        pick_id: 2,
                        draw: card.map_or(Draw::Mesh, Draw::Card),
                        transforms: buffer(&bench.d, &[m]).into(),
                    });
                }
                batches
            };
            let mesh = weight > 0.;
            let (bare, impostor, unshadowed, shadowed) = (
                scene(false, false, false),
                scene(true, false, false),
                scene(true, mesh, false),
                scene(true, mesh, true),
            );
            let bare = bench.draw(&bare, view);
            let impostor = bench.draw(&impostor, view);
            let unshadowed = bench.draw(&unshadowed, view);
            let shadowed = bench.draw(&shadowed, view);
            // Pixels on the specimen's outline, and the impostor's soft
            // edge, blend in the ground behind them. Judge only opaque
            // pixels that the impostor draws itself, away from the
            // outline; halfway through the switch the mesh draws the rest.
            let side = ShadowBench::SIZE as usize;
            let differs = |a: &[[u8; 4]], b: &[[u8; 4]]| -> Vec<bool> {
                a.iter()
                    .zip(b)
                    .map(|(a, b)| (brightness(*a) - brightness(*b)).abs() > 24)
                    .collect()
            };
            let covered = differs(&bare, &unshadowed);
            let drawn = differs(&bare, &impostor);
            // The soft edge is up to two pixels wide.
            let inside = |i: usize| {
                let (x, y) = (i % side, i / side);
                (x.saturating_sub(2)..(x + 3).min(side)).all(|x| {
                    (y.saturating_sub(2)..(y + 3).min(side)).all(|y| covered[y * side + x])
                })
            };
            let (mut own, mut darkest, mut cast) = (0, 0, 0);
            for (i, (u, s)) in unshadowed.iter().zip(&shadowed).enumerate() {
                let darker = brightness(*u) - brightness(*s);
                if inside(i) && drawn[i] && u[3] == 255 {
                    own += 1;
                    darkest = darkest.max(darker);
                } else if !covered[i] && darker > 30 {
                    cast += 1;
                }
            }
            assert!(
                own > 150,
                "sun {sun}, yaw {yaw}: only {own} impostor pixels"
            );
            // The impostor must really cast, or this test proves nothing.
            assert!(
                cast > 20,
                "sun {sun}, yaw {yaw}: only {cast} pixels of cast shadow"
            );
            results.push(format!(
                "sun {sun}, yaw {yaw}, weight {weight}: darkest pixel {darkest} darker"
            ));
            failed |= darkest > 6;
        }
    }
    assert!(!failed, "{results:#?}");
}

#[test]
#[ignore = "requires a GPU"]
fn a_project_bark_texture_shapes_the_trees_trunk() {
    use procgena_core::library::Layer;
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&d);
    let builtins = crate::recipes::builtin_library();
    let mut library = builtins.clone();
    let project_bark = "base: builtin:silver_furrowed_bark\n\
        texture:\n  resolution: 256\n  relief: 2.0\n  cracks: 1.0\n  scale: 0.5\n";
    library
        .add("texture", "project_bark", project_bark, None)
        .unwrap();
    let oak = Specimen::resolve(&library, "flora", "tg_english_oak", Layer::BuiltIn).unwrap();

    // Each vertex of the oak naming `bark`, in a fixed order: grown as
    // Studio grows it, or with the texture found by its name alone.
    let vertices = |bark: &str, studio: bool| {
        let mut tree = oak.clone();
        std::sync::Arc::make_mut(&mut tree.value)["bark_texture"] = bark.into();
        let mut e = d.create_command_encoder(&Default::default());
        let mesh = if studio {
            super::grow(&generator, &d, &mut e, &tree, &library).unwrap()
        } else {
            // Only a built-in texture is found among the built-ins.
            let found = procgena_texture::TextureOptions::find(&builtins, bark).ok();
            generator
                .encode_flora(&d, &mut e, &tree, found.as_ref(), false)
                .unwrap()
        };
        q.submit([e.finish()]);
        let mut vertices: Vec<Vec<u8>> = mesh
            .read_vertices(&d, &q)
            .unwrap()
            .iter()
            .map(|v| bytemuck::bytes_of(v).to_vec())
            .collect();
        vertices.sort_unstable();
        vertices
    };

    // Built-in bark and the species bark grow as before.
    for bark in ["", "silver_furrowed_bark"] {
        assert!(vertices(bark, true) == vertices(bark, false), "{bark:?}");
    }
    // A project texture shapes the trunk, which the generator alone can't
    // find.
    assert!(vertices("project_bark", true) != vertices("project_bark", false));
    assert!(vertices("project_bark", false) == vertices("", false));
}

/// One subject of [`impostor_pictures`] as a batch: `mesh`, drawn as `card`
/// when given, at each of `at`, picked as `pick_id`.
fn picture_batch<'a>(
    d: &Device,
    mesh: &'a procgena_gpu::GpuMesh,
    card: Option<&'a super::atlas::Atlas>,
    pick_id: u32,
    at: &[[f32; 16]],
) -> Batch<'a> {
    Batch {
        pick_id,
        cast_shadow: true,
        mesh,
        draw: card.map_or(Draw::Mesh, Draw::Card),
        transforms: super::ecotope::buffer(d, at).into(),
    }
}

/// The mean brightness (0 to 765) of the pixels of `picture` that differ
/// from `empty`, a picture of the same scene without the subject, and how
/// many there are.
fn subject_brightness(picture: &image::RgbaImage, empty: &image::RgbaImage) -> (f32, usize) {
    let (mut sum, mut count) = (0i64, 0usize);
    for (p, e) in picture.pixels().zip(empty.pixels()) {
        if (brightness(p.0) - brightness(e.0)).abs() > 24 {
            sum += i64::from(brightness(p.0));
            count += 1;
        }
    }
    (sum as f32 / count.max(1) as f32, count)
}

/// Draws Studio's impostors (cards) beside the meshes they stand for, for
/// comparing pictures before and after a change, and picks a card.
///
/// An English oak and a boulder are each drawn as their mesh, as their card
/// and half way between the two, side by side on a grey floor; the oak's
/// scene again from above with long shadows; and grids of oaks and boulders
/// far away, once as cards and once as meshes. Then the oak's card and the
/// sky are picked, and the ids checked.
///
/// With `PROCGENA_IMPOSTOR_PICTURES` set to a folder, each scene is written
/// there as a PNG, and the picks and the mean brightness and covered pixels
/// of each subject alone, as mesh and as card, to `measures.txt`.
#[test]
#[ignore = "requires a GPU"]
fn impostor_pictures() {
    use glam::{Mat4, Vec3};
    use procgena_core::library::Layer;
    use std::fmt::Write as _;

    const SIZE: u32 = 384;
    const CARD_ID: u32 = 7;
    const MESH_ID: u32 = 3;
    let folder = std::env::var_os("PROCGENA_IMPOSTOR_PICTURES").map(std::path::PathBuf::from);
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut stage = Stage::new(&d);
    let target = Target::new(&d, [SIZE; 2]);
    let output = readable_output(&d, [SIZE; 2]);
    let read = d.create_buffer(&BufferDescriptor {
        label: Some("Impostor picture"),
        size: u64::from(SIZE * SIZE * 4),
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    // The subjects and their cards, and a floor to cast shadows on.
    let generator = Generator::new(&d);
    let registry = crate::recipes::builtin_library();
    let mut e = d.create_command_encoder(&Default::default());
    let oak_spec = Specimen::resolve(&registry, "flora", "tg_english_oak", Layer::BuiltIn).unwrap();
    let oak = generator
        .encode_flora(&d, &mut e, &oak_spec, None, false)
        .unwrap();
    let boulder_spec = Specimen::resolve(&registry, "stone", "boulder", Layer::BuiltIn).unwrap();
    let boulder = generator.encode(&d, &mut e, &boulder_spec).unwrap();
    let oak_card = stage.bake(&q, &d, &mut e, &oak);
    let boulder_card = stage.bake(&q, &d, &mut e, &boulder);
    q.submit([e.finish()]);
    let floor = {
        use wgpu::util::DeviceExt;
        let mut bounds = [0u32; 8];
        for (i, x) in [1f32, 0., 1., 1., 0., 1.].iter().enumerate() {
            bounds[i] = x.to_bits() ^ 0x80000000;
        }
        procgena_gpu::GpuMesh {
            vertices: d.create_buffer_init(&util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(&shadow_test_floor()),
                usage: BufferUsages::VERTEX,
            }),
            bounds: d.create_buffer_init(&util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(&bounds),
                usage: BufferUsages::STORAGE,
            }),
            vertex_count: 6,
            indirect: None,
            materials: Default::default(),
            sprigs: None,
        }
    };

    // Draws `batches` in a Biome frame `span` metres across, picking at `pick`
    // if given, and reads the picture back with the id picked.
    let mut draw = |batches: &[Batch<'_>], view: View, span: f32, pick: Option<[f32; 2]>| {
        let mut e = d.create_command_encoder(&Default::default());
        let (tx, rx) = std::sync::mpsc::channel();
        stage.draw_batches(
            &q,
            &d,
            &mut e,
            batches,
            &target,
            &output.create_view(&Default::default()),
            view,
            pick.map(|at| Pick {
                at,
                done: Box::new(move |id, _| tx.send(id).unwrap()),
            }),
            Frame::Biome {
                span,
                centre: Vec3::ZERO,
                scale: 1.,
                ground: None,
                eye: None,
            },
        );
        e.copy_texture_to_buffer(
            output.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &read,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE * 4),
                    rows_per_image: None,
                },
            },
            output.size(),
        );
        q.submit([e.finish()]);
        read.map_async(MapMode::Read, .., |r| r.unwrap());
        d.poll(PollType::wait_indefinitely()).unwrap();
        let bytes = read.get_mapped_range(..).unwrap().to_vec();
        read.unmap();
        let picture = image::RgbaImage::from_raw(SIZE, SIZE, bytes).unwrap();
        (picture, rx.try_recv().ok())
    };
    let place = |x: f32, z: f32, fade: f32| {
        let mut m = Mat4::from_translation(Vec3::new(x, 0., z)).to_cols_array();
        m[3] = fade;
        m
    };
    let floor_at = |half: f32| [Mat4::from_scale(Vec3::splat(half)).to_cols_array()];
    let mut pictures: Vec<(&str, image::RgbaImage)> = Vec::new();
    let mut measures = String::new();

    // Each subject as mesh, half way, and card, side by side, then from
    // above with long shadows. Alone and without the floor, each as mesh
    // and as card gives its brightness and covered area.
    for (name, mesh, card, span, spacing, height) in [
        ("oak", &oak, &oak_card, 30., 14., 7.),
        ("boulder", &boulder, &boulder_card, 5., 2.6, 0.6),
    ] {
        let mut view = View {
            yaw: 0.,
            pitch: 0.12,
            grid: false,
            ..Default::default()
        };
        view.centre_on(Vec3::new(0., height / span, 0.));
        let floor_batch = picture_batch(&d, &floor, None, 0, &floor_at(3. * span));
        let scene = [
            picture_batch(
                &d,
                mesh,
                None,
                MESH_ID,
                &[place(-spacing, 0., 0.), place(0., 0., 0.5)],
            ),
            picture_batch(
                &d,
                mesh,
                Some(card),
                CARD_ID,
                &[place(0., 0., 0.5), place(spacing, 0., 0.)],
            ),
        ];
        let mut all = vec![floor_batch];
        all.extend(scene);
        pictures.push((name, draw(&all, view, span, None).0));
        let above = View {
            pitch: 1.0,
            sun: 1.9,
            ..view
        };
        pictures.push((
            if name == "oak" {
                "oak_above"
            } else {
                "boulder_above"
            },
            draw(&all, above, span, None).0,
        ));

        let (empty, _) = draw(&[], view, span, None);
        let alone = |card: Option<_>| {
            let id = if card.is_some() { CARD_ID } else { MESH_ID };
            [picture_batch(&d, mesh, card, id, &[place(0., 0., 0.)])]
        };
        let (as_mesh, _) = draw(&alone(None), view, span, None);
        let (as_card, _) = draw(&alone(Some(card)), view, span, None);
        let (mesh_light, mesh_area) = subject_brightness(&as_mesh, &empty);
        let (card_light, card_area) = subject_brightness(&as_card, &empty);
        writeln!(
            measures,
            "{name}: mesh brightness {mesh_light:.1} over {mesh_area} px, card {card_light:.1} \
             over {card_area} px; card/mesh brightness {:.3}, area {:.3}",
            card_light / mesh_light.max(1.),
            card_area as f32 / mesh_area.max(1) as f32,
        )
        .unwrap();
        assert!(mesh_area > 500 && card_area > 500, "{measures}");

        // Pick the oak's card where it covers the picture nearest its middle,
        // and the sky.
        if name == "oak" {
            let covered: Vec<(u32, u32)> = as_card
                .enumerate_pixels()
                .zip(empty.pixels())
                .filter(|((_, _, p), e)| (brightness(p.0) - brightness(e.0)).abs() > 24)
                .map(|((x, y, _), _)| (x, y))
                .collect();
            let n = covered.len() as f32;
            let middle = covered.iter().fold((0., 0.), |(sx, sy), &(x, y)| {
                (sx + x as f32 / n, sy + y as f32 / n)
            });
            let &(x, y) = covered
                .iter()
                .min_by(|a, b| {
                    let d = |&(x, y): &(u32, u32)| {
                        (x as f32 - middle.0).powi(2) + (y as f32 - middle.1).powi(2)
                    };
                    d(a).total_cmp(&d(b))
                })
                .unwrap();
            let at = [
                (x as f32 + 0.5) / SIZE as f32,
                (y as f32 + 0.5) / SIZE as f32,
            ];
            let card_only = alone(Some(card));
            let (_, card_pick) = draw(&card_only, view, span, Some(at));
            let (_, sky_pick) = draw(&card_only, view, span, Some([0.02, 0.02]));
            writeln!(
                measures,
                "pick at {at:.3?} on the oak's card: {card_pick:?}; sky: {sky_pick:?}"
            )
            .unwrap();
            assert_eq!(card_pick, Some(CARD_ID), "{measures}");
            assert_eq!(sky_pick, Some(0), "{measures}");
        }
    }

    // Far away: a grid of oaks with boulders between them, as cards and as
    // meshes.
    let span = 150.;
    let mut view = View {
        yaw: 0.3,
        pitch: 0.35,
        grid: false,
        ..Default::default()
    };
    view.centre_on(Vec3::new(0., 8. / span, 0.));
    let grid = |offset: f32| -> Vec<[f32; 16]> {
        (0..25)
            .map(|i| {
                let (x, z) = ((i % 5) as f32 - 2., (i / 5) as f32 - 2.);
                place(x * 24. + offset, z * 24. + offset, 0.)
            })
            .collect()
    };
    for (name, cards) in [("far_cards", true), ("far_meshes", false)] {
        let batches = [
            picture_batch(&d, &floor, None, 0, &floor_at(span)),
            picture_batch(&d, &oak, cards.then_some(&oak_card), 1, &grid(0.)),
            picture_batch(&d, &boulder, cards.then_some(&boulder_card), 2, &grid(12.)),
        ];
        pictures.push((name, draw(&batches, view, span, None).0));
    }

    eprint!("{measures}");
    if let Some(folder) = folder {
        std::fs::create_dir_all(&folder).unwrap();
        for (name, picture) in &pictures {
            picture.save(folder.join(format!("{name}.png"))).unwrap();
        }
        std::fs::write(folder.join("measures.txt"), &measures).unwrap();
    }
}

#[test]
fn thumbnails_beyond_the_cap_drop_the_least_recently_shown() {
    use crate::recipes::RecipeId;
    let mut images = Default::default();
    let mut textures = Default::default();
    let mut preview = super::Preview::new(&mut images, &mut textures);
    let id = |n: usize| RecipeId::recipe("flora", &format!("plant_{n}"), true);
    let specimen = flora("tg_english_oak_full");

    // The first recipe stays on screen while 300 others are shown, one a
    // frame.
    for n in 0..300 {
        preview.visible = vec![id(0), id(n)];
        preview.set_thumbnail(&mut images, &mut textures, id(n), specimen.clone(), None);
        preview.keep_thumbnails(&mut textures);
    }
    assert!(preview.thumbnail(&id(0)).is_some());
    assert!(preview.thumbnail(&id(299)).is_some());
    let kept = (0..300)
        .filter(|&n| preview.thumbnail(&id(n)).is_some())
        .count();
    assert_eq!(kept, super::THUMBNAILS);
    // The oldest after the first are the ones dropped.
    assert!(preview.thumbnail(&id(1)).is_none());
    assert!(
        preview
            .thumbnail(&id(300 - super::THUMBNAILS + 1))
            .is_some()
    );

    preview.forget_thumbnails(&mut textures);
    assert!((0..300).all(|n| preview.thumbnail(&id(n)).is_none()));
}

/// A library picture of `name`, kept in a scratch store for test `test`,
/// and pixels to save in it.
fn scratch_picture(test: &str, name: &str) -> (std::path::PathBuf, super::SavedPicture, Vec<u8>) {
    let folder = std::env::temp_dir().join(format!("procgena-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let store = procgena_core::derived::DerivedStore::new(&folder);
    let saved =
        super::SavedPicture::new(store, &asset_library(), name, &flora("tg_english_oak_full"))
            .unwrap();
    let size = super::PICTURE * super::PICTURE * 4;
    let pixels = (0..size).map(|n| (n % 253) as u8).collect();
    (folder, saved, pixels)
}

#[test]
fn a_saved_picture_is_shown_from_its_file_and_a_missing_one_is_drawn() {
    use super::Source;
    use crate::recipes::RecipeId;
    let (_, missing, _) = scratch_picture("picture-shown", "missing");
    let (folder, saved, pixels) = scratch_picture("picture-shown", "oak");
    saved.save(&pixels).unwrap();
    let mut images = Default::default();
    let mut textures = Default::default();
    let mut preview = super::Preview::new(&mut images, &mut textures);
    let id = |key: &str| RecipeId::recipe("flora", key, true);
    let oak = flora("tg_english_oak_full");
    preview.set_thumbnail(
        &mut images,
        &mut textures,
        id("oak"),
        oak.clone(),
        Some(saved),
    );
    preview.set_thumbnail(
        &mut images,
        &mut textures,
        id("missing"),
        oak,
        Some(missing),
    );
    let waiting = |preview: &super::Preview| {
        ["oak", "missing"]
            .iter()
            .any(|key| preview.thumbnail(&id(key)).unwrap().source == Source::Loading)
    };
    assert!(waiting(&preview));

    // Once read, the saved picture is shown as read and is never drawn;
    // the missing one is drawn.
    let start = std::time::Instant::now();
    while waiting(&preview) {
        assert!(start.elapsed().as_secs() < 10);
        std::thread::sleep(std::time::Duration::from_millis(2));
        preview.load_thumbnails(&mut images);
    }
    let shown = preview.thumbnail(&id("oak")).unwrap();
    assert!(shown.source == Source::File && preview.ready(shown));
    assert_eq!(
        images.get(&shown.handle).unwrap().data.as_ref(),
        Some(&pixels)
    );
    let drawn = preview.thumbnail(&id("missing")).unwrap();
    assert!(drawn.source == Source::Draw && !preview.ready(drawn));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
#[ignore = "requires a GPU"]
fn a_drawn_picture_is_saved_once_the_gpu_has_copied_it() {
    let (folder, saved, pixels) = scratch_picture("picture-drawn", "oak");
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let size = Extent3d {
        width: super::PICTURE,
        height: super::PICTURE,
        depth_or_array_layers: 1,
    };
    let texture = d.create_texture(&TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: FORMAT,
        usage: TextureUsages::COPY_SRC | TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    q.write_texture(
        texture.as_image_copy(),
        &pixels,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(super::PICTURE * 4),
            rows_per_image: None,
        },
        size,
    );
    let mut e = d.create_command_encoder(&Default::default());
    super::save_when_drawn(&d, &mut e, &texture, std::sync::Arc::new(saved.clone()));
    q.submit([e.finish()]);
    d.poll(PollType::wait_indefinitely()).unwrap();

    // The file is written on another thread.
    let start = std::time::Instant::now();
    while saved.load().is_none() {
        assert!(start.elapsed().as_secs() < 10);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(saved.load().unwrap(), pixels);
    std::fs::remove_dir_all(folder).unwrap();
}

/// Checks that the grid marks whole metres even when the specimen changes
/// size or sits off centre. A close view of a small specimen should also
/// show fainter lines every 10 cm.
#[test]
#[ignore = "requires a GPU"]
fn ground_grid_is_in_metres() {
    use wgpu::util::DeviceExt;

    const SIZE: u32 = 512;
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut stage = Stage::new(&d);
    let target = Target::new(&d, [SIZE; 2]);
    let output = readable_output(&d, [SIZE; 2]);
    let read = d.create_buffer(&BufferDescriptor {
        label: Some("Ground grid picture"),
        size: u64::from(SIZE * SIZE * 4),
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let vertices = d.create_buffer_init(&util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&shadow_test_floor()),
        usage: BufferUsages::VERTEX,
    });
    let view = View {
        yaw: 0.,
        pitch: 1.55,
        ..Default::default()
    };

    // Frame each specimen by its width and draw only the ground so no lines
    // are hidden. Expect 1 m squares in the wider views and 10 cm squares
    // in the close view.
    for (low_x, high_x, spacing) in [
        (-2.3f32, 7.7, 1.),
        (-5., 5., 1.),
        (-0.4, 6.6, 1.),
        (-0.17, 0.33, 0.1),
    ] {
        // The shader expects the lower bounds with their signs reversed,
        // then the upper bounds. All six values here are nonnegative, so
        // flipping the sign bit puts them in the shader's format.
        let width = high_x - low_x;
        let (depth, height) = (0.1 * width, 0.05 * width);
        let mut bounds = [0u32; 8];
        for (bits, x) in bounds
            .iter_mut()
            .zip([-low_x, 0., depth, high_x, height, depth])
        {
            *bits = x.to_bits() ^ 0x8000_0000;
        }
        let mesh = procgena_gpu::GpuMesh {
            vertices: vertices.clone(),
            bounds: d.create_buffer_init(&util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(&bounds),
                usage: BufferUsages::STORAGE,
            }),
            vertex_count: 0,
            indirect: None,
            materials: Default::default(),
            sprigs: None,
        };
        let batch = Batch {
            mesh: &mesh,
            transforms: super::ecotope::buffer(&d, &[glam::Mat4::IDENTITY.to_cols_array()]).into(),
            cast_shadow: false,
            draw: Draw::Mesh,
            pick_id: 0,
        };
        let mut e = d.create_command_encoder(&Default::default());
        stage.draw_batches(
            &q,
            &d,
            &mut e,
            &[batch],
            &target,
            &output.create_view(&Default::default()),
            view,
            None,
            Frame::Specimen,
        );
        e.copy_texture_to_buffer(
            output.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &read,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE * 4),
                    rows_per_image: None,
                },
            },
            output.size(),
        );
        q.submit([e.finish()]);
        read.map_async(MapMode::Read, .., |r| r.unwrap());
        d.poll(PollType::wait_indefinitely()).unwrap();
        let bytes = read.get_mapped_range(..).unwrap().to_vec();
        read.unmap();

        // Read a row midway between horizontal lines. Count each run of
        // pixels brighter than the ground on both sides as one vertical line.
        let pixels_per_metre = SIZE as f32 / (1.44 * width);
        let row = (SIZE as f32 / 2. + 0.5 * spacing * pixels_per_metre) as u32;
        let brightness = |x: u32| -> i32 {
            let i = ((row * SIZE + x) * 4) as usize;
            bytes[i..i + 3].iter().map(|&b| i32::from(b)).sum()
        };
        let contrast = |x: u32| brightness(x) - brightness(x - 3).max(brightness(x + 3));
        let mut peaks: Vec<Vec<u32>> = Vec::new();
        for x in 3..SIZE - 3 {
            if contrast(x) > 6 {
                match peaks.last_mut() {
                    Some(run) if *run.last().unwrap() + 1 == x => run.push(x),
                    _ => peaks.push(vec![x]),
                }
            }
        }

        // Measure each line's centre in metres from x = 0 and record its
        // strongest contrast with the ground. Each centre should fall within
        // 1.5 pixels of a grid mark, with no missing marks between lines.
        let centre_x = 0.5 * (low_x + high_x);
        let lines: Vec<(f32, i32)> = peaks
            .iter()
            .map(|run| {
                let column = run.iter().sum::<u32>() as f32 / run.len() as f32 + 0.5;
                let x = centre_x + (column - SIZE as f32 / 2.) / pixels_per_metre;
                (x, run.iter().map(|&c| contrast(c)).max().unwrap())
            })
            .collect();
        let near = |x: f32| {
            (x / spacing - (x / spacing).round()).abs() <= 1.5 / (spacing * pixels_per_metre)
        };
        assert!(
            lines.len() >= 3 && lines.iter().all(|&(x, _)| near(x)),
            "lines at {lines:?} m for bounds {low_x}..{high_x} m, every {spacing} m"
        );
        let steps: Vec<i32> = lines
            .iter()
            .map(|(x, _)| (x / spacing).round() as i32)
            .collect();
        assert!(
            steps.windows(2).all(|w| w[1] == w[0] + 1),
            "lines at {lines:?} m should be {spacing} m apart"
        );

        // The only whole metre in the close view is 0 m. Its line should
        // stand out more than the 10 cm lines.
        if spacing < 1. {
            let brightest = lines.iter().max_by_key(|&&(_, c)| c).unwrap().0;
            assert!(
                brightest.abs() < 0.01,
                "the line at 0 m should be the brightest of {lines:?}"
            );
        }
    }
}
