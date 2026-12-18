//! The built-in flora files in the assets folder and the species profiles
//! agree.

use std::collections::BTreeSet;

use procgena_core::library::{Entry, Layer, Library, assets_dir};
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

/// The built-in flora entries of `library` made from the species profiles:
/// every one but the variations of the Studio collection, in the group
/// `Studio`.
fn built_in(library: &Library) -> Vec<Entry> {
    library
        .entries(FloraRecipe::KIND)
        .into_iter()
        .filter(|entry| entry.layer == Layer::BuiltIn && entry.group != "Studio")
        .collect()
}

#[test]
fn every_file_has_its_species_names_and_tags() {
    let library = library();
    for entry in built_in(&library) {
        let recipe = library.resolve::<FloraRecipe>(&entry.key).unwrap();
        let catalogue = &profile(&recipe.flora.recipe.species).unwrap()["catalogue"];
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
        assert_eq!(entry.aliases, aliases, "{}", entry.key);
        assert_eq!(entry.tags, tags, "{}", entry.key);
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
    assert_eq!(built_in(&library).len(), 1463);
}
