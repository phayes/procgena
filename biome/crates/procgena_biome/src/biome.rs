//! The Biome type, its Terrain and its Ecotope rules.

use std::borrow::Cow;
use std::fmt;

use crate::EcotopeRule;
use crate::file::{Source, read_source};
use procgena_core::library::link;
use procgena_core::recipe::to_value;
use procgena_core::region_seed;
use procgena_terrain::{
    EdgeAgreement, OptionsError, Region, RegionId, Terrain, TerrainError, TerrainGenerator,
    TerrainOptions, TerrainRecipe,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One region's climate and character: its Terrain and the rules for which
/// Ecotopes cover it.
///
/// A Biome doesn't store a seed. Pass the World seed each time you resolve
/// its Terrain with [`terrain_options`](Self::terrain_options) or build it
/// with [`build`](Self::build). To build a recipe's Biome on its own, use the
/// recipe's [`default_seed`](crate::BiomeRecipe::default_seed).
#[derive(Debug, Clone, PartialEq)]
pub struct Biome {
    /// The ground of the Biome's region.
    pub terrain: BiomeTerrain,
    /// Which Ecotope grows on which kind of ground.
    pub ecotope_rules: Vec<EcotopeRule>,
}

/// The Terrain of a [`Biome`]: a Terrain recipe, settings given inline, or
/// a link to a recipe's settings.
#[derive(Debug, Clone, PartialEq)]
pub enum BiomeTerrain {
    /// The key of a built-in Terrain recipe, such as `"rolling_hills"` (see
    /// [`TerrainRecipe::named`]). Many Biomes can share one. An unknown key
    /// is an error when the Terrain is resolved.
    Recipe(Cow<'static, str>),
    /// Terrain settings given in full. Their `default_seed` is ignored: the
    /// Biome replaces it with the World seed.
    Inline(TerrainOptions),
    /// A link (see [`link`](procgena_core::library::link)): the reference
    /// its author wrote, and the settings it names. Written back as a link.
    /// As with [`Inline`](Self::Inline), the World seed replaces
    /// `default_seed`.
    Linked {
        /// The reference as its author wrote it.
        reference: Value,
        /// The Terrain settings the reference names, with any changes
        /// applied.
        options: TerrainOptions,
    },
}

impl Serialize for BiomeTerrain {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Recipe(key) => key.serialize(s),
            Self::Inline(options) => options.serialize(s),
            Self::Linked { reference, options } => {
                link(reference.clone(), to_value(options)).serialize(s)
            }
        }
    }
}

impl<'de> Deserialize<'de> for BiomeTerrain {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match read_source(Value::deserialize(d)?, "Terrain")? {
            Source::Name(key) => Self::Recipe(key.into()),
            Source::Inline(options) => Self::Inline(options),
            Source::Linked(reference, options) => Self::Linked { reference, options },
        })
    }
}

/// A Biome whose land could not be built.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum BiomeError {
    /// [`BiomeTerrain::Recipe`] names no built-in Terrain recipe. Holds the
    /// unknown key.
    UnknownTerrainRecipe(String),
    /// The Terrain's settings are invalid.
    Options(OptionsError),
    /// The Terrain could not be bound to its region, for example because a
    /// border agreement is missing.
    Terrain(TerrainError),
}

impl fmt::Display for BiomeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownTerrainRecipe(key) => write!(f, "no terrain recipe is named {key:?}"),
            Self::Options(e) => write!(f, "invalid terrain settings: {e}"),
            Self::Terrain(e) => write!(f, "terrain could not be built: {e}"),
        }
    }
}

impl std::error::Error for BiomeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::UnknownTerrainRecipe(_) => None,
            Self::Options(e) => Some(e),
            Self::Terrain(e) => Some(e),
        }
    }
}

impl From<OptionsError> for BiomeError {
    fn from(e: OptionsError) -> Self {
        Self::Options(e)
    }
}

impl From<TerrainError> for BiomeError {
    fn from(e: TerrainError) -> Self {
        Self::Terrain(e)
    }
}

/// The seed key of a region's Biome: see [`biome_seed`].
pub const BIOME_SEED_ROLE: &str = "biome.region.local";

/// The seed of the Biome instance in `region` of a World seeded with
/// `world_seed`.
///
/// Every region has its own Biome instance with its own seed, even when
/// its neighbours use the same Biome recipe. It depends only on the World
/// seed and the region's id, so it is the same whichever Biome fills the
/// region and whichever regions were built first. The seeds of the Biome's
/// Ecotopes and layers come from it. Its Terrain doesn't use it: see
/// [`Biome::terrain_options`].
pub fn biome_seed(world_seed: u32, region: RegionId) -> u32 {
    region_seed(world_seed, BIOME_SEED_ROLE, region)
}

impl Biome {
    /// An empty Biome: `terrain` with no Ecotope rules, which builds bare
    /// land.
    pub const fn empty(terrain: BiomeTerrain) -> Self {
        Self {
            terrain,
            ecotope_rules: Vec::new(),
        }
    }

    /// Returns true if the Biome has no Ecotope rules, so it builds bare
    /// land.
    pub fn is_empty(&self) -> bool {
        self.ecotope_rules.is_empty()
    }

    /// The settings of this Biome's Terrain in a World with seed
    /// `world_seed`.
    ///
    /// The `default_seed` in the result is `world_seed`, also for inline and
    /// linked settings: every Terrain in a World samples the World's shared noise,
    /// so neighbouring regions join at their borders. The settings are not
    /// checked; [`build`](Self::build) checks them.
    ///
    /// # Errors
    ///
    /// [`BiomeError::UnknownTerrainRecipe`] if the Biome names a Terrain
    /// recipe that doesn't exist.
    pub fn terrain_options(&self, world_seed: u32) -> Result<TerrainOptions, BiomeError> {
        let mut options = match &self.terrain {
            BiomeTerrain::Recipe(key) => TerrainRecipe::named(key)
                .ok_or_else(|| BiomeError::UnknownTerrainRecipe(key.to_string()))?
                .terrain
                .clone(),
            BiomeTerrain::Inline(options) | BiomeTerrain::Linked { options, .. } => options.clone(),
        };
        options.default_seed = world_seed;
        Ok(options)
    }

    /// Builds this Biome's land on `region`, bent to meet `agreements`, in a
    /// World with seed `world_seed`.
    ///
    /// The result is the same [`Terrain`] that building the settings from
    /// [`terrain_options`](Self::terrain_options) on their own gives. There
    /// must be exactly one agreement for every edge of `region` that has a
    /// neighbour; a region with no neighbours takes none.
    ///
    /// # Errors
    ///
    /// [`BiomeError::UnknownTerrainRecipe`] if the Biome names a Terrain
    /// recipe that doesn't exist, [`BiomeError::Options`] if the Terrain's
    /// settings are invalid, and [`BiomeError::Terrain`] if the agreements
    /// don't fit `region`.
    pub fn build(
        &self,
        world_seed: u32,
        region: Region,
        agreements: &[EdgeAgreement],
    ) -> Result<Terrain, BiomeError> {
        let generator = TerrainGenerator::new(self.terrain_options(world_seed)?)?;
        Ok(generator.build(region, agreements)?)
    }
}
