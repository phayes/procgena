//! Built-in recipes for the crate's tests, read from the assets folder.

use std::sync::{Arc, LazyLock};

use procgena_core::library::Library;
use procgena_flora::FloraRecipe;

/// The crate's [`asset_library`](crate::asset_library): every kind it draws, with
/// the built-in recipes of the assets folder, read once.
pub(crate) fn library() -> Library {
    static LIBRARY: LazyLock<Library> = LazyLock::new(crate::asset_library);
    LIBRARY.clone()
}

/// The built-in flora recipe `key`.
///
/// # Panics
///
/// If there is none.
pub(crate) fn flora(key: &str) -> Arc<FloraRecipe> {
    library()
        .resolve(key)
        .unwrap_or_else(|error| panic!("no built-in flora recipe {key}: {error}"))
}

/// As [`flora`], with leaf cards where the recipe asks for sprigs.
///
/// # Panics
///
/// If there is no recipe `key`.
pub(crate) fn flora_with_cards(key: &str) -> Arc<FloraRecipe> {
    let mut recipe = (*flora(key)).clone();
    recipe.flora = recipe.flora.without_sprigs();
    Arc::new(recipe)
}
