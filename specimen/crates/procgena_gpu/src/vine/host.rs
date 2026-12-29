//! The object that a vine grows on.

use glam::Vec3;
use procgena_specimen::{Specimen as Tagged, TagFilter};

/// The surface that a vine grows on: triangles in metres, in the coordinates
/// that the vine is built in.
#[derive(Clone, Debug)]
pub struct VineHost {
    pub(super) positions: Vec<[f32; 3]>,
    pub(super) triangles: Vec<[u32; 3]>,
    pub(super) low: Vec3,
    pub(super) high: Vec3,
}

impl VineHost {
    /// A host made of the triangles of any mesh: `indices` holds three points
    /// of `positions` for each. Triangles without an area are left out. The
    /// mesh may be open, and its triangles may face either way.
    ///
    /// # Errors
    ///
    /// Fails when `indices` names a missing point, when a triangle has a
    /// point that isn't finite, and when no triangle has an area.
    pub fn new(positions: &[[f32; 3]], indices: &[u32]) -> Result<Self, String> {
        Self::joined([(positions, indices)])
    }

    /// A host made of the parts of `specimen` that `filter` picks, such as
    /// the bark of a tree, at its full detail.
    ///
    /// # Errors
    ///
    /// Fails when `filter` picks nothing with an area, and as for
    /// [`new`](Self::new).
    pub fn of(specimen: &Tagged, filter: &TagFilter) -> Result<Self, String> {
        let parts = specimen.parts(0, filter);
        Self::joined(parts.map(|part| (&part.mesh.positions[..], &part.mesh.indices[..])))
    }

    fn joined<'a>(
        meshes: impl IntoIterator<Item = (&'a [[f32; 3]], &'a [u32])>,
    ) -> Result<Self, String> {
        let mut host = Self {
            positions: vec![],
            triangles: vec![],
            low: Vec3::INFINITY,
            high: Vec3::NEG_INFINITY,
        };
        for (positions, indices) in meshes {
            let first = host.positions.len() as u32;
            for &triangle in indices.as_chunks::<3>().0 {
                let mut corners = [Vec3::ZERO; 3];
                for (corner, i) in corners.iter_mut().zip(triangle) {
                    let p = positions
                        .get(i as usize)
                        .ok_or("The host has a corner without a point")?;
                    *corner = Vec3::from(*p);
                }

                // Thin triangles have no direction to grow on.
                let [a, b, c] = corners;
                let area = (b - a).cross(c - a).length_squared();
                if !area.is_finite() {
                    return Err("The host has a point that is not finite".into());
                }
                if area < 1e-18 {
                    continue;
                }
                host.triangles.push(triangle.map(|i| first + i));
                for p in corners {
                    host.low = host.low.min(p);
                    host.high = host.high.max(p);
                }
            }
            host.positions.extend_from_slice(positions);
        }
        if host.triangles.is_empty() {
            return Err("There is no surface for the vine to grow on".into());
        }
        Ok(host)
    }
}
