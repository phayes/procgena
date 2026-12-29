//! A vine as a tagged specimen on the CPU.

use crate::Vertex;
use procgena_specimen::{Level, Part, SurfaceMesh, tags};

/// The numbers that a vine's vertices give its parts, with the tag of each.
const PARTS: [(u32, procgena_specimen::Tag); 3] =
    [(1, tags::STEM), (2, tags::LEAF), (3, tags::FLOWER)];

/// One level of a vine made of `vertices`, three for each triangle, with a part for its stems,
/// one for its leaves and one for its flowers. A part without triangles is left out.
pub(super) fn level(vertices: &[Vertex]) -> Level {
    let part = |(number, tag)| {
        // A triangle's corners all belong to the same part.
        let corners = vertices.iter().filter(|v| v.part == number);
        let mut mesh = SurfaceMesh::default();
        for (i, corner) in corners.enumerate() {
            mesh.positions.push(corner.position);
            mesh.normals.push(corner.normal);
            mesh.indices.push(i as u32);
        }
        (!mesh.indices.is_empty()).then(|| Part::new([tag], mesh))
    };
    Level {
        parts: PARTS.into_iter().filter_map(part).collect(),
    }
}
