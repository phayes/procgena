//! Compare the linked compute pipeline with the independent double-precision
//! reference, retaining the original branch and leaf ids across reductions.
use super::{Generator, Specimen, Vertex};
use futures_lite::future::block_on;
use glam::{Vec2, Vec3};
use procgena_flora::{FloraPreset, GameLevel, Surface, import_treegen};

fn compare(label: &str, gpu: &[Vertex], surface: &Surface) {
    assert_eq!(gpu.len(), surface.idx.len(), "{label} triangle stream");
    // The CPU appends cap triangles after the last grid. The GPU allocates
    // a cap with its grid, so put both streams in stable instance order.
    let mut indices = surface.idx.clone();
    indices.sort_by_key(|&i| surface.instance[i as usize]);
    let mut worst = [0_f32; 4];
    let mut tint_sum = 0.;
    let mut at = [0; 4];
    for (k, (v, &index)) in gpu.iter().zip(&indices).enumerate() {
        let i = index as usize;
        assert_eq!(v.instance, surface.instance[i], "{label} vertex {k}");
        let errors = [
            Vec3::from(v.position).distance(surface.pos[i].into()),
            Vec3::from(v.normal).distance(surface.nor[i].into()),
            Vec2::from(v.uv).distance(surface.uv[i].into()),
            Vec3::from(v.colour).distance(surface.tint[i].into()),
        ];
        tint_sum += f64::from(errors[3]);
        for (j, d) in errors.into_iter().enumerate() {
            assert!(d.is_finite(), "{label} vertex {k} attribute {j}");
            if d > worst[j] {
                worst[j] = d;
                at[j] = k;
            }
        }
    }
    let mean_tint = tint_sum / gpu.len().max(1) as f64;
    eprintln!("{label} mean tint {mean_tint} max position,normal,uv,tint {worst:?} at {at:?}");
    // Every CPU path uses f64 while the compute shader uses f32. Test
    // positions to a tenth of a millimetre. A point on a voxel boundary
    // can sample either side, so bound average canopy colour error.
    assert!(worst[0] < 0.0001, "{label} position error {}", worst[0]);
    assert!(worst[1] < 0.001, "{label} normal error {}", worst[1]);
    assert!(worst[2] < 0.0001, "{label} UV error {}", worst[2]);
    assert!(mean_tint < 0.0005, "{label} average tint error {mean_tint}");
}

#[test]
#[ignore = "requires a GPU"]
fn woody_vertices() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&device);
    for (name, input, level) in [
        (
            "oak",
            r#"{"species":"English Oak","seed":334}"#,
            GameLevel::Full,
        ),
        (
            "other seed",
            r#"{"species":"English Oak","seed":335}"#,
            GameLevel::Full,
        ),
        (
            "leafless",
            r#"{"species":"English Oak","density":0}"#,
            GameLevel::Full,
        ),
        (
            "ring rounding",
            r#"{"species":"English Oak","density":0,"ringRes":1.166666666}"#,
            GameLevel::Full,
        ),
        (
            "curve and cap rounding",
            r#"{"species":"English Oak","density":0,"curveRes":1.166666666,"tipRadius":0.02700000001}"#,
            GameLevel::Full,
        ),
        (
            "taller",
            r#"{"species":"English Oak","height":13}"#,
            GameLevel::Game,
        ),
        (
            "donor",
            r#"{"species":"English Oak","leafSource":"Douglas Fir"}"#,
            GameLevel::Mobile,
        ),
        (
            "roots and tips",
            r#"{"species":"English Oak","seed":0,"surfaceRoots":0.9,"tipRadius":0.1,"ringRes":0.72,"curveRes":0.8}"#,
            GameLevel::Full,
        ),
        (
            "autumn",
            r#"{"species":"English Oak","autumn":0.7}"#,
            GameLevel::Game,
        ),
        ("fir", r#"{"species":"Douglas Fir"}"#, GameLevel::Full),
        // Game moves the needle sprays onto resampled twigs. Mobile drops
        // the last shoots entirely and attaches each spray to its parent.
        ("fir game", r#"{"species":"Douglas Fir"}"#, GameLevel::Game),
        (
            "fir mobile",
            r#"{"species":"Douglas Fir"}"#,
            GameLevel::Mobile,
        ),
        ("salal", r#"{"species":"Salal"}"#, GameLevel::Full),
        ("salal game", r#"{"species":"Salal"}"#, GameLevel::Game),
        ("salal mobile", r#"{"species":"Salal"}"#, GameLevel::Mobile),
    ] {
        let mut preset = FloraPreset::tg_english_oak_full().clone();
        preset.flora = import_treegen(input).unwrap().options;
        preset.flora.game_level = level;
        let mut encoder = device.create_command_encoder(&Default::default());
        let mesh = generator
            .encode(&device, &mut encoder, &Specimen::of(&preset))
            .unwrap();
        queue.submit([encoder.finish()]);
        let mut vertices = mesh.read_vertices(&device, &queue).unwrap();
        // Workgroup scheduling only determines the order of complete grids.
        vertices.sort_by_key(|v| (v.part, v.instance));
        let first_leaf = vertices.partition_point(|v| v.part == 1);
        let reference = preset.flora.plan(false).unwrap();
        if name == "ring rounding" {
            // Pinned TreeGen output, with three sides on all 1,512 shoots.
            assert_eq!(first_leaf, 68_770 * 3);
        }
        compare(
            &format!("{name} wood"),
            &vertices[..first_leaf],
            &reference.wood,
        );
        compare(
            &format!("{name} foliage"),
            &vertices[first_leaf..],
            &reference.foliage,
        );
    }
}
