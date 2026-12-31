//! Ground to collide with, kept around whatever needs it rather than
//! around the camera.

use std::collections::BTreeSet;

use bevy::prelude::*;
use glam::DVec2;
use procgena_terrain::ChunkKey;
use procgena_terrain::tin::ResidentTins;
use procgena_terrain_gpu::ResidentChunks;

use crate::levels::chunks_near;

/// Keeps ground to collide with around an entity, wherever the cameras are.
///
/// Put it on anything that must meet the ground: a player, a creature far
/// from every camera, a rolling stone. Each
/// [`TerrainStream`](crate::TerrainStream) then builds the finest chunks
/// (level 0) within `radius` of the entity and holds them in its
/// [`CollisionGround`]. Graphics quality doesn't change them.
///
/// Building takes a while. Until a chunk is there, queries report it as
/// not loaded. Hold a new entity still until its ground has come, and make
/// `radius` wide enough for how fast it moves. The chunks nearest to an
/// anchor come first, and they take turns with the chunks needed for
/// drawing, so a wide radius slows the drawn ground down as well.
///
/// When a stream's ground is replaced, the old ground stays until the new
/// is built. Where the ground is drawn too, what is drawn and what is
/// collided with change in the same frame, so a wide radius there makes the
/// new ground appear later. If a camera reaches an anchor whose old ground
/// is still waiting, there can be holes in the ground drawn there and well
/// around it, until the new is built. The wider the radius, the longer that
/// takes.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(Transform)]
pub struct CollisionAnchor {
    /// How far around the entity ground is kept, in metres, measured across
    /// the ground. At 0 or less, that is only the chunk under the entity.
    /// Anything above [`MAX_RADIUS`](Self::MAX_RADIUS) counts as that, with
    /// a warning the first time. An anchor whose radius or position isn't
    /// finite is ignored.
    pub radius: f32,
}

impl CollisionAnchor {
    /// The widest [`radius`](Self::radius), in metres. One anchor then
    /// keeps about 870 chunks, which take about 200 MB of GPU memory, and
    /// twice that once points are looked up in all of them. While it moves,
    /// it can keep about 1,000.
    pub const MAX_RADIUS: f32 = 1024.0;
}

/// The ground a [`TerrainStream`](crate::TerrainStream) holds for
/// collision, on the stream's entity: the finest chunks (level 0) near each
/// [`CollisionAnchor`], drawn or not.
///
/// - [`cast_ray`](ResidentTins::cast_ray) finds what a ray meets.
/// - [`sample`](procgena_terrain::tin::GroundSurface::sample) gives the
///   height and slope under a point.
/// - [`triangles_within`](ResidentTins::triangles_within) gives the
///   triangles near a shape of your own.
/// - For thousands of points at once, a
///   [`GroundLookup`](procgena_terrain_gpu::GroundLookup) made from the
///   app's `RenderDevice` looks them up in [`chunks`](Self::chunks) on the
///   GPU.
///
/// Positions are in the stream's own frame, which is the world's unless you
/// move the stream. Ground that isn't loaded is reported as missing, never
/// as empty space.
///
/// The ways of asking agree closely, but not exactly. Ray casts and
/// triangles are within 5 mm of what the GPU finds. `sample` also rounds the
/// point to whole centimetres, so it can be about 12 mm off on a 45° slope,
/// and more on steeper ground.
///
/// These are the triangles drawn wherever level 0 is drawn. Farther from
/// the camera the drawn ground is coarser, so it can lie a little above or
/// below them. For where things rest on the ground you see, use
/// [`CanonicalGround`](crate::CanonicalGround).
///
/// # With a physics engine
///
/// Give the engine one fixed triangle mesh for each chunk, and follow
/// [`CollisionGroundChanged`] to add and remove them:
///
/// ```no_run
/// use bevy::prelude::*;
/// use procgena_terrain_bevy::{CollisionGround, CollisionGroundChanged};
///
/// fn update_colliders(
///     mut changes: MessageReader<CollisionGroundChanged>,
///     streams: Query<&CollisionGround>,
/// ) {
///     for change in changes.read() {
///         let Ok(ground) = streams.get(change.stream) else { continue };
///         for key in &change.removed {
///             // Remove your engine's collider for `key`.
///         }
///         for &key in &change.added {
///             // A later change may have dropped it again.
///             let Some(index) = ground.tins.get(key) else { continue };
///             let mesh = index.chunk().collider();
///             // Make a triangle mesh from `mesh.vertices` and
///             // `mesh.indices`, at (`mesh.origin.x`, 0, `mesh.origin.y`).
///         }
///     }
/// }
/// ```
#[derive(Component, Debug, Clone, Default)]
pub struct CollisionGround {
    /// The chunks loaded now.
    pub tins: ResidentTins,
    /// The same chunks on the GPU.
    pub chunks: ResidentChunks,
}

/// Sent when a stream's [`CollisionGround`] changes. The component already
/// holds the new ground when this is sent.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct CollisionGroundChanged {
    /// The stream's entity.
    pub stream: Entity,
    /// Chunks that went, or whose ground was replaced. Handle these first:
    /// a replaced chunk is in `added` too.
    pub removed: Vec<ChunkKey>,
    /// Chunks that came, or whose ground was replaced.
    pub added: Vec<ChunkKey>,
}

/// The level-0 chunks needed by `anchors`, each a position (x and z) and a
/// radius, keeping those in `previous` until they are a little past it.
/// Warns once in the app's life if a radius is over the limit.
pub(crate) fn chunks_around(
    anchors: &[(DVec2, f32)],
    previous: &BTreeSet<ChunkKey>,
) -> BTreeSet<ChunkKey> {
    let mut chunks = BTreeSet::new();
    for &(p, radius) in anchors {
        // Any radius takes the chunk under the anchor.
        chunks.insert(ChunkKey::containing(p, 0));
        if radius <= 0.0 {
            continue;
        }

        let most = CollisionAnchor::MAX_RADIUS;
        if radius > most {
            warn_once!("a collision anchor's radius of {radius} m counts as {most} m, the widest");
        }
        chunks_near(0, p, radius.min(most).into(), previous, &mut chunks);
    }
    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchors_take_the_chunks_within_their_radius() {
        let none = BTreeSet::new();
        let under = |x: f64, z: f64| ChunkKey::containing(DVec2::new(x, z), 0);

        // Radius 0: the chunk underneath, and no other.
        let one = chunks_around(&[(DVec2::new(5000.0, -10.0), 0.0)], &none);
        assert_eq!(one, BTreeSet::from([under(5000.0, -10.0)]));

        // Also exactly on a corner that four chunks share.
        let corner = chunks_around(&[(DVec2::ZERO, 0.0)], &none);
        assert_eq!(corner, BTreeSet::from([under(0.0, 0.0)]));

        // Two anchors far apart get ground each, and none between.
        let (a, b) = (DVec2::new(32.0, 32.0), DVec2::new(9632.0, 32.0));
        let both = chunks_around(&[(a, 40.0), (b, 0.0)], &none);
        assert_eq!(both.len(), 5 + 1);
        assert!(both.contains(&under(0.0, 0.0)) && both.contains(&under(9632.0, 32.0)));

        // Chunks stay until they are a little past the radius.
        let moved = DVec2::new(35.0, 32.0);
        let west = under(-1.0, 32.0);
        assert!(!chunks_around(&[(moved, 34.0)], &none).contains(&west));
        assert!(chunks_around(&[(moved, 34.0)], &both).contains(&west));
    }

    #[test]
    fn a_radius_past_the_limit_counts_as_the_limit() {
        let none = BTreeSet::new();
        let at = DVec2::new(10.0, 20.0);
        let most = chunks_around(&[(at, CollisionAnchor::MAX_RADIUS)], &none);
        assert!((800..1000).contains(&most.len()), "{}", most.len());
        for radius in [1025.0, 10_000.0, f32::MAX] {
            let chunks = chunks_around(&[(at, radius)], &none);
            assert_eq!(chunks.len(), most.len(), "at {radius} m");
        }
    }
}
