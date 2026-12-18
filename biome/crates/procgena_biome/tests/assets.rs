//! The Biome recipes of the assets folder are the code catalogue's.

use procgena_biome::BiomeRecipe;
use procgena_core::library::Reference;

mod support;

/// Every built-in Biome reads from its file in the assets folder with the
/// same key, name, description, group, seed, Terrain and Ecotope rules as
/// the code's.
#[test]
fn the_assets_folder_holds_the_code_catalogue() {
    let library = support::library();
    assert_eq!(library.problems(), &[]);

    // The folder holds the code's keys, no more and no fewer.
    let mut folder: Vec<String> =
        std::fs::read_dir(procgena_core::library::assets_dir().join("recipes/biome"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter_map(|name| name.strip_suffix(".biome.yml").map(str::to_owned))
            .collect();
    folder.sort();
    let mut code: Vec<String> = BiomeRecipe::all().map(|r| r.key.to_string()).collect();
    code.sort();
    assert_eq!(folder, code);

    // Each file reads as the code's recipe.
    let files = BiomeRecipe::built_in(&library).unwrap();
    assert_eq!(files.len(), code.len());
    for file in &files {
        let key = &file.key;
        let code = BiomeRecipe::named(key).unwrap();
        assert_eq!(file.name, code.name, "{key}");
        assert_eq!(file.description, code.description, "{key}");
        assert_eq!(file.group, code.group, "{key}");
        assert_eq!(file.default_seed, code.default_seed, "{key}");
        assert_eq!(
            file.biome.terrain_options(0),
            code.biome.terrain_options(0),
            "{key}"
        );
        // The same Terrain recipe, whether written with its layer or not.
        let terrain = |recipe: &BiomeRecipe| {
            let reference = recipe.biome.terrain.reference.as_ref().unwrap();
            Reference::parse(reference.as_str().unwrap())
                .unwrap()
                .key
                .to_owned()
        };
        assert_eq!(terrain(file), terrain(code), "{key}");
        assert_eq!(file.biome.ecotope_rules, code.biome.ecotope_rules, "{key}");
    }
}
