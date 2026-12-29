//! Plants through the year. `seasons.json` holds what ProcThreeTree does with the same recipes:
//! `flora/tools/seasons.mjs` records it.
use procgena_flora::{
    FloraOptions, Recipe, Stage, calendar_species, has_calendar, has_dead_stems, import_treegen,
    species,
};
use serde_json::{Map, Value, json};

fn read(input: &Value) -> FloraOptions {
    import_treegen(&input.to_string())
        .unwrap_or_else(|error| panic!("{input}: {error}"))
        .options
}

/// The recipe and its season under the names that `seasons.mjs` uses.
fn state(recipe: &Recipe) -> Value {
    let s = recipe.season.as_ref().expect("a season");
    let stage = match s.stage {
        Stage::Winter => "winter",
        Stage::Dormant => "dormant",
        Stage::Emerging => "emerging",
        Stage::Vegetative => "vegetative",
        Stage::Bud => "bud",
        Stage::Bloom => "bloom",
        Stage::Fading => "fading",
        Stage::Seed => "seed",
        Stage::Fall => "fall",
    };
    json!({
        "height": recipe.height, "spread": recipe.spread, "density": recipe.density,
        "leafSize": recipe.leaf_size, "unfurl": recipe.unfurl,
        "leaf": recipe.leaf, "tips": recipe.tips,
        "autumn": recipe.autumn, "autumnColour": recipe.autumn_colour,
        "habit": recipe.habit, "barkType": recipe.bark_type, "organ": recipe.organ,
        "leaves": s.leaves, "flowers": s.open_flowers(), "seed": s.ripe_fruit(),
        "resting": s.resting, "rosette": s.rosette, "runnersOnly": s.runners_only,
        "spentStems": s.spent_stems, "stubble": s.stubble, "thatch": s.thatch,
        "lodging": s.lodging, "flush": s.flush, "panicleStep": s.panicle_step,
        "clusters": s.clusters, "variant": s.variant, "stage": stage,
        // On shrubs from the farm calendars, the tips have the colour of the fruit.
        "fruit": s.fruit_colour.as_ref().filter(|_| s.clusters),
    })
}

fn same(ours: &Value, theirs: &Value) -> bool {
    match (ours.as_f64(), theirs.as_f64()) {
        (Some(a), Some(b)) => (a - b).abs() <= 1e-5 * b.abs().max(1e-3),
        _ => ours == theirs,
    }
}

#[test]
fn every_calendar_matches_treegen() {
    let rows: Vec<Value> = serde_json::from_str(include_str!("seasons.json")).unwrap();
    let mut checked = 0;
    for row in &rows {
        let mut expected = Map::new();
        for day in (1..=361).step_by(10) {
            // Each day holds what changed since the one before.
            if let Some(changed) = row["days"][day.to_string()].as_object() {
                expected.extend(changed.clone());
            }

            let mut input = json!({"species": row["species"], "seed": row["seed"], "day": day});
            if let Some(cutback) = row["cutback"].as_u64() {
                input["cutback"] = cutback.into();
            }
            if let Some(ahead) = row["ahead"].as_u64() {
                input["siteDay"] = (day + ahead).min(365).into();
            }
            let ours = state(&read(&input).on_its_day().recipe);
            for (key, theirs) in &expected {
                // `null` stands for a setting that this kind of plant doesn't have.
                if theirs.is_null() && !matches!(key.as_str(), "panicleStep" | "variant" | "fruit")
                {
                    continue;
                }
                assert!(
                    same(&ours[key], theirs),
                    "{input}: {key} is {}, not {theirs}",
                    ours[key]
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 300_000, "{checked}");
    let mut recorded: Vec<_> = rows
        .iter()
        .map(|r| r["species"].as_str().unwrap())
        .collect();
    recorded.sort_unstable();
    recorded.dedup();
    assert!(calendar_species().eq(recorded));
}

#[test]
fn a_plant_without_a_day_stays_as_it_is() {
    for species in species() {
        let options = read(&json!({ "species": species }));
        let mut expected = options.clone();
        expected.recipe.seed = options.default_seed;
        assert_eq!(options.on_its_day(), expected, "{species}");
    }
}

#[test]
fn a_tree_keeps_the_habit_that_it_was_given() {
    let dated = |habit: &str, day: u32| {
        let mut options = read(&json!({"species": "Staghorn Sumac", "day": day}));
        options.recipe.habit = habit.into();
        options.on_its_day().recipe
    };

    // Resting in spring, with the fruit of last year.
    assert!(!dated("natural", 100).is_barren());
    let pollarded = dated("pollarded", 100);
    assert_eq!(pollarded.habit, "pollarded");
    assert_eq!(pollarded.density, 0.);
    assert_eq!(dated("pollarded", 200).habit, "pollarded");
    // A tree that is bare by choice stays so in summer.
    assert!(dated("winter", 200).is_barren());
    assert!(dated("dead", 200).is_barren());
}

#[test]
fn only_plants_with_a_calendar_have_a_day() {
    for species in species() {
        let fields = [
            ("day", has_calendar(species)),
            ("cutback", has_dead_stems(species)),
            ("siteDay", has_dead_stems(species)),
        ];
        for (key, applies) in fields {
            let input = json!({"species": species, key: 80});
            assert_eq!(
                import_treegen(&input.to_string()).is_ok(),
                applies,
                "{input}"
            );
        }
    }
    let error = |day: i32| {
        let mut options = read(&json!({"species": "Sassafras"}));
        options.recipe.day = u32::try_from(day).ok();
        options.validate().is_err()
    };
    assert_eq!([0, 1, 365, 366].map(error), [true, false, false, true]);
}

#[test]
fn a_dated_recipe_is_drawn_and_never_saved() {
    let options = read(&json!({"species": "Wild Bergamot", "day": 206}));
    let dated = options.on_its_day();
    assert_eq!(dated, options.on_its_day());
    assert_eq!(dated, dated.on_its_day());

    // The saved recipe holds the day, and nothing that follows from it.
    let saved = serde_json::to_value(&options).unwrap();
    assert_eq!(saved["recipe"]["day"], 206);
    assert_eq!(saved["recipe"].get("season"), None);
    assert_eq!(
        serde_json::from_value::<FloraOptions>(saved).unwrap(),
        options
    );

    // Plants of another day don't share a specimen, and one without a day keeps its own.
    let undated = read(&json!({"species": "Wild Bergamot"}));
    let ids = [
        &options,
        &undated,
        &read(&json!({"species": "Wild Bergamot", "day": 207})),
    ]
    .map(FloraOptions::pool_id);
    assert!(ids[0] != ids[1] && ids[0] != ids[2]);
}

#[test]
fn treegen_calendar_settings_are_imported() {
    let import = |species: &str, phenology: Value| {
        import_treegen(&json!({"species": species, "phenology": phenology}).to_string()).unwrap()
    };
    let dates = |r: &Recipe| [r.day, r.cutback, r.site_day];
    let grass = import(
        "Prairie Dropseed",
        json!({"day": 100.4, "cutback": true, "siteDay": 94}),
    );
    assert_eq!(
        dates(&grass.options.recipe),
        [Some(100), Some(79), Some(94)]
    );
    let tree = import("Sassafras", json!({"day": 100, "cutback": 80}));
    assert_eq!(dates(&tree.options.recipe), [Some(100), None, None]);
    let oak = import("English Oak", json!({"day": 100}));
    assert_eq!(dates(&oak.options.recipe), [None; 3]);
    assert_eq!(oak.diagnostics.len(), 1);
    assert_eq!(import("Sassafras", json!(false)).options.recipe.day, None);
}
