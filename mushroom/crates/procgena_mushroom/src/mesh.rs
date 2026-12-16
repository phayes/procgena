//! Triangle meshes of a mushroom at a chosen detail, ready for a renderer or
//! a file exporter.

use std::ops::Range;

/// Which surface of the mushroom a vertex belongs to.
///
/// Renderers use it to draw gill lines only on the underside, and patterns
/// and warts only on the cap. [`id`](Self::id) gives a number to store in a
/// vertex attribute for a shader.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Zone {
    /// The cap's top surface.
    CapTop,
    /// The narrow band at the cap's edge, between top and underside.
    CapRim,
    /// The cap's underside (the gills).
    Underside,
    /// The stem, including its closed bottom.
    Stem,
    /// The annulus.
    Annulus,
}

impl Zone {
    /// Returns a number for this zone that won't change between versions:
    /// 0 for [`CapTop`](Self::CapTop) up to 4 for
    /// [`Annulus`](Self::Annulus), in the order listed.
    pub fn id(self) -> u32 {
        self as u32
    }
}

/// What a group of triangles in a [`MushroomMesh`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PartKind {
    /// The cap, including its rim and underside when those are built.
    Cap,
    /// The stem's surface, including its closed bottom.
    Stem,
    /// The annulus.
    Annulus,
}

impl PartKind {
    /// Every kind, in the order parts appear in a mesh.
    pub const ALL: [PartKind; 3] = [PartKind::Cap, PartKind::Stem, PartKind::Annulus];
}

/// Where one part's triangles are in [`MushroomMesh::surfaces`].
#[derive(Debug, Clone, PartialEq)]
pub struct PartRange {
    /// What the triangles are.
    pub kind: PartKind,
    /// The vertices the part uses.
    pub vertices: Range<u32>,
    /// The part's entries in the index list (three per triangle).
    pub indices: Range<u32>,
    /// True if the part is watertight: closed, with no holes, so it has an
    /// inside and an outside.
    pub closed: bool,
    /// The part's separate closed pieces, such as one per mushroom in a
    /// cluster, as ranges of triangle numbers counted from the part's first
    /// triangle. Empty when the part is open.
    pub shells: Vec<Range<u32>>,
}

/// A triangle mesh as plain lists, in metres, with Y up and the ground at
/// height 0.
///
/// Every list except `indices` has one entry per vertex. Each group of three
/// `indices` is a triangle, listed counter-clockwise when seen from its
/// front.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshBuffers {
    /// Vertex positions.
    pub positions: Vec<[f32; 3]>,
    /// Unit normals: the outward direction of the surface at each vertex,
    /// used for lighting.
    pub normals: Vec<[f32; 3]>,
    /// Texture coordinates. `u` goes once around the mushroom's axis, from 0
    /// to 1. `v` goes from 0 to 1 along each surface: rim to top on the cap,
    /// base to top on the stem.
    pub uvs: Vec<[f32; 2]>,
    /// Direction of increasing `u` at each vertex, used to apply normal
    /// maps. The fourth value is 1 or -1 and says which way `v` runs
    /// relative to it.
    pub tangents: Vec<[f32; 4]>,
    /// Vertex colours as red, green, blue and alpha in linear light (not
    /// sRGB). Alpha is always 1.
    pub colors: Vec<[f32; 4]>,
    /// The surface each vertex belongs to.
    pub zones: Vec<Zone>,
    /// Vertex numbers, three per triangle.
    pub indices: Vec<u32>,
}

impl MeshBuffers {
    /// Returns the number of vertices.
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    /// Returns the number of triangles.
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }
}

/// A mushroom's mesh at one detail.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MushroomMesh {
    /// Every surface.
    pub surfaces: MeshBuffers,
    /// Where each part (cap, stem, annulus) is in
    /// [`surfaces`](Self::surfaces). Parts a detail leaves out are absent.
    pub parts: Vec<PartRange>,
    /// True when [`surfaces`](Self::surfaces) has open surfaces whose inside
    /// can be seen. Draw such meshes two-sided (without hiding back faces),
    /// or they will show holes.
    pub double_sided: bool,
}

impl MushroomMesh {
    /// Returns the number of triangles.
    pub fn triangle_count(&self) -> usize {
        self.surfaces.triangle_count()
    }

    /// Returns where part `kind` is, or `None` if this mesh doesn't have it.
    pub fn part(&self, kind: PartKind) -> Option<&PartRange> {
        self.parts.iter().find(|p| p.kind == kind)
    }
}
