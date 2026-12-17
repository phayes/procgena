//! The baker's view axes against Bevy's cameras, which bake each view.

use bevy::math::{Mat3, Vec3};
use bevy::prelude::Transform;

use crate::view_basis;

#[test]
fn the_basis_matches_a_bevy_camera_looking_at_the_object() {
    for direction in [
        Vec3::new(0.3, 0.8, -0.5),
        Vec3::new(0.3, -0.8, -0.5),
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::X,
    ] {
        let back = direction.normalize();
        let up = if back.y > 0.99 {
            Vec3::NEG_Z
        } else if back.y < -0.99 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let camera = Transform::from_translation(direction).looking_at(Vec3::ZERO, up);
        let basis = view_basis(direction);
        let expected = Mat3::from_quat(camera.rotation);
        assert!(basis.abs_diff_eq(expected, 1e-5), "{basis} vs {expected}");
    }
}
