//! Ready-made Biomes to use directly or customise.
//!
//! [`BiomeRecipe::all`] lists the built-in recipes in group order, and
//! [`BiomeRecipe::named`] looks one up by its exact key.

use std::borrow::Cow;

use crate::biome::{Biome, BiomeTerrain};

/// A named, ready-made Biome.
///
/// Bare recipes are available as constants, such as
/// [`BiomeRecipe::PLAINS`].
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

/// The default empty Biome on the Terrain recipe with key `terrain`.
const fn bare_recipe(
    key: &'static str,
    name: &'static str,
    description: &'static str,
    terrain: &'static str,
) -> BiomeRecipe {
    BiomeRecipe {
        key: Cow::Borrowed(key),
        name: Cow::Borrowed(name),
        description: Cow::Borrowed(description),
        group: Cow::Borrowed("Bare land"),
        biome: Biome::empty(BiomeTerrain::Recipe(Cow::Borrowed(terrain))),
        default_seed: 0,
    }
}

impl BiomeRecipe {
    /// Bare plains: nearly flat land with slow swells, and no cover.
    pub const PLAINS: Self = bare_recipe(
        "plains",
        "Plains",
        "Bare plains: nearly flat land with slow swells, and no cover.",
        "plains",
    );

    /// Bare rolling hills a few tens of metres high, and no cover.
    pub const ROLLING_HILLS: Self = bare_recipe(
        "rolling_hills",
        "Rolling hills",
        "Bare rolling hills a few tens of metres high, and no cover.",
        "rolling_hills",
    );

    /// Bare ridged mountain ranges, and no cover.
    pub const MOUNTAINS: Self = bare_recipe(
        "mountains",
        "Mountains",
        "Bare ridged mountain ranges, and no cover.",
        "mountains",
    );

    /// Low, smooth ridges break up a gently rippled desert floor.
    pub const DESERT: Self = bare_recipe(
        "desert",
        "Desert",
        "Low, smooth ridges break up a gently rippled desert floor.",
        "desert",
    );

    /// Closely spaced single-octave crests and soft hollows.
    pub const DUNES: Self = bare_recipe(
        "dunes",
        "Dunes",
        "Closely spaced single-octave crests and soft hollows.",
        "dunes",
    );

    /// A high, eroded plain cut by branching ravines.
    pub const BADLANDS: Self = bare_recipe(
        "badlands",
        "Badlands",
        "A high, eroded plain cut by branching ravines.",
        "badlands",
    );

    /// Low banks of silt and narrow channels near sea level.
    pub const TIDAL_FLATS: Self = bare_recipe(
        "tidal_flats",
        "Tidal flats",
        "Low banks of silt and narrow channels near sea level.",
        "tidal_flats",
    );

    /// A sunken shelf with rounded islets and a broken volcanic backbone.
    pub const ISLANDS: Self = bare_recipe(
        "islands",
        "Islands",
        "A sunken shelf with rounded islets and a broken volcanic backbone.",
        "islands",
    );

    /// A rolling seabed with low submerged banks.
    pub const SHALLOW_OCEAN: Self = bare_recipe(
        "shallow_ocean",
        "Shallow ocean",
        "A rolling seabed with low submerged banks.",
        "shallow_ocean",
    );

    /// A deep basin with long trenches and gentle abyssal hills.
    pub const DEEP_OCEAN: Self = bare_recipe(
        "deep_ocean",
        "Deep ocean",
        "A deep basin with long trenches and gentle abyssal hills.",
        "deep_ocean",
    );

    /// The default empty Biome for each Terrain recipe, in the Terrain
    /// recipes' order.
    pub const BARE_LAND: [Self; 10] = [
        Self::PLAINS,
        Self::ROLLING_HILLS,
        Self::MOUNTAINS,
        Self::DESERT,
        Self::DUNES,
        Self::BADLANDS,
        Self::TIDAL_FLATS,
        Self::ISLANDS,
        Self::SHALLOW_OCEAN,
        Self::DEEP_OCEAN,
    ];

    /// Bare terrain groups. Covered recipes are loaded from Biome files.
    pub const GROUPS: &'static [&'static [Self]] = &[&Self::BARE_LAND];

    /// Lists every built-in recipe in group order.
    pub fn all() -> impl Iterator<Item = &'static Self> {
        use procgena_core::recipe::Recipe;
        static COVERED: std::sync::LazyLock<Vec<BiomeRecipe>> = std::sync::LazyLock::new(|| {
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
        Self::GROUPS
            .iter()
            .flat_map(|group| group.iter())
            .chain(COVERED.iter())
    }

    /// Finds a built-in recipe by its exact key.
    ///
    /// For example, `"plains"` matches; a display name or the constant's
    /// name `"PLAINS"` does not. Returns `None` for unknown keys.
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
        Self::GROUPS.iter().flat_map(|group| group.iter()).find(
            |recipe| matches!(&recipe.biome.terrain, BiomeTerrain::Recipe(key) if key == terrain),
        )
    }
}
