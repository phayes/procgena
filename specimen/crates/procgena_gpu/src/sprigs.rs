//! A sprig is a small piece of a plant's crown modelled as triangles: a twig with
//! its leaves, a small branch with its needles, or one flower or fruit. Each plant
//! can reuse the same sprig at many positions in its crown.
use crate::{Vertex, flora::ModelKey};
use bytemuck::{Pod, Zeroable};
use wgpu::{Buffer, RenderPass};

/// The position, orientation, size and colour of one sprig on a tree.
///
/// For a point `p` on the sprig, `position + scale * (rotation * p)` gives its
/// position in metres relative to the tree's origin.
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable, Default)]
#[repr(C)]
pub struct Placement {
    pub position: [f32; 3],
    pub scale: f32,
    /// Rotation as a unit quaternion in `[x, y, z, w]` order.
    pub rotation: [f32; 4],
    /// Red, green and blue multipliers for the colours of leaves and needles (material 2).
    /// Flowers and their stalks use only the largest of the three, as a brightness.
    pub tint: [f32; 3],
    /// Brightness multiplier for stems. A value of `1` preserves their colour.
    pub shade: f32,
    /// Add this offset to a leaf's index within the sprig to get its index in the tree.
    pub source: u32,
    /// Index of the joint that moves this sprig. See [`flora_rig`](crate::flora_rig).
    pub joint: u32,
    /// Index of the shoot in the tree. It identifies the sprig's stems.
    pub shoot: u32,
    pub padding: u32,
}

impl Placement {
    /// The multipliers for the colour of `v`, a leaf, needle, flower or fruit of this
    /// sprig (material 2).
    #[must_use]
    pub fn tint_of(&self, v: &Vertex) -> [f32; 3] {
        // Flowers don't turn with the leaves in autumn.
        let class = crate::flora_rig::class_name(crate::flora_rig::binding(v).kind);
        if matches!(class, "Flower" | "Flower stalk") {
            [self.tint.into_iter().fold(0., f32::max); 3]
        } else {
            self.tint
        }
    }
}

/// The sprig meshes for a tree and their positions in its crown.
///
/// Draw these alongside the main mesh to show the complete tree.
pub struct Sprigs {
    /// Triangle vertices in [`Vertex`] format, with equal space reserved for each sprig kind.
    /// Don't write to them: several plants can share this buffer.
    pub vertices: Buffer,
    /// One equal-sized block of [`Placement`] entries per sprig kind. The instance count
    /// in the corresponding draw command tells you how many entries to use.
    pub placements: Buffer,
    /// One indirect draw command per sprig kind. Each starts at instance zero, so bind
    /// only that kind's block of `placements` or call [`draw`](Self::draw).
    pub draws: Buffer,
    /// What `vertices` depends on.
    pub(crate) key: ModelKey,
    /// The draw commands for `vertices` before any sprig is placed.
    pub(crate) unplaced: Buffer,
    /// The tree's branches, as the shaders store them.
    #[cfg(test)]
    pub(crate) branches: Option<Buffer>,
}

impl Sprigs {
    pub(crate) const DRAW_BYTES: u64 = 16;

    /// Number of distinct models that this plant's sprigs, flowers and fruit use.
    #[must_use]
    pub fn kinds(&self) -> u32 {
        (self.draws.size() / Self::DRAW_BYTES) as u32
    }

    /// Draws all the twigs and leaves for one tree.
    ///
    /// Set the pipeline and bind groups first. The pipeline must accept [`Vertex`]
    /// in slot 0 and one [`Placement`] per instance in a separate slot. Pass that
    /// second slot as `slot`. This call replaces both vertex buffer bindings.
    pub fn draw(&self, pass: &mut RenderPass<'_>, slot: u32) {
        let kinds = u64::from(self.kinds());
        let share = self.placements.size() / kinds;
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        for kind in 0..kinds {
            pass.set_vertex_buffer(
                slot,
                self.placements.slice(kind * share..(kind + 1) * share),
            );
            pass.draw_indirect(&self.draws, kind * Self::DRAW_BYTES);
        }
    }
}

// Count each sprig's triangles once for every placement in its draw command.
pub(crate) fn triangles(draws: &[[u32; 4]]) -> u32 {
    draws
        .iter()
        .map(|[n, instances, ..]| n / 3 * instances)
        .sum()
}

/// One kind of sprig, and everywhere it stands on a tree.
///
/// Every tree of the same recipe has the same kinds, whatever its seed.
#[derive(Clone, Debug)]
pub struct PlacedSprig {
    /// Triangles in metres: stems (material 1), and leaves, needles, flowers and fruit
    /// (material 2), in any order. The sprig grows from the origin towards +X, with
    /// +Y up.
    pub vertices: Vec<Vertex>,
    pub placements: Vec<Placement>,
}

// Separate the contents of the three buffers of `Sprigs` by kind.
pub(crate) fn split(
    vertices: &[Vertex],
    placements: &[Placement],
    draws: &[[u32; 4]],
) -> Vec<PlacedSprig> {
    let share = placements.len() / draws.len();
    let kinds = placements.chunks_exact(share).zip(draws);
    kinds
        .map(|(places, &[count, instances, first, _])| PlacedSprig {
            vertices: vertices[first as usize..][..count as usize].to_vec(),
            placements: places[..instances as usize].to_vec(),
        })
        .collect()
}

// Add a copy of each sprig to `out` for every placement, in tree coordinates.
pub(crate) fn flatten(sprigs: &[PlacedSprig], out: &mut Vec<Vertex>) {
    let count = |sprig: &PlacedSprig| sprig.vertices.len() * sprig.placements.len();
    out.reserve(sprigs.iter().map(count).sum());
    for sprig in sprigs {
        for place in &sprig.placements {
            out.extend(sprig.vertices.iter().map(|v| placed(v, place)));
        }
    }
}

fn placed(v: &Vertex, place: &Placement) -> Vertex {
    let turn = glam::Quat::from_array(place.rotation);
    let position =
        glam::Vec3::from(place.position) + place.scale * (turn * glam::Vec3::from(v.position));
    // Leaves are numbered through the tree. A twig takes the number of its shoot.
    let (tint, source) = if v.material == 2 {
        (place.tint_of(v), place.source + v.instance)
    } else {
        ([place.shade; 3], place.shoot)
    };
    Vertex {
        position: position.to_array(),
        normal: (turn * glam::Vec3::from(v.normal)).to_array(),
        colour: std::array::from_fn(|i| v.colour[i] * tint[i]),
        instance: source,
        // Store the joint index in the low 16 bits, as read by `flora_rig::binding`.
        padding: [source, (v.padding[1] & 0xffff_0000) | place.joint],
        ..*v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placed_sprigs_are_turned_scaled_and_tinted() {
        // Use one triangle per sprig kind. Skip the first kind and draw the second twice.
        let corner = |material, x| Vertex {
            position: [x, 0., 0.],
            normal: [1., 0., 0.],
            colour: [0.5; 3],
            material,
            instance: 3,
            padding: [3, 7 << 24 | 255 << 16],
            ..Default::default()
        };
        let vertices = [
            corner(2, 9.),
            corner(2, 9.),
            corner(2, 9.),
            corner(2, 1.),
            corner(2, 2.),
            corner(1, 3.),
        ];
        let place = |y| Placement {
            position: [0., y, 0.],
            scale: 2.,
            // Rotating 90 degrees around Y maps the positive X axis to negative Z.
            rotation: glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2).to_array(),
            tint: [1., 2., 4.],
            shade: 0.5,
            source: 40,
            joint: 11,
            shoot: 21,
            padding: 0,
        };
        let unused = Placement::default();
        let placements = [unused, unused, place(5.), place(6.)];
        let draws = [[3, 0, 0, 0], [3, 2, 3, 0]];

        let mut out = vec![];
        flatten(&split(&vertices, &placements, &draws), &mut out);
        assert_eq!(triangles(&draws), 2);
        assert_eq!(out.len(), 6);
        let near = |a: [f32; 3], b: [f32; 3]| {
            assert!(
                glam::Vec3::from(a).abs_diff_eq(b.into(), 1e-5),
                "{a:?} {b:?}"
            );
        };
        near(out[0].position, [0., 5., -2.]);
        near(out[4].position, [0., 6., -4.]);
        near(out[0].normal, [0., 0., -1.]);
        near(out[0].colour, [0.5, 1., 2.]);
        near(out[2].colour, [0.25; 3]);
        // A flower takes the brightness of the leaves, but not their hue.
        let flower = Vertex {
            padding: [3, 9 << 24],
            ..vertices[0]
        };
        near(placed(&flower, &place(0.)).colour, [2.; 3]);
        assert_eq!(out[0].instance, 43);
        let binding = crate::flora_rig::binding(&out[0]);
        assert_eq!((binding.kind, binding.source, binding.joint), (7, 43, 11));
        assert_eq!(crate::flora_rig::binding(&out[2]).source, 21);
    }
}
