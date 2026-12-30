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
    // Recipes with settings of their own. Every other recipe is its species as imported.
    const DESIGNED: [&str; 10] = [
        "alpine_fir",
        "black_spruce",
        "copper_beech",
        "field_maple",
        "tg_bigleaf_maple",
        "tg_bigleaf_maple_medium",
        "tg_salal",
        "tg_salal_bush",
        "tg_salmonberry",
        "wild_cherry",
    ];
    let library = library();
    for recipe in recipes() {
        let p = &recipe.flora;
        let json = json!({"kind":"treegen-plant","version":1,"species":p.recipe.species,"detail":p.recipe.detail});
        let mut imported = import_treegen(&json.to_string()).unwrap().options;
        imported.game_level = p.game_level;
        let designed = DESIGNED.contains(&&*recipe.key);
        assert_eq!(imported != *p, designed, "{}", recipe.key);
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
fn plants_default_to_modelled_leaves() {
    let mut modelled = 0;
    let mut cards = vec![];
    for name in procgena_flora::species() {
        let input = json!({ "species": name });
        let recipe = import_treegen(&input.to_string()).unwrap().options.recipe;
        let small = !recipe.planes.is_empty();
        let kind = &procgena_flora::profile(name).unwrap()["plantKind"];
        let woody = kind == "tree" || kind == "shrub";
        let expected = match (small, procgena_flora::has_sprigs(name)) {
            (true, _) => "closeup",
            (_, true) => "sprigs",
            _ => "balanced",
        };
        assert_eq!(recipe.detail, expected, "{name}");
        modelled += usize::from(small);
        if woody && expected == "balanced" {
            cards.push(name);
        }
    }
    assert_eq!(modelled, 571);
    assert!(cards.is_empty(), "{cards:?} still use cards");

    // An explicit `balanced` setting overrides the default and keeps leaf cards.
    let cards = import_treegen(r#"{"species":"Lady Fern","detail":"balanced"}"#).unwrap();
    assert_eq!(cards.options.recipe.detail, "balanced");
}

#[test]
fn sprigs_are_refused_where_they_would_show_the_wrong_leaves() {
    let read = |recipe: Value| import_treegen(&recipe.to_string());
    let oak = read(json!({"species": "English Oak", "detail": "sprigs"}))
        .unwrap()
        .options;
    assert!(oak.recipe.uses_sprigs());

    // Turning off sprigs should give the oak with cards and leave other settings alone.
    let cards = read(json!({"species": "English Oak", "detail": "balanced"}))
        .unwrap()
        .options;
    assert_eq!(oak.without_sprigs(), cards);
    assert_eq!(cards.without_sprigs(), cards);

    for species in procgena_flora::species() {
        let grown = read(json!({"species": species, "detail": "sprigs"}));
        assert_eq!(
            grown.is_ok(),
            procgena_flora::has_sprigs(species),
            "{species}"
        );
    }
    for (key, value) in [
        ("leafSource", json!("Salal")),
        ("leafCard", json!("oak")),
        ("leafCard", json!("maple")),
        ("leafForm", json!("bilobed")),
        ("basalNotch", json!(0.3)),
        ("splitTip", json!(0.46)),
        ("habit", json!("uprooted")),
    ] {
        let mut recipe = json!({"species": "English Oak", key: value});
        let fallback = read(recipe.clone()).unwrap().options.recipe;
        assert_eq!(fallback.detail, "balanced", "{key}");
        recipe["detail"] = "sprigs".into();
        let error = read(recipe).unwrap_err();
        assert!(error.contains(key), "{key}: {error}");
    }

    // A maple's sprigs can replace its card, on the branches that the card needs.
    let maple = |key: &str, value: Value| {
        read(json!({"species": "Bigleaf Maple", "detail": "sprigs", key: value}))
    };
    assert!(maple("leafCard", json!("maple")).is_ok());
    assert!(maple("leafCard", json!("oak")).is_err());
}

#[test]
fn stem_settings_suit_the_kind_of_shrub() {
    let read = |species: &str, key: &str, value: Value| {
        import_treegen(&json!({"species": species, key: value}).to_string())
    };
    // Canes can stand apart, but they have a form of their own.
    assert!(read("Salal", "stemSpacing", json!(0.3)).is_ok());
    assert!(read("Salal", "stemForm", json!("wand")).is_ok());
    assert!(read("American Elderberry", "stemSpacing", json!(0.3)).is_ok());
    for (species, key, value) in [
        ("American Elderberry", "stemForm", json!("wand")),
        ("American Elderberry", "newGrowth", json!(1)),
        ("English Oak", "stemSpacing", json!(0.3)),
        ("English Oak", "stemForm", json!("wand")),
        ("Salal", "stemForm", json!("vine")),
    ] {
        let error = read(species, key, value).unwrap_err();
        assert!(error.contains(key), "{species} {key}: {error}");
    }

    // The defaults leave the identity of a plant as it was, and other values change it.
    let salal = import_treegen(r#"{"species":"Salal"}"#).unwrap().options;
    let spread = read("Salal", "stemSpacing", json!(0.3)).unwrap().options;
    let wand = read("Salal", "stemForm", json!("wand")).unwrap().options;
    assert_ne!(spread.specimen_id(799, 0), salal.specimen_id(799, 0));
    assert_ne!(wand.specimen_id(799, 0), salal.specimen_id(799, 0));
}

#[test]
fn branch_settings_suit_trees_with_ordinary_limbs() {
    let read = |species: &str, key: &str, value: Value| {
        import_treegen(&json!({"species": species, key: value}).to_string())
    };
    let settings = [
        ("crook", json!(0.6)),
        ("stemHeight", json!(0.3)),
        ("leaderGirth", json!(0.4)),
        ("branchGirth", json!(0.6)),
        ("forkAngle", json!(55)),
        ("forkLength", json!(0.7)),
        ("crownDome", json!(0)),
        ("barkDrift", json!(0.2)),
    ];
    for (key, value) in settings {
        // Each changes the identity of a tree, and its default leaves it as it was.
        let oak = import_treegen(r#"{"species":"English Oak"}"#)
            .unwrap()
            .options;
        let changed = read("English Oak", key, value.clone()).unwrap().options;
        assert_ne!(changed.pool_id(), oak.pool_id(), "{key}");
        let usual = procgena_flora::profile("English Oak").unwrap()["settings"][key].clone();
        let same = read("English Oak", key, usual).unwrap().options;
        assert_eq!(same.pool_id(), oak.pool_id(), "{key}");

        for species in ["Coconut Palm", "Salal", "Tasmanian Blue Gum"] {
            let error = read(species, key, value.clone()).unwrap_err();
            assert!(error.contains(key), "{species} {key}: {error}");
        }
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
