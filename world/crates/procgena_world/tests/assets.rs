//! The built-in World files in the assets folder are the recipes in code.

use procgena_core::library::{BUILTIN, Layer, Library, Reference, assets_dir};
use procgena_core::recipe::Recipe;
use procgena_world::WorldRecipe;

/// A library of Worlds that reads the assets folder. It fails on any
/// problem.
fn library() -> Library {
    let mut library = Library::new();
    library.register::<WorldRecipe>();
    library.load_assets(&assets_dir()).unwrap();
    assert!(library.problems().is_empty(), "{:?}", library.problems());
    library
}

/// The keys of the built-in Worlds in `library`, sorted.
fn file_keys(library: &Library) -> Vec<String> {
    let mut keys: Vec<String> = library
        .entries(WorldRecipe::KIND)
        .into_iter()
        .filter(|entry| entry.layer == Layer::BuiltIn)
        .map(|entry| entry.key)
        .collect();
    keys.sort();
    keys
}

/// The keys of the files in the assets folder's World folder, sorted.
fn folder_keys() -> Vec<String> {
    let suffix = format!(".{}.yml", WorldRecipe::KIND);
    let folder = assets_dir().join("recipes").join(WorldRecipe::KIND);
    let mut keys: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .filter_map(|name| name.strip_suffix(&suffix).map(str::to_owned))
        .collect();
    keys.sort();
    keys
}

/// The keys of the Worlds in code, sorted.
fn code_keys() -> Vec<String> {
    let mut keys: Vec<String> = WorldRecipe::all()
        .map(|recipe| recipe.key.to_string())
        .collect();
    keys.sort();
    keys
}

#[test]
fn every_world_file_is_its_recipe_in_code() {
    let library = library();
    assert_eq!(folder_keys(), code_keys());
    assert_eq!(file_keys(&library), code_keys());
    for code in WorldRecipe::all() {
        let file = library
            .resolve::<WorldRecipe>(&Reference::qualified(BUILTIN, &code.key))
            .unwrap();
        assert_eq!(*file, *code, "{}", code.key);
    }
}
