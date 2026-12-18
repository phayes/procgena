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

#[cfg(target_arch = "wasm32")]
mod web {
    use procgena_core::library::{Library, RecipeFile};
    use procgena_core::recipe::Recipe;
    use procgena_plant_bevy::prelude::PlantRecipe;

    /// The key and text of each built-in plant file.
    macro_rules! plant_files {
        ($($key:ident)*) => {
            [$((
                stringify!($key),
                include_str!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../../assets/recipes/plant/",
                    stringify!($key),
                    ".plant.yml"
                )),
            ),)*]
        };
    }

    const PLANT_FILES: &[(&str, &str)] = &plant_files!(
        bracken bramble broad_leaf broom cattail clover cornflower cotton_grass fern
        huckleberry lawn_grass leaf_litter marram mature_bracken meadow_grass moss nettle
        oregon_grape pampas poppy salal sapling seed_heads summer_tall_grass wheat
        white_flowers yellow_flowers
    );

    /// A library of plants whose built-in recipes are [`PLANT_FILES`]. The
    /// plugins add their other kinds, which keep their code catalogues.
    pub(super) fn library() -> Library {
        let mut library = Library::new();
        library.register::<PlantRecipe>();
        let files = PLANT_FILES
            .iter()
            .map(|&(key, text)| RecipeFile {
                kind: PlantRecipe::KIND,
                key: key.to_owned(),
                path: format!("recipes/plant/{key}.plant.yml").into(),
                text: text.to_owned(),
            })
            .collect();
        library.load_builtin_files(&[PlantRecipe::KIND], files);
        library
    }
}
