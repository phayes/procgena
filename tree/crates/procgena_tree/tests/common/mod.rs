//! The built-in recipes the tests use, read from the assets folder.

#![allow(dead_code)]

use std::sync::LazyLock;

use procgena_core::library::{Library, assets_dir};
use procgena_tree::TreeRecipe;
use procgena_tree::procgena_fruit::{FlowerRecipe, FruitOptions, FruitRecipe};

/// A library of trees, fruit and flowers with the built-in recipes of the
/// assets folder.
///
/// # Panics
///
/// If the assets folder can't be read.
pub fn library() -> Library {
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

/// The settings of the built-in fruit recipe `key`.
///
/// # Panics
///
/// If there is none.
pub fn fruit(key: &str) -> FruitOptions {
    library().resolve::<FruitRecipe>(key).unwrap().fruit.clone()
}

/// The settings of the built-in flower recipe `key`.
///
/// # Panics
///
/// If there is none.
pub fn flower(key: &str) -> FruitOptions {
    library()
        .resolve::<FlowerRecipe>(key)
        .unwrap()
        .flower
        .clone()
}
