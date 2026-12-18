//! The built-in recipe files in the assets folder are the recipes in code.

use procgena_core::library::{BUILTIN, Layer, Library, Reference, assets_dir, fill_in_references};
use procgena_core::recipe::{Recipe, to_value};
use procgena_tree::TreeRecipe;
use procgena_tree::procgena_fruit::{FlowerRecipe, FruitRecipe};
use serde_json::Value;

/// A library of trees, fruit and flowers that reads the assets folder. It
/// fails on any problem.
fn library() -> Library {
    let mut library = Library::new();
    library
        .register::<TreeRecipe>()
        .register::<FruitRecipe>()
        .register::<FlowerRecipe>();
    library.load_assets(&assets_dir()).unwrap();
    assert!(library.problems().is_empty(), "{:?}", library.problems());
    library
}

/// The keys of `P`'s built-in recipes in `library`, sorted.
fn file_keys<P: Recipe>(library: &Library) -> Vec<String> {
    let mut keys: Vec<String> = library
        .entries(P::KIND)
        .into_iter()
        .filter(|entry| entry.layer == Layer::BuiltIn)
        .map(|entry| entry.key)
        .collect();
    keys.sort();
    keys
}

/// The keys of the files in the assets folder's `P` folder, sorted.
fn folder_keys<P: Recipe>() -> Vec<String> {
    let suffix = format!(".{}.yml", P::KIND);
    let mut keys: Vec<String> = std::fs::read_dir(assets_dir().join("recipes").join(P::KIND))
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .filter_map(|name| name.strip_suffix(&suffix).map(str::to_owned))
        .collect();
    keys.sort();
    keys
}

/// The keys of `P`'s recipes in code, sorted.
fn code_keys<P: Recipe>() -> Vec<String> {
    let mut keys: Vec<String> = P::all().map(|recipe| recipe.key().to_owned()).collect();
    keys.sort();
    keys
}

/// The settings of `recipe` with every fruit and flower link replaced by
/// the settings it names.
fn resolved(recipe: &TreeRecipe) -> Value {
    let mut value = to_value(&recipe.tree);
    fill_in_references(&mut value);
    value
}

#[test]
fn every_tree_file_is_its_recipe_in_code() {
    let library = library();
    assert_eq!(folder_keys::<TreeRecipe>(), code_keys::<TreeRecipe>());
    assert_eq!(file_keys::<TreeRecipe>(&library), code_keys::<TreeRecipe>());
    for code in TreeRecipe::all() {
        let key = &code.key;
        let file = library
            .resolve::<TreeRecipe>(&Reference::qualified(BUILTIN, key))
            .unwrap();
        assert_eq!(file.key, code.key);
        assert_eq!(file.name, code.name, "{key}");
        assert_eq!(file.description, code.description, "{key}");
        assert_eq!(file.group, code.group, "{key}");
        assert_eq!(resolved(&file), resolved(code), "{key}");
        assert_eq!(file.tree.pool_id(), code.tree.pool_id(), "{key}");
        assert_eq!(file.tree.cache_key(), code.tree.cache_key(), "{key}");
    }
}
