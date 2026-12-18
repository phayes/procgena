//! Setup the World tests share: the built-in Biomes, read through a library.

use std::sync::LazyLock;

use procgena_biome::{BiomeFile, BiomeRecipe};
use procgena_core::library::{Library, assets_dir};
use procgena_world::{World, WorldError, WorldOptions};

/// The built-in Biomes of a library of every built-in recipe, read from the
/// assets folder, in the order [`BiomeRecipe::built_in`] gives them.
pub fn built_in_biomes() -> Vec<BiomeRecipe> {
    static BIOMES: LazyLock<Vec<BiomeRecipe>> = LazyLock::new(|| {
        let mut library = Library::new();
        procgena_biome::register(&mut library).register::<BiomeFile>();
        library
            .load_assets(&assets_dir())
            .expect("the assets folder reads");
        BiomeRecipe::built_in(&library).expect("readable built-in Biomes")
    });
    BIOMES.clone()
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

/// The World for `options`, choosing among the built-in Biomes.
pub fn world(options: WorldOptions) -> Result<World, WorldError> {
    World::with_biomes(options, built_in_biomes())
}
