//! The built-in plant recipes the unit tests use, read from the assets
//! folder.

use std::sync::{Arc, LazyLock};

use procgena_core::library::{Library, assets_dir};
use procgena_core::recipe::Recipe;

use crate::{PlantParams, PlantRecipe};

/// A library of plants with the built-in recipes of the assets folder.
///
/// # Panics
///
/// If the assets folder can't be read.
pub(crate) fn library() -> &'static Library {
    static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
        let mut library = Library::new();
        library.register::<PlantRecipe>();
        library
            .load_assets(&assets_dir())
            .expect("the assets folder reads");
        library
    });
    &LIBRARY
}

/// The built-in plant recipe `key`.
///
/// # Panics
///
/// If there is no such built-in recipe.
pub(crate) fn recipe(key: &str) -> Arc<PlantRecipe> {
    library()
        .resolve::<PlantRecipe>(key)
        .unwrap_or_else(|error| panic!("{key}: {error}"))
}

/// The plant of the built-in recipe `key`.
///
/// # Panics
///
/// If there is no such built-in recipe.
pub(crate) fn plant(key: &str) -> PlantParams {
    recipe(key).plant
}

/// Every built-in plant recipe, in the library's order.
pub(crate) fn recipes() -> Vec<Arc<PlantRecipe>> {
    library()
        .entries(PlantRecipe::KIND)
        .into_iter()
        .map(|entry| recipe(&entry.key))
        .collect()
}

/// Reads the text of a `.plant.yml` file named `key` through the library,
/// which finds the recipe it names as its `base`.
pub(crate) fn read(
    key: &str,
    text: &str,
) -> Result<PlantRecipe, procgena_core::recipe::RecipeFileError> {
    library().read::<PlantRecipe>(key, text)
}
