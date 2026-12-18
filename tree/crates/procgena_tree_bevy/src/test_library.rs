//! The built-in tree recipes for the crate's tests, read from the assets
//! folder.

use std::sync::{Arc, LazyLock};

use procgena_core::library::{Library, assets_dir};
use procgena_tree::procgena_fruit::{FlowerRecipe, FruitRecipe};

use procgena_tree::TreeRecipe;

/// A library of trees, fruit and flowers with the built-in recipes of the
/// assets folder.
///
/// # Panics
///
/// If the assets folder can't be read.
pub(crate) fn library() -> Library {
    static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
        let mut library = Library::new();
        library
            .register::<TreeRecipe>()
            .register::<FruitRecipe>()
            .register::<FlowerRecipe>();
        library
            .load_assets(&assets_dir())
            .expect("the assets folder reads");
        library
    });
    LIBRARY.clone()
}

/// The built-in tree recipe `key`.
///
/// # Panics
///
/// If there is none.
pub(crate) fn tree_recipe(key: &str) -> Arc<TreeRecipe> {
    library().resolve::<TreeRecipe>(key).unwrap()
}
