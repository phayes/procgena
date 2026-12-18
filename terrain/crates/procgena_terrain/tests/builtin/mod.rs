//! The built-in terrain recipes, read once from procgena's assets folder,
//! for the tests and examples.

#![allow(dead_code)]

use std::sync::LazyLock;

use procgena_core::library::{Library, assets_dir};
use procgena_terrain::TerrainRecipe;

/// The keys of every built-in recipe, in a fixed order: land, then
/// drylands, then coasts and oceans. Tests and examples that pick a recipe
/// by its position in this list keep their recorded figures.
pub const KEYS: [&str; 10] = [
    "plains",
    "rolling_hills",
    "mountains",
    "desert",
    "dunes",
    "badlands",
    "tidal_flats",
    "islands",
    "shallow_ocean",
    "deep_ocean",
];

/// A library of terrain with the built-in recipes of the assets folder.
///
/// # Panics
///
/// If the assets folder can't be read.
pub fn library() -> Library {
    static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
        let mut library = Library::new();
        library.register::<TerrainRecipe>();
        library
            .load_assets(&assets_dir())
            .expect("the assets folder reads");
        library
    });
    LIBRARY.clone()
}

/// Every built-in recipe, in [`KEYS`] order.
///
/// # Panics
///
/// If the assets folder holds a different set of terrain recipes than
/// [`KEYS`].
pub fn recipes() -> &'static [TerrainRecipe] {
    static RECIPES: LazyLock<Vec<TerrainRecipe>> = LazyLock::new(|| {
        let library = library();
        let mut found: Vec<String> = library
            .entries("terrain")
            .into_iter()
            .map(|entry| entry.key)
            .collect();
        found.sort();
        let mut keys = KEYS.map(str::to_owned).to_vec();
        keys.sort();
        assert_eq!(found, keys, "the built-in terrain recipes changed");
        KEYS.iter()
            .map(|key| (*library.resolve::<TerrainRecipe>(key).unwrap()).clone())
            .collect()
    });
    &RECIPES
}

/// The built-in recipe `key`.
///
/// # Panics
///
/// If there is none.
pub fn recipe(key: &str) -> &'static TerrainRecipe {
    recipes()
        .iter()
        .find(|recipe| recipe.key == key)
        .unwrap_or_else(|| panic!("no built-in terrain recipe {key:?}"))
}
