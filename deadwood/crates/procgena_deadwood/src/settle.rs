//! The contact solver lives in shaders/settle.wesl.

use glam::{Mat3, Vec3};

/// Where a piece came to rest on the ground.
///
/// A piece's meshes are already in their resting position and need no
/// further transform. This value describes how the piece got there, for
/// placing anything else that was built in the piece's generated position.
///
/// The turn and move are `rotation` then `translation`: a point `p` of the
/// generated piece moves to `rotation * p + translation`. Sagging and
/// flattening then bend the piece a little further, which this transform
/// does not include, so it is close but not exact for a sagged piece.
///
/// Stumps stand as built and can have an explicit burial depth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RestingPose {
    /// Rotation onto the resting side.
    pub rotation: Mat3,
    /// Movement after the rotation, in metres, including the lift to the
    /// ground.
    pub translation: Vec3,
    /// Suggested burial depth in metres, from
    /// [`crate::SettleOptions::burial`]. The piece is not lowered by it.
    /// Move it down by this much to sink it into the ground, as old,
    /// rotting wood does.
    pub burial: f32,
}

impl RestingPose {
    /// No movement and no burial.
    pub const IDENTITY: Self = Self {
        rotation: Mat3::IDENTITY,
        translation: Vec3::ZERO,
        burial: 0.0,
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;
    const DIRECTION_COUNT: u32 = 512;
    const GOLDEN_FRACTION: f32 = 0.381_966_02;

    /// Returns candidate direction `i` of [`DIRECTION_COUNT`], spread evenly
    /// over a sphere from up (`i = 0`) to down (the last).
    fn sphere_direction(i: u32) -> Vec3 {
        let y = 1.0 - (2 * i + 1) as f32 / DIRECTION_COUNT as f32;
        let r = (1.0 - y * y).max(0.0).sqrt();
        let angle = (i as f32 * GOLDEN_FRACTION).fract() * TAU;
        Vec3::new(r * angle.cos(), y, r * angle.sin())
    }

    fn rotation_to_down(down: Vec3) -> Mat3 {
        if down.y > 0.0 {
            let half_turn = Mat3::from_diagonal(Vec3::new(1.0, -1.0, -1.0));
            return smallest_rotation_to_down(half_turn * down) * half_turn;
        }
        smallest_rotation_to_down(down)
    }

    /// Returns the smallest rotation turning `down` (with `down.y <= 0`) to −Y.
    fn smallest_rotation_to_down(down: Vec3) -> Mat3 {
        let c = -down.y;
        let v = down.cross(Vec3::NEG_Y);
        let k = Mat3::from_cols(
            Vec3::new(0.0, v.z, -v.y),
            Vec3::new(-v.z, 0.0, v.x),
            Vec3::new(v.y, -v.x, 0.0),
        );
        Mat3::IDENTITY + k + k * k * (1.0 / (1.0 + c))
    }

    #[test]
    fn rotation_turns_down_to_minus_y() {
        for i in 0..DIRECTION_COUNT {
            let d = sphere_direction(i);
            let r = rotation_to_down(d);
            assert!((r * d - Vec3::NEG_Y).length() < 1e-3, "{d}");
        }
    }
}
