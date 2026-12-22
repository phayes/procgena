//! The regions around the origin of a region graph, joined with rivers and
//! roads crossing their borders, for tests and examples that need real
//! region shapes.

#![allow(dead_code)]

use std::collections::BTreeSet;

use glam::DVec2;
use procgena_terrain::{
    Boundary, Convergence, Elevation, RegionGraph, RegionId, RegionKey, RegionSpec, StitchedWorld,
    Terrain, TerrainOptions, WorldTerrainOptions,
};

/// The region at the origin and every region on its edges and corners.
pub struct Patch {
    /// The regions, the one at the origin first, then the others by id.
    pub regions: Vec<RegionId>,
    /// The graph the regions come from.
    pub graph: RegionGraph,
    /// The elevation the regions stand on.
    pub elevation: Elevation,
    /// The regions' terrains, joined.
    pub world: StitchedWorld,
}

impl Patch {
    /// The patch of the region graph of `options`, with each region's
    /// terrain settings from `terrain`. The options' seed replaces their
    /// default seed.
    ///
    /// # Panics
    ///
    /// If any of the settings aren't valid.
    pub fn new(
        options: &WorldTerrainOptions,
        terrain: impl Fn(RegionId) -> TerrainOptions,
    ) -> Self {
        let graph = RegionGraph::new(options.regions, options.seed).expect("a valid region graph");
        let elevation =
            Elevation::new(options.elevation.clone(), options.seed).expect("a valid elevation");

        // The region at the origin, then those round it.
        let centre = graph.region_at(DVec2::ZERO);
        let around: BTreeSet<RegionId> = graph
            .region(centre)
            .corners
            .iter()
            .flat_map(|corner| corner.incident.iter().copied())
            .filter(|&region| region != centre.id())
            .collect();
        let regions: Vec<RegionId> = std::iter::once(centre.id()).chain(around).collect();

        let specs = regions
            .iter()
            .map(|&id| {
                let Boundary::Polygon(polygon) = graph.region(RegionKey::from_id(id)).boundary
                else {
                    unreachable!("regions of a graph are polygons")
                };
                let mut options_of = terrain(id);
                options_of.default_seed = options.seed;
                RegionSpec {
                    id,
                    polygon,
                    options: options_of,
                }
            })
            .collect();
        let world = StitchedWorld::build(specs, &Convergence::default(), &elevation)
            .expect("the patch builds")
            .with_scale(options.scale);
        Self {
            regions,
            graph,
            elevation,
            world,
        }
    }

    /// The terrain of `region`.
    ///
    /// # Panics
    ///
    /// If the region isn't in the patch.
    pub fn terrain(&self, region: RegionId) -> &Terrain {
        self.world
            .terrains()
            .iter()
            .find(|terrain| terrain.region().id == region)
            .unwrap_or_else(|| panic!("region {} isn't in the patch", region.0))
    }

    /// The terrain of the region at the origin.
    pub fn centre(&self) -> &Terrain {
        self.terrain(self.regions[0])
    }

    /// The site of `region`: the point its region is built around.
    pub fn site(&self, region: RegionId) -> DVec2 {
        self.graph.site(RegionKey::from_id(region))
    }
}
