//! What a ray or a box meets on the canonical meshes loaded now.

use std::collections::BTreeSet;
use std::fmt;

use glam::{DVec2, DVec3};

use crate::chunk::ChunkKey;

use super::numeric::CM_PER_M;
use super::surface::{BINS, GroundSample, ResidentTins, TinIndex};

/// How far, in metres, a crossing may lie outside a triangle or a chunk and
/// still count, so rounding can't let a ray slip between two of them.
const SLACK: f64 = 1e-6;

/// Where a ray first meets the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RayHit {
    /// The distance from the ray's origin, in metres.
    pub distance: f64,
    /// The world position it meets the ground at.
    pub point: DVec3,
    /// The ground there. Its normal points up, whichever side the ray came
    /// from.
    pub ground: GroundSample,
}

/// One triangle of canonical ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundTriangle {
    /// Its corners in world metres, counter-clockwise seen from above.
    pub corners: [DVec3; 3],
    /// The chunk it belongs to.
    pub chunk: ChunkKey,
    /// Its index into that chunk's
    /// [`TinChunk::triangles`](super::TinChunk::triangles).
    pub triangle: u32,
}

/// The ground needed for an answer isn't loaded. There may well be ground
/// there: don't treat this as empty space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotLoaded {
    /// The first chunk found missing, at the finest level loaded, or at
    /// level 0 if nothing is loaded.
    pub chunk: ChunkKey,
}

impl fmt::Display for NotLoaded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the ground of {} is not loaded", self.chunk)
    }
}

impl std::error::Error for NotLoaded {}

/// The stretch of `origin + t · direction`, within `t`, over the square
/// from `lo` to `hi`, or `None` if it never crosses it.
fn over(
    origin: DVec2,
    direction: DVec2,
    lo: DVec2,
    hi: DVec2,
    (mut from, mut to): (f64, f64),
) -> Option<(f64, f64)> {
    for axis in 0..2 {
        let (o, d) = (origin[axis], direction[axis]);
        if d == 0.0 {
            if o < lo[axis] || o > hi[axis] {
                return None;
            }
            continue;
        }
        let (a, b) = ((lo[axis] - o) / d, (hi[axis] - o) / d);
        from = from.max(a.min(b));
        to = to.min(a.max(b));
    }
    (from <= to).then_some((from, to))
}

impl TinIndex {
    /// Triangle `t`'s corners in metres from the chunk's smallest corner,
    /// at their world height.
    fn triangle(&self, t: u32) -> [DVec3; 3] {
        self.chunk.triangles[t as usize].0.map(|i| {
            let (x, z) = self.local[i as usize];
            let h = self.chunk.vertices[i as usize].h.0;
            DVec3::new(x as f64, f64::from(h), z as f64) / CM_PER_M
        })
    }

    /// The triangles listed under the bin at `(x, z)`.
    fn bin(&self, x: i64, z: i64) -> &[u32] {
        let b = (z * BINS + x) as usize;
        &self.items[self.starts[b] as usize..self.starts[b + 1] as usize]
    }

    /// The nearest crossing within `t` of the ray from `origin` (metres
    /// from the chunk's smallest corner) along the unit `direction`: its
    /// distance and triangle.
    fn first_crossing(&self, origin: DVec3, direction: DVec3, t: (f64, f64)) -> Option<(f64, u32)> {
        // The bins the ray passes over, nearest first.
        let bin = self.width as f64 / CM_PER_M / BINS as f64;
        let (o, d) = (
            DVec2::new(origin.x, origin.z),
            DVec2::new(direction.x, direction.z),
        );
        let mut crossed: Vec<(f64, i64, i64)> = Vec::new();
        for z in 0..BINS {
            for x in 0..BINS {
                let lo = DVec2::new(x as f64, z as f64) * bin;
                if let Some((from, _)) = over(o, d, lo - SLACK, lo + bin + SLACK, t) {
                    crossed.push((from, x, z));
                }
            }
        }
        crossed.sort_by(|a, b| a.0.total_cmp(&b.0));

        // Test their triangles until every bin left starts past the
        // nearest crossing.
        let mut best: Option<(f64, u32)> = None;
        for (from, x, z) in crossed {
            if best.is_some_and(|(at, _)| at < from) {
                break;
            }
            for &i in self.bin(x, z) {
                let Some(at) = crossing(origin, direction, self.triangle(i), t) else {
                    continue;
                };
                if best.is_none_or(|(b, j)| at < b || at == b && i < j) {
                    best = Some((at, i));
                }
            }
        }
        best
    }

    /// The triangles whose bounds reach the box from `lo` to `hi` (metres
    /// from the chunk's smallest corner), in order.
    fn triangles_near(&self, lo: DVec2, hi: DVec2) -> BTreeSet<u32> {
        let bin = self.width as f64 / CM_PER_M / BINS as f64;
        let at = |m: f64| ((m / bin).floor() as i64).clamp(0, BINS - 1);
        let mut found = BTreeSet::new();
        for z in at(lo.y)..=at(hi.y) {
            for x in at(lo.x)..=at(hi.x) {
                found.extend(self.bin(x, z).iter().copied().filter(|&t| {
                    let corners = self.triangle(t).map(|c| DVec2::new(c.x, c.z));
                    let low = corners[0].min(corners[1]).min(corners[2]);
                    let high = corners[0].max(corners[1]).max(corners[2]);
                    low.cmple(hi).all() && high.cmpge(lo).all()
                }));
            }
        }
        found
    }
}

/// How far along the ray, within `t`, it crosses the triangle `[a, b, c]`.
fn crossing(origin: DVec3, direction: DVec3, [a, b, c]: [DVec3; 3], t: (f64, f64)) -> Option<f64> {
    // The ray's height over the triangle's plane changes evenly along it.
    let normal = (b - a).cross(c - a);
    let start = (origin - a).dot(normal);
    let rate = direction.dot(normal);
    let at = if rate != 0.0 {
        -start / rate
    } else if start == 0.0 {
        // It runs along the plane: it touches wherever it first enters.
        return along_plane(origin, direction, [a, b, c], t);
    } else {
        return None;
    };
    if !(t.0..=t.1).contains(&at) {
        return None;
    }

    // Keep the crossing if it lies in the triangle, seen from above.
    let p = origin + direction * at;
    let inside = [(a, b), (b, c), (c, a)].into_iter().all(|(u, v)| {
        let side = DVec2::new(v.x - u.x, v.z - u.z);
        let off = DVec2::new(p.x - u.x, p.z - u.z).perp_dot(side);
        off >= -SLACK * side.length()
    });
    inside.then_some(at)
}

/// Where a ray lying in the plane of the triangle first enters it, within
/// `t`.
fn along_plane(
    origin: DVec3,
    direction: DVec3,
    [a, b, c]: [DVec3; 3],
    (mut from, mut to): (f64, f64),
) -> Option<f64> {
    for (u, v) in [(a, b), (b, c), (c, a)] {
        let side = DVec2::new(v.x - u.x, v.z - u.z);
        let start = DVec2::new(origin.x - u.x, origin.z - u.z).perp_dot(side);
        let rate = DVec2::new(direction.x, direction.z).perp_dot(side);
        if rate > 0.0 {
            from = from.max(-start / rate);
        } else if rate < 0.0 {
            to = to.min(-start / rate);
        } else if start < 0.0 {
            return None;
        }
    }
    (from <= to).then_some(from)
}

impl ResidentTins {
    /// The first ground the ray from `origin` (world metres) along
    /// `direction` meets within `max_distance` metres, or `None` if it
    /// meets none. `direction` may have any length but zero. The ray meets
    /// the ground from below as well as from above.
    ///
    /// Where chunks of different levels meet at different heights, a ray
    /// can pass through the step between them.
    ///
    /// # Errors
    ///
    /// [`NotLoaded`] if the ray passes over ground that isn't loaded before
    /// meeting any.
    ///
    /// # Panics
    ///
    /// If `origin` isn't finite, `direction` is zero or isn't finite, or
    /// `max_distance` is negative or not a number.
    pub fn cast_ray(
        &self,
        origin: DVec3,
        direction: DVec3,
        max_distance: f64,
    ) -> Result<Option<RayHit>, NotLoaded> {
        assert!(origin.is_finite(), "a ray needs a finite origin");
        assert!(max_distance >= 0.0, "a ray needs a positive length");
        let direction = direction
            .try_normalize()
            .expect("a ray needs a finite direction that isn't zero");
        let level = self.finest().unwrap_or(0);
        let size = ChunkKey::size_at(level);
        let flat = DVec2::new(origin.x, origin.z);
        let run = DVec2::new(direction.x, direction.z);

        // Follow the ray from one square of the finest level to the next.
        let mut square = ChunkKey::containing(flat, level);
        let mut from = 0.0;
        loop {
            // Where it leaves this square, and over which side.
            let (lo, hi) = (square.min_corner(), square.max_corner());
            let leaves = |axis: usize| match run[axis] {
                d if d > 0.0 => (hi[axis] - flat[axis]) / d,
                d if d < 0.0 => (lo[axis] - flat[axis]) / d,
                _ => f64::INFINITY,
            };
            let (x, z) = (leaves(0), leaves(1));
            let to = x.min(z).min(max_distance).max(from);

            // The chunk holding that square, from its middle.
            let index = self.owning(lo + 0.5 * size);
            let index = index.ok_or(NotLoaded { chunk: square })?;
            let corner = index.chunk.key.min_corner();
            let local = origin - DVec3::new(corner.x, 0.0, corner.y);
            let range = ((from - SLACK).max(0.0), (to + SLACK).min(max_distance));
            if let Some((distance, triangle)) = index.first_crossing(local, direction, range) {
                let point = origin + direction * distance;
                let [a, b, c] = index.triangle(triangle);
                return Ok(Some(RayHit {
                    distance,
                    point,
                    ground: GroundSample {
                        height: point.y,
                        normal: (b - a).cross(c - a).normalize(),
                        chunk: index.chunk.key,
                        triangle,
                    },
                }));
            }
            if to >= max_distance {
                return Ok(None);
            }
            let step = |along: f64, d: f64| if along <= to { d.signum() as i64 } else { 0 };
            square = square.offset(step(x, run.x), step(z, run.y));
            from = to;
        }
    }

    /// The triangles whose bounds, seen from above, reach the box from
    /// `min` to `max` (world x and z, metres), at any height. Use it to test
    /// a shape of your own against the ground. A box that starts or ends
    /// exactly on a chunk's border gets the loaded triangles on both sides
    /// of it.
    ///
    /// Meant for loaded chunks that don't overlap: where a finer chunk lies
    /// over a coarser one, the coarser one's triangles can come too.
    ///
    /// # Errors
    ///
    /// [`NotLoaded`] if any ground in the box, its sides included, isn't
    /// loaded. The ground on a border belongs to the chunk that starts
    /// there.
    ///
    /// # Panics
    ///
    /// If `min` or `max` isn't finite, or `min` is past `max`.
    pub fn triangles_within(
        &self,
        min: DVec2,
        max: DVec2,
    ) -> Result<Vec<GroundTriangle>, NotLoaded> {
        assert!(
            min.is_finite() && max.is_finite() && min.cmple(max).all(),
            "a box needs finite corners in order"
        );

        // The loaded chunks under the box, each once. A box starting on a
        // border also touches the chunks before it, but the ground on the
        // border isn't theirs, so they may be missing.
        let level = self.finest().unwrap_or(0);
        let size = ChunkKey::size_at(level);
        let first = ChunkKey::containing(min, level);
        let last = ChunkKey::containing(max, level);
        let touched = ((min / size).ceil() - 1.0).as_i64vec2();
        let mut chunks = BTreeSet::new();
        for z in touched.y..=last.z {
            for x in touched.x..=last.x {
                let square = ChunkKey::new(x, z, level);
                match self.owning(square.min_corner() + 0.5 * size) {
                    Some(index) => {
                        chunks.insert(index.chunk.key);
                    }
                    None if x < first.x || z < first.z => {}
                    None => return Err(NotLoaded { chunk: square }),
                }
            }
        }

        // Their triangles near the box, in world metres.
        let mut triangles = Vec::new();
        for key in chunks {
            let index = self.get(key).expect("it was just found");
            let corner = key.min_corner();
            let offset = DVec3::new(corner.x, 0.0, corner.y);
            for triangle in index.triangles_near(min - corner, max - corner) {
                triangles.push(GroundTriangle {
                    corners: index.triangle(triangle).map(|c| c + offset),
                    chunk: key,
                    triangle,
                });
            }
        }
        Ok(triangles)
    }
}
