//! The built-in recipe files in the assets folder are the recipes in code.

use procgena_core::library::{BUILTIN, Layer, Library, Problem, Reference, assets_dir};
use procgena_core::recipe::Recipe;
use procgena_fruit::{FlowerRecipe, FruitRecipe};

/// A library of the fruit kinds that reads the assets folder. It fails on
/// any problem other than a folder of a kind it doesn't register.
fn library() -> Library {
    let mut library = Library::new();
    library.register::<FruitRecipe>();
    library.register::<FlowerRecipe>();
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
fn every_fruit_file_is_its_recipe_in_code() {
    let library = library();
    assert_eq!(folder_keys::<FruitRecipe>(), code_keys::<FruitRecipe>());
    assert_eq!(
        file_keys::<FruitRecipe>(&library),
        code_keys::<FruitRecipe>()
    );
    for code in FruitRecipe::all() {
        let file = library
            .resolve::<FruitRecipe>(&Reference::qualified(BUILTIN, &code.key))
            .unwrap();
        assert_eq!(*file, *code, "{}", code.key);
        assert_eq!(
            file.fruit.options_hash(),
            code.fruit.options_hash(),
            "{}",
            code.key
        );
    }
}

#[test]
fn every_flower_file_is_its_recipe_in_code() {
    let library = library();
    assert_eq!(folder_keys::<FlowerRecipe>(), code_keys::<FlowerRecipe>());
    assert_eq!(
        file_keys::<FlowerRecipe>(&library),
        code_keys::<FlowerRecipe>()
    );
    for code in FlowerRecipe::all() {
        let file = library
            .resolve::<FlowerRecipe>(&Reference::qualified(BUILTIN, &code.key))
            .unwrap();
        assert_eq!(*file, *code, "{}", code.key);
        assert_eq!(
            file.flower.options_hash(),
            code.flower.options_hash(),
            "{}",
            code.key
        );
    }
}
