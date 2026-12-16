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
