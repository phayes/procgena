use procgena_flora::{FloraPreset, GameLevel, import_treegen, slot_seed};
use serde_json::{Value, json};

#[test]
fn native_defaults_and_sparse_imports_are_identical() {
    for preset in FloraPreset::all() {
        let p = &preset.flora;
        let json = json!({"kind":"treegen-plant","version":1,"species":p.recipe.species,"detail":p.recipe.detail});
        let mut imported = import_treegen(&json.to_string()).unwrap().options;
        imported.game_level = p.game_level;
        assert_eq!(&imported, p);
        let text = preset.to_yaml(None);
        assert_eq!(FloraPreset::from_yaml("saved", &text).unwrap().flora, *p);
        let copy = FloraPreset::from_yaml(
            "derived",
            &format!("base: {}\nflora:\n  default_seed: 0\n", preset.key),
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
    let error = FloraPreset::from_yaml("invalid", "base: tg_salal\nflora:\n  recipe: {height: 88}")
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
fn catalogue_geometry_matches_upstream() {
    let oracle: Value = serde_json::from_str(include_str!("../data/reference.json")).unwrap();
    for row in oracle["rows"].as_array().unwrap() {
        let options = import_treegen(&row["input"].to_string()).unwrap().options;
        assert_eq!(options.default_seed, row["seed"].as_u64().unwrap() as u32);
        let plan = options.plan(false).unwrap();
        assert_eq!(
            plan.wood.idx.len() / 3,
            row["wood"].as_u64().unwrap() as usize
        );
        assert_eq!(
            plan.foliage.idx.len() / 3,
            row["foliage"].as_u64().unwrap() as usize,
            "{}",
            row["input"]
        );
        assert_eq!(plan.leaves, row["leaves"].as_u64().unwrap() as usize);
        for surface in [&plan.wood, &plan.foliage] {
            assert!(
                surface
                    .idx
                    .iter()
                    .all(|&i| (i as usize) < surface.pos.len())
            );
            assert!(surface.pos.iter().flatten().all(|f| f.is_finite()));
        }
    }
}

#[test]
fn balanced_reductions_match_treegen_catalogue() {
    // TreeGen 2.17.2 editor/library-stats.json. The editor uses the balanced
    // form for both distance profiles even when the native preset has fronds.
    for (preset, game, mobile) in [
        (FloraPreset::tg_english_oak(), 39_006, 11_488),
        (FloraPreset::tg_douglas_fir(), 25_262, 6_562),
        (FloraPreset::tg_salal(), 19_324, 6_344),
        (FloraPreset::tg_western_sword_fern(), 6, 4),
    ] {
        let mut o = preset.flora.clone();
        o.game_level = GameLevel::Game;
        for (lower, triangles) in [(false, game), (true, mobile)] {
            let plan = o.plan(lower).unwrap();
            assert_eq!(
                (plan.wood.idx.len() + plan.foliage.idx.len()) / 3,
                triangles,
                "{} lower={lower}",
                preset.key
            );
        }
    }
}

#[test]
fn card_layout_survives_reduction() {
    for (planes, density, high, low) in [
        ("flat", 1, 1, 1),
        ("cross", 1, 2, 2),
        ("star", 1, 3, 2),
        ("hash", 1, 4, 2),
        ("star", 0, 0, 0),
    ] {
        let input = json!({"species":"Western Sword Fern","planes":planes,"density":density,"resolution":512.0});
        let mut options = import_treegen(&input.to_string()).unwrap().options;
        options.game_level = GameLevel::Game;
        for (lower, count) in [(false, high), (true, low)] {
            let plan = options.plan(lower).unwrap();
            assert_eq!(plan.leaves, count);
            assert_eq!(plan.foliage.idx.len(), count * 6);
        }
    }
}

#[test]
fn legacy_woodland_project_geometry() {
    let oracle: Value = serde_json::from_str(include_str!("../data/reference.json")).unwrap();
    let woodland = &oracle["woodland"];
    let input = woodland["recipe"].to_string();
    assert!(
        import_treegen(&input)
            .unwrap_err()
            .contains("recipe.shader")
    );
    let base = procgena_flora::import_treegen_base(&input).unwrap();
    assert!(base.omitted_shader && base.diagnostics.iter().any(|d| d.contains("shader")));
    let options = base.options;
    assert_eq!(options.recipe.height_mode, woodland["heightMode"]);
    let plan = options.plan(false).unwrap();
    assert_eq!(
        (plan.wood.idx.len() + plan.foliage.idx.len()) / 3,
        woodland["triangles"].as_u64().unwrap() as usize
    );
}

#[test]
fn reference_parts_and_game_levels() {
    use procgena_specimen::{TagFilter, tags};
    let oak = FloraPreset::tg_english_oak()
        .flora
        .reference_specimen()
        .unwrap();
    let bark = TagFilter::any_of([tags::BARK]);
    let leaf = TagFilter::any_of([tags::LEAF]);
    for (level, count) in [39006, 11488].into_iter().enumerate() {
        let wood = oak.merged(level, &bark).unwrap().triangle_count();
        let crown = oak.merged(level, &leaf).unwrap().triangle_count();
        assert!(wood > 0 && crown > 0);
        assert_eq!(wood + crown, count);
    }
    let fern = FloraPreset::tg_western_sword_fern()
        .flora
        .reference_specimen()
        .unwrap();
    assert_eq!(fern.merged(0, &leaf).unwrap().triangle_count(), 61136);
    assert_eq!(fern.merged(1, &leaf).unwrap().triangle_count(), 6);
}
