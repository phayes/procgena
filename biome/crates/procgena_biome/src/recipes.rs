//! Ready-made Biomes to use directly or customise.
//!
//! The built-in Biomes are `.biome.yml` files in procgena's assets folder
//! (`assets/recipes/biome/`): an empty Biome on each Terrain recipe, under
//! that Terrain's key, and Biomes with Ecotopes. Read them through a
//! [`Library`]: [`BiomeRecipe::built_in`] lists them, and
//! [`BiomeRecipe::find`] reads one by its key.

use std::borrow::Cow;
use std::fmt;

use procgena_core::library::{BUILTIN, Layer, Library, Reference};
use procgena_core::recipe::{Recipe, RecipeFileError};

use crate::biome::Biome;

/// A named, ready-made Biome.
#[derive(Debug, Clone, PartialEq)]
pub struct BiomeRecipe {
    /// The recipe's key, such as `"plains"`: lower case with underscores.
    /// Those of [`of_project`](Self::of_project) begin with the project's
    /// namespace, such as `"my_forest:marsh"`.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"Plains"`.
    pub name: Cow<'static, str>,
    /// What the Biome looks like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under, such as `"Bare land"`.
    pub group: Cow<'static, str>,
    /// The Biome itself.
    pub biome: Biome,
    /// The base seed to build the Biome with when it is built on its own: see
    /// [`WorldSeeds`](procgena_core::WorldSeeds). Ignored once the Biome is
    /// part of a World, which has its own.
    pub default_seed: u32,
}

impl BiomeRecipe {
    /// The built-in Biomes of `library`, ready to pass to a World, in the
    /// library's order. A project's own Biomes are never listed, even one
    /// with a built-in's key.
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
        Self::check_kind(library)?;
        library
            .entries(crate::BiomeFile::KIND)
            .into_iter()
            .filter(|entry| entry.layer == Layer::BuiltIn)
            .map(|entry| {
                let reference = Reference::qualified(BUILTIN, &entry.key);
                Self::read(library, &reference, entry.key)
            })
            .collect()
    }

    /// The project Biomes of `library`, in the library's order, to pass to a
    /// World beside the [built-in ones](Self::built_in).
    ///
    /// Each is keyed by its [`world_key`](Self::world_key), so it never
    /// takes the place of a built-in Biome. A Biome that can't be read is an
    /// error in its place in the list, and the others can still be used.
    ///
    /// # Errors
    ///
    /// [`BuiltInBiomesError::NoBiomeKind`] if `library` has no Biome kind
    /// (register [`BiomeFile`](crate::BiomeFile) in it).
    pub fn of_project(
        library: &Library,
    ) -> Result<Vec<Result<BiomeRecipe, BuiltInBiomesError>>, BuiltInBiomesError> {
        Self::check_kind(library)?;
        let biomes = library
            .entries(crate::BiomeFile::KIND)
            .into_iter()
            .filter(|entry| entry.layer == Layer::Project)
            .map(|entry| {
                let key = Self::world_key(library, Layer::Project, &entry.key);
                Self::read(library, &key.clone(), key)
            })
            .collect();
        Ok(biomes)
    }

    /// The key a World's settings name a Biome by: `key` itself for a
    /// built-in Biome, and `key` after the project's namespace for a
    /// project one, such as `my_forest:marsh`. A project without a
    /// namespace gives `key` itself.
    #[must_use]
    pub fn world_key(library: &Library, layer: Layer, key: &str) -> String {
        match (layer, library.namespace(layer)) {
            (Layer::Project, Some(namespace)) => Reference::qualified(namespace, key),
            _ => key.to_owned(),
        }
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
}

/// Why [`BiomeRecipe::built_in`], [`BiomeRecipe::of_project`] or
/// [`BiomeRecipe::find`] couldn't read a library's Biomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuiltInBiomesError {
    /// The library has no Biome kind: register
    /// [`BiomeFile`](crate::BiomeFile) in it. Holds the library's
    /// [`RecipeFileError::UnknownKind`].
    NoBiomeKind(RecipeFileError),
    /// The Biome `key` isn't there, can't be read, or its settings aren't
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
            Self::Biome { key, error } => write!(f, "Biome {key}: {error}"),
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
