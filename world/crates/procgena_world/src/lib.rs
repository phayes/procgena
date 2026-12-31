//! # procgena_world
//!
//! A World is the whole map: the plane split into regions, each region
//! filled by its own Biome, all standing on land that joins without seams
//! at the borders. Two seeds fix everything in it: the project's base seed,
//! which it shares with other Worlds, and its own.
//!
//! [`WorldOptions`] set the World's own seed, its scale, how it is split into
//! regions, the world elevation E, and how each region's Biome is chosen:
//! smooth selector fields (ruggedness and moisture) read with E at each
//! region, rules that turn those values into Biomes or, optionally,
//! [weighted selection](BiomeSelectionOptions) that draws Biomes by how
//! well they suit the fields and their neighbours, and pins that set a
//! region's Biome by hand. [`WorldRecipe`] has ready-made settings for
//! archipelagos, drylands and headlands, plus five scale classes.
//!
//! World selection returns a Biome recipe for each region. Sample its
//! ground through [`World::terrain`] and evaluate the Biome's Ecotope rules
//! separately for a bounded placement request.
//!
//! ```
//! use glam::DVec2;
//! use procgena_biome::{BiomeFile, BiomeRecipe};
//! use procgena_core::DEFAULT_BASE_SEED;
//! use procgena_core::library::{Library, assets_dir};
//! use procgena_world::{World, WorldRecipe};
//!
//! // A library of the built-in Worlds and Biomes and every recipe they
//! // name, read from the folder of built-in assets.
//! let mut library = Library::new();
//! procgena_biome::register(&mut library)
//!     .register::<BiomeFile>()
//!     .register::<WorldRecipe>();
//! library.load_assets(&assets_dir())?;
//!
//! let biomes = BiomeRecipe::built_in(&library)?;
//! let medium = library.resolve::<WorldRecipe>("medium")?;
//! let world = World::with_biomes(medium.world.clone(), biomes, DEFAULT_BASE_SEED)?;
//! let p = DVec2::new(500.0, 2500.0);
//! let biome = world.biome_at(p);
//! println!("{} on E = {} m", biome.recipe.name, biome.fields.elevation);
//! // `world.terrain()` is the land: pass it to `procgena_terrain_gpu` to sample it.
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod options;
mod recipes;
mod selection;
mod world;

pub use options::{
    BIOME_SELECTION_VERSION, BiomeCompatibility, BiomePin, BiomeRule, BiomeRules,
    BiomeSelectionOptions, BiomeSuitability, CompatibilityPair, FieldPreference, FieldRange,
    GroundMesh, GroundMeshLevel, MAX_ITERATIONS, SelectionError, SelectorField, SelectorFields,
    WorldOptions, WorldOptionsError, WorldScale,
};
pub use recipes::WorldRecipe;

/// The text of `world.meta.yml`: each World setting's label, description
/// and range, for tools that edit World recipes. Read it with
/// [`KindMeta::parse`](procgena_core::meta::KindMeta::parse).
pub const WORLD_META: &str = include_str!("world.meta.yml");
pub use world::{FieldValues, RegionBiome, World, WorldError};
