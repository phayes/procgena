//! The built-in recipe files in the assets folder are the recipes in code.

use procgena_clump::ClumpRecipe;
use procgena_core::library::{BUILTIN, Layer, Library, Problem, Reference, assets_dir};
use procgena_core::recipe::Recipe;

/// A library of clumps that reads the assets folder. It fails on any
/// problem other than a folder of a kind it doesn't register.
fn library() -> Library {
    let mut library = Library::new();
    library.register::<ClumpRecipe>();
    library.load_assets(&assets_dir()).unwrap();
    let problems: Vec<Problem> = library
        .problems()
        .into_iter()
        .filter(|problem| !matches!(problem, Problem::UnknownKind { .. }))
        .collect();
    assert!(problems.is_empty(), "{problems:?}");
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

#[test]
fn every_clump_file_is_its_recipe_in_code() {
    let library = library();
    assert_eq!(folder_keys::<ClumpRecipe>(), code_keys::<ClumpRecipe>());
    assert_eq!(
        file_keys::<ClumpRecipe>(&library),
        code_keys::<ClumpRecipe>()
    );
    for code in ClumpRecipe::all() {
        let file = library
            .resolve::<ClumpRecipe>(&Reference::qualified(BUILTIN, &code.key))
            .unwrap();
        assert_eq!(*file, *code, "{}", code.key);
        assert_eq!(file.clump.pool_id(), code.clump.pool_id(), "{}", code.key);
    }
}
