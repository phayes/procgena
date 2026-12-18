//! Render the material cutouts, shadows and two distances in a fixed camera sweep.
use super::*;

/// The TreeGen reference species the sheet shows, one pair of rows each.
const KEYS: [&str; 5] = [
    "tg_english_oak",
    "tg_english_oak_full",
    "tg_douglas_fir",
    "tg_salal",
    "tg_western_sword_fern",
];

#[test]
#[ignore = "requires a GPU"]
fn flora_views() {
    const N: u32 = 320;
    let i = Instance::new(InstanceDescriptor::new_without_display_handle());
    let a = block_on(i.request_adapter(&Default::default())).unwrap();
    let (device, q) = block_on(a.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&device);
    let target = Target::new(&device, [N, N]);
    let output = readable_output(&device, [N, N]);
    let view = output.create_view(&Default::default());
    let buffer = device.create_buffer(&BufferDescriptor {
        label: Some("Vegetation view"),
        size: u64::from(N * N * 4),
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut stage = Stage::new(&device);
    let mut sheet = image::RgbaImage::new(8 * N, 10 * N);
    for (row, key) in KEYS.into_iter().enumerate() {
        let s = super::flora(key);
        let mut e = device.create_command_encoder(&Default::default());
        let library = asset_library();
        let mut high = super::super::grow(&generator, &device, &mut e, &s, &library).unwrap();
        let low = super::super::grow_lower(&generator, &device, &mut e, &s, &library)
            .unwrap()
            .unwrap();
        q.submit([e.finish()]);
        let mut draw = |mesh: &procgena_gpu::GpuMesh, angle: u32| {
            let mut e = device.create_command_encoder(&Default::default());
            stage.draw(
                &q,
                &device,
                &mut e,
                mesh,
                &target,
                &view,
                View {
                    yaw: angle as f32 * std::f32::consts::FRAC_PI_4,
                    grid: false,
                    ..Default::default()
                },
                None,
            );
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
        let mut scores = vec![];
        for angle in 0..8 {
            let a = draw(&high, angle);
            let b = draw(&low, angle);
            let indirect = high.indirect.take();
            let count = std::mem::take(&mut high.vertex_count);
            let empty = draw(&high, angle);
            high.indirect = indirect;
            high.vertex_count = count;
            let (mut both, mut either) = (0, 0);
            for ((a, b), c) in a.pixels().zip(b.pixels()).zip(empty.pixels()) {
                both += usize::from(a != c && b != c);
                either += usize::from(a != c || b != c);
            }
            assert!(both > 100, "{} view {angle} disappeared", key);
            scores.push(both as f32 / either as f32);
            for (level, pic) in [&a, &b].into_iter().enumerate() {
                image::imageops::replace(
                    &mut sheet,
                    pic,
                    i64::from(angle * N),
                    i64::from((2 * row + level) as u32 * N),
                );
            }
        }
        eprintln!("{} lit pixel overlap {scores:.2?}", key);
        // A fern reduces from individual pinnae to three projected planes.
        // A wrong atlas cell exposed a solid square and drove overlap to 0.33.
        let floor = if key == "tg_western_sword_fern" {
            0.38
        } else {
            0.70
        };
        assert!(scores.iter().all(|&s| s >= floor), "{} {scores:.2?}", key);
    }
    if let Some(path) = std::env::var_os("PROCGENA_FLORA_GALLERY") {
        sheet.save(path).unwrap();
    }
}
