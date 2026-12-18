//! The built-in dead wood recipes for the crate's tests, read from the assets
//! folder.

use std::sync::{Arc, LazyLock};

use procgena_core::library::{Library, assets_dir};

use crate::DeadwoodRecipe;

/// A library of dead wood with the built-in recipes of the assets folder.
///
/// # Panics
///
/// If the assets folder can't be read.
pub(crate) fn library() -> Library {
    static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
        let mut library = Library::new();
        library.register::<DeadwoodRecipe>();
        library
            .load_assets(&assets_dir())
            .expect("the assets folder reads");
        library
    });
    LIBRARY.clone()
}

/// The built-in dead wood recipe `key`.
///
/// # Panics
///
/// If there is none.
pub(crate) fn recipe(key: &str) -> Arc<DeadwoodRecipe> {
    library().resolve(key).unwrap()
}

/// Every built-in dead wood recipe, in the library's order.
pub(crate) fn recipes() -> Vec<Arc<DeadwoodRecipe>> {
    let library = library();
    library
        .entries("deadwood")
        .into_iter()
        .map(|entry| library.resolve(&entry.key).unwrap())
        .collect()
}
