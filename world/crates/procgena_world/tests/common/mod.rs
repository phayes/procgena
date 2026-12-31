//! Setup the World tests share: the built-in Biomes, read through a library.

#![allow(dead_code)]

use std::sync::{Arc, LazyLock};

use procgena_biome::{BiomeFile, BiomeRecipe};
use procgena_core::DEFAULT_BASE_SEED;
use procgena_core::library::{Library, assets_dir};
use procgena_terrain::TerrainRecipe;
use procgena_world::{World, WorldError, WorldOptions, WorldRecipe};

/// A library of every built-in recipe, read from the assets folder.
///
/// # Panics
///
/// If the assets folder can't be read.
pub fn library() -> Library {
    static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
        let mut library = Library::new();
        procgena_biome::register(&mut library)
            .register::<BiomeFile>()
            .register::<WorldRecipe>();
        library
            .load_assets(&assets_dir())
            .expect("the assets folder reads");
        library
    });
    LIBRARY.clone()
}

/// The built-in Biomes of [`library`], in the order
/// [`BiomeRecipe::built_in`] gives them.
pub fn built_in_biomes() -> Vec<BiomeRecipe> {
    static BIOMES: LazyLock<Vec<BiomeRecipe>> =
        LazyLock::new(|| BiomeRecipe::built_in(&library()).expect("readable built-in Biomes"));
    BIOMES.clone()
}

/// The built-in Terrain recipe with key `key`.
///
/// # Panics
///
/// Panics if there is none.
pub fn terrain(key: &str) -> Arc<TerrainRecipe> {
    library()
        .resolve(key)
        .unwrap_or_else(|error| panic!("no built-in Terrain recipe {key}: {error}"))
}

/// The built-in Biome with key `key`.
///
/// # Panics
///
/// Panics if there is none.
pub fn biome(key: &str) -> BiomeRecipe {
    built_in_biomes()
        .into_iter()
        .find(|recipe| recipe.key == key)
        .unwrap_or_else(|| panic!("no built-in Biome {key}"))
}

/// The World for `options`, choosing among the built-in Biomes, with the
/// default base seed.
pub fn world(options: WorldOptions) -> Result<World, WorldError> {
    World::with_biomes(options, built_in_biomes(), DEFAULT_BASE_SEED)
}

/// The built-in World recipe `key`.
///
/// # Panics
///
/// If there is none.
pub fn world_recipe(key: &str) -> Arc<WorldRecipe> {
    library()
        .resolve(key)
        .unwrap_or_else(|error| panic!("no built-in World recipe {key}: {error}"))
}

/// Every built-in World recipe, in the library's order.
pub fn world_recipes() -> Vec<Arc<WorldRecipe>> {
    let library = library();
    library
        .entries("world")
        .into_iter()
        .map(|entry| library.resolve(&entry.key).unwrap())
        .collect()
}
