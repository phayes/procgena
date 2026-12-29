//! The built-in produce recipes, and `produce.meta.yml` beside the options.

use std::sync::Arc;

use procgena_core::library::{Library, assets_dir};
use procgena_core::meta::{ChoiceLists, KindMeta, SettingPath, assert_in_step};
use procgena_core::recipe::{Recipe, to_value};
use procgena_fruit::{PRODUCE_META, ProduceForm, ProduceOptions, ProduceRecipe};

/// A library of the produce kind with the built-in recipes of the assets
/// folder.
fn library() -> Library {
    let mut library = Library::new();
    library.register::<ProduceRecipe>();
    library.load_assets(&assets_dir()).unwrap();
    library
}

/// Every built-in produce recipe of `library`.
fn recipes(library: &Library) -> Vec<Arc<ProduceRecipe>> {
    library
        .entries(ProduceRecipe::KIND)
        .into_iter()
        .map(|entry| library.resolve(&entry.key).unwrap())
        .collect()
}

#[test]
fn the_metadata_is_in_step_with_the_options() {
    let meta = KindMeta::parse(PRODUCE_META).unwrap();
    let mut samples = vec![("default".to_owned(), to_value(&ProduceOptions::default()))];
    samples.extend(
        recipes(&library())
            .iter()
            .map(|recipe| (recipe.key.to_string(), to_value(&recipe.produce))),
    );
    assert_in_step(&meta, &samples, &ChoiceLists::new(), &[]);
}

#[test]
fn tools_show_the_settings_that_a_form_uses() {
    let meta = KindMeta::parse(PRODUCE_META).unwrap();
    for form in ProduceForm::ALL {
        let options = ProduceOptions {
            form,
            ..Default::default()
        };
        let value = to_value(&options);
        let shown = |path: &str| meta.is_shown(&SettingPath::parse(path), &value);
        for (path, used) in [
            ("shape.length", form.stretches()),
            ("shape.girth", form.stretches()),
            ("shape.taper", form.has_outline()),
            ("shape.shoulder", form.has_outline()),
            ("shape.bend", form.has_outline()),
            ("shape.stem", form.has_stem()),
            ("shape.hairs", form.has_hairs()),
            ("shape.tail", form.has_tail()),
            ("cut.kind", form.can_be_cut()),
        ] {
            assert_eq!(shown(path), used, "{form:?} {path}");
        }
        assert!(!shown("cut.at") && !shown("cut.size"), "{form:?}");
    }
}

#[test]
fn every_form_has_a_recipe_and_every_recipe_a_description() {
    let recipes = recipes(&library());
    assert_eq!(recipes.len(), 40);
    for form in ProduceForm::ALL {
        assert!(
            recipes.iter().any(|recipe| recipe.produce.form == form),
            "{form:?}"
        );
    }
    for recipe in &recipes {
        recipe.produce.validate().unwrap();
        assert!(!recipe.description.is_empty(), "{}", recipe.key);
        assert!(
            ["Fruit", "Fruiting vegetables", "Roots, bulbs and heads"].contains(&&*recipe.group),
            "{}",
            recipe.key
        );
    }
}

#[test]
fn recipes_round_trip_through_their_files() {
    let library = library();
    let apple = library.resolve::<ProduceRecipe>("apple_fruit").unwrap();
    for recipe in recipes(&library) {
        let read = ProduceRecipe::from_yaml(&recipe.key, &recipe.to_yaml(None)).unwrap();
        assert_eq!(read.produce, recipe.produce, "{}", recipe.key);
        let text = recipe.to_yaml(Some(&apple));
        let read = library.read::<ProduceRecipe>(&recipe.key, &text).unwrap();
        assert_eq!(read.produce, recipe.produce, "{} over apple", recipe.key);
    }
}

#[test]
fn a_file_with_a_setting_out_of_range_is_refused() {
    let error = ProduceRecipe::from_yaml("bent", "produce:\n  shape: {bend: 1.5}\n").unwrap_err();
    assert!(error.to_string().contains("shape.bend"), "{error}");
}
