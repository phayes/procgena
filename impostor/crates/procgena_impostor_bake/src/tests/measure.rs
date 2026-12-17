//! Measuring the sphere around a mesh.

use std::sync::mpsc;

use glam::Vec3;
use wgpu::util::DeviceExt;
use wgpu::{Buffer, BufferUsages, Device, Queue};

use super::support::{device, wait};
use crate::measure::ordered_key;
use crate::{BakeError, Bounds, LiveCount, Measurer, Sphere, Vertices, read_sphere};

/// Bytes per test vertex: two words before the position, and one after.
const STRIDE: u64 = 24;
const POSITION: u64 = 8;

/// A vertex buffer holding `positions` in the test layout.
fn vertex_buffer(device: &Device, positions: &[Vec3]) -> Buffer {
    let words: Vec<f32> = positions
        .iter()
        .flat_map(|p| [7.0, 7.0, p.x, p.y, p.z, 7.0])
        .collect();
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Test vertices"),
        contents: bytemuck::cast_slice(&words),
        usage: BufferUsages::STORAGE,
    })
}

/// A storage buffer holding `words`.
fn word_buffer(device: &Device, words: &[u32]) -> Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Test words"),
        contents: bytemuck::cast_slice(words),
        usage: BufferUsages::STORAGE,
    })
}

/// Measures and reads back.
fn measure(
    device: &Device,
    queue: &Queue,
    vertices: &Buffer,
    bounds: Bounds,
    live: Option<LiveCount>,
) -> Result<Sphere, BakeError> {
    let measurer = Measurer::new(device).expect("measuring fits the device");
    let mut encoder = device.create_command_encoder(&Default::default());
    let sphere = measurer.encode(
        device,
        &mut encoder,
        Vertices {
            buffer: vertices,
            stride: STRIDE,
            position_offset: POSITION,
        },
        bounds,
        live,
    )?;
    let (sender, receiver) = mpsc::channel();
    read_sphere(device, &mut encoder, &sphere, move |result| {
        sender.send(result).unwrap()
    });
    queue.submit([encoder.finish()]);
    wait(device);
    receiver.recv().unwrap()
}

/// Positions on a spiral, then far-off ones that only a reader past the
/// live count would see.
fn positions(live: usize, stored: usize) -> Vec<Vec3> {
    (0..stored)
        .map(|i| {
            if i < live {
                let angle = i as f32 * 0.7;
                Vec3::new(
                    angle.cos() * (1.0 + i as f32 * 0.01),
                    i as f32 * 0.02 - 0.3,
                    angle.sin() * 0.5,
                )
            } else {
                Vec3::splat(1000.0)
            }
        })
        .collect()
}

/// The CPU's sphere for `points`, centred on the middle of their bounds.
fn expected(points: &[Vec3]) -> (Vec3, Vec3, Sphere) {
    let min = points.iter().copied().reduce(Vec3::min).unwrap();
    let max = points.iter().copied().reduce(Vec3::max).unwrap();
    let centre = (min + max) * 0.5;
    let radius = points
        .iter()
        .map(|p| p.distance(centre))
        .fold(0.0, f32::max);
    (min, max, Sphere { centre, radius })
}

fn assert_near(sphere: Sphere, expected: Sphere) {
    assert!(
        sphere.centre.distance(expected.centre) < 1e-5,
        "{sphere:?} against {expected:?}"
    );
    assert!(
        (sphere.radius - expected.radius).abs() < 1e-5,
        "{sphere:?} against {expected:?}"
    );
}

#[test]
#[ignore = "requires a GPU"]
fn measures_only_the_live_vertices() {
    let (device, queue) = device(wgpu::Features::empty());
    let points = positions(301, 500);
    let (min, max, sphere) = expected(&points[..301]);
    let vertices = vertex_buffer(&device, &points);
    // The live count sits after three other words.
    let counts = word_buffer(&device, &[9, 9, 9, 301]);
    let live = Some(LiveCount {
        buffer: &counts,
        offset: 12,
    });

    // Bounds from the CPU.
    let measured = measure(&device, &queue, &vertices, Bounds::Box { min, max }, live).unwrap();
    assert_near(measured, sphere);

    // Bounds as ordered keys, after one other word.
    let keys: Vec<u32> = [0.0]
        .into_iter()
        .chain((-min).to_array())
        .chain(max.to_array())
        .map(ordered_key)
        .collect();
    let keys = word_buffer(&device, &keys);
    let ordered = Bounds::Ordered {
        buffer: &keys,
        offset: 4,
    };
    assert_near(
        measure(&device, &queue, &vertices, ordered, live).unwrap(),
        sphere,
    );

    // Without a live count, every stored vertex counts.
    let (min, max, every) = expected(&points);
    assert_near(
        measure(&device, &queue, &vertices, Bounds::Box { min, max }, None).unwrap(),
        every,
    );
}

#[test]
#[ignore = "requires a GPU"]
fn empty_and_non_finite_meshes_are_errors() {
    let (device, queue) = device(wgpu::Features::empty());
    let mut points = positions(40, 40);
    let (min, max, _) = expected(&points);
    let bounds = Bounds::Box { min, max };

    // No live vertices.
    let vertices = vertex_buffer(&device, &points);
    let none = word_buffer(&device, &[0]);
    let live = Some(LiveCount {
        buffer: &none,
        offset: 0,
    });
    let empty = measure(&device, &queue, &vertices, bounds, live);
    assert!(matches!(empty, Err(BakeError::Sphere(_))), "{empty:?}");

    // A position that isn't a number, or is infinite.
    for bad in [f32::NAN, f32::INFINITY, -f32::NAN] {
        points[17].y = bad;
        let vertices = vertex_buffer(&device, &points);
        let result = measure(&device, &queue, &vertices, bounds, None);
        assert!(
            matches!(result, Err(BakeError::Sphere(_))),
            "{bad}: {result:?}"
        );
    }

    // Bounds that aren't finite.
    let vertices = vertex_buffer(&device, &positions(40, 40));
    let infinite = Bounds::Box {
        min,
        max: Vec3::new(f32::INFINITY, 0.0, 0.0),
    };
    let result = measure(&device, &queue, &vertices, infinite, None);
    assert!(matches!(result, Err(BakeError::Sphere(_))), "{result:?}");
}

#[test]
#[ignore = "requires a GPU"]
fn bad_layouts_are_errors() {
    // The queue must outlive the encoders.
    let (device, _queue) = device(wgpu::Features::empty());
    let measurer = Measurer::new(&device).expect("measuring fits the device");
    let vertices = vertex_buffer(&device, &positions(4, 4));
    let small = word_buffer(&device, &[1, 2, 3]);
    let not_storage = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Test vertices without storage usage"),
        contents: &[0; 96],
        usage: BufferUsages::VERTEX,
    });
    let bounds = Bounds::Box {
        min: Vec3::ZERO,
        max: Vec3::ONE,
    };
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut try_layout = |stride, position_offset, buffer: &Buffer, bounds, live| {
        measurer.encode(
            &device,
            &mut encoder,
            Vertices {
                buffer,
                stride,
                position_offset,
            },
            bounds,
            live,
        )
    };
    let cases = [
        (
            "stride not a multiple of 4",
            try_layout(22, 8, &vertices, bounds, None),
        ),
        (
            "position outside the stride",
            try_layout(24, 16, &vertices, bounds, None),
        ),
        ("zero stride", try_layout(0, 0, &vertices, bounds, None)),
        ("no whole vertex", try_layout(16, 0, &small, bounds, None)),
        (
            "no storage usage",
            try_layout(24, 8, &not_storage, bounds, None),
        ),
        (
            "unaligned bounds",
            try_layout(
                24,
                8,
                &vertices,
                Bounds::Ordered {
                    buffer: &vertices,
                    offset: 2,
                },
                None,
            ),
        ),
        (
            "unaligned live count",
            try_layout(
                24,
                8,
                &vertices,
                bounds,
                Some(LiveCount {
                    buffer: &vertices,
                    offset: 6,
                }),
            ),
        ),
        (
            "bounds past the buffer's end",
            try_layout(
                24,
                8,
                &vertices,
                Bounds::Ordered {
                    buffer: &small,
                    offset: 0,
                },
                None,
            ),
        ),
        (
            "live count past the buffer's end",
            try_layout(
                24,
                8,
                &vertices,
                bounds,
                Some(LiveCount {
                    buffer: &small,
                    offset: 12,
                }),
            ),
        ),
    ];
    for (case, result) in cases {
        assert!(
            matches!(result, Err(BakeError::Mesh(_))),
            "{case}: {result:?}"
        );
    }
}

#[test]
fn spheres_need_a_finite_positive_radius() {
    assert!(Sphere::from_values([1.0, 2.0, 3.0, 0.5]).is_ok());
    for values in [
        [0.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, -1.0],
        [f32::NAN, 0.0, 0.0, 1.0],
        [0.0, 0.0, 0.0, f32::INFINITY],
    ] {
        assert!(Sphere::from_values(values).is_err(), "{values:?}");
    }
}

#[test]
fn ordered_keys_keep_the_order_of_their_values() {
    let values = [
        f32::NEG_INFINITY,
        -3.5,
        -1.0,
        -0.0,
        0.0,
        1e-30,
        2.0,
        f32::INFINITY,
    ];
    for pair in values.windows(2) {
        assert!(ordered_key(pair[0]) <= ordered_key(pair[1]), "{pair:?}");
    }
}
