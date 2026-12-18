//! The built-in terrain recipes, read from their files in procgena's assets
//! folder.

#![allow(dead_code)]

use procgena_terrain::{TerrainOptions, TerrainRecipe};

/// The keys of every built-in recipe: land, then drylands, then coasts and
/// oceans.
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

/// The built-in recipe `key`, read from `assets/recipes/terrain/`.
///
/// # Panics
///
/// If there is no such file, or it doesn't read as a terrain recipe that
/// gives its settings in full.
pub fn recipe(key: &str) -> TerrainRecipe {
    let path = format!(
        "{}/../../../assets/recipes/terrain/{key}.terrain.yml",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    TerrainRecipe::from_yaml(key, &text).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// The settings of the built-in recipe `key`.
///
/// # Panics
///
/// As [`recipe`].
pub fn options(key: &str) -> TerrainOptions {
    recipe(key).terrain
}
