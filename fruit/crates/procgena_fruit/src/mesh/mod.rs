//! Coloured triangle meshes of one cluster: its items and their stalks.

use procgena_core::chain::LowerDetail;
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod oracle;

/// Vertex data and triangle indices of one cluster's mesh, in the cluster
/// frame (see [`crate::FruitSkeleton`]).
///
/// Every vertex list is in position order. Triangles are counter-clockwise
/// seen from their front; draw both sides, since stalk strips, flat items
/// and petals are single surfaces.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FruitMesh {
    /// Vertex positions in metres.
    pub positions: Vec<[f32; 3]>,
    /// Unit lighting directions.
    pub normals: Vec<[f32; 3]>,
    /// Texture coordinates `(u, v)` in 0–1. Clusters use no textures; these
    /// only say where on each surface a vertex lies.
    pub uvs: Vec<[f32; 2]>,
    /// Surface colours as linear `[red, green, blue, alpha]`, ready for
    /// lighting. Multiply them by the material's base colour.
    pub colors: Vec<[f32; 4]>,
    /// How strongly wind moves each vertex on top of its host's sway, from
    /// 0 at the cluster's attachment to 1 at its farthest stalk tip or item.
    pub flutter: Vec<f32>,
    /// Groups of three indices into the vertex lists, one group per triangle.
    pub indices: Vec<u32>,
}

impl FruitMesh {
    /// The number of vertices.
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    /// The number of triangles.
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }
}

/// How much geometry a cluster mesh uses.
///
/// A recipe's [`crate::FruitOptions::game_level`] is one of these: the cluster's
/// real geometry. The coarser mesh drawn when the cluster is small on
/// screen is derived from it ([`LowerDetail::lower`]). The default is
/// [`SIMPLE`](Self::SIMPLE); [`FULL`](Self::FULL) is the most detailed.
///
/// When deserialized, omitted fields use their defaults.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClusterDetail {
    /// Amount of shape detail for items and their stalks.
    pub item_detail: ItemDetail,
    /// Keep every Nth item, starting with the first. At least 1. Stalks
    /// that hold no kept item are left out. Flat items ignore this and keep
    /// every item.
    pub item_stride: u32,
    /// Multiplies the size of each kept item, to fill the gaps left by the
    /// others. Stalks keep their size.
    pub item_scale: f32,
    /// Whether to draw the stalks that hold the items.
    pub stalks: bool,
    /// Draw fruit and flowers flat when [`crate::FruitOptions::size`] is below this
    /// many metres: each fruit becomes a rough disc and each flower a single
    /// triangle, facing away from the host. Catkins are not affected. 0
    /// turns this off.
    pub flat_item_size: f32,
}

impl ClusterDetail {
    /// Full detail: every item and stalk, at full shape detail.
    pub const FULL: Self = Self {
        item_detail: ItemDetail::Full,
        item_stride: 1,
        item_scale: 1.0,
        stalks: true,
        flat_item_size: 0.0,
    };

    /// Every item and stalk, at [`ItemDetail::Simple`]: fewer sides, and no
    /// calyx. The default game level.
    pub const SIMPLE: Self = Self {
        item_detail: ItemDetail::Simple,
        ..Self::FULL
    };
}

impl Default for ClusterDetail {
    /// [`ClusterDetail::SIMPLE`], the default game level of every cluster.
    fn default() -> Self {
        Self::SIMPLE
    }
}

impl LowerDetail for ClusterDetail {
    /// One [`ItemDetail`] step coarser (no coarser than
    /// [`Minimal`](ItemDetail::Minimal)), every second kept item drawn 1.25
    /// times as large, with the same stalks and flat items.
    fn lower(&self) -> Self {
        let item_detail = match self.item_detail {
            ItemDetail::Full => ItemDetail::Simple,
            ItemDetail::Simple | ItemDetail::Minimal => ItemDetail::Minimal,
        };
        Self {
            item_detail,
            item_stride: self.item_stride.max(1) * 2,
            item_scale: self.item_scale * 1.25,
            ..*self
        }
    }
}

/// How much geometry each fruit, flower and stalk uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemDetail {
    /// The full fruit and flower shape settings.
    #[default]
    Full,
    /// Fewer sides for fruit and stalks, and no calyx (the small flower
    /// remains on a fruit). Flowers have one petal layer with at most two
    /// divisions per petal.
    Simple,
    /// Coarse fruit bodies without stems or calyxes, a star-shaped surface
    /// for each non-catkin flower, and flat strips for stalks.
    Minimal,
}
