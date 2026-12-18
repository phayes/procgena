//! A library of built-in recipes for the tests, and Ecotope entries and
//! files read through it.

#![allow(dead_code)]

use procgena_biome::{Asset, BiomeFile, Ecotope, EcotopeRecipe};
use std::sync::LazyLock;

use procgena_core::library::{Library, assets_dir};
use serde_json::{Value, json};

/// A library of every kind an Ecotope or Biome names, and of Biomes, with
/// the built-in recipes of the assets folder only.
///
/// # Panics
///
/// If the assets folder can't be read.
pub fn library() -> Library {
    static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
        let mut library = Library::new();
        procgena_biome::register(&mut library).register::<BiomeFile>();
        library
            .load_assets(&assets_dir())
            .expect("the assets folder reads");
        library
    });
    LIBRARY.clone()
}

/// `source`, what an Ecotope entry of asset kind `kind` names (a
/// reference, or a map of changes with a `base`), as a link the library
/// made to the settings it names.
pub fn linked(kind: &str, source: Value) -> Value {
    let mut value = json!({
        "layers": { "layer": { "priority": 1, "entries": { "entry": { kind: source } } } }
    });
    library().relink("ecotope", &mut value).unwrap();
    value["layers"]["layer"]["entries"]["entry"][kind].take()
}

/// The asset of kind `kind` that `source` names, read from its link.
pub fn asset(kind: &str, source: Value) -> Asset {
    Asset::new(kind, linked(kind, source)).unwrap()
}

/// The Ecotope of a file's text, read through the library.
pub fn ecotope(text: &str) -> Ecotope {
    library()
        .read::<EcotopeRecipe>("test", text)
        .unwrap()
        .ecotope
}

/// The built-in Terrain recipe `key`.
///
/// # Panics
///
/// If there is none.
pub fn terrain(key: &str) -> std::sync::Arc<procgena_terrain::TerrainRecipe> {
    library().resolve(key).unwrap()
}

/// The built-in Ecotope recipe `key`.
///
/// # Panics
///
/// If there is none.
pub fn builtin_ecotope(key: &str) -> std::sync::Arc<EcotopeRecipe> {
    library().resolve(key).unwrap()
}

/// Every built-in Ecotope recipe, in the library's order.
pub fn builtin_ecotopes() -> Vec<std::sync::Arc<EcotopeRecipe>> {
    let library = library();
    library
        .entries("ecotope")
        .into_iter()
        .map(|entry| library.resolve(&entry.key).unwrap())
        .collect()
}

/// Every built-in Terrain recipe, in the library's order.
pub fn terrains() -> Vec<std::sync::Arc<procgena_terrain::TerrainRecipe>> {
    let library = library();
    library
        .entries("terrain")
        .into_iter()
        .map(|entry| library.resolve(&entry.key).unwrap())
        .collect()
}
