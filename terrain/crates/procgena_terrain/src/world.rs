//! An endless world: the region graph, the world elevation E, and the
//! terrain settings of each region.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use glam::DVec2;

use crate::elevation::{Elevation, ElevationError, ElevationOptions};
use crate::graph::{RegionGraph, RegionGraphError, RegionGraphOptions, RegionKey};
use crate::lookup::{self, BlendSource, Warp};
use crate::options::{OptionsError, TerrainOptions};
use crate::region::RegionId;
use crate::scale::WorldScale;
use crate::tin::TinTolerance;

/// How many regions' settings a [`WorldTerrain`] keeps.
const KEPT_SETTINGS: usize = 1024;

/// How a [`WorldTerrain`] is laid out.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldTerrainOptions {
    /// The world seed. Every region's terrain, the region graph and the
    /// world elevation are seeded from it, so the same seed and settings
    /// always give the same world.
    pub seed: u32,
    /// The world elevation E that every region stands on.
    pub elevation: ElevationOptions,
    /// How the plane is split into regions.
    pub regions: RegionGraphOptions,
    /// How much the world stretches its landscape against reference scale
    /// 1.
    pub scale: WorldScale,
    /// How closely the world's canonical ground meshes (see
    /// [`tin`](crate::tin)) follow its ground. Every chunk of a world is
    /// built within this one tolerance, so neighbours meet exactly.
    /// [`TinTolerance::GENERAL`] by default; a level such as
    /// [`TinTolerance::LOW_POLY`] gives faceted, low-poly ground.
    pub tin: TinTolerance,
    /// The widest [`EdgeOptions::blend`](crate::EdgeOptions::blend) of any
    /// terrain the source gives, in metres. Wider blends are cut to it. The
    /// default, infinity, is always safe; the true value makes the ground
    /// quicker to sample.
    pub max_blend: f64,
}

impl Default for WorldTerrainOptions {
    fn default() -> Self {
        Self {
            seed: 0,
            elevation: ElevationOptions::default(),
            regions: RegionGraphOptions::default(),
            scale: WorldScale::default(),
            tin: TinTolerance::GENERAL,
            max_blend: f64::INFINITY,
        }
    }
}

/// Gives each region of a [`WorldTerrain`] its terrain settings.
///
/// It must give the same settings every time it is asked about the same
/// region, from any thread. The settings' `default_seed` is replaced by the
/// world seed, so every region shares the world's noise.
///
/// Any `Fn(RegionId, DVec2, &Elevation) -> TerrainOptions` closure that is
/// `Send + Sync` is a source.
pub trait TerrainSource: Send + Sync {
    /// The settings for `region`, whose site (the point the region is
    /// built around) is `site`. `elevation` is the world elevation, so the
    /// choice can depend on how high the land stands there.
    fn terrain_options(
        &self,
        region: RegionId,
        site: DVec2,
        elevation: &Elevation,
    ) -> TerrainOptions;
}

impl<F> TerrainSource for F
where
    F: Fn(RegionId, DVec2, &Elevation) -> TerrainOptions + Send + Sync,
{
    fn terrain_options(
        &self,
        region: RegionId,
        site: DVec2,
        elevation: &Elevation,
    ) -> TerrainOptions {
        self(region, site, elevation)
    }
}

/// Why a [`WorldTerrain`] could not be made, or one of its regions has no
/// usable terrain settings.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum WorldError {
    /// The world elevation settings aren't valid.
    Elevation(ElevationError),
    /// The region graph settings aren't valid.
    Regions(RegionGraphError),
    /// A part of the scale isn't finite and positive.
    Scale(WorldScale),
    /// The canonical ground tolerance has a value out of range (see
    /// [`TinTolerance::is_valid`]).
    Tin,
    /// The source gave a region invalid settings.
    Options(RegionId, OptionsError),
}

impl fmt::Display for WorldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Elevation(e) => write!(f, "world elevation: {e}"),
            Self::Regions(e) => write!(f, "region graph: {e}"),
            Self::Scale(s) => write!(
                f,
                "the scale must be finite and positive, not {} × {}",
                s.horizontal, s.vertical
            ),
            Self::Tin => write!(f, "the canonical ground tolerance is out of range"),
            Self::Options(id, e) => write!(f, "region {}: {e}", id.0),
        }
    }
}

impl std::error::Error for WorldError {}

/// An endless world: the plane split into regions, all standing on one
/// world elevation E, each with the terrain its [`TerrainSource`] gives it.
///
/// It says which region holds each point and which terrain each region
/// has. Near a border the terrains blend into each other; to sample that
/// ground, pass the world to `procgena_terrain_gpu` as a [`BlendSource`].
///
/// Answers depend only on the settings and the source, whatever order they
/// are asked in and from any thread.
///
/// ```
/// use std::sync::Arc;
/// use glam::DVec2;
/// use procgena_core::library::{Library, assets_dir};
/// use procgena_terrain::{Elevation, RegionId, TerrainRecipe, WorldTerrain, WorldTerrainOptions};
///
/// // The built-in recipes, from procgena's assets folder.
/// let mut library = Library::new();
/// library.register::<TerrainRecipe>();
/// library.load_assets(&assets_dir())?;
/// let plains = library.resolve::<TerrainRecipe>("plains")?.terrain.clone();
/// let hills = library.resolve::<TerrainRecipe>("rolling_hills")?.terrain.clone();
///
/// // Plains wherever the land stands low, rolling hills elsewhere.
/// let lowland = plains.base.clone();
/// let source = move |_: RegionId, site: DVec2, elevation: &Elevation| {
///     if elevation.height(site) < 0.0 {
///         plains.clone()
///     } else {
///         hills.clone()
///     }
/// };
/// let world = WorldTerrain::new(WorldTerrainOptions::default(), Arc::new(source))?;
/// let region = world.region_at(DVec2::new(1200.0, -300.0));
/// let is_low = world.elevation().height(world.site(region)) < 0.0;
/// assert_eq!(world.terrain_options(region)?.base == lowland, is_low);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct WorldTerrain {
    options: WorldTerrainOptions,
    source: Arc<dyn TerrainSource>,
    elevation: Elevation,
    graph: RegionGraph,
    /// Bends the borders between regions.
    warp: Warp,
    /// Regions' settings from the source, checked.
    settings: Cache<TerrainOptions>,
}

impl fmt::Debug for WorldTerrain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorldTerrain")
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl WorldTerrain {
    /// The world for `options`, with each region's terrain settings from
    /// `source`.
    ///
    /// # Errors
    ///
    /// If the elevation or region settings aren't valid, if `options.scale`
    /// isn't finite and positive, or if `options.tin` isn't valid.
    pub fn new(
        options: WorldTerrainOptions,
        source: Arc<dyn TerrainSource>,
    ) -> Result<Self, WorldError> {
        if !options.scale.is_valid() {
            return Err(WorldError::Scale(options.scale));
        }
        if !options.tin.is_valid() {
            return Err(WorldError::Tin);
        }
        let elevation = Elevation::new(options.elevation.clone(), options.seed)
            .map_err(WorldError::Elevation)?;
        let graph = RegionGraph::new(options.regions, options.seed).map_err(WorldError::Regions)?;
        let warp = Warp::new(options.seed, &options.regions.warp)
            .map_err(|e| WorldError::Regions(RegionGraphError::Warp(e)))?;
        Ok(Self {
            settings: Cache::new(KEPT_SETTINGS),
            options,
            source,
            elevation,
            graph,
            warp,
        })
    }

    /// This world on a lattice graph ([`RegionGraph::lattice`]), where every
    /// region is an irregular hexagon with exactly six neighbours. Call it
    /// straight after [`new`](Self::new), before asking about any region.
    #[must_use]
    pub fn with_lattice_regions(mut self) -> Self {
        self.graph = RegionGraph::lattice(self.options.regions, self.options.seed)
            .expect("checked by `new`");
        self
    }

    /// The settings.
    pub fn options(&self) -> &WorldTerrainOptions {
        &self.options
    }

    /// The world elevation E: the height every region's relief stands on.
    pub fn elevation(&self) -> &Elevation {
        &self.elevation
    }

    /// The region graph, which places each region's site. For the borders
    /// as they run on the ground, see [`outline`](Self::outline).
    pub fn graph(&self) -> &RegionGraph {
        &self.graph
    }

    /// The warp that bends the borders between regions.
    pub fn warp(&self) -> &Warp {
        &self.warp
    }

    /// The site of `region`: the point its region is built around, and the
    /// one its source is given.
    pub fn site(&self, region: RegionId) -> DVec2 {
        self.graph.site(RegionKey::from_id(region))
    }

    /// A point well inside `region` on the ground, such as for a marker or
    /// a pin. It lies near the region's [`site`](Self::site), moved the way
    /// the wander of the borders moves the region around it. Very strong
    /// wander can still put it in another region.
    pub fn middle(&self, region: RegionId) -> DVec2 {
        self.warp.undo(self.site(region))
    }

    /// The region holding `p` (x and z, metres). Near a border the ground
    /// is also shaped by the regions across it.
    ///
    /// # Panics
    ///
    /// If `p` isn't finite or is too far out to have a region (see
    /// [`find_region`](Self::find_region)).
    pub fn region_at(&self, p: DVec2) -> RegionId {
        self.find_region(p)
            .unwrap_or_else(|| panic!("no region holds {p}"))
    }

    /// The region holding `p`, as [`region_at`](Self::region_at) gives it.
    /// `None` if `p` isn't finite, or is more than about two thousand
    /// million regions from the origin, where the graph ends.
    pub fn find_region(&self, p: DVec2) -> Option<RegionId> {
        lookup::region_on_ground(&self.graph, &self.warp, p).map(RegionKey::id)
    }

    /// The border of `region` as a closed loop, one side per neighbour, for
    /// drawing maps. It runs where [`region_at`](Self::region_at) changes
    /// from this region to another. `spacing` is about how far apart its
    /// points are, in metres (see [`lookup::outline`]).
    ///
    /// Returns `None` for a region at the very end of the graph.
    ///
    /// # Panics
    ///
    /// If `spacing` is zero, negative or NaN.
    pub fn outline(&self, region: RegionId, spacing: f64) -> Option<Vec<lookup::Side>> {
        lookup::outline(&self.graph, &self.warp, RegionKey::from_id(region), spacing)
    }

    /// The terrain settings of `region` from the source, with the world
    /// seed in place of their default seed.
    ///
    /// # Errors
    ///
    /// [`WorldError::Options`] if the source gave invalid settings.
    pub fn terrain_options(&self, region: RegionId) -> Result<TerrainOptions, WorldError> {
        let kept = self.settings.get(RegionKey::from_id(region), || {
            let mut options =
                self.source
                    .terrain_options(region, self.site(region), &self.elevation);
            options.default_seed = self.options.seed;
            options
                .validate()
                .map_err(|e| WorldError::Options(region, e))?;
            Ok(options)
        })?;
        Ok(TerrainOptions::clone(&kept))
    }
}

impl BlendSource for WorldTerrain {
    fn graph(&self) -> &RegionGraph {
        &self.graph
    }

    fn seed(&self) -> u32 {
        self.options.seed
    }

    fn elevation(&self) -> &ElevationOptions {
        &self.options.elevation
    }

    /// See [`WorldTerrain::terrain_options`].
    fn terrain(&self, key: RegionKey) -> Result<TerrainOptions, String> {
        self.terrain_options(key.id()).map_err(|e| e.to_string())
    }

    fn max_blend(&self) -> f64 {
        self.options.max_blend
    }

    fn scale(&self) -> WorldScale {
        self.options.scale
    }

    fn mesh_tolerance(&self) -> TinTolerance {
        self.options.tin
    }
}

/// One kept value, built once by whichever thread asks first, while any
/// other thread asking waits for that build. If a build panics, the next
/// thread to ask builds the value.
type Slot<T> = Arc<OnceLock<Result<Arc<T>, WorldError>>>;

/// Values kept per region, at most `capacity` of them, dropping the one
/// used longest ago.
struct Cache<T> {
    capacity: usize,
    state: Mutex<CacheState<T>>,
}

struct CacheState<T> {
    /// Counts every use, to find the one used longest ago.
    clock: u64,
    /// Each region's slot and when it was last used.
    slots: HashMap<RegionKey, (u64, Slot<T>)>,
}

impl<T> Cache<T> {
    fn new(capacity: usize) -> Self {
        Self {
            capacity,
            state: Mutex::new(CacheState {
                clock: 0,
                slots: HashMap::new(),
            }),
        }
    }

    /// The value for `key`, built once with `build` if it isn't kept.
    /// Threads asking for the same key while it builds wait for that build
    /// (see [`Slot`]).
    fn get(
        &self,
        key: RegionKey,
        build: impl FnOnce() -> Result<T, WorldError>,
    ) -> Result<Arc<T>, WorldError> {
        // Find or make the slot, without holding the lock while building.
        let slot = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.clock += 1;
            let now = state.clock;
            if let Some((used, slot)) = state.slots.get_mut(&key) {
                *used = now;
                slot.clone()
            } else {
                let slot = Slot::default();
                state.slots.insert(key, (now, slot.clone()));
                if state.slots.len() > self.capacity {
                    let oldest = state
                        .slots
                        .iter()
                        .min_by_key(|(_, (used, _))| *used)
                        .map(|(k, _)| *k)
                        .expect("the cache isn't empty");
                    state.slots.remove(&oldest);
                }
                slot
            }
        };
        slot.get_or_init(|| build().map(Arc::new)).clone()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use glam::IVec2;

    use super::*;

    /// Key `i` of the test caches.
    fn key(i: i32) -> RegionKey {
        RegionKey(IVec2::new(i, 0))
    }

    #[test]
    fn other_threads_share_one_build_per_key() {
        // Eight threads ask for the same few keys at once; each key
        // is built once and all get that value.
        let cache = Cache::new(100);
        let builds = AtomicUsize::new(0);
        let got: Vec<Vec<u64>> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..8)
                .map(|t| {
                    let (cache, builds) = (&cache, &builds);
                    scope.spawn(move || {
                        (0..4)
                            .map(|i| {
                                let i = (i + t) % 4;
                                *cache
                                    .get(key(i), || {
                                        builds.fetch_add(1, Ordering::Relaxed);
                                        std::thread::sleep(Duration::from_millis(20));
                                        Ok(u64::from(i.unsigned_abs()) * 10)
                                    })
                                    .unwrap()
                            })
                            .collect()
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        assert_eq!(builds.load(Ordering::Relaxed), 4);
        for (t, values) in got.iter().enumerate() {
            for (i, &v) in values.iter().enumerate() {
                assert_eq!(v, ((i + t) % 4) as u64 * 10);
            }
        }
    }

    #[test]
    fn a_build_that_panics_lets_the_next_thread_build() {
        let cache: Cache<u64> = Cache::new(10);
        let first = std::thread::scope(|scope| {
            scope
                .spawn(|| cache.get(key(0), || panic!("the build fails")))
                .join()
        });
        assert!(first.is_err());
        assert_eq!(*cache.get(key(0), || Ok(7)).unwrap(), 7);
    }

    #[test]
    fn a_full_cache_drops_the_value_used_longest_ago() {
        let cache: Cache<i32> = Cache::new(2);
        let get = |i: i32, value: i32| *cache.get(key(i), || Ok(value)).unwrap();
        assert_eq!((get(0, 10), get(1, 11)), (10, 11));
        // Using the first again makes the second the older one.
        assert_eq!(get(0, 20), 10);
        assert_eq!(get(2, 12), 12);
        assert_eq!((get(0, 30), get(1, 31)), (10, 31));
    }
}
