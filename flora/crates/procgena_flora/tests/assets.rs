//! The built-in recipe files in the assets folder are the recipes in code,
//! and every species profile has a recipe.

use std::collections::BTreeSet;

use procgena_core::library::{BUILTIN, Entry, Layer, Library, Reference, assets_dir};
use procgena_core::recipe::Recipe;
use procgena_flora::{FloraRecipe, profile, species};

/// A library of flora that reads the assets folder. It fails on any
/// problem.
fn library() -> Library {
    let mut library = Library::new();
    library.register::<FloraRecipe>();
    library.load_assets(&assets_dir()).unwrap();
    assert_eq!(library.problems(), &[], "the assets folder reads cleanly");
    library
}

/// The built-in flora entries of `library`.
fn built_in(library: &Library) -> Vec<Entry> {
    library
        .entries(FloraRecipe::KIND)
        .into_iter()
        .filter(|entry| entry.layer == Layer::BuiltIn)
        .collect()
}

/// The keys of the flora files in the assets folder, sorted.
fn folder_keys() -> Vec<String> {
    let dir = assets_dir().join("recipes").join(FloraRecipe::KIND);
    let suffix = format!(".{}.yml", FloraRecipe::KIND);
    let mut keys: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter_map(|name| name.strip_suffix(&suffix).map(str::to_owned))
        .collect();
    keys.sort();
    keys
}

#[test]
fn every_flora_file_is_its_recipe_in_code() {
    let library = library();
    let entries = built_in(&library);

    // The same keys in the folder, in code and in the library.
    let mut code_keys: Vec<String> = FloraRecipe::all().map(|r| r.key.to_string()).collect();
    code_keys.sort();
    let mut library_keys: Vec<String> = entries.iter().map(|e| e.key.clone()).collect();
    library_keys.sort();
    assert_eq!(folder_keys(), code_keys);
    assert_eq!(library_keys, code_keys);

    // Each file has the code recipe's name, group and settings. Its
    // aliases are the species' botanical and other names, and its tags the
    // species' tags; the code recipe appends those to its description, so
    // descriptions aren't compared.
    for code in FloraRecipe::all() {
        let file = library
            .resolve::<FloraRecipe>(&Reference::qualified(BUILTIN, &code.key))
            .unwrap();
        assert_eq!(file.name, code.name, "{}", code.key);
        assert_eq!(file.group, code.group, "{}", code.key);
        assert_eq!(file.flora, code.flora, "{}", code.key);
        assert_eq!(file.flora.pool_id(), code.flora.pool_id(), "{}", code.key);

        let entry = entries.iter().find(|e| e.key == code.key).unwrap();
        let catalogue = &profile(&code.flora.recipe.species).unwrap()["catalogue"];
        let aliases: Vec<&str> = std::iter::once(&catalogue["botanicalName"])
            .chain(catalogue.get("alias"))
            .map(|v| v.as_str().unwrap())
            .collect();
        let tags: Vec<&str> = catalogue["tags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(entry.aliases, aliases, "{}", code.key);
        assert_eq!(entry.tags, tags, "{}", code.key);
    }
}

#[test]
fn every_profile_has_a_recipe_and_every_recipe_a_profile() {
    let library = library();
    let mut named = BTreeSet::new();
    for entry in built_in(&library) {
        let recipe = library.resolve::<FloraRecipe>(&entry.key).unwrap();
        let name = recipe.flora.recipe.species.clone();
        assert!(
            profile(&name).is_some(),
            "{} names no profile: {name}",
            entry.key
        );
        named.insert(name);
    }
    let profiles: BTreeSet<String> = species().map(str::to_owned).collect();
    let missing: Vec<&String> = profiles.difference(&named).collect();
    assert!(missing.is_empty(), "profiles without a recipe: {missing:?}");
}
