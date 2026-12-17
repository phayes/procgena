//! How far an impostor's quad reaches: a CPU copy of `quad_margin` in
//! `shaders/place.wesl`, for tests. The two must match.

use bevy::math::Vec3;

/// The most the quad reaches from the bounding sphere's centre, in radii.
/// Must match `MAX_QUAD_MARGIN` in `place.wesl`.
pub(crate) const MAX_QUAD_MARGIN: f32 = 6.0;

/// How far the quad reaches from the bounding sphere's centre, in radii,
/// for a viewer at `to_view` from the centre (the view axis for
/// `orthographic` views) and a quad facing unit direction `facing`. Must
/// match `quad_margin` in `place.wesl`.
pub(crate) fn quad_margin(to_view: Vec3, facing: Vec3, radius: f32, orthographic: bool) -> f32 {
    // How wide the sphere looks from the viewer, and how far the quad is
    // turned from facing the viewer, both as angles.
    let length = to_view.length();
    let mut seen = 0.0;
    if !orthographic {
        seen = (radius / length.max(1e-20)).min(1.0).asin();
    }
    let tilt = (to_view.dot(facing) / length.max(1e-20))
        .clamp(-1.0, 1.0)
        .acos();
    1.0 / (seen + tilt).cos().max(1.0 / MAX_QUAD_MARGIN)
}

#[cfg(test)]
mod tests {
    use bevy::math::Vec2;

    use super::*;
    use procgena_impostor_bake::{ViewCoverage, view_basis, view_cell, view_direction};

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
                        // A viewer's grazing rays touch the sphere on a
                        // circle 1/d along `direction`.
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
    /// origin facing `facing`, along that view's right and up axes, or
    /// `None` if it never does in front of `start`.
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
    fn the_quad_covers_the_sphere_as_the_viewer_sees_it() {
        for lowest in [0.0, -45.0, -90.0, 90.0] {
            let coverage = ViewCoverage::from_lowest_elevation(lowest);
            for frames in [6, 8, 12] {
                for distance in DISTANCES {
                    let covered = directions()
                        .into_iter()
                        .filter(|d| d.y.asin().to_degrees() >= lowest - 1e-3);
                    for direction in covered {
                        // The quad faces the view of the viewer's cell, and
                        // the sphere has radius 2, to check the scaling.
                        let cell = view_cell(direction, frames, coverage);
                        let facing = view_direction(cell, frames, coverage);
                        let to_view = direction * 2.0 * distance.unwrap_or(1.0);
                        let margin = quad_margin(to_view, facing, 2.0, distance.is_none());
                        let case = format!(
                            "coverage {lowest}, {frames} frames, distance {distance:?}, \
                             from {direction}: margin {margin}"
                        );
                        assert!(margin < MAX_QUAD_MARGIN, "{case}: capped");

                        // Every grazing ray meets the quad, and the farthest
                        // one meets its edge, so it is no larger than needed.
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
            }
        }
    }

    #[test]
    fn viewers_inside_the_sphere_or_far_outside_the_coverage_get_the_largest_quad() {
        let facing = Vec3::Y;
        // Inside the sphere, on it, and just outside it.
        for distance in [0.0, 0.5, 1.0, 1.0001] {
            let margin = quad_margin(Vec3::new(0.0, distance, 0.0), facing, 1.0, false);
            assert_eq!(margin, MAX_QUAD_MARGIN, "distance {distance}");
        }
        // Looking from the side or below at a view from above.
        for to_view in [Vec3::X * 10.0, Vec3::NEG_Y * 10.0, Vec3::new(1.0, 0.1, 0.0)] {
            for orthographic in [false, true] {
                let margin = quad_margin(to_view, facing, 1.0, orthographic);
                assert_eq!(margin, MAX_QUAD_MARGIN, "from {to_view}, {orthographic}");
            }
        }
    }
}
