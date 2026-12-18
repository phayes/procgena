use std::sync::{Arc, LazyLock};

use procgena_core::library::{Library, assets_dir};
use procgena_flora::{FloraRecipe, GameLevel, import_treegen, slot_seed};
use serde_json::{Value, json};

/// A library of flora with the built-in recipes of the assets folder.
fn library() -> Library {
    static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
        let mut library = Library::new();
        library.register::<FloraRecipe>();
        library
            .load_assets(&assets_dir())
            .expect("the assets folder reads");
        library
    });
    LIBRARY.clone()
}

/// Every built-in flora recipe, in the library's order.
fn recipes() -> Vec<Arc<FloraRecipe>> {
    let library = library();
    library
        .entries("flora")
        .into_iter()
        .map(|entry| library.resolve(&entry.key).unwrap())
        .collect()
}

#[test]
fn native_defaults_and_sparse_imports_are_identical() {
    let library = library();
    for recipe in recipes() {
        let p = &recipe.flora;
        let json = json!({"kind":"treegen-plant","version":1,"species":p.recipe.species,"detail":p.recipe.detail});
        let mut imported = import_treegen(&json.to_string()).unwrap().options;
        imported.game_level = p.game_level;
        assert_eq!(&imported, p);
        let text = recipe.to_yaml(None);
        assert_eq!(FloraRecipe::from_yaml("saved", &text).unwrap().flora, *p);
        let copy = library
            .read::<FloraRecipe>(
                "derived",
                &format!("base: {}\nflora:\n  default_seed: 0\n", recipe.key),
            )
            .unwrap();
        assert_eq!(copy.flora.default_seed, 0);
        assert_eq!(copy.flora.pool_id(), p.pool_id());
    }
}

#[test]
fn recipe_and_slot_seed_domains_are_separate() {
    let mut options = import_treegen(r#"{"species":"English Oak","seed":0}"#)
        .unwrap()
        .options;
    assert_eq!(options.validated_recipe().unwrap().seed, 0);
    let id = options.specimen_id(799, 0);
    options.game_level = GameLevel::Mobile;
    options.default_seed = 334;
    assert_eq!(options.specimen_id(799, 0), id);
    assert_ne!(options.specimen_id(799, 1), id);
    options.recipe.leaf_size += 0.01;
    assert_ne!(options.specimen_id(799, 0), id);
    assert_eq!(slot_seed(0), 0);
    assert_eq!(slot_seed(1 << 31), 500000);
    assert_eq!(slot_seed(u32::MAX), 999999);
}
#[test]
fn donors_overrides_and_legacy_height() {
    let saved = r##"{"kind":"treegen-plant","version":1,"species":"English Oak","height":14,"leafSource":"Douglas Fir","barkSource":"Salal","bark":"#123456","leafRibs":null,"lod":{"profile":"mobile"}}"##;
    let import = import_treegen(saved).unwrap();
    assert_eq!(import.options.game_level, GameLevel::Full);
    let r = import.options.recipe;
    assert_eq!(r.height_mode, "legacy");
    assert_eq!(r.bark_type, "scaly");
    assert_eq!(r.leaf_curl, 0.);
    assert_eq!(r.bark, "#123456");
    assert_eq!(r.shape, "needle");
    assert_eq!(r.leaf_ribs, None);
    assert_eq!(
        import_treegen(r#"{"species":"English Oak","height":14}"#)
            .unwrap()
            .options
            .recipe
            .height_mode,
        "natural"
    );
}
#[test]
fn json_limits_and_strict_yaml() {
    let imported =
        import_treegen(r#"{"species":"Salal","seed":-4,"height":88,"branches":3.5}"#).unwrap();
    assert_eq!(imported.diagnostics.len(), 3);
    assert_eq!(imported.options.default_seed, 0);
    assert_eq!(imported.options.recipe.height, 6.);
    assert_eq!(imported.options.recipe.branches, 4);
    let error = library()
        .read::<FloraRecipe>("invalid", "base: tg_salal\nflora:\n  recipe: {height: 88}")
        .unwrap_err();
    assert!(error.to_string().contains("recipe.height"));
    for (field, bad) in [
        ("species", json!("Oakish")),
        ("version", json!(2)),
        ("kind", json!("treegen-forest")),
        ("bark", json!("brown")),
        ("density", Value::Null),
        ("shader", json!({})),
        ("epiphytes", json!([])),
        ("branchSketch", json!({})),
        ("leafSource", json!("nonexistent")),
        ("lod", json!(2)),
    ] {
        let mut input = json!({"species":"English Oak"});
        input[field] = bad;
        let e = import_treegen(&input.to_string()).unwrap_err();
        assert!(e.contains(field), "{field} {e}");
    }
}

#[test]
fn texture_names_list_a_named_bark_texture_only() {
    let maple = library()
        .resolve::<FloraRecipe>("tg_bigleaf_maple")
        .unwrap();
    assert_eq!(maple.flora.texture_names(), ["bigleaf_maple_bark"]);
    assert!(
        procgena_flora::FloraOptions::default()
            .texture_names()
            .is_empty()
    );
}
