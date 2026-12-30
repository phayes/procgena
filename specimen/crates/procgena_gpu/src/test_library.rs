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

/// The two built-in bigleaf maples with the authored maple card in place of single leaves.
/// Their key is that of the maple and `_card`.
const CARD_MAPLES: [&str; 2] = ["tg_bigleaf_maple", "tg_bigleaf_maple_medium"];

/// The built-in flora recipe `key`, or one of [`CARD_MAPLES`].
///
/// # Panics
///
/// If there is none.
pub(crate) fn flora(key: &str) -> Arc<FloraRecipe> {
    static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
        let mut library = library();
        for maple in CARD_MAPLES {
            let text = format!(
                "base: builtin:{maple}\nflora:\n  recipe:\n    leafCard: maple\n    density: 0.12\n"
            );
            let key = format!("{maple}_card");
            library.add("flora", &key, &text, None).unwrap();
        }
        library
    });
    LIBRARY
        .resolve(key)
        .unwrap_or_else(|error| panic!("no flora recipe {key}: {error}"))
}

/// The recipe `key` with only its species, seed and level kept, and every other setting
/// as TreeGen has it for that species. Its leaves are cards.
///
/// # Panics
///
/// If there is no recipe `key`.
pub(crate) fn treegen_flora(key: &str) -> Arc<FloraRecipe> {
    let mut recipe = (*flora(key)).clone();
    let input = serde_json::json!({
        "species": recipe.flora.recipe.species,
        "seed": recipe.flora.default_seed,
        "detail": "balanced",
    });
    let mut options = procgena_flora::import_treegen(&input.to_string())
        .unwrap()
        .options;
    options.game_level = recipe.flora.game_level;
    recipe.flora = options;
    Arc::new(recipe)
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
