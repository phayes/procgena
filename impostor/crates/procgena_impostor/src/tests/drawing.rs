//! `drawing.wesl` against `surface.wesl`: a point drawn into a view with
//! `view_clip` lands where the surface shader looks for it, and the depth
//! `detail_texel` stores is the height the surface shader reads back.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use wgpu::util::DeviceExt;
use wgpu::{BufferUsages, ComputePipelineDescriptor, ShaderModuleDescriptor, ShaderSource};

use super::support::{device, read_buffer};
use crate::shader_constants::LINE;
use crate::view_basis;

/// One case, as `test_drawing.wesl`'s `Case`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Case {
    point: [f32; 3],
    radius: f32,
    center: [f32; 3],
    padding: f32,
    direction: [f32; 3],
    padding_too: f32,
}

#[test]
#[ignore = "requires a GPU"]
fn drawn_points_land_where_the_surface_shader_reads_them() {
    // Points inside spheres of a few sizes and places, seen from directions
    // spread over the sphere.
    let mut cases = Vec::new();
    for i in 0..300u32 {
        let t = i as f32;
        let y = 1.0 - 2.0 * (t + 0.5) / 300.0;
        let r = (1.0 - y * y).sqrt();
        let direction = Vec3::new(r * (t * 2.399_963).cos(), y, r * (t * 2.399_963).sin());
        let center = Vec3::new(t.sin() * 3.0, 1.0 + t % 5.0, -2.0);
        let radius = 0.5 + (i % 7) as f32;
        let along = Vec3::new((t * 1.3).sin(), (t * 0.7).cos(), (t * 2.1).sin()) * 0.55;
        cases.push(Case {
            point: (center + along * radius).to_array(),
            radius,
            center: center.to_array(),
            padding: 0.0,
            direction: direction.to_array(),
            padding_too: 0.0,
        });
    }

    // Run them on the GPU.
    let (device, queue) = device(wgpu::Features::empty());
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("Drawing test"),
        source: ShaderSource::Wgsl(linked_wgsl!("test_drawing").into()),
    });
    let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
        label: Some("Drawing test"),
        layout: None,
        module: &module,
        entry_point: Some("run"),
        compilation_options: Default::default(),
        cache: None,
    });
    let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Drawing cases"),
        contents: bytemuck::cast_slice(&cases),
        usage: BufferUsages::STORAGE,
    });
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Drawing results"),
        size: (cases.len() * 2 * 16) as u64,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: input.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: output.as_entire_binding(),
            },
        ],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut pass = encoder.begin_compute_pass(&Default::default());
    pass.set_pipeline(&pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups((cases.len() as u32).div_ceil(LINE), 1, 1);
    drop(pass);
    queue.submit([encoder.finish()]);
    let results: Vec<[f32; 4]> =
        bytemuck::cast_slice(&read_buffer(&device, &queue, &output)).to_vec();

    for i in 0..cases.len() {
        let [placed, depth] = [results[i * 2], results[i * 2 + 1]];
        let label = format!("case {i}");
        // Across the view: where the surface shader looks.
        assert!(
            (placed[0] - placed[2]).abs() < 1e-5 && (placed[1] - placed[3]).abs() < 1e-5,
            "{label}: drawn at {:?}, read at {:?}",
            &placed[..2],
            &placed[2..]
        );
        // Towards the viewer: the height the surface shader reads, inside
        // the depth range, stored as the texel's depth.
        let [drawn, read, stored, w] = depth;
        assert!(
            (drawn - read).abs() < 1e-5,
            "{label}: height {drawn} against {read}"
        );
        assert!(
            drawn.abs() <= 1.0,
            "{label}: height {drawn} outside the frame"
        );
        assert!(
            (stored - (read * 0.5 + 0.5)).abs() < 1e-6,
            "{label}: depth {stored}"
        );
        assert_eq!(w, 1.0, "{label}");
    }

    // The views are right-handed, so drawn triangles keep their winding:
    // one whose front faces the viewer is counter-clockwise on screen.
    for case in &cases {
        let basis = view_basis(Vec3::from_array(case.direction));
        let handed = basis.x_axis.cross(basis.y_axis).dot(basis.z_axis);
        assert!((handed - 1.0).abs() < 1e-5, "{handed}");
    }
}
