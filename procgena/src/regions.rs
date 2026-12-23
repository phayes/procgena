//! Ground region outlines and areas for previews and measurements.
use glam::{DVec2, UVec2};
use procgena_terrain::{
    RegionGraph, RegionKey,
    lookup::{self, Warp},
};
use std::{collections::HashMap, ops::Range};

/// Border tolerance in metres when checking whether a square lies in one region.
const TOUCH: f64 = 1.0e-3;

/// Subdivide without a lookup if a square could exceed this region count.
const MOST_LISTED: f64 = 256.;

/// Polygon covering part of one ground region.
pub struct Piece {
    pub region: RegionKey,
    corners: Range<usize>,
}

/// Straight segment of a shared region border.
#[derive(Clone, Copy)]
pub struct Border {
    /// Region keys on opposite sides of the segment.
    pub regions: [RegionKey; 2],
    /// Segment endpoints as world x and z coordinates in metres.
    pub line: [DVec2; 2],
}

impl Border {
    /// Returns whether `region` shares this border.
    pub fn touches(&self, region: RegionKey) -> bool {
        self.regions.contains(&region)
    }
}

/// Ground polygons and shared borders within a square. A region can
/// occupy several disconnected patches.
#[derive(Default)]
pub struct RegionMap {
    pub pieces: Vec<Piece>,
    pub borders: Vec<Border>,
    corners: Vec<DVec2>,
}

impl RegionMap {
    /// Maps warped ground borders in a square covering `lo` to `hi` (world
    /// x and z in metres). `spacing` sets the target border resolution in
    /// metres, up to 65,536 intervals per side. Narrower patches can be missed.
    ///
    /// Skips areas outside `graph` or far from every region accepted by
    /// `wanted`. Nearby regions can still appear even if rejected.
    ///
    /// # Panics
    ///
    /// Panics unless `hi` exceeds `lo` on both axes and `spacing` is positive.
    pub fn new(
        graph: &RegionGraph,
        warp: &Warp,
        [lo, hi]: [DVec2; 2],
        spacing: f64,
        wanted: impl Fn(RegionKey) -> bool,
    ) -> Self {
        assert!(hi.cmpgt(lo).all() && spacing > 0.);

        // Choose a power-of-two grid covering the longer side.
        let side = (hi - lo).max_element();
        let halvings = (side / spacing).log2().ceil().clamp(0., 16.) as u32;
        let mut tracer = Tracer {
            graph,
            warp,
            lo,
            step: side / f64::from(1_u32 << halvings),
            wanted,
            found: HashMap::new(),
            map: Self::default(),
        };
        if let Some(region) = tracer.square(UVec2::ZERO, 1 << halvings) {
            tracer.whole(region, UVec2::ZERO, 1 << halvings);
        }
        tracer.map
    }

    /// Returns the corners of a piece from this map in perimeter order
    /// (world x and z in metres). Use the first corner as a triangle fan origin.
    pub fn corners(&self, piece: &Piece) -> &[DVec2] {
        &self.corners[piece.corners.clone()]
    }

    /// Returns the area of a piece from this map in square metres.
    pub fn area(&self, piece: &Piece) -> f64 {
        let corners = self.corners(piece);
        let fan = corners.windows(2).skip(1);
        fan.map(|pair| 0.5 * (pair[0] - corners[0]).perp_dot(pair[1] - corners[0]))
            .sum()
    }

    fn piece(&mut self, region: RegionKey, corners: impl IntoIterator<Item = DVec2>) {
        let start = self.corners.len();
        self.corners.extend(corners);
        self.pieces.push(Piece {
            region,
            corners: start..self.corners.len(),
        });
    }
}

/// Traces borders on a grid starting at `lo` with `step` metres between points.
struct Tracer<'a, W> {
    graph: &'a RegionGraph,
    warp: &'a Warp,
    lo: DVec2,
    step: f64,
    wanted: W,
    /// Cached region lookups by grid point.
    found: HashMap<UVec2, Option<RegionKey>>,
    map: RegionMap,
}

impl<W: Fn(RegionKey) -> bool> Tracer<'_, W> {
    fn position(&self, at: UVec2) -> DVec2 {
        self.lo + at.as_dvec2() * self.step
    }

    fn region(&mut self, at: UVec2) -> Option<RegionKey> {
        let p = self.position(at);
        *self
            .found
            .entry(at)
            .or_insert_with(|| lookup::region_on_ground(self.graph, self.warp, p))
    }

    /// Adds one square piece starting at `at` with sides of `size` grid steps.
    fn whole(&mut self, region: RegionKey, at: UVec2, size: u32) {
        let ends = [(0, 0), (size, 0), (size, size), (0, size)];
        let corners = ends.map(|end| self.position(at + UVec2::from(end)));
        self.map.piece(region, corners);
    }

    /// Maps a square of `size` steps starting at `at`. For a uniform square,
    /// returns its region without adding a piece so adjacent squares can merge.
    fn square(&mut self, at: UVec2, size: u32) -> Option<RegionKey> {
        if size == 1 {
            return self.smallest(at);
        }

        // Try to classify the whole square when the candidate list is short.
        let half = 0.5 * f64::from(size) * self.step;
        let centre = self.position(at) + half;
        let radius = half * std::f64::consts::SQRT_2;
        if lookup::most_on_ground(self.graph, self.warp, radius, TOUCH) <= MOST_LISTED {
            let width = |_| Ok::<_, std::convert::Infallible>(TOUCH);
            let near =
                lookup::candidates_on_ground(self.graph, self.warp, centre, radius, TOUCH, width);
            match near.as_deref() {
                Ok(near) if !near.iter().any(|c| (self.wanted)(c.key)) => return None,
                Ok([only]) => return Some(only.key),
                _ => {}
            }
        }

        // Merge the four quarters if they all belong to the same region.
        let half = size / 2;
        let quarters =
            [(0, 0), (half, 0), (0, half), (half, half)].map(|part| at + UVec2::from(part));
        let held = quarters.map(|quarter| self.square(quarter, half));
        if held[0].is_some() && held.iter().all(|region| *region == held[0]) {
            return held[0];
        }
        for (region, quarter) in held.into_iter().zip(quarters) {
            if let Some(region) = region {
                self.whole(region, quarter, half);
            }
        }
        None
    }

    /// Handles the smallest [`square`](Self::square) using its four corner regions.
    fn smallest(&mut self, at: UVec2) -> Option<RegionKey> {
        let corners = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|c| at + UVec2::from(c));
        let [Some(a), Some(b), Some(c), Some(d)] = corners.map(|c| self.region(c)) else {
            return None;
        };
        let regions = [a, b, c, d];
        if !regions.iter().any(|&key| (self.wanted)(key)) {
            return None;
        }

        // Find a crossing on each side whose endpoints belong to different regions.
        let crossings: Vec<(usize, DVec2)> = (0..4)
            .filter(|&i| regions[i] != regions[(i + 1) % 4])
            .map(|i| (i, self.crossing(corners[i], corners[(i + 1) % 4])))
            .collect();
        if crossings.is_empty() {
            return Some(a);
        }

        // Connect two crossings directly. Join three or more at their mean position.
        let n = crossings.len();
        let sum: DVec2 = crossings.iter().map(|&(_, p)| p).sum();
        let middle = (n > 2).then_some(sum / n as f64);
        for (j, &(side, from)) in crossings.iter().enumerate() {
            // Collect the corners between consecutive crossings into one piece.
            let (last, to) = crossings[(j + 1) % n];
            let count = (last + 4 - side - 1) % 4 + 1;
            let held = (1..=count).map(|k| self.position(corners[(side + k) % 4]));
            let held: Vec<_> = held.collect();
            let corners = middle.into_iter().chain([from]).chain(held).chain([to]);
            self.map.piece(regions[(side + 1) % 4], corners);
            if let Some(middle) = middle {
                self.map.borders.push(Border {
                    regions: [regions[side], regions[(side + 1) % 4]],
                    line: [from, middle],
                });
            }
        }
        if let [(side, from), (_, to)] = crossings[..] {
            self.map.borders.push(Border {
                regions: [regions[side], regions[(side + 1) % 4]],
                line: [from, to],
            });
        }
        None
    }

    /// Finds the border between grid points in different regions.
    /// Reversing the endpoints gives the same crossing.
    fn crossing(&mut self, a: UVec2, b: UVec2) -> DVec2 {
        let [a, b] = if (a.x, a.y) < (b.x, b.y) {
            [a, b]
        } else {
            [b, a]
        };
        let region = self.region(a);
        let (mut inside, mut outside) = (self.position(a), self.position(b));
        for _ in 0..12 {
            let middle = inside.midpoint(outside);
            if lookup::region_on_ground(self.graph, self.warp, middle) == region {
                inside = middle;
            } else {
                outside = middle;
            }
        }
        inside.midpoint(outside)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use procgena_terrain::{BorderWarp, RegionGraphOptions};

    /// Includes the default warp and a strong warp that creates many islands.
    fn graphs() -> impl Iterator<Item = (RegionGraph, Warp)> {
        [(50., 400., 2), (1600., 2400., 4), (2400., 2400., 4)]
            .into_iter()
            .map(|(amplitude, wavelength, octaves)| {
                let warp = BorderWarp {
                    amplitude,
                    wavelength,
                    octaves,
                };
                let options = RegionGraphOptions {
                    warp,
                    ..Default::default()
                };
                let graph = RegionGraph::new(options, 7).unwrap();
                (graph, Warp::new(7, &warp).unwrap())
            })
    }

    const AREA: [DVec2; 2] = [DVec2::splat(-4000.), DVec2::splat(4000.)];

    #[test]
    fn pieces_cover_the_ground_once_and_hold_their_region() {
        for (graph, warp) in graphs() {
            let map = RegionMap::new(&graph, &warp, AREA, 25., |_| true);
            let areas: Vec<f64> = map.pieces.iter().map(|p| map.area(p)).collect();
            assert!(areas.iter().all(|&a| a >= 0.));
            let total: f64 = areas.iter().sum();
            assert!((total / 8000_f64.powi(2) - 1.).abs() < 1e-9, "{total} m²");

            // Check ownership at the centre of every piece, regardless of size.
            let mut wrong = 0.;
            for (piece, area) in map.pieces.iter().zip(&areas) {
                let corners = map.corners(piece);
                let middle = corners.iter().sum::<DVec2>() / corners.len() as f64;
                if lookup::region_on_ground(&graph, &warp, middle) != Some(piece.region) {
                    wrong += area;
                }
            }
            assert!(wrong < 1e-4 * total, "{wrong} m² in the wrong region");
        }
    }

    #[test]
    fn regions_change_across_every_border() {
        for (graph, warp) in graphs() {
            let map = RegionMap::new(&graph, &warp, AREA, 25., |_| true);
            assert!(map.borders.len() > 1000);
            let mut missed = 0;
            for border in &map.borders {
                assert_ne!(border.regions[0], border.regions[1]);
                let [a, b] = border.line;
                let across = (b - a).normalize_or(DVec2::X).perp() * 2.;
                let beside = [across, -across]
                    .map(|by| lookup::region_on_ground(&graph, &warp, a.midpoint(b) + by).unwrap());
                missed += usize::from(beside[0] == beside[1]);
            }
            // Allow for curvature inside each square, especially near corners.
            let most = map.borders.len() / 50;
            assert!(missed <= most, "{missed} of {}", map.borders.len());
        }
    }

    #[test]
    fn a_map_of_one_region_has_all_of_it() {
        for (graph, warp) in graphs() {
            let whole = RegionMap::new(&graph, &warp, AREA, 25., |_| true);
            let key = lookup::region_on_ground(&graph, &warp, DVec2::ZERO).unwrap();
            let one = RegionMap::new(&graph, &warp, AREA, 25., |k| k == key);
            let held = |map: &RegionMap| -> f64 {
                let own = map.pieces.iter().filter(|p| p.region == key);
                own.map(|p| map.area(p)).sum()
            };
            assert!(held(&whole) > 1e6);
            assert!((held(&whole) - held(&one)).abs() < 1.);
            assert!(one.pieces.len() < whole.pieces.len());
            let edge = |map: &RegionMap| map.borders.iter().filter(|b| b.touches(key)).count();
            assert_eq!(edge(&whole), edge(&one));
        }
    }
}
