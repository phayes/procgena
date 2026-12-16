//! # procgena_biome
//!
//! A Biome is one region of the world with one climate and character, such
//! as "temperate forest" or "alpine". It holds exactly one Terrain, the
//! ground of its region, and rules for which Ecotopes grow on which kind of
//! ground.
//!
//! [`Biome::build`] builds the ground. [`Biome::place`] reads its tags,
//! blends neighbouring landforms and places the selected Ecotopes together.
//! [`BiomeFile`] reads `.biome.yml` settings through the preset registry.
//! For custom surfaces and borders, pass [`Biome::offers`] and canonical
//! terrain labels to [`place_coverage`].
//!
//! # Ecotopes
//!
//! An [`Ecotope`] is one kind of ground cover, such as "pine forest floor":
//! keyed layers place asset instances on a shared ground in priority order.
//!
//! ```
//! use glam::{DVec2, Vec2};
//! use procgena_biome::EcotopePreset;
//! use procgena_core::FlatGround;
//! use procgena_biome::{PlacementArea, PlacementInput};
//!
//! let preset = EcotopePreset::pine_forest_floor();
//! let ground = FlatGround;
//! let area = PlacementArea::new(DVec2::ZERO, Vec2::splat(20.0));
//! let input = PlacementInput::new(&ground, area, preset.ecotope.default_seed);
//! let placed = preset.ecotope.place(&input)?;
//! for layer in placed.layers() {
//!     println!("{}: {} copies", layer.key(), layer.copies().len());
//! }
//! # Ok::<(), procgena_biome::EcotopeError>(())
//! ```
//!
//! ```
//! use procgena_biome::{BiomePreset, PlacementArea, PlacementInput};
//! use procgena_terrain::{Boundary, Region, RegionId};
//! use glam::DVec2;
//!
//! let preset = BiomePreset::named("pine_glade").expect("built-in preset");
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
//! let terrain = preset.biome.build(preset.default_seed, region, &[])?;
//! let area = PlacementArea::new(DVec2::splat(500.), glam::Vec2::splat(24.));
//! let request = PlacementInput::new(&terrain, area, preset.default_seed);
//! let placed = preset.biome.place(&terrain, request)?;
//! assert!(placed.layers().len() >= 2);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod biome;
mod coverage;
mod ecotope;
mod file;
mod presets;

pub use biome::{BIOME_SEED_ROLE, Biome, BiomeError, BiomeTerrain, biome_seed};
pub use coverage::*;
pub use ecotope::*;
pub use file::{BiomeFile, BiomeOptions, EcotopeSource, RuleOptions};
pub use presets::BiomePreset;
