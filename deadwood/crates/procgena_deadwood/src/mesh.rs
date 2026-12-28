//! Triangle meshes of a piece at a chosen detail, ready for a renderer or a
//! file exporter.
//!
//! Every round stem is one closed, outward-facing shell: its bark wall, its
//! two ends and, for a hollow log, the inside of the hollow. Thin twigs can
//! instead become flat strips that a renderer turns toward the camera.

use std::f32::consts::TAU;
use std::ops::Range;

use glam::Vec3;

use crate::detail::DeadwoodDetail;
use crate::limb::{Limb, SizeClass};

/// Shortest edge around a stem, in metres; thin stems get fewer sides.
const MIN_EDGE: f32 = 0.002;

/// Which surface of a stem a vertex lies on. It is stored as a number in
/// the first value of [`MeshBuffers::wood`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Zone {
    /// The outside of a stem: bark, or bare wood where bark has peeled off.
    /// A natural, bark-covered tip ([`crate::EndKind::Taper`]) also counts
    /// as side.
    Side = 0,
    /// A broken or axe-cut end, showing growth rings, with a rim of bark.
    End = 1,
    /// The inside of a hollow.
    Hollow = 2,
    /// A flat saw or chainsaw cut, showing clean growth rings, with a rim
    /// of bark. An end-grain photo fits here.
    Cut = 3,
}

/// Vertex and triangle data for one mesh.
///
/// Every vertex list has one entry per vertex. Triangles list three vertex
/// numbers each, counter-clockwise when seen from the side the normal
/// points to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshBuffers {
    /// Positions in metres.
    pub positions: Vec<[f32; 3]>,
    /// Unit surface directions, for lighting.
    pub normals: Vec<[f32; 3]>,
    /// Texture coordinates. On a stem's side, `u` runs from 0 to 1 once
    /// around it and `v` runs along it, one unit per circumference at the
    /// stem's base, so a square bark texture keeps its shape. On ends, the
    /// coordinates lie flat across the end, with 0.5 at the middle and 0
    /// and 1 at the stem's smooth outline (before bumps and bark plates),
    /// so a square photo of a tree end fits the end.
    pub uvs: Vec<[f32; 2]>,
    /// Tangents for normal maps, which add fine surface relief in the
    /// renderer. The first three values are the direction in which `u`
    /// increases. The fourth is +1 or −1: the sign to apply to
    /// `normal × tangent` to get the direction in which `v` increases.
    pub tangents: Vec<[f32; 4]>,
    /// Linear RGBA vertex colours, to multiply with any texture.
    pub colors: Vec<[f32; 4]>,
    /// Extra values a wood material can use, per vertex:
    ///
    /// 0. the [`Zone`] as a number;
    /// 1. distance from the stem's centre line in metres, for drawing growth
    ///    rings on ends;
    /// 2. how much bark covers the vertex, from 0 (bare wood) to 1 (bark);
    /// 3. how rotten the wood looks, from 0 to 1.
    pub wood: Vec<[f32; 4]>,
    /// Three vertex numbers per triangle.
    pub indices: Vec<u32>,
}

impl MeshBuffers {
    /// Number of vertices.
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    /// Number of triangles.
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }
}

/// Where one part of a piece lies in [`DeadwoodMesh::surfaces`].
///
/// A part holds all the round stems of one [`SizeClass`], so a renderer can
/// draw or tag trunks, limbs and branches separately.
#[derive(Debug, Clone, PartialEq)]
pub struct PartRange {
    /// Which size of stems the part holds.
    pub size: SizeClass,
    /// The part's vertices, as positions in the vertex lists.
    pub vertices: Range<u32>,
    /// The part's entries in [`MeshBuffers::indices`]. These count single
    /// vertex numbers, three per triangle, and refer to vertices in the
    /// whole mesh, not from the start of the part.
    pub indices: Range<u32>,
    /// One closed shell per stem, as ranges of triangle numbers counted from
    /// the part's first triangle.
    pub shells: Vec<Range<u32>>,
    /// Whether any of the part still has bark on it.
    pub bark: bool,
}

/// What a renderer needs to keep one vertex of a flat strip turned toward
/// the camera, rotating it around a fixed axis. Shapes that turn to face
/// the camera like this are often called billboards.
///
/// Each frame, place the vertex at `pivot + right * offset[0] + axis *
/// offset[1]`, where `right` is `axis` crossed with the direction from the
/// pivot to the viewer (the viewer's right), normalised. The strip then
/// shows its front face to the viewer. The normals stored in
/// [`Ribbons::strip`] are for its resting position, so turn them with the
/// strip, or point them at the viewer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BillboardVertex {
    /// Point on the stem's centre line that the vertex turns around, in
    /// metres.
    pub pivot: [f32; 3],
    /// Unit axis to turn around: the stem's direction at the pivot.
    pub axis: [f32; 3],
    /// Distance from the pivot to the right and along the axis, in metres.
    pub offset: [f32; 2],
}

/// Thin twigs and branches drawn as flat strips instead of round tubes.
///
/// A strip has far fewer triangles than a tube, and from a distance looks
/// much the same if it keeps facing the camera. There are two ways to draw
/// them:
///
/// - Turn them toward the camera: draw [`strip`](Self::strip) and move its
///   vertices each frame using [`billboards`](Self::billboards).
/// - If your renderer can't turn them, draw [`strip`](Self::strip) and
///   [`cull`](Self::cull) as they are. They form two strips crossing at
///   right angles, which are visible from every side but look flatter.
///
/// Either way, turn off back-face culling so both sides of the strips are
/// drawn.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ribbons {
    /// The strips, in a fixed resting position.
    pub strip: MeshBuffers,
    /// Turning data, one entry per vertex of [`strip`](Self::strip).
    pub billboards: Vec<BillboardVertex>,
    /// A second set of fixed strips, at right angles to
    /// [`strip`](Self::strip) and with the same triangle layout. Draw it
    /// only if your renderer can't turn the strips.
    pub cull: MeshBuffers,
}

/// A piece's mesh at one level of detail.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeadwoodMesh {
    /// Every round stem, as closed shells.
    pub surfaces: MeshBuffers,
    /// Where each size class of stems is in [`surfaces`](Self::surfaces),
    /// in the order trunk, limb, branch. A size class with no round stems
    /// at this detail is left out.
    pub parts: Vec<PartRange>,
    /// Stems drawn as flat strips; `None` when there are none.
    pub ribbons: Option<Ribbons>,
    /// Leaf cards or modelled shoots ([`crate::LeafOptions`]); `None` when
    /// there are none at this detail. Each card is a square showing the leaf
    /// texture, with `v` running from 0 at the base, where it grows from the
    /// wood, to 1 at its tip. Each leaf and twig of a shoot shows a small
    /// part of the same texture. Draw them two-sided with alpha testing, using
    /// [`crate::LeafMap::Color`]'s alpha to cut out the leaves. The vertex
    /// colour is [`crate::LeafOptions::tint`], and the wood values are
    /// unused (zero).
    pub leaves: Option<MeshBuffers>,
}

impl DeadwoodMesh {
    /// Number of triangles, counting leaf cards and both [`Ribbons::strip`]
    /// and [`Ribbons::cull`]. A renderer that turns the strips draws only one of
    /// these, so it draws fewer triangles than this.
    pub fn triangle_count(&self) -> usize {
        self.surfaces.triangle_count()
            + self
                .ribbons
                .as_ref()
                .map_or(0, |r| r.strip.triangle_count() + r.cull.triangle_count())
            + self.leaves.as_ref().map_or(0, MeshBuffers::triangle_count)
    }

    /// A sphere around everything the mesh draws, as a centre and a radius
    /// in metres: the sphere through the corners of the smallest box around
    /// the round stems, the leaf cards, and every position a strip can turn
    /// to. A mesh with nothing in it gives a point at the origin.
    ///
    /// Its diameter is the piece's size on screen for choosing what to
    /// draw, and an impostor of the piece covers it.
    pub fn bounding_sphere(&self) -> ([f32; 3], f32) {
        let mut min = Vec3::INFINITY;
        let mut max = Vec3::NEG_INFINITY;
        let mut add = |lo: Vec3, hi: Vec3| {
            min = min.min(lo);
            max = max.max(hi);
        };
        let buffers = std::iter::once(&self.surfaces).chain(self.leaves.as_ref());
        for p in buffers.flat_map(|b| &b.positions) {
            add(Vec3::from(*p), Vec3::from(*p));
        }
        for b in self.ribbons.iter().flat_map(|r| &r.billboards) {
            let pivot = Vec3::from(b.pivot);
            let reach = b.offset[0].hypot(b.offset[1]);
            add(pivot - reach, pivot + reach);
        }
        if min.x > max.x {
            return ([0.0; 3], 0.0);
        }
        let centre = (min + max) * 0.5;
        (centre.into(), (max - centre).length())
    }
}

/// Returns how many sides, wall rings and end rings `limb` gets at
/// `detail`.
pub(crate) fn resolution(
    limb: &Limb,
    detail: &DeadwoodDetail,
    main_radius: f32,
) -> (u32, u32, u32) {
    // Fewer sides on thinner stems, and none narrower than about 2 mm.
    let ratio = (limb.base_radius() / main_radius).min(1.0);
    let by_size = (TAU * limb.base_radius() / MIN_EDGE).ceil() as u32;
    let sides = ((detail.sides as f32 * ratio.powf(0.6)).round() as u32)
        .min(by_size.max(6))
        .max(3);
    // Space rings by the stem's diameter, but give one stem no more rings
    // than 16 diameters' worth, so long, thin sticks don't get hundreds.
    let spacing = (2.0 * limb.base_radius()).max(0.4 * main_radius) / detail.segments_per_diameter;
    let most = (16.0 * detail.segments_per_diameter).ceil() as u32;
    let rings = ((limb.length() / spacing).ceil() as u32).clamp(1, most.max(1));
    let caps = ((detail.cap_rings as f32 * ratio.sqrt()).round() as u32).max(1);
    (sides, rings, caps)
}
