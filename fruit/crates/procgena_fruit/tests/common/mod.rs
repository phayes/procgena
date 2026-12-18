//! The built-in fruit and flower recipes for the tests, read from the
//! assets folder.

#![allow(dead_code)]

use std::sync::{Arc, LazyLock};

use procgena_core::library::{Library, assets_dir};
use procgena_core::recipe::Recipe;
use procgena_fruit::{FlowerRecipe, FruitOptions, FruitRecipe};

/// A library of the fruit and flower kinds with the built-in recipes of the
/// assets folder.
///
/// # Panics
///
/// If the assets folder can't be read.
pub fn library() -> Library {
    static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
        let mut library = Library::new();
        library.register::<FruitRecipe>().register::<FlowerRecipe>();
        library
            .load_assets(&assets_dir())
            .expect("the assets folder reads");
        library
    });
    LIBRARY.clone()
}

/// The built-in fruit recipe `key`.
///
/// # Panics
///
/// If there is none.
pub fn fruit(key: &str) -> Arc<FruitRecipe> {
    library().resolve(key).unwrap()
}

/// The built-in flower recipe `key`.
///
/// # Panics
///
/// If there is none.
pub fn flower(key: &str) -> Arc<FlowerRecipe> {
    library().resolve(key).unwrap()
}

/// Every built-in fruit recipe, as its key and settings, in the library's
/// order.
pub fn fruits() -> Vec<(String, FruitOptions)> {
    let library = library();
    library
        .entries(FruitRecipe::KIND)
        .into_iter()
        .map(|entry| (entry.key.clone(), fruit(&entry.key).fruit.clone()))
        .collect()
}

/// Every built-in flower recipe, as its key and settings, in the library's
/// order.
pub fn flowers() -> Vec<(String, FruitOptions)> {
    let library = library();
    library
        .entries(FlowerRecipe::KIND)
        .into_iter()
        .map(|entry| (entry.key.clone(), flower(&entry.key).flower.clone()))
        .collect()
}

/// Every built-in fruit recipe, then every built-in flower recipe, as its
/// key and settings.
pub fn clusters() -> Vec<(String, FruitOptions)> {
    let mut clusters = fruits();
    clusters.extend(flowers());
    clusters
}
