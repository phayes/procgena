//! The structure of one cluster: its stalks and the place, size and
//! direction of each item, in the cluster's own frame.

use crate::FruitOptions;
use glam::{Quat, Vec3};

/// The stalks and items of one cluster, in the cluster's own frame.
///
/// The cluster attaches to its host at the origin and faces local +Y. For
/// [`crate::Facing::Hang`] and [`crate::Facing::Up`] its host's surface lies toward local
/// −Z, so stalks start out along +Z; for [`crate::Facing::Outward`] they start
/// out along +Y. Lengths are in metres.
///
/// Both lists are flat and stable: index `k` of [`stalks`](Self::stalks)
/// is part `stalk k`, and index `k` of [`items`](Self::items) is part
/// `item k`, at every level of detail.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FruitSkeleton {
    /// Supporting stalks and main stems. Each appears after any stalk it
    /// grows from.
    pub stalks: Vec<ClusterStalk>,
    /// The individual fruit or flowers.
    pub items: Vec<ClusterItem>,
}

/// A supporting stalk or main stem, described by points from its base to its tip.
#[derive(Debug, Clone, PartialEq)]
pub struct ClusterStalk {
    /// Points along the stalk in the cluster frame, from base to tip. A
    /// built stalk has at least two points.
    pub points: Vec<Vec3>,
    /// Thickness of the stalk, as a radius in metres.
    pub radius: f32,
    /// Distance from the cluster origin to this stalk's base, following the
    /// supporting stalks rather than measuring in a straight line.
    pub base_distance: f32,
    /// The supporting stalk's index in [`FruitSkeleton::stalks`], which
    /// comes earlier in that list. `None` when this stalk starts at the
    /// cluster origin.
    pub parent: Option<usize>,
}

/// Position, size, direction and individual differences of one fruit or flower.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClusterItem {
    /// Attachment point of the item, in the cluster frame.
    pub origin: Vec3,
    /// Rotation from item coordinates to the cluster frame. Local +Y points
    /// away from the attachment into the item.
    pub orientation: Quat,
    /// Size in metres after random variation and cluster taper, before
    /// maturity changes it.
    pub size: f32,
    /// Index of the supporting stalk in [`FruitSkeleton::stalks`]. `None`
    /// when the item attaches directly at the cluster origin.
    pub stalk: Option<usize>,
    /// Distance from the cluster origin to the item, measured along its
    /// supporting stalks.
    pub distance: f32,
    /// How this item differs from the cluster's settings.
    pub variation: ItemVariation,
}

/// How one item differs from its cluster's settings, drawn from
/// [`Variation`](crate::Variation).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemVariation {
    /// Added to the cluster's maturity, then clamped to 0–1.
    pub maturity: f32,
    /// Turn of the item's colours around the colour wheel, in fractions of
    /// a whole turn.
    pub hue: f32,
    /// Multiplies the fruit's blush strength.
    pub blush: f32,
    /// Lopsidedness from −1 to 1 for each of three shape traits, already
    /// scaled by [`Variation::shape_jitter`](crate::Variation::shape_jitter).
    pub shape: [f32; 3],
    /// Turn of the fruit's stem bend around the stem, in radians.
    pub stem_turn: f32,
}

impl ItemVariation {
    /// No difference from the cluster's settings.
    pub const NONE: Self = Self {
        maturity: 0.0,
        hue: 0.0,
        blush: 1.0,
        shape: [0.0; 3],
        stem_turn: 0.0,
    };
}

impl FruitSkeleton {
    /// Grows the cluster that `options` describe from `seed`. The same
    /// options and seed always grow the same cluster.
    ///
    /// Pass validated options.
    ///
    /// # Panics
    /// Panics if the compute device cannot generate the cluster.
    pub fn generate(options: &FruitOptions, seed: u32) -> Self {
        let compute = crate::gpu::Compute::headless().expect("native cluster compute adapter");
        crate::gpu::skeleton(&compute, options, seed).expect("native cluster generation")
    }

    /// The distance from the cluster origin to the farthest point of its
    /// stalks and items, each item counted as a ball of its size, in metres.
    pub fn radius(&self) -> f32 {
        let stalks = self
            .stalks
            .iter()
            .flat_map(|stalk| &stalk.points)
            .map(|point| point.length());
        let items = self
            .items
            .iter()
            .map(|item| item.origin.length() + item.size);
        stalks.chain(items).fold(0.0, f32::max)
    }

    /// The distance from the cluster origin to the farthest stalk tip or
    /// item, measured along the stalks. Zero for a cluster with no length.
    pub fn reach(&self) -> f32 {
        let stalk_reach = self
            .stalks
            .iter()
            .map(|s| s.base_distance + polyline_length(&s.points));
        let item_reach = self.items.iter().map(|i| i.distance);
        stalk_reach.chain(item_reach).fold(0.0, f32::max)
    }
}

/// Adds the distances between successive points. Zero for fewer than two points.
pub(crate) fn polyline_length(points: &[Vec3]) -> f32 {
    points.windows(2).map(|w| w[0].distance(w[1])).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Returns a unit direction tilted `angle` radians from `axis`. `azimuth`
    /// chooses the direction of tilt in the plane of `u` and `v`; these and
    /// `axis` must be mutually perpendicular unit vectors.
    fn tilted(axis: Vec3, u: Vec3, v: Vec3, angle: f32, azimuth: f32) -> Vec3 {
        let side = u * azimuth.cos() + v * azimuth.sin();
        axis * angle.cos() + side * angle.sin()
    }

    /// Rotates unit vector `from` toward unit vector `to`: `t = 0` keeps
    /// `from`, and `t = 1` reaches `to`.
    fn turn_toward(from: Vec3, to: Vec3, t: f32) -> Vec3 {
        Quat::IDENTITY.slerp(Quat::from_rotation_arc(from, to), t) * from
    }

    /// A stalk path made of equal-length straight sections, each with a unit direction.
    struct Path {
        points: Vec<Vec3>,
        headings: Vec<Vec3>,
        length: f32,
    }

    impl Path {
        /// Approximates a curved stalk with `segments` straight sections
        /// totalling `length`, beginning at `start`. Unit directions `from` and
        /// `to` are the first and target headings, and `down` the unit
        /// direction droop bends toward. `turn` is the fraction of the path
        /// over which the heading reaches the target; `droop` turns that target
        /// toward `down` progressively. Headings are taken at section midpoints.
        #[allow(clippy::too_many_arguments)]
        fn curve(
            start: Vec3,
            from: Vec3,
            to: Vec3,
            down: Vec3,
            turn: f32,
            droop: f32,
            length: f32,
            segments: usize,
        ) -> Self {
            let step = length / segments as f32;
            let mut points = Vec::with_capacity(segments + 1);
            let mut headings = Vec::with_capacity(segments);
            let mut point = start;
            points.push(point);
            for k in 0..segments {
                // Use the wanted direction at the midpoint as this section's heading.
                let f = (k as f32 + 0.5) / segments as f32;
                let target = turn_toward(to, down, droop * f);
                let heading = turn_toward(from, target, (f / turn).min(1.0));
                point += heading * step;
                points.push(point);
                headings.push(heading);
            }
            Self {
                points,
                headings,
                length,
            }
        }

        /// The point at the tip of the path.
        fn end(&self) -> Vec3 {
            *self.points.last().expect("a path has at least one point")
        }

        /// A position and unit heading along the path. `f = 0` is the base and
        /// `f = 1` the tip; values outside that range are clamped.
        fn at(&self, f: f32) -> (Vec3, Vec3) {
            let segments = self.headings.len();
            let scaled = f.clamp(0.0, 1.0) * segments as f32;
            let i = (scaled.floor() as usize).min(segments - 1);
            let point = self.points[i].lerp(self.points[i + 1], scaled - i as f32);
            (point, self.headings[i])
        }
    }

    #[test]
    fn path_turns_from_start_heading_to_end_heading() {
        let path = Path::curve(
            Vec3::ZERO,
            Vec3::X,
            Vec3::NEG_Y,
            Vec3::NEG_Y,
            1.0,
            0.0,
            4.0,
            8,
        );
        assert_eq!(path.points.len(), 9);
        assert!(path.headings[0].dot(Vec3::X) > 0.9);
        assert!(path.headings[7].dot(Vec3::NEG_Y) > 0.9);

        // The straight sections together must have the requested path length.
        let measured: f32 = path.points.windows(2).map(|w| w[0].distance(w[1])).sum();
        assert!((measured - 4.0).abs() < 1e-4, "{measured}");
    }

    #[test]
    fn droop_bends_the_end_toward_down() {
        let curve =
            |down, droop| Path::curve(Vec3::ZERO, Vec3::X, Vec3::X, down, 1.0, droop, 1.0, 4);
        assert!(curve(Vec3::NEG_Y, 0.0).end().y.abs() < 1e-6);
        assert!(curve(Vec3::NEG_Y, 1.0).end().y < -0.2);
        assert!(curve(Vec3::Z, 1.0).end().z > 0.2);
    }

    #[test]
    fn path_at_interpolates_points() {
        let path = Path::curve(Vec3::ZERO, Vec3::Y, Vec3::Y, Vec3::NEG_Y, 1.0, 0.0, 2.0, 4);
        let (point, heading) = path.at(0.5);
        assert!(point.abs_diff_eq(Vec3::new(0.0, 1.0, 0.0), 1e-6));
        assert!(heading.abs_diff_eq(Vec3::Y, 1e-6));
        assert!(path.at(1.0).0.abs_diff_eq(path.end(), 1e-6));
    }

    #[test]
    fn tilted_keeps_unit_length_and_angle() {
        let (u, v) = Vec3::Y.any_orthonormal_pair();
        let d = tilted(Vec3::Y, u, v, 0.5, 1.3);
        assert!((d.length() - 1.0).abs() < 1e-6);
        assert!((d.dot(Vec3::Y) - 0.5_f32.cos()).abs() < 1e-6);
    }
}
