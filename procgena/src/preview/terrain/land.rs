//! The Terrain editor shows the recipe being edited in the centre region.
//! All surrounding regions use the selected neighbour recipe.
use crate::regions::{Border, RegionMap};
use glam::DVec2;
use procgena_terrain::{
    BorderWarp, ElevationOptions, RegionGraph, RegionGraphOptions, RegionKey, TerrainOptions,
    lookup::{self, BlendSource, Warp},
};
use std::collections::BTreeSet;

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

/// Builds the preview regions with `warp` applied to their ground borders.
pub(in crate::preview) fn regions(warp: BorderWarp, seed: u32) -> Result<RegionGraph, String> {
    let options = RegionGraphOptions {
        warp,
        ..Default::default()
    };
    RegionGraph::new(options, seed).map_err(|e| e.to_string())
}

impl Land {
    pub fn new(
        warp: BorderWarp,
        seed: u32,
        inside: TerrainOptions,
        outside: TerrainOptions,
    ) -> Result<Self, String> {
        let graph = regions(warp, seed)?;
        let warp = Warp::new(seed, &warp).map_err(|e| e.to_string())?;
        let centre = lookup::region_on_ground(&graph, &warp, DVec2::ZERO)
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
        outline(self, self.centre)
    }
}

/// Traces region `key` and its neighbours in `land`, including any
/// disconnected patches.
pub(in crate::preview) fn outline(
    land: &impl BlendSource,
    key: RegionKey,
) -> Result<Outline, String> {
    let graph = land.graph();
    let options = graph.options();
    let warp = Warp::new(land.seed(), &options.warp).map_err(|e| e.to_string())?;

    // Bound the distance from the region's site before applying the warp.
    let site = graph.site(key);
    let widest =
        options.size * (3_f64.sqrt().recip() + options.jitter * std::f64::consts::FRAC_1_SQRT_2);
    let reach = DVec2::splat(3. * widest + warp.amplitude() + SPACING);

    // Neighbouring sites lie within twice that distance.
    let near = |k: RegionKey| graph.site(k).distance(site) <= 2. * widest + 1.;
    let map = RegionMap::new(graph, &warp, [site - reach, site + reach], SPACING, near);
    let own = map.pieces.iter().filter(|p| p.region == key);
    let area: f64 = own.map(|p| map.area(p)).sum();
    if area == 0. {
        return Err("Region beyond the graph".into());
    }

    // Keep only the centre region and its immediate neighbours.
    let (centre, others): (Vec<&Border>, Vec<&Border>) =
        map.borders.iter().partition(|b| b.touches(key));
    let mut held: BTreeSet<_> = centre.iter().flat_map(|b| b.regions).collect();
    held.remove(&key);
    let line = |b: &Border| b.line.to_vec();
    Ok(Outline {
        area_km2: area * 1e-6,
        centre: centre.into_iter().map(line).collect(),
        neighbours: held.len(),
        others: others
            .into_iter()
            .filter(|b| b.regions.iter().any(|k| held.contains(k)))
            .map(line)
            .collect(),
    })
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
#[derive(Clone)]
pub(in crate::preview) struct Outline {
    /// All border segments around the centre region.
    pub centre: Vec<Vec<DVec2>>,
    /// Number of distinct regions touching the centre region.
    pub neighbours: usize,
    /// All remaining borders of the centre region's neighbours.
    pub others: Vec<Vec<DVec2>>,
    /// Area of the centre region in square kilometres.
    pub area_km2: f64,
}
