//! The built-in clump recipes for the crate's tests, read from the assets
//! folder.

use std::sync::{Arc, LazyLock};

use procgena_core::library::{Library, assets_dir};

use crate::ClumpRecipe;

/// A library of clumps with the built-in recipes of the assets folder.
///
/// # Panics
///
/// If the assets folder can't be read.
pub(crate) fn library() -> Library {
    static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
        let mut library = Library::new();
        library.register::<ClumpRecipe>();
        library
            .load_assets(&assets_dir())
            .expect("the assets folder reads");
        library
    });
    LIBRARY.clone()
}

/// The built-in clump recipe `key`.
///
/// # Panics
///
/// If there is none.
pub(crate) fn recipe(key: &str) -> Arc<ClumpRecipe> {
    library().resolve(key).unwrap()
}

/// Every built-in clump recipe, in the library's order.
pub(crate) fn recipes() -> Vec<Arc<ClumpRecipe>> {
    let library = library();
    library
        .entries("clump")
        .into_iter()
        .map(|entry| library.resolve(&entry.key).unwrap())
        .collect()
}
