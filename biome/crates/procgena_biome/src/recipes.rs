//! Ready-made Biomes to use directly or customise.
//!
//! [`BiomeRecipe::all`] lists the built-in recipes in group order, and
//! [`BiomeRecipe::named`] looks one up by its exact key.

use std::borrow::Cow;
use std::fmt;
use std::sync::LazyLock;

use procgena_core::library::{BUILTIN, Layer, Library, Reference};
use procgena_core::recipe::RecipeFileError;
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
    /// The built-in Biomes of `library`, ready to pass to a World: the
    /// empty Biome of each Terrain recipe, then the Biomes with Ecotopes.
    /// A project's own Biomes are never listed, even one with a built-in's
    /// key.
    ///
    /// Each is read through `library`, so the recipes it names are found
    /// there.
    ///
    /// # Errors
    ///
    /// [`BuiltInBiomesError::NoBiomeKind`] if `library` has no Biome kind
    /// (register [`BiomeFile`](crate::BiomeFile) in it), and
    /// [`BuiltInBiomesError::Biome`] for the first built-in Biome that can't
    /// be read or whose settings aren't valid. A World made from fewer
    /// Biomes could put different Biomes in its regions, so none is left
    /// out.
    pub fn built_in(library: &Library) -> Result<Vec<BiomeRecipe>, BuiltInBiomesError> {
        use procgena_core::recipe::Recipe;
        Self::check_kind(library)?;

        // The built-in entries, in the code catalogue's order while it
        // exists, then any others in the library's order.
        let order: Vec<&str> = Self::all().map(|recipe| recipe.key.as_ref()).collect();
        let mut entries: Vec<_> = library
            .entries(crate::BiomeFile::KIND)
            .into_iter()
            .filter(|entry| entry.layer == Layer::BuiltIn)
            .collect();
        entries.sort_by_key(|entry| {
            order
                .iter()
                .position(|key| *key == entry.key)
                .unwrap_or(order.len())
        });

        // Each read from the built-in layer and resolved.
        entries
            .into_iter()
            .map(|entry| {
                let reference = Reference::qualified(BUILTIN, &entry.key);
                Self::read(library, &reference, entry.key)
            })
            .collect()
    }

    /// The Biome `key` names in `library`, resolved: a project Biome, or a
    /// built-in one (`builtin:` in front names only those). A bare key
    /// finds the project's Biome first. The recipes it names are found in
    /// `library` too.
    ///
    /// # Errors
    ///
    /// [`BuiltInBiomesError::NoBiomeKind`] if `library` has no Biome kind
    /// (register [`BiomeFile`](crate::BiomeFile) in it), and
    /// [`BuiltInBiomesError::Biome`] if there is no such Biome, it can't be
    /// read, or its settings aren't valid.
    pub fn find(library: &Library, key: &str) -> Result<BiomeRecipe, BuiltInBiomesError> {
        Self::check_kind(library)?;
        let short = Reference::parse(key).map_or(key, |reference| reference.key);
        Self::read(library, key, short.to_owned())
    }

    /// Checks that `library` has the Biome kind.
    fn check_kind(library: &Library) -> Result<(), BuiltInBiomesError> {
        use procgena_core::recipe::Recipe;
        let kind = crate::BiomeFile::KIND;
        if library.kinds().any(|registered| registered == kind) {
            Ok(())
        } else {
            Err(BuiltInBiomesError::NoBiomeKind(
                RecipeFileError::UnknownKind {
                    kind: kind.to_owned(),
                },
            ))
        }
    }

    /// The Biome `reference` names in `library`, resolved, under `key`.
    fn read(
        library: &Library,
        reference: &str,
        key: String,
    ) -> Result<BiomeRecipe, BuiltInBiomesError> {
        use procgena_core::recipe::Recipe;
        let failed = |error| BuiltInBiomesError::Biome {
            key: key.clone(),
            error,
        };
        let file = library
            .resolve::<crate::BiomeFile>(reference)
            .map_err(failed)?;
        let biome = file
            .options
            .resolve()
            .map_err(|message| failed(RecipeFileError::Invalid { message }))?;
        Ok(BiomeRecipe {
            name: file.name().to_owned().into(),
            description: file.description().to_owned().into(),
            group: file.group().to_owned().into(),
            biome,
            default_seed: file.options.default_seed,
            key: key.into(),
        })
    }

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

/// Why [`BiomeRecipe::built_in`] couldn't list a library's built-in Biomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuiltInBiomesError {
    /// The library has no Biome kind: register
    /// [`BiomeFile`](crate::BiomeFile) in it. Holds the library's
    /// [`RecipeFileError::UnknownKind`].
    NoBiomeKind(RecipeFileError),
    /// The built-in Biome `key` can't be read, or its settings aren't
    /// valid.
    Biome {
        /// The Biome's key.
        key: String,
        /// Why it can't be read.
        error: RecipeFileError,
    },
}

impl fmt::Display for BuiltInBiomesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoBiomeKind(error) => write!(f, "the library has no Biomes: {error}"),
            Self::Biome { key, error } => write!(f, "built-in Biome {key}: {error}"),
        }
    }
}

impl std::error::Error for BuiltInBiomesError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NoBiomeKind(error) | Self::Biome { error, .. } => Some(error),
        }
    }
}
