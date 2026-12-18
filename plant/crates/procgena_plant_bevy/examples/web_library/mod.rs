//! The built-in plant recipes for the examples in a browser.
//!
//! In a browser the app's library reads no folder of built-in assets, so
//! the examples carry the built-in plant files in the program and give
//! them to the library themselves. A game for the web does the same with
//! the recipe files it needs.

use bevy::prelude::*;

/// On the web, gives `app` a library whose built-in plants are the files
/// of the assets folder's `recipes/plant`, carried in the program. Does
/// nothing natively, where the library reads that folder itself.
pub(crate) fn add_builtin_plants(app: &mut App) {
    #[cfg(target_arch = "wasm32")]
    app.insert_resource(procgena_plant_bevy::prelude::AssetLibrary::new(
        web::library(),
    ));
    #[cfg(not(target_arch = "wasm32"))]
    let _ = app;
}

/// Calls the macro `$then` with the key of every built-in plant file the
/// examples carry. It must name exactly the files of the assets folder's
/// `recipes/plant`: the test in the crate's `src/tests/web_library.rs`
/// checks it.
macro_rules! with_plant_keys {
    ($then:ident) => {
        $then!(
            agave bracken bramble broad_leaf broom cattail clover cornflower cotton_grass fern
            huckleberry lawn_grass leaf_litter marram mature_bracken meadow_grass moss nettle
            oregon_grape pampas poppy salal sapling sedge seed_heads summer_tall_grass wheat
            white_flowers yellow_flowers
        )
    };
}

/// The keys given, as strings.
macro_rules! key_names {
    ($($key:ident)*) => {
        [$(stringify!($key)),*]
    };
}

/// The key of each built-in plant file the examples carry.
#[cfg_attr(
    not(target_arch = "wasm32"),
    allow(dead_code, reason = "natively only the test of the list reads it")
)]
pub(crate) const PLANT_KEYS: &[&str] = &with_plant_keys!(key_names);

#[cfg(target_arch = "wasm32")]
mod web {
    use procgena_core::library::{Library, RecipeFile};
    use procgena_core::recipe::Recipe;
    use procgena_plant_bevy::prelude::PlantRecipe;

    /// The text of each built-in plant file whose key is given.
    macro_rules! plant_texts {
        ($($key:ident)*) => {
            [$(
                include_str!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../../assets/recipes/plant/",
                    stringify!($key),
                    ".plant.yml"
                )),
            )*]
        };
    }

    /// The text of each built-in plant file, in the order of
    /// [`PLANT_KEYS`](super::PLANT_KEYS).
    const PLANT_TEXTS: &[&str] = &with_plant_keys!(plant_texts);

    /// A library of plants whose built-in recipes are the files of
    /// [`PLANT_KEYS`](super::PLANT_KEYS). The other kinds the plugins add
    /// have no built-in recipes here.
    pub(super) fn library() -> Library {
        let mut library = Library::new();
        library.register::<PlantRecipe>();
        let files = super::PLANT_KEYS
            .iter()
            .zip(PLANT_TEXTS)
            .map(|(&key, &text)| RecipeFile {
                kind: PlantRecipe::KIND,
                key: key.to_owned(),
                path: format!("recipes/plant/{key}.plant.yml").into(),
                text: text.to_owned(),
            })
            .collect();
        library.load_builtin_files(files);
        library
    }
}
