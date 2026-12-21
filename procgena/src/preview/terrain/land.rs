//! The Terrain editor shows the recipe being edited in the centre region.
//! All surrounding regions use the selected neighbour recipe.
use super::area_km2;
use glam::DVec2;
use procgena_terrain::{
    Boundary, ElevationOptions, Region, RegionGraph, RegionKey, TerrainOptions,
    lookup::{self, BlendSource, Warp},
};

/// Maximum distance in metres between border samples before the border bends.
const SPACING: f64 = 25.;

pub(super) struct Land {
    graph: RegionGraph,
    seed: u32,
    elevation: ElevationOptions,
    /// The region containing the world origin (0, 0).
    centre: RegionKey,
    /// Terrain settings for the centre region.
    pub inside: TerrainOptions,
    /// Terrain settings shared by all other regions.
    pub outside: TerrainOptions,
}

impl Land {
    pub fn new(seed: u32, inside: TerrainOptions, outside: TerrainOptions) -> Result<Self, String> {
        let graph = RegionGraph::new(Default::default(), seed).map_err(|e| e.to_string())?;
        let warp = Warp::new(seed, &graph.options().warp).map_err(|e| e.to_string())?;
        let centre = lookup::owner(&graph, warp.displacement(DVec2::ZERO))
            .ok_or("No region at the world origin")?;
        Ok(Self {
            graph,
            seed,
            elevation: ElevationOptions::default(),
            centre,
            inside,
            outside,
        })
    }

    pub fn outline(&self) -> Result<Outline, String> {
        let warp = Warp::new(self.seed, &self.graph.options().warp).map_err(|e| e.to_string())?;
        let trace = |key| {
            lookup::outline(&self.graph, &warp, key, SPACING).ok_or("Region beyond the graph")
        };
        let centre = trace(self.centre)?;

        // Skip borders already drawn for the centre region or an earlier neighbour.
        let ring: Vec<_> = centre.iter().map(|side| side.neighbour).collect();
        let mut others = Vec::new();
        for (i, &key) in ring.iter().enumerate() {
            let traced = &ring[..i];
            others.extend(
                trace(key)?
                    .into_iter()
                    .filter(|side| {
                        side.neighbour != self.centre && !traced.contains(&side.neighbour)
                    })
                    .map(|side| side.line),
            );
        }

        let centre: Vec<_> = centre.into_iter().map(|side| side.line).collect();
        Ok(Outline {
            area_km2: area_km2(&centre.concat()),
            centre,
            others,
        })
    }
}

impl BlendSource for Land {
    fn graph(&self) -> &RegionGraph {
        &self.graph
    }

    fn seed(&self) -> u32 {
        self.seed
    }

    fn elevation(&self) -> &ElevationOptions {
        &self.elevation
    }

    fn terrain(&self, key: RegionKey) -> Result<TerrainOptions, String> {
        Ok(if key == self.centre {
            self.inside.clone()
        } else {
            self.outside.clone()
        })
    }

    fn max_blend(&self) -> f64 {
        self.inside.edges.blend.max(self.outside.edges.blend).into()
    }
}

/// Borders to draw in the preview, with each shared border listed once.
/// Each line is a sequence of (x, z) points in world metres.
pub(super) struct Outline {
    /// The sides of the centre region.
    pub centre: Vec<Vec<DVec2>>,
    /// All remaining borders of the centre region's neighbours.
    pub others: Vec<Vec<DVec2>>,
    /// Area of the centre region in square kilometres.
    pub area_km2: f64,
}

impl Outline {
    /// Traces a single Biome region without its neighbours.
    pub fn standalone(region: &Region) -> Result<Self, String> {
        let Boundary::Polygon(points) = &region.boundary else {
            return Err("Expected a finite world region".into());
        };
        Ok(Self {
            centre: region.edges.iter().map(|e| e.polyline.clone()).collect(),
            others: Vec::new(),
            area_km2: area_km2(points),
        })
    }
}
