//! The plant recipes of the assets folder are the code catalogue's.

use procgena_core::library::{Library, assets_dir};
use procgena_plant::PlantRecipe;

/// Every built-in plant reads from its file in the assets folder with the
/// same key, name, description, group and settings as the code's.
#[test]
fn the_assets_folder_holds_the_code_catalogue() {
    let mut library = Library::new();
    library.register::<PlantRecipe>();
    library
        .load_assets(&assets_dir())
        .expect("the assets folder reads");
    assert_eq!(library.problems(), &[]);

    // The folder holds the code's keys, no more and no fewer.
    let mut folder: Vec<String> = std::fs::read_dir(assets_dir().join("recipes/plant"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter_map(|name| name.strip_suffix(".plant.yml").map(str::to_owned))
        .collect();
    folder.sort();
    let mut code: Vec<String> = PlantRecipe::all()
        .map(|recipe| recipe.key.to_string())
        .collect();
    code.sort();
    assert_eq!(folder, code);
    let mut listed: Vec<String> = library
        .entries("plant")
        .into_iter()
        .map(|entry| entry.key)
        .collect();
    listed.sort();
    assert_eq!(listed, code);

    // Each file reads as the code's recipe.
    for recipe in PlantRecipe::all() {
        let key = &recipe.key;
        let file = library
            .resolve::<PlantRecipe>(key)
            .unwrap_or_else(|error| panic!("{key}: {error}"));
        assert_eq!(file.key, recipe.key);
        assert_eq!(file.name, recipe.name, "{key}");
        assert_eq!(file.description, recipe.description, "{key}");
        assert_eq!(file.group, recipe.group, "{key}");
        assert_eq!(file.plant, recipe.plant, "{key}");
    }
}
