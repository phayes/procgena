//! Strip resolution and branch selection shared by the field renderer and specimen meshes.

/// Main-stem rows at near and mid detail. Far detail is six triangles. The
/// WESL twin is `plant::plant_rows`.
pub const PLANT_ROWS: [u32; 2] = [8, 4];

/// First-level branch rows at near and mid detail. Entry `[0]` is for terminal
/// leaves; `[1]` is for twigs carrying another level. The WESL twin is
/// `plant::child_rows`.
pub const CHILD_ROWS: [[u32; 2]; 2] = [[4, 1], [2, 1]];

/// Leaf rows on twigs at near and mid detail. The WESL twin is
/// `plant::grandchild_rows`.
pub const GRANDCHILD_ROWS: [u32; 2] = [3, 1];

/// Rendered children per parent, rounding opposite arrangements up to complete pairs.
/// The shader reads this result from the field table rather than recalculating it.
#[must_use]
pub fn drawn_children(count: u32, opposite: bool) -> u32 {
    if opposite {
        count.next_multiple_of(2)
    } else {
        count
    }
}

/// Maximum branches retained on each parent at mid detail.
///
/// Applies at both branch levels. The WESL twin is `plant::MID_MAX_CHILDREN`.
pub const MID_MAX_CHILDREN: u32 = 8;

/// Number of branches retained on each parent at mid detail.
///
/// Keeps roughly half, up to [`MID_MAX_CHILDREN`]. Even counts remain even
/// so paired branches can stay together. The WESL twin is `plant::mid_children`.
#[must_use]
pub fn mid_children(children: u32) -> u32 {
    let half = 2 * (children / 4) + (children % 4).min(2);
    half.min(MID_MAX_CHILDREN)
}

/// Selects an original branch for position `k` in the reduced mid-detail set.
///
/// Selections are spread along the parent, keeping opposite branches paired.
/// Used to check the shader's selection. The WESL twin is `plant::mid_child`.
#[must_use]
pub fn mid_child(k: u32, children: u32, opposite: bool) -> u32 {
    let kept = mid_children(children);
    if opposite {
        let (points, kept_points) = ((children / 2).max(1), (kept / 2).max(1));
        2 * ((2 * (k / 2) + 1) * points / (2 * kept_points)) + k % 2
    } else {
        (2 * k + 1) * children / (2 * kept)
    }
}
