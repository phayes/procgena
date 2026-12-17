//! `layout.wesl` against `layout.rs`: the same cells, directions and axes
//! on the GPU as on the CPU.

use bytemuck::{Pod, Zeroable};
use glam::{UVec2, Vec2, Vec3};
use wgpu::util::DeviceExt;
use wgpu::{BufferUsages, ComputePipelineDescriptor, ShaderModuleDescriptor, ShaderSource};

use super::support::{device, read_buffer};
use crate::layout::atlas_square;
use crate::shader_constants::LINE;
use crate::{ViewCoverage, view_basis, view_cell, view_direction};

/// One case, as `test_layout.wesl`'s `Case`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Case {
    direction: [f32; 3],
    lowest: f32,
    cell: [u32; 2],
    frames: u32,
    padding: u32,
}

/// Directions spread over the sphere on a golden-angle spiral, the axes,
/// and the zero vector.
fn directions() -> Vec<Vec3> {
    let count = 400;
    let mut all: Vec<Vec3> = (0..count)
        .map(|i| {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
            let around = i as f32 * 2.399_963;
            let r = (1.0 - y * y).sqrt();
            Vec3::new(r * around.cos(), y, r * around.sin()) * (0.5 + i as f32 % 3.0)
        })
        .collect();
    all.extend([
        Vec3::X,
        Vec3::NEG_X,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::Z,
        Vec3::NEG_Z,
        Vec3::ZERO,
    ]);
    all
}

/// How far `t`, a coordinate on the atlas square, lies from the nearest
/// edge between two cells, in cells. The square's own border isn't such an
/// edge: both sides of it give the outermost cell.
fn from_edge(t: f32, frames: u32) -> f32 {
    let position = (t + 1.0) / 2.0 * frames as f32;
    let edge = position.round().clamp(1.0, frames as f32 - 1.0);
    (position - edge).abs()
}

#[test]
#[ignore = "requires a GPU"]
fn the_wesl_layout_matches_the_rust_layout() {
    // Every direction and every cell, for each coverage and atlas size.
    let mut cases = Vec::new();
    for lowest in [-90.0, -80.0, -45.0, 0.0, 30.0, 90.0] {
        for frames in [4, 6, 8] {
            let cells = (0..frames * frames).map(|i| [i % frames, i / frames]);
            let directions = directions();
            let count = directions.len().max((frames * frames) as usize);
            let mut cells = cells.cycle();
            for i in 0..count {
                cases.push(Case {
                    direction: directions[i % directions.len()].to_array(),
                    lowest,
                    cell: cells.next().unwrap(),
                    frames,
                    padding: 0,
                });
            }
        }
    }

    // Run them on the GPU.
    let (device, queue) = device(wgpu::Features::empty());
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("Layout test"),
        source: ShaderSource::Wgsl(linked_wgsl!("test_layout").into()),
    });
    let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
        label: Some("Layout test"),
        layout: None,
        module: &module,
        entry_point: Some("run"),
        compilation_options: Default::default(),
        cache: None,
    });
    let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Layout cases"),
        contents: bytemuck::cast_slice(&cases),
        usage: BufferUsages::STORAGE,
    });
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Layout results"),
        size: (cases.len() * 6 * 16) as u64,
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

    // Compare with the CPU.
    let mut edge_cases = 0;
    for (i, case) in cases.iter().enumerate() {
        let coverage = ViewCoverage::from_lowest_elevation(case.lowest);
        let direction = Vec3::from_array(case.direction);
        let frames = case.frames;
        let gpu = &results[i * 6..i * 6 + 6];
        let label = format!(
            "lowest {}, {frames} frames, direction {direction}",
            case.lowest
        );
        let near = |a: Vec3, b: Vec3| a.abs_diff_eq(b, 1e-5);

        let square = atlas_square(direction, coverage);
        let gpu_square = Vec2::new(gpu[0][0], gpu[0][1]);
        assert!(
            square.abs_diff_eq(gpu_square, 1e-5),
            "{label}: square {gpu_square} against {square}"
        );

        // Cells agree, except where the direction lies on an edge between
        // cells, where rounding may go either way.
        let cell = view_cell(direction, frames, coverage);
        let gpu_cell = UVec2::new(gpu[0][2] as u32, gpu[0][3] as u32);
        if from_edge(square.x, frames).min(from_edge(square.y, frames)) < 1e-4 {
            edge_cases += 1;
            assert!(
                cell.as_ivec2().distance_squared(gpu_cell.as_ivec2()) <= 2,
                "{label}: cell {gpu_cell} against {cell}"
            );
        } else {
            assert_eq!(cell, gpu_cell, "{label}");
        }

        let along = view_direction(UVec2::from_array(case.cell), frames, coverage);
        let gpu_along = Vec3::new(gpu[1][0], gpu[1][1], gpu[1][2]);
        assert!(
            near(along, gpu_along),
            "{label}: cell {:?} direction {gpu_along} against {along}",
            case.cell
        );

        let grid = (square + 1.0) * 0.5 * frames as f32 - 0.5;
        let gpu_grid = Vec2::new(gpu[2][0], gpu[2][1]);
        assert!(
            grid.abs_diff_eq(gpu_grid, 1e-4),
            "{label}: grid {gpu_grid} against {grid}"
        );

        let back = direction.try_normalize().unwrap_or(Vec3::Y);
        let basis = view_basis(back);
        for (column, expected) in [basis.x_axis, basis.y_axis, basis.z_axis]
            .into_iter()
            .enumerate()
        {
            let value = gpu[3 + column];
            let value = Vec3::new(value[0], value[1], value[2]);
            assert!(
                near(expected, value),
                "{label}: basis column {column} {value} against {expected}"
            );
        }
    }
    // Directions on cell edges are rare, so most cases test cells exactly.
    assert!(
        edge_cases * 10 < cases.len(),
        "{edge_cases} of {} on edges",
        cases.len()
    );
}
