//! Maps each point to the region supplying its cover, such as plants and
//! stones, before neighbouring regions mix in patches.
//!
//! Cover borders can differ from terrain borders. Each region stays
//! connected on the map. Each grid point (texel) names one region and
//! has a fixed position in the World.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use glam::{DMat2, DVec2, I64Vec2, IVec2};

use crate::MIN_BLEND;
use crate::graph::{ROW, RegionGraph, RegionKey};
use crate::hash::{
    COVER_MAP_EDGES, COVER_MAP_RANK, COVER_MAP_REFINE, derive_seed, hash2, seed_for,
};
use crate::lookup::{CoverPatches, CoverSource};

/// Side length of a square map page in texels.
pub const PAGE: i32 = 64;

/// Maximum texel count per read, roughly a 65 km square at 32 m spacing.
pub const MOST_TEXELS: i64 = 1 << 22;

/// Target texel spacing in metres. Each refinement halves the grid spacing.
const TEXEL: f64 = 32.0;

/// Maximum cached pages per map, at 32 KiB per page.
const MOST_PAGES: usize = 512;

/// Maximum absolute texel coordinate on either axis.
const FURTHEST: f64 = (1 << 30) as f64;

/// Extra search distance in metres to allow for GPU rounding.
const ROUNDING: f64 = 1.0;

/// Bias towards the most common neighbouring region. Higher values
/// smooth the borders.
const SMOOTHING: f64 = 0.15;

/// Bias towards the nearer site. Higher values bring cover borders closer
/// to ground borders.
const PULL: f64 = 0.2;

/// Errors when reading a cover map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverMapError {
    /// The requested area exceeds the map's range or has non-finite coordinates.
    OutOfRange,
    /// The request exceeds [`MOST_TEXELS`]. Read the map in smaller windows.
    TooLarge,
}

impl fmt::Display for CoverMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::OutOfRange => "the area lies beyond the regions the graph can name",
            Self::TooLarge => "the area takes in too much of the cover map",
        })
    }
}

impl std::error::Error for CoverMapError {}

/// Region keys for one page, with x varying fastest.
type Page = Arc<[RegionKey]>;

/// A World's cover regions before patch mixing. The same graph and seed
/// give identical results across threads and read orders.
///
/// For [`steps`] `[a, b]`, texel `(x, z)` lies at `x * a + z * b` metres.
/// Between texels, [`owner`] returns the region with the greatest combined
/// weight at the three corners of the surrounding triangle.
///
/// Every region forms one connected set of texels. Neighbours lie one
/// step apart along `a`, `b` or `a - b`, in either direction.
///
/// [`steps`]: Self::steps
/// [`owner`]: Self::owner
#[derive(Debug)]
pub struct CoverMap {
    borders: Grown,
    steps: [DVec2; 2],
    /// Converts world coordinates in metres to fractional texel coordinates.
    to_texels: DMat2,
    seed: u32,
    pages: Mutex<Pages>,
}

/// Cached pages and their most recent access times.
#[derive(Debug, Default)]
struct Pages {
    known: HashMap<IVec2, (Page, u64)>,
    now: u64,
}

impl CoverMap {
    /// Creates a cover map from the World's region `graph` and `seed`.
    pub fn new(graph: &RegionGraph, seed: u32) -> Self {
        let halvings = (graph.options().size / TEXEL).log2().round().max(0.0);
        Self::with_halvings(graph, seed, halvings as u32)
    }

    /// Builds a map with the graph spacing halved `halvings` times.
    fn with_halvings(graph: &RegionGraph, seed: u32, halvings: u32) -> Self {
        let borders = Grown {
            graph: graph.clone(),
            seed: seed_for(seed, COVER_MAP_REFINE),
            halvings,
        };
        let steps = borders.steps();
        Self {
            to_texels: DMat2::from_cols(steps[0], steps[1]).inverse(),
            steps,
            borders,
            seed,
            pages: Mutex::default(),
        }
    }

    /// Returns a lower-detail map for wide views. Pass the maximum desired
    /// texel `spacing` in metres. Requests finer than the original map
    /// retain its original resolution.
    ///
    /// Both maps agree at every retained texel. Between them, ownership
    /// can change only in triangles whose corners span multiple regions.
    pub fn coarser(&self, spacing: f64) -> Self {
        let graph = &self.borders.graph;
        let needed = (graph.options().size / spacing).log2().ceil().max(0.0);
        let halvings = self.borders.halvings.min(needed as u32);
        Self::with_halvings(graph, self.seed, halvings)
    }

    /// Returns the seed for patches of cover along region borders.
    pub fn edge_seed(&self) -> u32 {
        seed_for(self.seed, COVER_MAP_EDGES)
    }

    /// Returns the priority of region `key` for competing cover claims.
    /// Lowest rank wins, with ties going to the lowest key.
    pub fn rank(&self, key: RegionKey) -> u32 {
        let seed = seed_for(self.seed, COVER_MAP_RANK);
        hash2(key.0.x.into(), key.0.y.into(), seed)
    }

    /// Lists possible cover regions and patch settings in key order for
    /// the rectangle from `min` to `max` in world metres. Pass finite lower
    /// and upper bounds and the World this map belongs to. Some listed
    /// regions may supply no cover there.
    /// Reach is capped at both the World limit and half the site spacing.
    ///
    /// # Errors
    ///
    /// Fails if the search exceeds the map's range or read limit, a region
    /// lookup fails, or a nearby region has a non-finite width or one below
    /// [`MIN_BLEND`].
    pub fn cover_near(
        &self,
        world: &dyn CoverSource,
        min: DVec2,
        max: DVec2,
    ) -> Result<Vec<(RegionKey, CoverPatches)>, String> {
        let widest = world.max_cover().min(0.5 * world.graph().options().size);
        let near = self.near(min, max, widest).map_err(|e| e.to_string())?;
        let mut found = Vec::new();
        for (key, gap) in near {
            let mut cover = world.cover(key)?;
            if !(cover.width.is_finite() && cover.width >= f64::from(MIN_BLEND)) {
                return Err(format!(
                    "Cover must blend over a finite width of at least {MIN_BLEND} m"
                ));
            }
            cover.width = cover.width.min(widest);
            if gap <= cover.width + self.blur() + ROUNDING {
                found.push((key, cover));
            }
        }
        Ok(found)
    }

    /// Returns two displacement vectors in metres, first to the next
    /// texel in a row and then to the same column in the next row.
    pub fn steps(&self) -> [DVec2; 2] {
        self.steps
    }

    /// Returns an upper bound in metres on the distance from a point
    /// to any texel that can affect its region.
    pub fn blur(&self) -> f64 {
        let [x, z] = self.steps;
        x.length().max(z.length()).max(x.distance(z))
    }

    /// Converts `p` from world metres to fractional texel coordinates.
    pub fn texel_at(&self, p: DVec2) -> DVec2 {
        self.to_texels * p
    }

    /// Returns the cover region at world position `p` in metres before
    /// neighbouring patches mix across borders.
    ///
    /// # Errors
    ///
    /// Returns [`CoverMapError::OutOfRange`] for a non-finite point or a
    /// lookup outside the map's range.
    pub fn owner(&self, p: DVec2) -> Result<RegionKey, CoverMapError> {
        let at = self.texel_at(p);
        let cell = at.floor();
        let (cell, f) = (whole(cell)?, at - cell);

        // Choose the triangle containing the point and weight its corners.
        let (corner, shares) = if f.x + f.y <= 1.0 {
            (IVec2::ZERO, [1.0 - f.x - f.y, f.x, f.y])
        } else {
            (IVec2::ONE, [f.x + f.y - 1.0, 1.0 - f.y, 1.0 - f.x])
        };
        let window = self.window(cell, cell + 1)?;
        let key = |v: IVec2| window[(v.y * 2 + v.x) as usize];
        let keys = [key(corner), key(IVec2::new(1, 0)), key(IVec2::new(0, 1))];
        Ok(largest(keys, shares))
    }

    /// Returns region keys for the inclusive rectangle of texel coordinates
    /// from `min` to `max`, row by row with x varying fastest.
    ///
    /// # Errors
    ///
    /// Returns [`CoverMapError::OutOfRange`] outside the map or
    /// [`CoverMapError::TooLarge`] above [`MOST_TEXELS`] texels.
    ///
    /// # Panics
    ///
    /// Panics if the coordinates are in range but `max` is below `min` on either axis.
    pub fn window(&self, min: IVec2, max: IVec2) -> Result<Vec<RegionKey>, CoverMapError> {
        // Validate coordinates before calculating the size to avoid overflow.
        whole(min.as_dvec2())?;
        whole(max.as_dvec2())?;
        let size = max.as_i64vec2() - min.as_i64vec2() + 1;
        assert!(size.min_element() > 0, "the window must hold a texel");
        if size.element_product() > MOST_TEXELS {
            return Err(CoverMapError::TooLarge);
        }
        let width = size.x as usize;
        let mut out = vec![RegionKey(IVec2::ZERO); width * size.y as usize];
        let side = IVec2::splat(PAGE);
        let (low, high) = (min.div_euclid(side), max.div_euclid(side));
        for z in low.y..=high.y {
            for x in low.x..=high.x {
                let first = IVec2::new(x, z) * PAGE;
                let page = self.page(IVec2::new(x, z))?;

                // Copy only the overlap between this page and the window.
                let (from, to) = (first.max(min), (first + PAGE).min(max + 1));
                let across = (to.x - from.x) as usize;
                for row in from.y..to.y {
                    let source = ((row - first.y) * PAGE + from.x - first.x) as usize;
                    let target = (row - min.y) as usize * width + (from.x - min.x) as usize;
                    out[target..target + across].copy_from_slice(&page[source..source + across]);
                }
            }
        }
        Ok(out)
    }

    /// Returns inclusive texel bounds for the rectangle from `min` to `max`
    /// in world metres, extended by `reach` metres on every side. Supply
    /// lower and upper bounds and a non-negative reach.
    ///
    /// # Errors
    ///
    /// Returns [`CoverMapError::OutOfRange`] if the bounds exceed the map's
    /// range or aren't finite.
    pub fn texels(&self, min: DVec2, max: DVec2, reach: f64) -> Result<[IVec2; 2], CoverMapError> {
        let (lo, hi) = (min - reach, max + reach);
        if !(lo.is_finite() && hi.is_finite()) {
            return Err(CoverMapError::OutOfRange);
        }
        let corners = [lo, hi, DVec2::new(lo.x, hi.y), DVec2::new(hi.x, lo.y)];
        let at = corners.map(|p| self.texel_at(p));
        let low = at.into_iter().reduce(DVec2::min).unwrap_or(DVec2::NAN);
        let high = at.into_iter().reduce(DVec2::max).unwrap_or(DVec2::NAN);

        // Pad each side by one texel for GPU rounding.
        Ok([whole(low.floor() - 1.0)?, whole(high.floor() + 2.0)?])
    }

    /// Finds regions that could affect points within `reach` metres of the
    /// rectangle from `min` to `max` in world metres. Supply finite lower
    /// and upper bounds and a finite, non-negative reach.
    ///
    /// Each value is the shortest distance in metres from the rectangle to
    /// a texel of that region in the window. Extra regions can be included.
    ///
    /// # Errors
    ///
    /// Returns [`CoverMapError::OutOfRange`] outside the map or
    /// [`CoverMapError::TooLarge`] if the search exceeds [`MOST_TEXELS`] texels.
    pub fn near(
        &self,
        min: DVec2,
        max: DVec2,
        reach: f64,
    ) -> Result<BTreeMap<RegionKey, f64>, CoverMapError> {
        let [low, high] = self.texels(min, max, reach + self.blur())?;
        let window = self.window(low, high)?;
        let width = (high.x - low.x + 1) as usize;
        let mut near: BTreeMap<RegionKey, f64> = BTreeMap::new();
        for (z, row) in window.chunks(width).enumerate() {
            let mut last = None;
            for (x, &key) in row.iter().enumerate() {
                let at = low.as_dvec2() + DVec2::new(x as f64, z as f64);
                let p = self.steps[0] * at.x + self.steps[1] * at.y;
                let gap = (p - p.clamp(min, max)).length();

                // Combine consecutive texels of the same region before updating the map.
                let (known, least) = match last.take() {
                    Some((known, least)) if known == key => (known, f64::min(least, gap)),
                    Some((known, least)) => {
                        keep(&mut near, known, least);
                        (key, gap)
                    }
                    None => (key, gap),
                };
                last = Some((known, least));
            }
            if let Some((known, least)) = last {
                keep(&mut near, known, least);
            }
        }
        Ok(near)
    }

    /// Reads page `at` using page coordinates relative to the world origin.
    fn page(&self, at: IVec2) -> Result<Page, CoverMapError> {
        let pages = || self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        {
            let mut pages = pages();
            pages.now += 1;
            let now = pages.now;
            if let Some((page, used)) = pages.known.get_mut(&at) {
                *used = now;
                return Ok(page.clone());
            }
        }

        // Generate outside the lock. Concurrent reads produce identical pages.
        let page: Page = self
            .borders
            .page(at * PAGE)
            .ok_or(CoverMapError::OutOfRange)?
            .into();
        let mut pages = pages();
        let now = pages.now;
        pages.known.insert(at, (page.clone(), now));
        while pages.known.len() > MOST_PAGES {
            let oldest = pages.known.iter().min_by_key(|(_, (_, used))| *used);
            let Some(oldest) = oldest.map(|(&at, _)| at) else {
                break;
            };
            pages.known.remove(&oldest);
        }
        Ok(page)
    }

    /// Discards cached pages. Later reads regenerate the same regions.
    pub fn clear(&self) {
        let mut pages = self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        pages.known.clear();
    }
}

/// Keeps the smallest distance seen for `key`.
fn keep(near: &mut BTreeMap<RegionKey, f64>, key: RegionKey, gap: f64) {
    let least = near.entry(key).or_insert(gap);
    *least = least.min(gap);
}

/// Converts finite, in-range texel coordinates to integers.
fn whole(texel: DVec2) -> Result<IVec2, CoverMapError> {
    let within = texel.abs().max_element() <= FURTHEST && texel.is_finite();
    within
        .then(|| texel.as_ivec2())
        .ok_or(CoverMapError::OutOfRange)
}

/// Returns the key with the greatest combined weight, preferring the first on ties.
fn largest(keys: [RegionKey; 3], shares: [f64; 3]) -> RegionKey {
    let total = |key| -> f64 {
        let own = keys.iter().zip(shares).filter(|&(&k, _)| k == key);
        own.map(|(_, share)| share).sum()
    };
    let mut best = (keys[0], total(keys[0]));
    for key in [keys[1], keys[2]] {
        let sum = total(key);
        if sum > best.1 {
            best = (key, sum);
        }
    }
    best.0
}

/// Refines a triangular grid starting with one point per region. Each new
/// midpoint inherits the region of one endpoint, keeping regions connected.
#[derive(Debug)]
struct Grown {
    graph: RegionGraph,
    seed: u32,
    halvings: u32,
}

/// Rectangular grid of region keys at one refinement level.
struct Stage {
    min: IVec2,
    width: i32,
    keys: Vec<RegionKey>,
}

impl Stage {
    fn at(&self, p: IVec2) -> RegionKey {
        let p = p - self.min;
        self.keys[(p.y * self.width + p.x) as usize]
    }
}

impl Grown {
    /// World displacements in metres for one column and one row.
    fn steps(&self) -> [DVec2; 2] {
        let spacing = self.spacing(self.halvings);
        [IVec2::X, IVec2::Y].map(|p| position(p, spacing))
    }

    /// Generates a `PAGE` × `PAGE` square starting at `first`, with x varying
    /// fastest. Returns `None` outside the supported range.
    fn page(&self, first: IVec2) -> Option<Vec<RegionKey>> {
        // Every key the coarsest stage can reach must be one the graph has.
        let furthest = first.as_i64vec2().abs() + I64Vec2::splat(PAGE.into());
        if furthest.max_element() > FURTHEST as i64 {
            return None;
        }
        let mut sites = Sites {
            graph: &self.graph,
            known: HashMap::new(),
        };
        let page = self.stage(self.halvings, first, first + PAGE - 1, &mut sites);
        Some(page.keys)
    }

    /// Grid spacing in metres after `halvings` refinement steps.
    fn spacing(&self, halvings: u32) -> f64 {
        self.graph.options().size * 0.5_f64.powi(halvings as i32)
    }

    /// Generates the inclusive rectangle from `min` to `max` at level `halvings`.
    fn stage(&self, halvings: u32, min: IVec2, max: IVec2, sites: &mut Sites<'_>) -> Stage {
        let width = max.x - min.x + 1;
        let points = (min.y..=max.y).flat_map(|z| (min.x..=max.x).map(move |x| IVec2::new(x, z)));
        if halvings == 0 {
            // Convert to graph columns, allowing for the half-step offset
            // to the right on odd rows.
            let keys = points.map(|p| RegionKey(IVec2::new(p.x + p.y.div_euclid(2), p.y)));
            return Stage {
                min,
                width,
                keys: keys.collect(),
            };
        }

        let half = |p: IVec2| p.div_euclid(IVec2::splat(2));
        let last = self.stage(halvings - 1, half(min) - 1, half(max) + 1, sites);
        let seed = derive_seed(self.seed, halvings);
        let spacing = self.spacing(halvings);
        let key = |p: IVec2| {
            // Find the edge bisected by `p` and the opposite vertex of
            // each adjoining triangle.
            let base = half(p);
            let to = |x, z| last.at(base + IVec2::new(x, z));
            let (ends, facing) = match (p.x.rem_euclid(2), p.y.rem_euclid(2)) {
                (0, 0) => return to(0, 0),
                (1, 0) => ([to(0, 0), to(1, 0)], [to(0, 1), to(1, -1)]),
                (0, _) => ([to(0, 0), to(0, 1)], [to(1, 0), to(-1, 1)]),
                _ => ([to(1, 0), to(0, 1)], [to(0, 0), to(1, 1)]),
            };
            let [a, b] = ends;
            if a == b {
                return a;
            }

            // Favour the region with more neighbours or a closer site.
            let held = |key| facing.iter().filter(|&&k| k == key).count() as f64;
            let at = position(p, spacing);
            let nearer = sites.gap(b, at) - sites.gap(a, at);
            let chance =
                0.5 + SMOOTHING * (held(a) - held(b)) + PULL * nearer / self.graph.options().size;
            let roll = f64::from(hash2(p.x.into(), p.y.into(), seed)) / f64::from(u32::MAX);
            if roll < chance { a } else { b }
        };
        Stage {
            min,
            width,
            keys: points.map(key).collect(),
        }
    }
}

/// Converts grid point `p` to world metres at this level's spacing.
fn position(p: IVec2, spacing: f64) -> DVec2 {
    let p = p.as_dvec2();
    DVec2::new(p.x + 0.5 * p.y, ROW * p.y) * spacing
}

/// Caches region site positions while generating a page.
struct Sites<'a> {
    graph: &'a RegionGraph,
    known: HashMap<RegionKey, DVec2>,
}

impl Sites<'_> {
    /// Measures the distance from `p` to the site of region `key` in metres.
    fn gap(&mut self, key: RegionKey, p: DVec2) -> f64 {
        let graph = self.graph;
        let site = self.known.entry(key).or_insert_with(|| graph.site(key));
        site.distance(p)
    }
}

#[cfg(test)]
mod tests;
