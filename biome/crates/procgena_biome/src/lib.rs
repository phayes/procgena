//! # procgena_biome
//!
//! A Biome is one region of the world with one climate and character, such
//! as "temperate forest" or "alpine". It holds exactly one Terrain, the
//! ground of its region, and rules for which Ecotopes grow on which kind of
//! ground.
//!
//! [`Biome::build`] builds the ground. [`Biome::place`] reads its tags,
//! blends neighbouring landforms and places the selected Ecotopes together.
//! [`BiomeFile`] reads `.biome.yml` settings through the recipe library.
//! [`BlendedLand`] places the Biomes of many regions, which blend into each
//! other where they meet. For custom surfaces and borders, pass [`Biome::offers`] and canonical
//! terrain labels to [`place_coverage`].
//!
//! # Ecotopes
//!
//! An [`Ecotope`] is one kind of ground cover, such as "pine forest floor":
//! keyed layers place asset instances on a shared ground in priority order.
//!
//! ```
//! use glam::{DVec2, Vec2};
//! use procgena_biome::EcotopeRecipe;
//! use procgena_core::FlatGround;
//! use procgena_biome::{PlacementArea, PlacementInput};
//! use procgena_core::library::{Library, assets_dir};
//!
//! // A library of the built-in recipes, and every kind an Ecotope names.
//! let mut library = Library::new();
//! procgena_biome::register(&mut library);
//! library.load_assets(&assets_dir())?;
//!
//! let recipe = library.resolve::<EcotopeRecipe>("pine_forest_floor")?;
//! let ground = FlatGround;
//! let area = PlacementArea::new(DVec2::ZERO, Vec2::splat(20.0));
//! let input = PlacementInput::new(&ground, area, recipe.ecotope.default_seed);
//! let placed = recipe.ecotope.place(&input)?;
//! for layer in placed.layers() {
//!     println!("{}: {} copies", layer.key(), layer.copies().len());
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! ```
//! use procgena_biome::{BiomeFile, BiomeRecipe, PlacementArea, PlacementInput};
//! use procgena_core::WorldSeeds;
//! use procgena_core::library::{Library, assets_dir};
//! use procgena_terrain::{Boundary, Region, RegionId};
//! use glam::DVec2;
//!
//! // A library of the built-in recipes, Biomes included.
//! let mut library = Library::new();
//! procgena_biome::register(&mut library).register::<BiomeFile>();
//! library.load_assets(&assets_dir())?;
//! let recipe = BiomeRecipe::find(&library, "pine_glade")?;
//!
//! // A square region with no neighbours.
//! let region = Region {
//!     id: RegionId(1),
//!     boundary: Boundary::Polygon(vec![
//!         DVec2::new(0.0, 0.0),
//!         DVec2::new(1000.0, 0.0),
//!         DVec2::new(1000.0, 1000.0),
//!         DVec2::new(0.0, 1000.0),
//!     ]),
//!     edges: Vec::new(),
//!     corners: Vec::new(),
//! };
//! let seeds = WorldSeeds::new(recipe.default_seed);
//! let terrain = recipe.biome.build(seeds.world, region, &[])?;
//! let area = PlacementArea::new(DVec2::splat(500.), glam::Vec2::splat(24.));
//! let request = PlacementInput::new(&terrain, area, recipe.default_seed);
//! let placed = recipe.biome.place(&terrain, request)?;
//! assert!(placed.layers().len() >= 2);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod biome;
mod coverage;
mod ecotope;
mod file;
mod gpu;
mod land;
mod library;
mod recipes;

pub use biome::{Biome, BiomeError, BiomeTerrain, CoverBorders};
pub use coverage::*;
pub use ecotope::*;
pub use file::{BiomeFile, BiomeOptions, EcotopeSource, RuleOptions};
pub use gpu::{SurveyCoverage, SurveyGrid, set_placement_device};
pub use land::BlendedLand;
pub use library::register;
pub use procgena_specimen::gpu::Compute;
pub use recipes::{BiomeRecipe, BuiltInBiomesError};
