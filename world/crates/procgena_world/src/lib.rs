//! # procgena_world
//!
//! A World is the whole map: the plane split into regions, each region
//! filled by its own Biome, all standing on land that joins without seams
//! at the borders. One World seed fixes everything in it.
//!
//! [`WorldOptions`] set the World's seed, its scale, how it is split into
//! regions, the world elevation E, and how each region's Biome is chosen:
//! smooth selector fields (ruggedness and moisture) read with E at each
//! region, rules that turn those values into Biomes or, optionally,
//! [weighted selection](BiomeSelectionOptions) that draws Biomes by how
//! well they suit the fields and their neighbours, and pins that set a
//! region's Biome by hand. [`WorldPreset`] has ready-made settings for
//! archipelagos, drylands and headlands, plus five scale classes.
//!
//! World selection returns a Biome preset for each region. Build its
//! ground through [`World::terrain`] and evaluate the Biome's Ecotope rules
//! separately for a bounded placement request.
//!
//! ```
//! use glam::DVec2;
//! use procgena_world::{World, WorldPreset};
//!
//! let world = World::new(WorldPreset::medium().world.clone())?;
//! let p = DVec2::new(500.0, 2500.0);
//! let biome = world.biome_at(p);
//! println!("{} (seed {}) on E = {} m", biome.preset.name, biome.seed, biome.fields.elevation);
//! // `world.terrain()` builds the land of a region when it is first asked for.
//! # Ok::<(), procgena_world::WorldError>(())
//! ```

mod options;
mod presets;
mod selection;
mod world;

pub use options::{
    BIOME_SELECTION_VERSION, BiomeCompatibility, BiomePin, BiomeRule, BiomeRules,
    BiomeSelectionOptions, BiomeSuitability, CompatibilityPair, FieldPreference, FieldRange,
    GroundMesh, GroundMeshLevel, MAX_ITERATIONS, SelectionError, SelectorField, SelectorFields,
    WorldOptions, WorldOptionsError, WorldScale,
};
pub use presets::WorldPreset;

/// The text of `world.meta.yml`: each World setting's label, description
/// and range, for tools that edit World presets. Read it with
/// [`KindMeta::parse`](procgena_core::meta::KindMeta::parse).
pub const WORLD_META: &str = include_str!("../presets/world.meta.yml");
pub use world::{FieldValues, RegionBiome, World, WorldError};
