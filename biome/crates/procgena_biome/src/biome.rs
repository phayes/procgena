//! The Biome type, its Terrain and its Ecotope rules.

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
    /// How the cover mixes with that of neighbouring Biomes.
    pub borders: CoverBorders,
}

/// How a Biome's plants, stones and other cover mix with its neighbours'.
///
/// Near a border each Biome holds patches of ground, fewer and smaller the
/// further they lie inside the other. Every spot belongs to one Biome.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CoverBorders {
    /// How far the Biome's patches reach into a neighbour, in metres, from 1
    /// to 1000. A World also keeps it under half the width of a region.
    pub blend_metres: f32,
    /// About how wide a patch is, in metres, from 1 to 1000.
    pub patch_metres: f32,
}

impl CoverBorders {
    const DEFAULT: Self = Self {
        blend_metres: 240.,
        patch_metres: 40.,
    };

    /// Maximum reach and patch size, in metres.
    pub(crate) const MOST: f32 = 1000.;

    pub(crate) fn validate(&self) -> Result<(), String> {
        let range = 1.0..=Self::MOST;
        if !range.contains(&self.blend_metres) || !range.contains(&self.patch_metres) {
            return Err("borders: blend_metres and patch_metres must be from 1 to 1000".into());
        }
        Ok(())
    }
}

impl Default for CoverBorders {
    /// Patches about 40 m wide, reaching 240 m into a neighbour.
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The Terrain of a [`Biome`]: its settings, and the reference to the
/// Terrain recipe they came from, if there was one.
///
/// Make one from settings with [`new`](Self::new), or from a recipe with
/// [`recipe`](Self::recipe). Read from a file, a Terrain may be a link (see
/// [`link`](procgena_core::library::link)), settings in full, or the key of
/// a built-in Terrain recipe, such as `rolling_hills`; an unknown key is an
/// error when the settings are read. One with a reference is written as a
/// link, which a file saves as the reference.
#[derive(Debug, Clone, PartialEq)]
pub struct BiomeTerrain {
    /// The Terrain settings. Their `default_seed` is ignored: the Biome
    /// replaces it with the World seed.
    pub options: TerrainOptions,
    /// The reference the settings were read from, as its author wrote it,
    /// such as `"rolling_hills"`, or `None` for settings given in full.
    pub reference: Option<Value>,
}

impl BiomeTerrain {
    /// A Terrain given in full by `options`, naming no recipe.
    pub fn new(options: TerrainOptions) -> Self {
        Self {
            options,
            reference: None,
        }
    }

    /// The Terrain of `recipe`, which it names by its key.
    pub fn recipe(recipe: &TerrainRecipe) -> Self {
        Self {
            options: recipe.terrain.clone(),
            reference: Some(Value::String(recipe.key.to_string())),
        }
    }
}

impl Serialize for BiomeTerrain {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match &self.reference {
            Some(reference) => link(reference.clone(), to_value(&self.options)).serialize(s),
            None => self.options.serialize(s),
        }
    }
}

impl<'de> Deserialize<'de> for BiomeTerrain {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match read_source(Value::deserialize(d)?, "terrain")? {
            Source::Inline(options) => Self::new(options),
            Source::Linked(reference, options) => Self {
                options,
                reference: Some(reference),
            },
        })
    }
}

/// A Biome whose land could not be built.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum BiomeError {
    /// The Terrain's settings are invalid.
    Options(OptionsError),
    /// The Terrain could not be bound to its region, for example because a
    /// border agreement is missing.
    Terrain(TerrainError),
}

impl fmt::Display for BiomeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Options(e) => write!(f, "invalid terrain settings: {e}"),
            Self::Terrain(e) => write!(f, "terrain could not be built: {e}"),
        }
    }
}

impl std::error::Error for BiomeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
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
            borders: CoverBorders::DEFAULT,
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
    /// The `default_seed` in the result is `world_seed`, whatever the
    /// Terrain's settings say: every Terrain in a World samples the World's
    /// shared noise, so neighbouring regions join at their borders. The
    /// settings are not checked; [`build`](Self::build) checks them.
    pub fn terrain_options(&self, world_seed: u32) -> TerrainOptions {
        let mut options = self.terrain.options.clone();
        options.default_seed = world_seed;
        options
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
    /// [`BiomeError::Options`] if the Terrain's settings are invalid, and
    /// [`BiomeError::Terrain`] if the agreements don't fit `region`.
    pub fn build(
        &self,
        world_seed: u32,
        region: Region,
        agreements: &[EdgeAgreement],
    ) -> Result<Terrain, BiomeError> {
        let generator = TerrainGenerator::new(self.terrain_options(world_seed))?;
        Ok(generator.build(region, agreements)?)
    }
}
