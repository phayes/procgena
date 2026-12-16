//! A second source of candidates for the field renderer. Ecotope already
//! chose positions, species and variants, so only view-dependent work remains.
use std::collections::BTreeMap;
use std::f32::consts::TAU;

use super::{Arc, CHUNK_SIZE, ChunkGpu, Component, Plan, UVec4, Vec2, Vec3, Vec4, chunk_of, turn};

/// A crown relative to the centre of a [`crate::PlantCover`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedCrown {
    /// Position in metres, including ground height.
    pub root: Vec3,
    /// Stem zero's seed, shared with specimen generation.
    pub seed: u32,
    /// Direction in turns from +Z towards +X.
    pub facing: f32,
    /// Fraction of the field plant's height and width, in 0..=1.
    pub scale: f32,
}

/// Supply explicit roots alongside a single-species [`crate::PlantCover`].
/// Replaces procedural placement, tuft pull and ground sampling. The GPU
/// still applies masks, wind, interaction, shading, culling and detail.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct PlacedCrowns(pub Arc<[PlacedCrown]>);

pub(super) fn append(
    plan: &Plan,
    crowns: &PlacedCrowns,
    chunks: &mut Vec<ChunkGpu>,
    words: &mut Vec<u32>,
) {
    let field = &plan.input.placement;
    let origin = Vec2::new(field.corner.x, field.corner.z) + turn(field.axis, field.size * 0.5);
    let scale = field.size / plan.input.field.size;
    let mut by_chunk = BTreeMap::<_, Vec<_>>::new();
    for mut crown in crowns.0.iter().copied() {
        let at = origin + turn(field.axis, Vec2::new(crown.root.x, crown.root.z) * scale);
        crown.root = Vec3::new(at.x, field.corner.y + crown.root.y, at.y);
        crown.facing = (crown.facing - field.axis.to_angle() / TAU).rem_euclid(1.);
        let chunk = chunk_of(at);
        by_chunk.entry((chunk.y, chunk.x)).or_default().push(crown);
    }
    // Row order for highest_ground_at. ids.w is one-based so zero still
    // denotes a blue-noise chunk. The word just before the roots is the count.
    for ((z, x), group) in by_chunk {
        words.push(group.len() as u32);
        let first = words.len() as u32;
        let mut low = f32::INFINITY;
        let mut high = f32::NEG_INFINITY;
        for c in group {
            low = low.min(c.root.y);
            high = high.max(c.root.y);
            words.extend(c.root.to_array().map(f32::to_bits));
            words.extend([c.seed, c.facing.to_bits(), c.scale.to_bits()]);
        }
        chunks.push(ChunkGpu {
            bounds: Vec4::new(x as f32 * CHUNK_SIZE, z as f32 * CHUNK_SIZE, low, high),
            ids: UVec4::new(plan.first as u32, x as u32, z as u32, first),
        });
    }
}

/// One placed copy of a pooled plant specimen. Its two basis vectors
/// include the copy's rotation, size and the placement-level ground slope.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedClump {
    /// Copy origin in layer space.
    pub root: Vec3,
    /// Transformed local X direction, including ground slope.
    pub x_axis: Vec3,
    /// Transformed local Z direction, including ground slope.
    pub z_axis: Vec3,
    /// The pool variant seed.
    pub seed: u32,
    /// Uniform scale for blade lengths.
    pub scale: f32,
}

/// An Ecotope has already placed these copies. The GPU expands each
/// specimen's crowns once, using the same local layout as Studio.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct PlacedClumps {
    /// Placement records for all copies of the layer.
    pub copies: Arc<[PlacedClump]>,
    /// Crowns in each specimen.
    pub crowns: u32,
    /// Specimen radius in metres.
    pub radius: f32,
    /// Amount of grouping into tufts.
    pub tufts: f32,
    /// Local tuft size control.
    pub tuft_size: f32,
}

pub(super) fn append_clumps(
    plan: &Plan,
    clumps: &PlacedClumps,
    chunks: &mut Vec<ChunkGpu>,
    words: &mut Vec<u32>,
) {
    let field = &plan.input.placement;
    let origin = Vec2::new(field.corner.x, field.corner.z) + turn(field.axis, field.size * 0.5);
    let scale = field.size / plan.input.field.size;
    let vector = |v: Vec3| {
        let xz = turn(field.axis, Vec2::new(v.x, v.z) * scale);
        Vec3::new(xz.x, v.y, xz.y)
    };
    let mut by_chunk = BTreeMap::<_, Vec<_>>::new();
    for &copy in clumps.copies.iter() {
        let at = vector(copy.root) + Vec3::new(origin.x, field.corner.y, origin.y);
        let chunk = chunk_of(Vec2::new(at.x, at.z));
        by_chunk
            .entry((chunk.y, chunk.x))
            .or_default()
            .push((copy, at));
    }
    // The high bit distinguishes compact clump records from imported roots.
    // The shader receives twelve words per copy and expands only visible
    // candidates. Grow culling bounds by the largest possible local offset.
    for ((z, x), group) in by_chunk {
        words.push(0x8000_0000 | (group.len() as u32 * clumps.crowns));
        let first = words.len() as u32;
        words.extend(
            [
                clumps.crowns as f32,
                clumps.radius,
                clumps.tufts,
                clumps.tuft_size,
                0.,
            ]
            .map(f32::to_bits),
        );
        let mut low = f32::INFINITY;
        let mut high = f32::NEG_INFINITY;
        let mut margin = 0f32;
        for (c, at) in group {
            let (a, b) = (vector(c.x_axis), vector(c.z_axis));
            let reach = (a.abs() + b.abs()) * (clumps.radius * 1.4);
            low = low.min(at.y - reach.y);
            high = high.max(at.y + reach.y);
            margin = margin.max(reach.x.max(reach.z));
            let yaw = c.z_axis.x.atan2(c.z_axis.z) - field.axis.to_angle();
            words.extend(at.to_array().map(f32::to_bits));
            words.extend([c.seed, (yaw / TAU).to_bits(), c.scale.to_bits()]);
            words.extend(a.to_array().map(f32::to_bits));
            words.extend(b.to_array().map(f32::to_bits));
        }
        words[first as usize + 4] = margin.to_bits();
        chunks.push(ChunkGpu {
            bounds: Vec4::new(x as f32 * CHUNK_SIZE, z as f32 * CHUNK_SIZE, low, high),
            ids: UVec4::new(plan.first as u32, x as u32, z as u32, first),
        });
    }
}
