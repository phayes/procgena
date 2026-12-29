//! Export generated materials.
use super::*;
use procgena_gpu::{Materials, Vertex, flora_maps::Painter};
use procgena_texture::TextureOptions;

/// The normal map of a generated bark lights the right way up in a GLB file:
/// glTF's green runs up the picture, and the painted one down.
#[test]
#[ignore = "requires a GPU"]
fn exported_bark_keeps_its_relief() {
    let i = Instance::new(InstanceDescriptor::new_without_display_handle());
    let a = block_on(i.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(a.request_device(&Default::default())).unwrap();
    let library = asset_library();

    // One triangle of bark.
    let triangle = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]].map(|position| Vertex {
        position,
        normal: [0., 0., 1.],
        material: 1,
        ..Default::default()
    });
    let materials = Materials {
        surface: Some("texture/arbutus_bark".into()),
        ..Default::default()
    };
    let path = std::env::temp_dir().join(format!("procgena-bark-{}.glb", std::process::id()));
    super::super::export::write(&path, &triangle, &materials, &library, Some((&d, &q)), None)
        .unwrap();
    let file = gltf::Gltf::open(&path).unwrap();
    std::fs::remove_file(path).unwrap();

    let material = file.materials().next().unwrap();
    let source = material.normal_texture().unwrap().texture().source();
    let gltf::image::Source::View { view, .. } = source.source() else {
        panic!("the map is not embedded")
    };
    let bytes = &file.blob.as_deref().unwrap()[view.offset()..][..view.length()];
    let exported = image::load_from_memory(bytes).unwrap().into_rgb8();

    let options = TextureOptions::find(&library, "arbutus_bark").unwrap();
    let painted = Painter::default()
        .readback_texture(&d, &q, &options)
        .unwrap();
    assert!(painted.normal.chunks(4).any(|texel| texel[1] > 140));
    for (texel, painted) in exported.pixels().zip(painted.normal.chunks(4)) {
        assert_eq!(texel.0, [painted[0], 255 - painted[1], painted[2]]);
    }
}
