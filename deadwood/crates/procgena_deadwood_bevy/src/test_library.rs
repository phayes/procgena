//! The built-in dead wood recipes, and the Ecotopes that place them, for
//! the crate's tests, read from the assets folder.

use std::sync::{Arc, LazyLock};

use procgena_biome::{Ecotope, EcotopeRecipe};
use procgena_core::library::{Library, assets_dir};
use procgena_deadwood::DeadwoodRecipe;

/// A library of every kind an Ecotope names, dead wood among them, with
/// the built-in recipes of the assets folder.
///
/// # Panics
///
/// If the assets folder can't be read.
pub(crate) fn library() -> Library {
    static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
        let mut library = Library::new();
        procgena_biome::register(&mut library);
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

/// The Ecotope of the built-in Ecotope recipe `key`.
///
/// # Panics
///
/// If there is none.
pub(crate) fn ecotope(key: &str) -> Ecotope {
    library()
        .resolve::<EcotopeRecipe>(key)
        .unwrap()
        .ecotope
        .clone()
}
