//! The built-in terrain recipes for the crate's tests, read from the assets
//! folder.

use std::sync::{Arc, LazyLock};

use procgena_core::library::{Library, assets_dir};

use crate::TerrainRecipe;

/// A library of terrain with the built-in recipes of the assets folder.
///
/// # Panics
///
/// If the assets folder can't be read.
pub(crate) fn library() -> Library {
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

/// The built-in terrain recipe `key`.
///
/// # Panics
///
/// If there is none.
pub(crate) fn recipe(key: &str) -> Arc<TerrainRecipe> {
    library().resolve(key).unwrap()
}

/// Every built-in terrain recipe, in the library's order.
pub(crate) fn recipes() -> Vec<Arc<TerrainRecipe>> {
    let library = library();
    library
        .entries("terrain")
        .into_iter()
        .map(|entry| library.resolve(&entry.key).unwrap())
        .collect()
}
