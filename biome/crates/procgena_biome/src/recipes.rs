//! Ready-made Biomes to use directly or customise.
//!
//! [`BiomeRecipe::all`] lists the built-in recipes in group order, and
//! [`BiomeRecipe::named`] looks one up by its exact key.

use std::borrow::Cow;
use std::sync::LazyLock;

use procgena_terrain::TerrainRecipe;
use serde_json::Value;

use crate::biome::{Biome, BiomeTerrain};

/// A named, ready-made Biome.
#[derive(Debug, Clone, PartialEq)]
pub struct BiomeRecipe {
    /// The recipe's key, such as `"plains"`: lower case with underscores.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"Plains"`.
    pub name: Cow<'static, str>,
    /// What the Biome looks like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under, such as `"Bare land"`.
    pub group: Cow<'static, str>,
    /// The Biome itself.
    pub biome: Biome,
    /// The World seed to build the Biome with when it is built on its own.
    /// Ignored once the Biome is part of a World, which passes its own seed.
    pub default_seed: u32,
}

/// The default empty Biome of each Terrain recipe, in the Terrain recipes'
/// order: its key, which is also its Terrain recipe's key, its name and its
/// description.
const BARE_LAND: [(&str, &str, &str); 10] = [
    (
        "plains",
        "Plains",
        "Bare plains: nearly flat land with slow swells, and no cover.",
    ),
    (
        "rolling_hills",
        "Rolling hills",
        "Bare rolling hills a few tens of metres high, and no cover.",
    ),
    (
        "mountains",
        "Mountains",
        "Bare ridged mountain ranges, and no cover.",
    ),
    (
        "desert",
        "Desert",
        "Low, smooth ridges break up a gently rippled desert floor.",
    ),
    (
        "dunes",
        "Dunes",
        "Closely spaced single-octave crests and soft hollows.",
    ),
    (
        "badlands",
        "Badlands",
        "A high, eroded plain cut by branching ravines.",
    ),
    (
        "tidal_flats",
        "Tidal flats",
        "Low banks of silt and narrow channels near sea level.",
    ),
    (
        "islands",
        "Islands",
        "A sunken shelf with rounded islets and a broken volcanic backbone.",
    ),
    (
        "shallow_ocean",
        "Shallow ocean",
        "A rolling seabed with low submerged banks.",
    ),
    (
        "deep_ocean",
        "Deep ocean",
        "A deep basin with long trenches and gentle abyssal hills.",
    ),
];

/// The built-in empty Biomes, in [`BARE_LAND`]'s order, each on its
/// Terrain recipe.
pub(crate) fn bare_land() -> &'static [BiomeRecipe] {
    static RECIPES: LazyLock<Vec<BiomeRecipe>> = LazyLock::new(|| {
        BARE_LAND
            .into_iter()
            .map(|(key, name, description)| {
                let terrain = crate::library::builtin()
                    .resolve::<TerrainRecipe>(key)
                    .expect("every bare Biome has a built-in Terrain recipe");
                BiomeRecipe {
                    key: Cow::Borrowed(key),
                    name: Cow::Borrowed(name),
                    description: Cow::Borrowed(description),
                    group: Cow::Borrowed("Bare land"),
                    biome: Biome::empty(BiomeTerrain::recipe(&terrain)),
                    default_seed: 0,
                }
            })
            .collect()
    });
    &RECIPES
}

impl BiomeRecipe {
    /// Lists every built-in recipe in group order: the empty Biomes of
    /// each Terrain recipe, then the Biomes with Ecotopes.
    pub fn all() -> impl Iterator<Item = &'static Self> {
        use procgena_core::recipe::Recipe;
        static COVERED: LazyLock<Vec<BiomeRecipe>> = LazyLock::new(|| {
            crate::BiomeFile::all()
                .filter(|f| !f.options.ecotopes.is_empty())
                .map(|f| BiomeRecipe {
                    key: f.key().to_owned().into(),
                    name: f.name().to_owned().into(),
                    description: f.description().to_owned().into(),
                    group: f.group().to_owned().into(),
                    biome: f.options.resolve().expect("checked Biome file"),
                    default_seed: f.options.default_seed,
                })
                .collect()
        });
        bare_land().iter().chain(COVERED.iter())
    }

    /// Finds a built-in recipe by its exact key.
    ///
    /// For example, `"plains"` matches; a display name such as `"Plains"`
    /// does not. Returns `None` for unknown keys.
    #[must_use]
    pub fn named(key: &str) -> Option<&'static Self> {
        Self::all().find(|recipe| recipe.key == key)
    }

    /// Finds the default empty Biome for the Terrain recipe with key
    /// `terrain`, such as `"plains"`.
    ///
    /// Returns `None` for an unknown key, or if a Terrain recipe has no
    /// default Biome yet.
    #[must_use]
    pub fn bare(terrain: &str) -> Option<&'static Self> {
        bare_land().iter().find(|recipe| {
            recipe
                .biome
                .terrain
                .reference
                .as_ref()
                .and_then(Value::as_str)
                == Some(terrain)
        })
    }
}
