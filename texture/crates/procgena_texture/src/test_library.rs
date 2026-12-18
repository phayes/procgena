//! The built-in textures for the crate's tests, read from the assets folder.

use std::sync::LazyLock;

use procgena_core::library::{Library, assets_dir};

use crate::TextureRecipe;

/// A library of textures with the built-in recipes of the assets folder.
///
/// # Panics
///
/// If the assets folder can't be read.
pub(crate) fn library() -> Library {
    static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
        let mut library = Library::new();
        library.register::<TextureRecipe>();
        library
            .load_assets(&assets_dir())
            .expect("the assets folder reads");
        library
    });
    LIBRARY.clone()
}
