use std::sync::{Arc, LazyLock};

use procgena_core::library::{Library, assets_dir};
use procgena_flora::{
    FloraRecipe, GameLevel, StemCount, grown_stems, import_treegen, most_stems, slot_seed,
    stem_count,
};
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
}

#[test]
fn trees_keep_their_sprigs_whatever_their_leaves_and_habit() {
    let settings = [
        ("leafSource", json!("Salal")),
        ("leafForm", json!("bilobed")),
        ("basalNotch", json!(0.3)),
        ("splitTip", json!(0.46)),
        ("habit", json!("uprooted")),
    ];
    let cards = procgena_flora::LEAF_KINDS.map(|card| ("leafCard", json!(card)));
    for (key, value) in settings.into_iter().chain(cards) {
        for species in ["English Oak", "Bigleaf Maple", "Scots Pine"] {
            let recipe = json!({"species": species, key: value});
            let grown = import_treegen(&recipe.to_string());
            let grown = grown.unwrap_or_else(|error| panic!("{recipe}: {error}"));
            assert!(grown.options.recipe.uses_sprigs(), "{recipe}");
        }
    }
}

#[test]
fn modelled_cards_have_leaves_of_their_own() {
    let grown = |recipe: Value| import_treegen(&recipe.to_string()).unwrap().options.recipe;
    for card in procgena_flora::LEAF_KINDS {
        // The leaves are those of a species that has them, in place of the picture.
        let oak = grown(json!({"species": "English Oak", "leafCard": card}));
        assert!(oak.uses_card(), "{card}");
        let modelled = oak.with_modelled_card();
        assert!(!modelled.uses_card(), "{card}");
        assert!(modelled.uses_sprigs(), "{card}");
        let bare = card.starts_with("bare_twig");
        assert_eq!(modelled.density == 0., bare, "{card}");
        assert!(bare || modelled.leaf_source != oak.leaf_source, "{card}");

        // A plant that asks for cards keeps its picture.
        let flat = json!({"species": "English Oak", "leafCard": card, "detail": "balanced"});
        let flat = grown(flat);
        assert_eq!(flat.with_modelled_card(), flat, "{card}");
    }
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
        ("English Oak", "stemForm", json!("wand")),
        ("Salal", "stemForm", json!("vine")),
        ("Salal", "stemForm", json!("slender")),
        ("Salal", "stems", json!(2)),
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

fn tree(settings: Value) -> procgena_flora::Recipe {
    import_treegen(&settings.to_string())
        .unwrap()
        .options
        .recipe
}

#[test]
fn trees_start_with_the_stems_of_their_species() {
    for (species, stems, form, spacing) in [
        ("Karo", 3, "slender", 0.305),
        ("Karoo Kuni-bush", 8, "slender", 0.106),
        ("Golden Cane Palm", 5, "slender", 0.328),
        ("Paper Birch", 3, "slender", 0.),
        ("Grey Mangrove", 3, "slender", 0.),
        ("English Oak", 1, "trunks", 0.),
        // Slender stems can't carry these crowns, so there is no form to choose.
        ("River Red Gum", 1, "", 0.),
        ("Doum Palm", 1, "", 0.),
    ] {
        let recipe = tree(json!({"species": species}));
        let found = (recipe.stems, recipe.stem_form.as_str());
        assert_eq!(found, (stems, form), "{species}");
        let off = (recipe.stem_spacing - spacing).abs();
        assert!(off < 1e-9, "{species}: {}", recipe.stem_spacing);
        assert_eq!(grown_stems(&recipe), stems, "{species}");
    }
    let gum = json!({"species": "River Red Gum", "stemForm": "slender"});
    assert!(import_treegen(&gum.to_string()).is_err());
}

/// The species that have several stems in nature, with their number.
const NATURAL_STEMS: [(&str, u32); 50] = [
    // Shrubby trees that branch from the ground.
    ("Swamp Paperbark", 6),
    ("Kermes Oak", 7),
    ("Water Birch", 6),
    ("Grey Willow", 7),
    ("Almond Willow", 7),
    ("Basket Willow", 9),
    ("Lemon Thorn", 7),
    ("Lemon Pistil-bush", 7),
    ("African Linden", 6),
    ("Sandpaper Fig", 8),
    ("Natal Plum", 9),
    ("Dune Poison Bush", 8),
    ("Candle Thorn", 7),
    ("Karoo Kuni-bush", 8),
    ("White Raisin", 6),
    ("Donkey Berry", 9),
    ("Small Lavender Croton", 5),
    ("Flame Thorn", 6),
    ("Common Sourberry", 8),
    ("Puzzle Bush", 8),
    ("Whau", 3),
    ("Māhoe", 3),
    ("Five Finger", 2),
    ("Patē", 3),
    ("Kānuka", 3),
    ("Ngaio", 2),
    ("Karo", 3),
    ("Māpou", 4),
    ("Houpara", 4),
    ("Large-leaved Kōwhai", 2),
    ("Akiraho", 3),
    // Palms and a tree fern that grow in clumps.
    ("Golden Cane Palm", 5),
    ("Madagascar Cane Palm", 2),
    ("Baron’s Palm", 4),
    ("Bactris major", 6),
    ("Cape Date Palm", 4),
    ("Whekī", 3),
    // Trees whose other stems leave the foot of the first.
    ("Grey Mangrove", 3),
    ("Black Mangrove", 3),
    ("Paper Birch", 3),
    ("Himalayan Birch", 3),
    ("River Birch", 3),
    ("Black Alder", 3),
    ("Açaí Palm", 3),
    ("Mountain Birch", 3),
    ("Andean Polylepis", 3),
    ("Polylepis", 3),
    ("Polylepis reticulata", 3),
    ("Polylepis incana", 3),
    ("Polylepis pauta", 3),
];

#[test]
fn species_keep_their_natural_number_of_stems() {
    let several: std::collections::BTreeMap<_, _> = NATURAL_STEMS.into();
    for species in several.keys() {
        assert!(procgena_flora::profile(species).is_some(), "{species}");
    }
    for species in procgena_flora::species() {
        let kind = &procgena_flora::profile(species).unwrap()["plantKind"];
        if kind == "tree" {
            let stems = tree(json!({"species": species})).stems;
            let expected = several.get(species).copied().unwrap_or(1);
            assert_eq!(stems, expected, "{species}");
        }
    }
}

#[test]
fn a_palm_has_no_more_stems_than_leafy_fronds() {
    let most = |species: &str, habit: &str, density: f64| {
        let settings =
            json!({"species": species, "habit": habit, "branches": 24, "density": density});
        most_stems(&tree(settings))
    };
    // Pollarding halves the 24 fronds to 12, and leaves every third of those.
    assert_eq!(most("Coconut Palm", "natural", 1.), 16);
    assert_eq!(most("Coconut Palm", "pollarded", 1.), 4);

    // A sparse fan palm has fewer blades. One without any is bare however many stems it has.
    let [bare, sparse, full] = [0., 0.4, 1.8].map(|n| most("Moriche Palm", "natural", n));
    assert_eq!((bare, full), (16, 16));
    assert!((2..9).contains(&sparse), "{sparse}");

    // Of the nine fronds that pollarding leaves on this one, the lowest three are dry.
    let palm = json!({"species": "California Fan Palm", "habit": "pollarded"});
    assert_eq!(most_stems(&tree(palm)), 6);

    // Pruning takes the lowest fronds.
    let palm = json!({"species": "Coconut Palm", "habit": "pruned", "branches": 12});
    assert_eq!(most_stems(&tree(palm)), 8);
}

#[test]
fn every_species_can_grow_the_stems_that_it_starts_with() {
    for species in procgena_flora::species() {
        let kind = &procgena_flora::profile(species).unwrap()["plantKind"];
        if kind != "tree" || stem_count(species) != StemCount::Recipe {
            continue;
        }
        let recipe = tree(json!({"species": species}));
        assert!(recipe.stems >= 1, "{species}");
        assert_eq!(grown_stems(&recipe), recipe.stems, "{species}");
        for habit in ["sapling", "old"] {
            let mut aged = recipe.clone();
            aged.habit = habit.into();
            assert_eq!(grown_stems(&aged), recipe.stems, "{species}, {habit}");
        }
    }
}

#[test]
fn a_tree_has_no_more_stems_than_branches() {
    let kuni = |stems: u32, branches: u32| {
        tree(json!({"species": "Karoo Kuni-bush", "stems": stems, "branches": branches}))
    };
    assert_eq!(most_stems(&kuni(8, 15)), 15);
    assert_eq!(most_stems(&kuni(8, 40)), 16);
    assert_eq!(grown_stems(&kuni(16, 15)), 15);
    assert_eq!(grown_stems(&kuni(4, 15)), 4);

    // Scaffold arms take branches too: the four of a boab, and up to six of a black box, whose
    // strongest can take a second branch.
    let armed = |species: &str, branches: u32| {
        most_stems(&tree(json!({"species": species, "branches": branches})))
    };
    assert_eq!(armed("Australian Boab", 13), 9);
    assert_eq!(armed("Black Box", 16), 9);
    assert_eq!(armed("Black Box", 3), 1);

    // The stems of a snow gum are part of its crown.
    let gum = tree(json!({"species": "Snow Gum", "stems": 4}));
    assert_eq!(grown_stems(&gum), 1);

    // A young lancewood is a bare pole, whatever its branches say.
    let pole = tree(json!({"species": "Toothed Lancewood", "stems": 4, "branches": 9}));
    assert_eq!(grown_stems(&pole), 1);
}

#[test]
fn pollarding_leaves_one_slender_stem() {
    let pollard =
        |species: &str| tree(json!({"species": species, "stems": 3, "habit": "pollarded"}));
    let karo = pollard("Karo");
    assert_eq!((grown_stems(&karo), most_stems(&karo)), (1, 1));

    // Full trunks stay, and so do the stems of species that grow them in their own way.
    let mut trunks = karo;
    trunks.stem_form = "trunks".into();
    assert_eq!(grown_stems(&trunks), 3);
    assert_eq!(grown_stems(&pollard("Paper Birch")), 3);
}

#[test]
fn branch_settings_suit_trees_with_ordinary_limbs() {
    let read = |species: &str, key: &str, value: Value| {
        import_treegen(&json!({"species": species, key: value}).to_string())
    };
    let settings = [
        ("crook", json!(0.6), json!(0)),
        ("crownDome", json!(0), json!(null)),
    ];
    for (key, value, usual) in settings {
        // Each changes the identity of a tree, and its default leaves it as it was.
        let oak = import_treegen(r#"{"species":"English Oak"}"#)
            .unwrap()
            .options;
        let pool = |v: &Value| {
            let read = read("English Oak", key, v.clone()).unwrap();
            read.options.pool_id()
        };
        assert_ne!(pool(&value), oak.pool_id(), "{key}");
        assert_eq!(pool(&usual), oak.pool_id(), "{key}");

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
fn recipe_files_never_hold_a_base_seed() {
    // Reading refuses one, even the default.
    for seed in [0, 9] {
        let file = format!("base: tg_salal\nflora:\n  base_seed: {seed}");
        let error = library().read::<FloraRecipe>("seeded", &file).unwrap_err();
        assert!(error.to_string().contains("base_seed"), "{error}");
    }

    // Writing leaves it out.
    let salal = library().resolve::<FloraRecipe>("tg_salal").unwrap();
    let mut seeded = (*salal).clone();
    seeded.flora.base_seed = 9;
    for base in [None, Some(&*salal)] {
        let file = procgena_core::recipe::write(&seeded, base);
        assert!(!file.contains("base_seed"), "{file}");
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
