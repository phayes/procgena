//! The built-in Ecotope files in the assets folder are the recipes in code.

use procgena_biome::EcotopeRecipe;
use procgena_core::library::{
    BUILTIN, Layer, Library, Reference, assets_dir, fill_in_references, restore_references,
    setting_mut,
};
use procgena_core::recipe::{Recipe, to_value};
use serde_json::Value;

/// A library of every kind an Ecotope names that reads the assets folder.
/// It fails on any problem.
fn library() -> Library {
    let mut library = Library::new();
    procgena_biome::register(&mut library);
    library.load_assets(&assets_dir()).unwrap();
    assert!(library.problems().is_empty(), "{:?}", library.problems());
    library
}

/// The keys of the built-in Ecotopes in `library`, sorted.
fn file_keys(library: &Library) -> Vec<String> {
    let mut keys: Vec<String> = library
        .entries(EcotopeRecipe::KIND)
        .into_iter()
        .filter(|entry| entry.layer == Layer::BuiltIn)
        .map(|entry| entry.key)
        .collect();
    keys.sort();
    keys
}

/// The keys of the files in the assets folder's Ecotope folder, sorted.
fn folder_keys() -> Vec<String> {
    let suffix = format!(".{}.yml", EcotopeRecipe::KIND);
    let folder = assets_dir().join("recipes").join(EcotopeRecipe::KIND);
    let mut keys: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .filter_map(|name| name.strip_suffix(&suffix).map(str::to_owned))
        .collect();
    keys.sort();
    keys
}

/// The keys of the Ecotopes in code, sorted.
fn code_keys() -> Vec<String> {
    let mut keys: Vec<String> = EcotopeRecipe::all()
        .map(|recipe| recipe.key.to_string())
        .collect();
    keys.sort();
    keys
}

#[test]
fn every_ecotope_file_is_its_recipe_in_code() {
    let library = library();
    assert_eq!(folder_keys(), code_keys());
    assert_eq!(file_keys(&library), code_keys());
    for code in EcotopeRecipe::all() {
        let file = library
            .resolve::<EcotopeRecipe>(&Reference::qualified(BUILTIN, &code.key))
            .unwrap();
        assert_eq!(
            (&file.name, &file.description, &file.group),
            (&code.name, &code.description, &code.group),
            "{}",
            code.key
        );
        let (file, code_tree) = (to_value(&file.ecotope), to_value(&code.ecotope));
        assert_eq!(
            written(file.clone()),
            qualified(written(code_tree.clone())),
            "{}",
            code.key
        );
        assert_eq!(filled(file), filled(code_tree), "{}", code.key);
    }
}

/// `settings` with each link replaced by what its author wrote.
fn written(mut settings: Value) -> Value {
    restore_references(&mut settings);
    settings
}

/// `settings` with each link replaced by the settings it names.
fn filled(mut settings: Value) -> Value {
    fill_in_references(&mut settings);
    settings
}

/// `settings`, an Ecotope's settings tree as its author wrote it, with
/// each reference that names no namespace given the built-in one, as a
/// built-in file's are read.
fn qualified(mut settings: Value) -> Value {
    for slot in (EcotopeRecipe::references().slots)(&settings) {
        let bare = Reference::parse(&slot.reference).is_ok_and(|r| r.namespace.is_none());
        if bare {
            // A slot is either the reference itself or a map that names it
            // as its `base`.
            let target = setting_mut(&mut settings, &slot.path).unwrap();
            let target = match target {
                Value::Object(map) => map.get_mut("base").unwrap(),
                reference => reference,
            };
            *target = Value::from(Reference::qualified(BUILTIN, &slot.reference));
        }
    }
    settings
}
