//! The built-in mushroom recipes for the tests, read from the assets folder.

#![allow(dead_code)]

use std::sync::{Arc, LazyLock};

use procgena_core::library::{Library, assets_dir};
use procgena_mushroom::MushroomRecipe;

/// A library of mushrooms with the built-in recipes of the assets folder.
///
/// # Panics
///
/// If the assets folder can't be read.
pub fn library() -> Library {
    static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
        let mut library = Library::new();
        library.register::<MushroomRecipe>();
        library
            .load_assets(&assets_dir())
            .expect("the assets folder reads");
        library
    });
    LIBRARY.clone()
}

/// The built-in mushroom recipe `key`.
///
/// # Panics
///
/// If there is none.
pub fn recipe(key: &str) -> Arc<MushroomRecipe> {
    library().resolve(key).unwrap()
}

/// Every built-in mushroom recipe, in the library's order.
pub fn recipes() -> Vec<Arc<MushroomRecipe>> {
    let library = library();
    library
        .entries("mushroom")
        .into_iter()
        .map(|entry| library.resolve(&entry.key).unwrap())
        .collect()
}
