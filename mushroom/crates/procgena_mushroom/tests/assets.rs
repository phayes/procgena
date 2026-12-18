//! The built-in recipe files in the assets folder are the recipes in code.

use procgena_core::library::{BUILTIN, Layer, Library, Reference, assets_dir};
use procgena_core::recipe::Recipe;
use procgena_mushroom::MushroomRecipe;

/// A library of mushrooms that reads the assets folder. It fails on any
/// problem.
fn library() -> Library {
    let mut library = Library::new();
    library.register::<MushroomRecipe>();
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

#[test]
fn every_mushroom_file_is_its_recipe_in_code() {
    let library = library();
    assert_eq!(
        folder_keys::<MushroomRecipe>(),
        code_keys::<MushroomRecipe>()
    );
    assert_eq!(
        file_keys::<MushroomRecipe>(&library),
        code_keys::<MushroomRecipe>()
    );
    for code in MushroomRecipe::all() {
        let file = library
            .resolve::<MushroomRecipe>(&Reference::qualified(BUILTIN, &code.key))
            .unwrap();
        assert_eq!(*file, *code, "{}", code.key);
        assert_eq!(file.mushroom.pool(), code.mushroom.pool(), "{}", code.key);
    }
}
