use super::render::*;
use futures_lite::future::block_on;
use procgena_gpu::{Generator, KINDS, Specimen, registry};
use wgpu::*;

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
    });
    // Exercise every native rendering family, then the entire studio
    // collection. Only the collection and two original trees go on the sheet.
    let registry = registry();
    let mut presets = Vec::new();
    for kind in KINDS {
        for p in registry.entries(kind).into_iter().take(4) {
            let spec = Specimen::resolve(&registry, kind, &p.key, p.layer).unwrap();
            presets.push((p.key, spec));
        }
    }
    let skip = presets.len();
    for tree in [
        procgena_tree::TreePreset::oak_medium(),
        procgena_tree::TreePreset::pine_medium(),
    ] {
        presets.push((tree.key.to_string(), Specimen::of(tree)));
    }
    for d in crate::studio::collection::variations().unwrap() {
        presets.push((d.key, d.current));
    }
    let mut sheet = image::RgbaImage::new(n * 4, n * (presets.len() - skip).div_ceil(4) as u32);
    for (ordinal, (key, spec)) in presets.into_iter().enumerate() {
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut mesh = generator.encode(&device, &mut encoder, &spec).unwrap();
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
    let s = Specimen::of(procgena_tree::TreePreset::oak_medium());
    let mesh = Generator::new(&d).encode(&d, &mut e, &s).unwrap();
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
    });
    let (tx, rx) = std::sync::mpsc::channel();
    for (i, at) in [
        [0.02, 0.05],
        [0.525, 0.76],
        [0.5, 0.44],
        [0.5, 0.42],
        [0.51, 0.36],
        [0.48, 0.40],
        [0.47, 0.42],
        [0.49, 0.46],
        [0.525, 0.76],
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
                focus: 1 << 5,
                ..Default::default()
            },
            Some(Pick {
                at,
                done: Box::new(move |id| tx.send((at, id)).unwrap()),
            }),
        );
    }
    q.submit([e.finish()]);
    d.poll(PollType::wait_indefinitely()).unwrap();
    let hits = rx.try_iter().collect::<Vec<_>>();
    assert_eq!(hits.len(), 9);
    assert!(
        hits.contains(&([0.525, 0.76], 0)),
        "isolated leaves still hit the trunk {hits:?}"
    );
    assert!(hits.contains(&([0.02, 0.05], 0)), "sky {hits:?}");
    assert!(hits.contains(&([0.525, 0.76], 1 << 24)), "trunk {hits:?}");
    assert!(
        hits.iter()
            .any(|(_, id)| id >> 24 == 5 && id & 0xffffff != 0),
        "leaf {hits:?}"
    );
}

#[test]
#[ignore = "requires a GPU and the tree textures"]
fn exported_oak_has_embedded_cutout_foliage() {
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let mut e = d.create_command_encoder(&Default::default());
    let mesh = Generator::new(&d)
        .encode(&d, &mut e, &Specimen::default())
        .unwrap();
    q.submit([e.finish()]);
    let verts = mesh.read_vertices(&d, &q).unwrap();
    let path = std::env::temp_dir().join(format!("procgena-oak-{}.glb", std::process::id()));
    super::export::write(&path, &verts, &mesh.materials).unwrap();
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
