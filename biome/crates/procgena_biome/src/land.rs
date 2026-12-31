//! A World's regions seen as one stretch of blended ground, with every
//! region's cover on it.
use crate::ecotope::{check_area, halo};
use crate::gpu::{SharedBlends, Surface};
use crate::{
    Biome, CachedFootprints, CoverBorders, CoverageOffer, EcotopeError, EcotopePlacement,
    PlacementInput,
    coverage::{place_resolved, transitions},
};
use glam::DVec2;
use procgena_core::{FlatGround, WorldSeeds};
use procgena_terrain::{
    ElevationOptions, RegionGraph, RegionKey, TerrainOptions, WorldScale,
    cover_map::CoverMap,
    lookup::{self, BlendSource, CoverPatches, CoverSource, Warp},
};
use std::sync::Arc;

/// The farthest a request looks beyond its area for copies that matter, in
/// metres. Biomes that need more can't be placed together.
const WIDEST_MARGIN: f64 = 4096.;

/// Looks up the Biome of a region.
type Biomes = dyn Fn(RegionKey) -> Result<Arc<Biome>, String> + Send + Sync;

/// A World in which neighbouring Biomes blend into each other, both their
/// ground and what grows on it.
///
/// The ground passes smoothly from one Biome's Terrain to the next. The cover
/// changes in patches: near a border each spot belongs to one region, and
/// only that region's Biome grows there. How far the two reach into each
/// other is set by each Biome's [`borders`](Biome::borders).
///
/// Cover follows more irregular borders than terrain, so a neighbour's
/// plants can grow on this region's ground.
///
/// This ground has no rivers or roads, so no Ecotope rule sees any.
#[derive(Clone)]
pub struct BlendedLand {
    graph: Arc<RegionGraph>,
    warp: Warp,
    seeds: WorldSeeds,
    elevation: ElevationOptions,
    scale: WorldScale,
    biomes: Arc<Biomes>,
    /// Optional GPU cache of placement densities shared by this World and its
    /// clones.
    blends: Option<Arc<SharedBlends>>,
    /// Cover regions before patch mixing.
    map: Arc<CoverMap>,
}

impl BlendedLand {
    /// Makes a World from `seeds` on the regions of `graph`, which must be
    /// made with the same World seed. `biomes` gives the Biome of each
    /// region. It is called often and from several threads, and must always
    /// give a region the same Biome.
    ///
    /// If several Biomes share recipes, size their pools together first: see
    /// [`PoolSizes`](crate::PoolSizes).
    ///
    /// # Errors
    ///
    /// If the graph's border warp is out of range.
    pub fn new(
        graph: RegionGraph,
        seeds: WorldSeeds,
        elevation: ElevationOptions,
        biomes: impl Fn(RegionKey) -> Result<Arc<Biome>, String> + Send + Sync + 'static,
    ) -> Result<Self, String> {
        Ok(Self {
            warp: Warp::new(seeds.world, &graph.options().warp).map_err(|e| e.to_string())?,
            map: Arc::new(CoverMap::new(&graph, seeds.world)),
            graph: Arc::new(graph),
            seeds,
            elevation,
            scale: WorldScale::default(),
            biomes: Arc::new(biomes),
            blends: None,
        })
    }

    /// The seeds given to [`new`](Self::new).
    pub fn seeds(&self) -> WorldSeeds {
        self.seeds
    }

    /// Stretches the landscape by `scale` and turns off [ground
    /// sharing](Self::with_shared_ground).
    pub fn with_scale(mut self, scale: WorldScale) -> Self {
        self.scale = scale;
        self.blends = None;
        self
    }

    /// Speeds up placement across neighbouring areas by reusing work on the
    /// GPU. Sharing leaves the resulting instances unchanged.
    ///
    /// To blend placement across landform boundaries, each rule uses points on
    /// a grid fixed to the World. At each point, called a node, the surrounding
    /// landforms help determine how densely to place plants or stones.
    /// Neighbouring areas often need the same nodes.
    ///
    /// The GPU keeps squares of these densities in a cache that uses up to
    /// about 70 MB. Clones share the cache across threads. Dropping the last
    /// clone releases it.
    ///
    /// Call this last. Both [`with_scale`](Self::with_scale) and
    /// [`with_biomes`](Self::with_biomes) turn sharing off.
    ///
    /// Skip this for a single area. Sampling whole squares takes extra time
    /// when no later request will reuse them.
    ///
    /// Never start placement on this same World from a Biome lookup or a GPU
    /// callback. The two operations can wait for each other forever.
    pub fn with_shared_ground(mut self) -> Self {
        self.blends = Some(Arc::default());
        self
    }

    pub(crate) fn blends(&self) -> Option<&SharedBlends> {
        self.blends.as_deref()
    }

    /// Returns a World with the same regions and a new Biome lookup. For
    /// example, you can omit layers from each Biome. The ground and patches
    /// stay the same if you keep each Biome’s Terrain and
    /// [`borders`](Biome::borders) unchanged.
    ///
    /// This turns sharing off for the returned World. Call
    /// [`with_shared_ground`](Self::with_shared_ground) on it to share ground
    /// again.
    pub fn with_biomes(
        &self,
        biomes: impl Fn(RegionKey) -> Result<Arc<Biome>, String> + Send + Sync + 'static,
    ) -> Self {
        Self {
            biomes: Arc::new(biomes),
            // New Biomes can change the ground under the cached nodes.
            blends: None,
            ..self.clone()
        }
    }

    /// The Biome of region `key`.
    ///
    /// # Errors
    ///
    /// The error of the function the World was made with.
    pub fn biome(&self, key: RegionKey) -> Result<Arc<Biome>, String> {
        (self.biomes)(key)
    }

    /// Returns the ground region at `p`, or `None` outside the graph.
    /// A neighbouring region may supply the cover there. See
    /// [`cover_region_at`](Self::cover_region_at).
    pub fn region_at(&self, p: DVec2) -> Option<RegionKey> {
        lookup::region_on_ground(&self.graph, &self.warp, p)
    }

    /// Returns the cover region at `p` before neighbours mix in patches,
    /// or `None` outside the graph. Each region forms one connected area
    /// on this map.
    pub fn cover_region_at(&self, p: DVec2) -> Option<RegionKey> {
        self.map.owner(p).ok()
    }

    /// Lists regions that could supply cover within `radius` metres of
    /// `centre`, sorted by key. Some may supply no cover there.
    ///
    /// # Errors
    ///
    /// Fails if the radius is negative or NaN, the search is too large or
    /// extends outside the graph, or a region lacks a valid Biome.
    pub fn regions_near(&self, centre: DVec2, radius: f64) -> Result<Vec<RegionKey>, String> {
        if radius.is_nan() || radius < 0. {
            return Err(format!("Can't look up the regions within {radius} m"));
        }
        let near = self
            .map
            .cover_near(self, centre - radius, centre + radius)?;
        Ok(near.into_iter().map(|(key, _)| key).collect())
    }

    /// Places the cover of every Biome that grows in the area of `request`.
    ///
    /// Layers are placed in order of priority whichever Biome they belong to,
    /// and no copy overlaps the footprint of an earlier one. Only layers of
    /// one Biome keep their usual spacing: where the patches of two Biomes
    /// meet, their plants can stand closer than either spaces its own.
    ///
    /// The World supplies the ground and the seeds; those in the request are
    /// ignored. The same copy comes back whatever area is asked for.
    ///
    /// # Errors
    ///
    /// If the area is too large or lies beyond the graph, a Biome in it is
    /// invalid, copies in it depend on others more than 4 km away, or there
    /// is no GPU to place with.
    pub fn place(&self, request: PlacementInput<'_>) -> Result<EcotopePlacement, EcotopeError> {
        self.place_cached(request, None)
    }

    /// As [`place`](Self::place), but keeps clear of the `cached` footprints
    /// too. Use it to place the cover after the solid layers.
    ///
    /// # Errors
    ///
    /// As for [`place`](Self::place), and if there are `cached` footprints and
    /// a Biome in the area has a solid layer.
    pub fn place_cached(
        &self,
        request: PlacementInput<'_>,
        cached: Option<&CachedFootprints>,
    ) -> Result<EcotopePlacement, EcotopeError> {
        check_area(&request.area)?;

        // A solid copy just outside the area can hold back one inside it, and
        // may itself be held back by one further out. Regions found on the way
        // widen the search only if they bring a new priority or larger sizes.
        let radius = 0.5 * request.area.size.as_dvec2().length();
        let mut regions = self.regions_near(request.area.centre, radius)?;
        let biomes = loop {
            let biomes = self.biomes_of(&regions)?;
            let ecotopes = || {
                let rules = biomes.iter().flat_map(|(_, biome)| &biome.ecotope_rules);
                rules.map(|rule| &rule.ecotope)
            };
            ecotopes().try_for_each(|ecotope| ecotope.validate())?;
            let layers = ecotopes().flat_map(|ecotope| ecotope.layers.values());
            let margin = std::f64::consts::SQRT_2 * halo(layers);
            if margin > WIDEST_MARGIN {
                return Err(format!(
                    "The layers around the area depend on copies up to {margin:.0} m away. \
                     Reduce their spacing or radius, or give more of them the same priority"
                ));
            }
            let wider = self.regions_near(request.area.centre, radius + margin)?;
            if wider == regions {
                break biomes;
            }
            regions = wider;
        };

        let offers = offers(&biomes);
        let fields = transitions(&offers)?;
        let request = PlacementInput {
            ground: &FlatGround,
            seeds: self.seeds,
            ..request
        };
        let surface = Surface::Blended(self, &fields);
        let placed = place_resolved(&offers, request, surface, None, cached);

        // The GPU may have left a square incomplete. Recompute it on the next
        // request.
        if placed.is_err()
            && let Some(blends) = self.blends()
        {
            blends.clear();
        }
        placed
    }

    /// The Biomes of `regions`, in the same order.
    pub(crate) fn biomes_of(
        &self,
        regions: &[RegionKey],
    ) -> Result<Vec<(RegionKey, Arc<Biome>)>, String> {
        regions
            .iter()
            .map(|&key| Ok((key, self.biome(key)?)))
            .collect()
    }
}

/// The offers of every one of `biomes`.
pub(crate) fn offers(biomes: &[(RegionKey, Arc<Biome>)]) -> Vec<CoverageOffer<'_>> {
    biomes
        .iter()
        .flat_map(|(key, biome)| biome.offers(key.id()))
        .collect()
}

impl BlendSource for BlendedLand {
    fn graph(&self) -> &RegionGraph {
        &self.graph
    }

    fn seed(&self) -> u32 {
        self.seeds.world
    }

    fn elevation(&self) -> &ElevationOptions {
        &self.elevation
    }

    fn terrain(&self, key: RegionKey) -> Result<TerrainOptions, String> {
        Ok(self.biome(key)?.terrain_options(self.seeds.world))
    }

    fn scale(&self) -> WorldScale {
        self.scale
    }
}

impl CoverSource for BlendedLand {
    fn cover(&self, key: RegionKey) -> Result<CoverPatches, String> {
        let borders = self.biome(key)?.borders;
        borders.validate()?;
        Ok(CoverPatches {
            width: borders.blend_metres.into(),
            wavelength: borders.patch_metres.into(),
        })
    }

    fn max_cover(&self) -> f64 {
        CoverBorders::MOST.into()
    }

    fn cover_map(&self) -> &CoverMap {
        &self.map
    }
}
