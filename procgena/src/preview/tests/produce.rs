//! Draw and export single fruits and vegetables, whole and cut.
use super::*;

/// The built-in piece `key`, cut in the way `cut` names.
fn piece(key: &str, cut: &str) -> Specimen {
    let layer = procgena_core::library::Layer::BuiltIn;
    let mut spec = Specimen::resolve(&asset_library(), "produce", key, layer).unwrap();
    std::sync::Arc::make_mut(&mut spec.value)["cut"]["kind"] = cut.into();
    spec
}

/// Every piece shows in the preview, and a cut one looks different from a
/// whole one. The sheet has a row for each piece: whole on the left, cut in
/// the middle, and the cut one from closer by on the right. It is saved at
/// the path in `PROCGENA_PRODUCE_GALLERY`.
#[test]
#[ignore = "requires a GPU"]
fn whole_and_cut_pieces_are_drawn() {
    const N: u32 = 512;
    const PIECES: [(&str, &str); 8] = [
        ("apple_fruit", "half"),
        ("avocado_fruit", "half"),
        ("orange_fruit", "across"),
        ("tomato_fruit", "across"),
        ("watermelon_fruit", "wedge"),
        ("pumpkin_fruit", "wedge"),
        ("kiwi_fruit", "slice"),
        ("cucumber_fruit", "slice"),
    ];
    let i = Instance::new(InstanceDescriptor::new_without_display_handle());
    let a = block_on(i.request_adapter(&Default::default())).unwrap();
    let (device, q) = block_on(a.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&device);
    let library = asset_library();
    let target = Target::new(&device, [N, N]);
    let output = readable_output(&device, [N, N]);
    let buffer = device.create_buffer(&BufferDescriptor {
        label: Some("Produce view"),
        size: u64::from(N * N * 4),
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut stage = Stage::new(&device);

    // One picture of a specimen, as the preview would show it.
    let mut draw = |spec: &Specimen, zoom: f32, shown: bool| {
        let mut e = device.create_command_encoder(&Default::default());
        let mut mesh = super::super::grow(&generator, &device, &mut e, spec, &library).unwrap();
        if !shown {
            mesh.vertex_count = 0;
            mesh.indirect = None;
        }
        let view = View {
            pitch: 0.55,
            grid: false,
            zoom,
            ..Default::default()
        };
        let image = output.create_view(&Default::default());
        stage.draw(&q, &device, &mut e, &mesh, &target, &image, view, None);
        e.copy_texture_to_buffer(
            output.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * N),
                    rows_per_image: None,
                },
            },
            output.size(),
        );
        q.submit([e.finish()]);
        buffer.map_async(MapMode::Read, .., |r| r.unwrap());
        device.poll(PollType::wait_indefinitely()).unwrap();
        let bytes = buffer.get_mapped_range(..).unwrap().to_vec();
        buffer.unmap();
        image::RgbaImage::from_raw(N, N, bytes).unwrap()
    };
    let differing = |a: &image::RgbaImage, b: &image::RgbaImage| {
        a.pixels().zip(b.pixels()).filter(|(a, b)| a != b).count()
    };

    let mut sheet = image::RgbaImage::new(3 * N, PIECES.len() as u32 * N);
    for (y, (key, cut)) in PIECES.into_iter().enumerate() {
        let [whole, cut] = ["whole", cut].map(|cut| piece(key, cut));
        let empty = draw(&whole, 1., false);
        let pictures = [draw(&whole, 1., true), draw(&cut, 1., true)];
        for picture in &pictures {
            assert!(differing(picture, &empty) > 5_000, "{key} is not visible");
        }
        assert!(
            differing(&pictures[0], &pictures[1]) > 5_000,
            "the cut {key} looks whole"
        );

        let [whole, across] = pictures;
        for (x, picture) in [whole, across, draw(&cut, 1.8, true)].iter().enumerate() {
            let at = [x as u32 * N, y as u32 * N].map(i64::from);
            image::imageops::replace(&mut sheet, picture, at[0], at[1]);
        }
    }
    if let Some(path) = std::env::var_os("PROCGENA_PRODUCE_GALLERY") {
        sheet.save(path).unwrap();
    }
}

/// A cut piece exports as a GLB file with its painted maps and the notice of
/// the project it was ported from, and without a skeleton.
#[test]
#[ignore = "requires a GPU"]
fn a_piece_exports_to_glb_with_its_maps() {
    let i = Instance::new(InstanceDescriptor::new_without_display_handle());
    let a = block_on(i.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(a.request_device(&Default::default())).unwrap();
    let library = asset_library();
    let mut spec = piece("apple_fruit", "half");
    std::sync::Arc::make_mut(&mut spec.value)["texture_size"] = 256.into();
    let mut e = d.create_command_encoder(&Default::default());
    let mesh = super::super::grow(&Generator::new(&d), &d, &mut e, &spec, &library).unwrap();
    q.submit([e.finish()]);
    let vertices = mesh.read_vertices(&d, &q).unwrap();
    let path = std::env::temp_dir().join(format!("procgena-apple-{}.glb", std::process::id()));
    super::super::export::write(
        &path,
        &vertices,
        &mesh.materials,
        &library,
        Some((&d, &q)),
        mesh.indirect.as_ref(),
    )
    .unwrap();
    let file = gltf::Gltf::open(&path).unwrap();
    std::fs::remove_file(path).unwrap();

    let blob = file.blob.as_deref();
    let embedded = |texture: gltf::Texture<'_>| {
        let gltf::image::Source::View { view, .. } = texture.source().source() else {
            panic!("a map is not embedded")
        };
        let bytes = &blob.unwrap()[view.offset()..][..view.length()];
        image::load_from_memory(bytes).unwrap().into_rgb8()
    };
    let key = mesh.materials.leaf.as_deref().unwrap();
    let options = procgena_gpu::produce_map_options(key).unwrap();
    let painted = procgena_gpu::ProducePainter::default()
        .readback(&d, &q, &options)
        .unwrap();

    // Every triangle is there, solid and textured.
    assert_eq!(file.skins().count(), 0);
    let mut count = 0;
    for primitive in file.meshes().next().unwrap().primitives() {
        let reader = primitive.reader(|_| blob);
        count += reader.read_positions().unwrap().len();
        let material = primitive.material();
        assert_eq!(material.alpha_mode(), gltf::material::AlphaMode::Opaque);

        // glTF's green runs up the picture, and the painted one down.
        let normal = embedded(material.normal_texture().unwrap().texture());
        for (texel, painted) in normal.pixels().zip(painted.normal.chunks(4)) {
            assert_eq!(texel.0, [painted[0], 255 - painted[1], painted[2]]);
        }
        let pbr = material.pbr_metallic_roughness();
        assert!(pbr.metallic_roughness_texture().is_some());

        // The colour map has the size asked for, and shows skin and flesh.
        let map = embedded(pbr.base_color_texture().unwrap().texture());
        assert_eq!(map.dimensions(), (256, 256));
        let red = map.pixels().filter(|p| p[0] > 100 && p[1] < 60).count();
        let pale = map
            .pixels()
            .filter(|p| p.0.iter().all(|c| *c > 120))
            .count();
        assert!(red > 1_000 && pale > 1_000, "red {red}, pale {pale}");
    }
    assert_eq!(count, vertices.len());
    let json = file.document.into_json();
    assert_eq!(
        json.asset.copyright.as_deref(),
        Some(procgena_gpu::PRODUCE_NOTICE)
    );
}
