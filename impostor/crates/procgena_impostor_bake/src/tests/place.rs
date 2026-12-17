//! `quad_margin` in `place.wesl`, run on the GPU: how far an impostor's quad
//! reaches.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

use super::support::{Binding, device, run_test_surface};
use crate::shader_constants::LINE;
use crate::{ViewCoverage, view_basis, view_cell, view_direction};

/// One case, as `test_surface.wesl`'s `MarginCase`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MarginCase {
    to_view: [f32; 3],
    radius: f32,
    facing: [f32; 3],
    orthographic: u32,
}

/// The margin `quad_margin` gives for each case, and `MAX_QUAD_MARGIN`.
fn margins(cases: &[MarginCase]) -> (Vec<f32>, f32) {
    let (device, queue) = device(wgpu::Features::empty());
    let output = run_test_surface(
        &device,
        &queue,
        "margin",
        (cases.len() as u32).div_ceil(LINE),
        &[
            (0, Binding::Input(bytemuck::cast_slice(cases))),
            (1, Binding::Output((cases.len() * 8) as u64)),
        ],
    );
    let pairs: &[[f32; 2]] = bytemuck::cast_slice(&output);
    let max = pairs.first().map_or(f32::NAN, |pair| pair[1]);
    (pairs.iter().map(|pair| pair[0]).collect(), max)
}

/// A case for a viewer at `to_view` and a quad facing `facing`.
fn case(to_view: Vec3, facing: Vec3, radius: f32, orthographic: bool) -> MarginCase {
    MarginCase {
        to_view: to_view.to_array(),
        radius,
        facing: facing.to_array(),
        orthographic: orthographic.into(),
    }
}

/// Unit directions spread evenly over the sphere, on a golden-angle
/// spiral, plus straight up and straight down.
fn directions() -> Vec<Vec3> {
    let count = 1500;
    let mut all: Vec<Vec3> = (0..count)
        .map(|i| {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
            let around = i as f32 * 2.399_963;
            let r = (1.0 - y * y).sqrt();
            Vec3::new(r * around.cos(), y, r * around.sin())
        })
        .collect();
    all.extend([Vec3::Y, Vec3::NEG_Y]);
    all
}

/// The rays that graze a unit sphere at the origin, seen from
/// `direction` (a unit vector from the sphere towards the viewer):
/// from a viewer `distance` radii away, or from far away along
/// `-direction` when `distance` is `None`. Each ray is a start and a
/// unit direction.
fn grazing_rays(direction: Vec3, distance: Option<f32>) -> Vec<(Vec3, Vec3)> {
    let side = direction.any_orthonormal_vector();
    let other = direction.cross(side);
    (0..180)
        .map(|i| {
            let a = i as f32 / 180.0 * std::f32::consts::TAU;
            let around = side * a.cos() + other * a.sin();
            match distance {
                Some(d) => {
                    // A viewer's grazing rays touch the sphere on a circle
                    // 1/d along `direction`.
                    let eye = direction * d;
                    let touch = direction / d + around * (1.0 - 1.0 / (d * d)).sqrt();
                    (eye, (touch - eye).normalize())
                }
                None => (around + direction * 10.0, -direction),
            }
        })
        .collect()
}

/// Where the ray from `start` along `ray` meets the plane through the
/// origin facing `facing`, along that view's right and up axes, or `None`
/// if it never does in front of `start`.
fn on_quad(start: Vec3, ray: Vec3, facing: Vec3) -> Option<Vec2> {
    let basis = view_basis(facing);
    let along = ray.dot(basis.z_axis);
    if along.abs() < 1e-9 {
        return None;
    }
    let s = -start.dot(basis.z_axis) / along;
    (s > 0.0).then(|| {
        let point = start + ray * s;
        Vec2::new(point.dot(basis.x_axis), point.dot(basis.y_axis))
    })
}

/// The distances the quad tests view from, in radii; `None` is an
/// orthographic view.
const DISTANCES: [Option<f32>; 8] = [
    Some(1.5),
    Some(2.0),
    Some(3.0),
    Some(6.0),
    Some(12.0),
    Some(25.0),
    Some(60.0),
    None,
];

#[test]
#[ignore = "requires a GPU"]
fn the_quad_covers_the_sphere_as_the_viewer_sees_it() {
    // Every viewer, as its direction, distance and the quad it faces: the
    // view of the viewer's cell. The sphere has radius 2, to check the
    // scaling.
    let mut viewers = Vec::new();
    for lowest in [0.0, -45.0, -90.0, 90.0] {
        let coverage = ViewCoverage::from_lowest_elevation(lowest);
        for frames in [6, 8, 12] {
            for distance in DISTANCES {
                let covered = directions()
                    .into_iter()
                    .filter(|d| d.y.asin().to_degrees() >= lowest - 1e-3);
                for direction in covered {
                    let cell = view_cell(direction, frames, coverage);
                    let facing = view_direction(cell, frames, coverage);
                    viewers.push((lowest, frames, distance, direction, facing));
                }
            }
        }
    }
    let cases: Vec<MarginCase> = viewers
        .iter()
        .map(|&(_, _, distance, direction, facing)| {
            let to_view = direction * 2.0 * distance.unwrap_or(1.0);
            case(to_view, facing, 2.0, distance.is_none())
        })
        .collect();
    let (margins, max) = margins(&cases);

    for (&(lowest, frames, distance, direction, facing), &margin) in viewers.iter().zip(&margins) {
        let case = format!(
            "coverage {lowest}, {frames} frames, distance {distance:?}, \
             from {direction}: margin {margin}"
        );
        assert!(margin < max, "{case}: capped");

        // Every grazing ray meets the quad, and the farthest one meets its
        // edge, so it is no larger than needed.
        let mut farthest = 0.0f32;
        for (start, ray) in grazing_rays(direction, distance) {
            let at = on_quad(start, ray, facing)
                .unwrap_or_else(|| panic!("{case}: a ray misses the plane"));
            assert!(
                at.abs().max_element() <= margin * 1.0001 + 1e-5,
                "{case}: the outline reaches {at}"
            );
            farthest = farthest.max(at.length());
        }
        assert!(
            farthest >= margin * 0.995,
            "{case}: reaches only {farthest}"
        );
    }
}

#[test]
#[ignore = "requires a GPU"]
fn viewers_inside_the_sphere_or_far_outside_the_coverage_get_the_largest_quad() {
    let facing = Vec3::Y;
    let mut cases = Vec::new();
    let mut labels = Vec::new();

    // Inside the sphere, on it, and just outside it.
    for distance in [0.0, 0.5, 1.0, 1.0001] {
        cases.push(case(Vec3::new(0.0, distance, 0.0), facing, 1.0, false));
        labels.push(format!("distance {distance}"));
    }
    // Looking from the side or below at a view from above.
    for to_view in [Vec3::X * 10.0, Vec3::NEG_Y * 10.0, Vec3::new(1.0, 0.1, 0.0)] {
        for orthographic in [false, true] {
            cases.push(case(to_view, facing, 1.0, orthographic));
            labels.push(format!("from {to_view}, {orthographic}"));
        }
    }

    let (margins, max) = margins(&cases);
    assert_eq!(max, 6.0, "MAX_QUAD_MARGIN");
    for (margin, label) in margins.iter().zip(&labels) {
        assert_eq!(*margin, max, "{label}");
    }
}
