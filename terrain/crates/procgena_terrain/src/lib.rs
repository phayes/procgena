//! # procgena_terrain
//!
//! Procedural terrain for regions of a larger world. Each region gets one
//! terrain type (plains, hills, mountains and so on), and neighbouring
//! regions join without seams, whatever types they are: both meet at
//! exactly the same height along their shared border, though the slope may
//! change across it. Past the border each
//! region's ground is its own, so readings that look around a point near
//! a border, such as curvature and shape labels, can differ a little from
//! side to side.
//!
//! This is an early version. It makes ground heights, joins regions, and
//! cuts in rivers, ponds and roads, including rivers and roads that cross
//! from one region into the next. [`ChunkSelection`] selects draw levels.
//! `procgena_terrain_gpu` samples fields and builds meshes from these plans.
//! The `reference` feature exposes the CPU grid and TIN comparison tools.
//! Rivers and roads are planned only
//! for regions with a polygon boundary.
//!
//! ## Rivers and roads across borders
//!
//! An offer also lists the terrain's own rivers that reach the border, and
//! where it would like roads to cross. Negotiation turns these into agreed
//! crossings ([`Port`]) only where they work for both sides: a river must
//! flow downhill into gently falling ground, and a road must be able to
//! reach both sides' own ground within its grade. Both terrains carve the
//! same short piece of river or road across the border at each crossing. A
//! river flowing in ends in a pond or joins one of the receiving terrain's
//! rivers.
//!
//! ## How regions join
//!
//! 1. Neighbouring terrains agree what their ground should be like where
//!    they meet, and how steep their roads may be: each states its
//!    [`relief_amplitude`](TerrainGenerator::relief_amplitude),
//!    [`relief_target`] picks one amplitude per edge and corner, and the
//!    road grades are the steepest of the terrains meeting there
//!    ([`RoadGrades::steepest`]).
//!    [`with_edge_targets`](TerrainGenerator::with_edge_targets) makes
//!    each terrain's relief and road grades fade towards these near its
//!    borders, as the world's [`Convergence`] says, and works out from the
//!    neighbours' settings the height profile it shares with each of them
//!    along their edge ([`TerrainGenerator::border`]). Both terrains on an
//!    edge work out the same profile. An edge between two terrains with the
//!    same relief (see [`same_relief`](TerrainGenerator::same_relief))
//!    needs no target unless a terrain with other relief is near.
//! 2. Each region's [`TerrainGenerator`] makes an [`EdgeOffer`] for every
//!    border it shares. An offer depends only on the terrain making it.
//! 3. [`negotiate`] turns both offers into each edge's river and road
//!    crossings. It gives the same result whichever side calls it.
//! 4. [`TerrainGenerator::build`] binds the generator to its region. The
//!    resulting [`Terrain`] meets each edge's profile exactly on the edge
//!    and gives way to its own ground beside it, so heights match across
//!    every border.
//!
//! [`WorldTerrain`] does all four steps for an endless world of regions,
//! building each region's terrain when it is first asked for.
//! [`StitchedWorld`] does them for regions given as polygons:
//!
//! The built-in terrain recipes are files in procgena's assets folder; read
//! them through a recipe library:
//!
//! ```
//! use glam::DVec2;
//! use procgena_core::library::{Library, assets_dir};
//! use procgena_terrain::{
//!     Convergence, Elevation, HeightField, RegionId, RegionSpec, StitchedWorld, TerrainRecipe,
//! };
//!
//! let mut library = Library::new();
//! library.register::<TerrainRecipe>();
//! library.load_assets(&assets_dir())?;
//! let options = |key: &str| library.resolve::<TerrainRecipe>(key).map(|r| r.terrain.clone());
//!
//! let west = vec![DVec2::new(-500.0, -500.0), DVec2::new(0.0, -500.0), DVec2::new(0.0, 500.0), DVec2::new(-500.0, 500.0)];
//! let east = vec![DVec2::new(0.0, -500.0), DVec2::new(500.0, -500.0), DVec2::new(500.0, 500.0), DVec2::new(0.0, 500.0)];
//! let world = StitchedWorld::build(vec![
//!     RegionSpec { id: RegionId(1), polygon: west, options: options("plains")? },
//!     RegionSpec { id: RegionId(2), polygon: east, options: options("mountains")? },
//! ], &Convergence::default(), &Elevation::flat())?;
//!
//! // Both sides meet at the same height on their shared border.
//! let on_border = DVec2::new(0.0, 120.0);
//! let [plains, mountains] = [&world.terrains()[0], &world.terrains()[1]];
//! assert!((plains.height(on_border) - mountains.height(on_border)).abs() < 1e-3);
//! assert!(world.height(DVec2::new(250.0, 0.0)).is_finite());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! ## Blended borders
//!
//! In a World with blended borders, each region's terrain fades into its
//! neighbours. Set [`EdgeOptions::blend`] to control how far the terrain
//! extends across a border. Where just two regions meet, they contribute
//! equally at the border.
//!
//! Use [`lookup`] to find each region's share at a point. To sample the
//! resulting ground heights on the GPU, use `procgena_terrain_gpu`.
//!
//! ## Units and coordinates
//!
//! Lengths and heights are in metres. The ground lies in the x–z plane with
//! y up. World positions are `f64`, so the terrain stays exact far from the
//! origin. GPU surveys accept regular grids and arbitrary positions.
//!
//! Everything here runs on the calling thread: the crate starts no threads
//! of its own.

mod border;
mod calibration;
mod carve;
mod chunk;
mod chunk_levels;
mod converge;
// Measurements only, for now: see the module's own documentation.
#[cfg(test)]
mod drainage;
mod elevation;
mod feature;
pub mod field;
pub mod fixtures;
mod graph;
mod grid;
mod gully;
mod hash;
mod label;
pub mod lookup;
mod measure;
mod noise;
mod options;
mod plan;
mod ports;
mod recipes;
mod region;
mod relief;
mod river;
mod road;
mod scale;
mod seam;
mod stitch;
mod terrain;
#[cfg(test)]
mod test_library;
pub mod tin;
mod warp;
mod world;

pub use carve::{FeatureKind, FeatureLine, PoiKind, PointOfInterest, Pond, RoadTags};
pub use chunk::{
    CHUNK_CELLS, CHUNK_SIZE, ChunkBlend, ChunkCorner, ChunkDetail, ChunkFeature, ChunkFeatureShape,
    ChunkKey, ChunkMesh, ChunkSelection, ChunkSelectionError, ChunkSide, ChunkSource,
    MAX_CHUNK_LEVEL, SurfacePoint, Transitions, WaterMesh, chunk_levels,
};
#[cfg(feature = "reference")]
pub use chunk::{ChunkError, ChunkSamples};
pub use chunk_levels::{ChunkLevel, ChunkLevels, ChunkLevelsError};
pub use converge::{
    BorderTarget, Convergence, DEFAULT_RELIEF_MEETING, EdgeTarget, relief_meeting_is_valid,
    relief_target,
};
pub use elevation::{Elevation, ElevationError, ElevationOptions, HeightBump};
pub use feature::{FeatureId, FeatureLevel, FeatureShape, FeatureTier, TerrainFeature, TierLevels};
pub use graph::{
    EdgePolicy, MAX_JITTER, MAX_SIZE, MIN_EDGE, RegionGraph, RegionGraphError, RegionGraphOptions,
    RegionKey,
};
pub use hash::region_local_seed;
pub use label::{
    BANK_HEIGHT, BANK_WIDTH, CLIFF_SLOPE, Flags, Labels, Landform, SHAPE_AXIS_RATIO,
    SHAPE_CURVATURE, SHAPE_STEP, STEEP_SLOPE, WET_HEIGHT,
};
pub use measure::{CURVATURE_STEP, MEASURE_REACH, Measures, SampleDetail, WATER_HEIGHT_REACH};
pub use noise::MAX_OCTAVES;
pub use options::{
    BaseOptions, EdgeOptions, FeatureOptions, MAX_BLEND, MAX_EROSION, MAX_HEIGHT, MAX_MARGIN,
    MAX_RIVER_DENSITY, MAX_ROAD_CROSSFALL, MAX_ROAD_RADIUS, MAX_ROAD_SHOULDER, MAX_ROAD_SIDE_SLOPE,
    MAX_WAVELENGTH, MIN_BLEND, MountainLayer, NoiseLayer, OptionsError, RiverOptions, RoadGrades,
    RoadOptions, TerrainOptions,
};
pub use ports::{
    FEATURE_CLEARANCE, INNER_DEPTHS, MAX_PORT_WIDTH, Port, PortKind, PortWish, Side, inner_depth,
};
pub use recipes::TerrainRecipe;
pub use road::{
    Alignment, AlignmentPiece, BreaklineKind, Earthwork, JunctionFootprint, RiverCrossing,
    RoadBreakline, RoadEarthworks, RoadId, RoadNetwork, RoadNode, RoadNodeId, RoadNodeKind,
    RoadQuality, RoadSegment, RoadStation, RouteStats, SectionShape, SegmentEarthworks,
    SideSection, StationSection, road_quality,
};
/// The text of `terrain.meta.yml`: each Terrain setting's label,
/// description and range, for tools that edit Terrain recipes. Read it with
/// [`KindMeta::parse`](procgena_core::meta::KindMeta::parse).
pub const TERRAIN_META: &str = include_str!("terrain.meta.yml");
pub use border::BorderProfile;
pub use procgena_core::recipe::RecipeFileError;
pub use region::{
    Boundary, CornerId, EdgeId, Region, RegionCorner, RegionEdge, RegionError, RegionId, corner_id,
};
pub use scale::WorldScale;
pub use seam::{
    EDGE_STEP, EdgeAgreement, EdgeOffer, EdgeSample, SeamError, negotiate, sample_count,
};
pub use stitch::{RegionSpec, StitchError, StitchedWorld};
#[cfg(feature = "reference")]
pub use terrain::HeightTile;
pub use terrain::{
    HeightField, LabelField, RiverTrace, Terrain, TerrainError, TerrainGenerator, TerrainSample,
};
pub use warp::{BorderWarp, BorderWarpError, MIN_WARP_WAVELENGTH, warp_borders};
pub use world::{
    DEFAULT_CACHE, ProgressHook, RegionProgress, RegionStage, TerrainSource, WorldError,
    WorldTerrain, WorldTerrainOptions,
};
