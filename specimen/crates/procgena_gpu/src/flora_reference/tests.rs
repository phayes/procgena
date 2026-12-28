use super::Reference;
use procgena_flora::{GameLevel, import_treegen};
use serde_json::{Value, json};

#[test]
fn catalogue_geometry_matches_upstream() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../../../../flora/crates/procgena_flora/data/reference.json"
    ))
    .unwrap();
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
    // form for both distance profiles even when the native recipe has fronds.
    for (recipe, game, mobile) in [
        (crate::test_library::flora("tg_english_oak"), 39_006, 11_488),
        (crate::test_library::flora("tg_douglas_fir"), 25_262, 6_562),
        (
            crate::test_library::treegen_flora("tg_salal"),
            19_324,
            6_344,
        ),
        (crate::test_library::flora("tg_western_sword_fern"), 6, 4),
    ] {
        let mut o = recipe.flora.clone();
        o.game_level = GameLevel::Game;
        for (lower, triangles) in [(false, game), (true, mobile)] {
            let plan = o.plan(lower).unwrap();
            assert_eq!(
                (plan.wood.idx.len() + plan.foliage.idx.len()) / 3,
                triangles,
                "{} lower={lower}",
                recipe.key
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
    let oracle: Value = serde_json::from_str(include_str!(
        "../../../../../flora/crates/procgena_flora/data/reference.json"
    ))
    .unwrap();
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
    let oak = crate::test_library::flora("tg_english_oak")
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
    let fern = crate::test_library::flora("tg_western_sword_fern")
        .flora
        .reference_specimen()
        .unwrap();
    assert_eq!(fern.merged(0, &leaf).unwrap().triangle_count(), 61136);
    assert_eq!(fern.merged(1, &leaf).unwrap().triangle_count(), 6);
}
