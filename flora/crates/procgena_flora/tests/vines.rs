//! The built-in vine recipes, their settings and `vine.meta.yml`.

use std::sync::Arc;

use procgena_core::library::{Library, assets_dir};
use procgena_core::meta::{ChoiceLists, KindMeta, SettingPath, assert_in_step};
use procgena_core::recipe::{Recipe, to_value};
use procgena_flora::GameLevel;
use procgena_flora::vine::{
    VINE_META, VineHabit, VineMix, VineOptions, VinePlant, VineRecipe, VineStyle,
};

/// A library of the vine kind with the built-in recipes of the assets folder.
fn library() -> Library {
    let mut library = Library::new();
    library.register::<VineRecipe>();
    library.load_assets(&assets_dir()).unwrap();
    library
}

/// Every built-in vine recipe of `library`.
fn recipes(library: &Library) -> Vec<Arc<VineRecipe>> {
    library
        .entries(VineRecipe::KIND)
        .into_iter()
        .map(|entry| library.resolve(&entry.key).unwrap())
        .collect()
}

/// Valid settings that grow English ivy.
fn ivy() -> VineOptions {
    VineOptions {
        mix: VineMix {
            english_ivy: 1.0,
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn the_metadata_is_in_step_with_the_options() {
    let meta = KindMeta::parse(VINE_META).unwrap();
    let mut samples = vec![("default".to_owned(), to_value(&VineOptions::default()))];
    samples.extend(
        recipes(&library())
            .iter()
            .map(|recipe| (recipe.key.to_string(), to_value(&recipe.vine))),
    );
    assert_in_step(&meta, &samples, &ChoiceLists::new(), &[]);
}

#[test]
fn tools_show_the_flower_settings_of_plants_that_flower() {
    let meta = KindMeta::parse(VINE_META).unwrap();
    for recipe in recipes(&library()) {
        let value = to_value(&recipe.vine);
        let shown = |path: &str| meta.is_shown(&SettingPath::parse(path), &value);
        for plant in VinePlant::ALL {
            if recipe.vine.flower_colors.of(plant).is_some() {
                let grows = recipe.vine.mix.share(plant) > 0.0;
                let path = format!("flower_colors.{}", plant.key());
                assert_eq!(shown(&path), grows, "{} {path}", recipe.key);
            }
        }
    }
}

#[test]
fn every_plant_has_a_recipe_with_its_names() {
    let library = library();
    let recipes = recipes(&library);
    assert_eq!(recipes.len(), VinePlant::ALL.len());
    for plant in VinePlant::ALL {
        let recipe = library.resolve::<VineRecipe>(plant.key()).unwrap();
        assert_eq!(recipe.name, plant.traits().name);
        assert!(!recipe.description.is_empty(), "{}", recipe.key);
        let plants: Vec<_> = recipe.vine.mix.plants().collect();
        assert_eq!(plants, [(plant, 1.0)], "{}", recipe.key);
        assert!(recipe.vine.start.foot != recipe.vine.start.edges);
    }
    for entry in library.entries(VineRecipe::KIND) {
        let plant = VinePlant::ALL.into_iter().find(|p| p.key() == entry.key);
        assert_eq!(entry.aliases, [plant.unwrap().traits().latin]);
    }
}

#[test]
fn recipes_round_trip_through_their_files() {
    let library = library();
    let ivy = library.resolve::<VineRecipe>("english_ivy").unwrap();
    for recipe in recipes(&library) {
        let read = VineRecipe::from_yaml(&recipe.key, &recipe.to_yaml(None)).unwrap();
        assert_eq!(read.vine, recipe.vine, "{}", recipe.key);
        let text = recipe.to_yaml(Some(&ivy));
        let read = library.read::<VineRecipe>(&recipe.key, &text).unwrap();
        assert_eq!(read.vine, recipe.vine, "{} over ivy", recipe.key);
    }
}

#[test]
fn settings_out_of_range_are_refused_by_name() {
    type Change = fn(&mut VineOptions);
    let cases: [(&str, Change); 10] = [
        ("vine.length", |o| o.length = 13.0),
        ("vine.thickness", |o| o.thickness = 0.2),
        ("vine.leaf_size", |o| o.leaf_size = f32::NAN),
        ("vine.flowers", |o| o.flowers = -0.1),
        ("vine.uneven", |o| o.uneven = 1.1),
        ("vine.climb_height", |o| o.climb_height = 0.4),
        ("vine.climb_width", |o| o.climb_width = 7.0),
        ("vine.mix.boston_ivy", |o| o.mix.boston_ivy = 0.01),
        ("vine.mix needs", |o| o.mix = VineMix::default()),
        ("vine.flower_colors.bougainvillea", |o| {
            o.flower_colors.bougainvillea = 0x100_0000;
        }),
    ];
    assert_eq!(ivy().validate(), Ok(()));
    for (name, change) in cases {
        let mut options = ivy();
        change(&mut options);
        let error = options.validate().unwrap_err();
        assert!(error.contains(name), "{name}: {error}");
    }
}

#[test]
fn at_most_six_plants_grow_together() {
    let mut mix = VineMix {
        english_ivy: 1.0,
        boston_ivy: 0.5,
        creeping_jenny: 0.05,
        golden_pothos: 0.3,
        star_jasmine: 0.2,
        bougainvillea: 0.1,
        ..Default::default()
    };
    assert_eq!(VineOptions { mix, ..ivy() }.validate(), Ok(()));
    mix.ivy_geranium = 0.1;
    let error = VineOptions { mix, ..ivy() }.validate().unwrap_err();
    assert!(error.contains("at most 6"), "{error}");
}

#[test]
fn the_growth_style_overrides_what_a_plant_does_by_itself() {
    for plant in VinePlant::ALL {
        for (style, habit) in [
            (VineStyle::Automatic, plant.traits().habit),
            (VineStyle::Hang, VineHabit::Hang),
            (VineStyle::Climb, VineHabit::Climb),
            (VineStyle::Both, VineHabit::Both),
        ] {
            assert_eq!(VineOptions { style, ..ivy() }.habit(plant), habit);
        }
    }
}

#[test]
fn the_seed_and_the_detail_are_not_part_of_a_vines_name() {
    let base = ivy();
    let same = VineOptions {
        default_seed: 9,
        game_level: GameLevel::Mobile,
        ..base.clone()
    };
    assert_eq!(base.pool_id(), same.pool_id());
    let longer = VineOptions {
        length: 2.0,
        ..base.clone()
    };
    assert_ne!(base.pool_id(), longer.pool_id());
}
