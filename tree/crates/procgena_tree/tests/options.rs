//! Check defaults, recipes, `.tree.yml` files and option validation.

mod common;

use std::path::Path;

use glam::Vec3;
use procgena_core::library::restore_references;
use procgena_tree::procgena_fruit::{ClusterKind, Facing, FruitOptions, ItemShape};
use procgena_tree::{
    AttachedFruit, BarkUvMode, OptionsError, RecipeFileError, Tree, TreeOptions, TreeRecipe,
};

/// Default tree settings that grow default fruit and flowers.
fn with_clusters() -> TreeOptions {
    TreeOptions {
        fruit: Some(AttachedFruit::default()),
        flowers: Some(AttachedFruit::default()),
        ..TreeOptions::default()
    }
}

/// The tree's fruit settings, which must be present.
fn fruit(options: &mut TreeOptions) -> &mut AttachedFruit {
    options.fruit.as_mut().unwrap()
}

/// The tree's flower settings, which must be present.
fn flowers(options: &mut TreeOptions) -> &mut AttachedFruit {
    options.flowers.as_mut().unwrap()
}
use serde_json::Value;

/// Reads a file in the crate's folder.
fn crate_file(path: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path))
        .unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// The names of the files in a folder of the crate that end with `suffix`.
fn files_ending(folder: &str, suffix: &str) -> Vec<String> {
    let mut names: Vec<String> =
        std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(folder))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.ends_with(suffix))
            .collect();
    names.sort();
    names
}

/// Reads tree recipe file text through a library of the built-ins, with
/// the default key used by these tests.
fn tree_yaml(text: &str) -> Result<TreeOptions, RecipeFileError> {
    common::library()
        .read::<TreeRecipe>("test", text)
        .map(|recipe| recipe.tree)
}

/// Each recipe is its file in `recipes/`, and writes and reads back equal.
#[test]
fn recipe_files_match_the_catalogue() {
    let mut expected: Vec<String> = TreeRecipe::all()
        .map(|recipe| format!("{}.tree.yml", recipe.key))
        .collect();
    expected.sort();
    assert_eq!(files_ending("recipes", ".tree.yml"), expected);

    let library = common::library();
    let other = TreeRecipe::oak_medium();
    for recipe in TreeRecipe::all() {
        let key = &recipe.key;
        let file = library
            .read::<TreeRecipe>(key, &crate_file(&format!("recipes/{key}.tree.yml")))
            .unwrap_or_else(|error| panic!("{key}: {error}"));
        assert_eq!(file.key, recipe.key);
        assert_eq!(file.tree, recipe.tree, "{key}");
        assert_eq!(file.name, recipe.name, "{key}");
        assert_eq!(file.description, recipe.description, "{key}");
        assert_eq!(file.group, recipe.group, "{key}");

        for base in [None, Some(other)] {
            let text = recipe.to_yaml(base);
            let read = library
                .read::<TreeRecipe>(key, &text)
                .unwrap_or_else(|error| panic!("{key}: {error}\n{text}"));
            assert_eq!(read.tree, recipe.tree, "{key}\n{text}");
            assert_eq!(read.name, recipe.name, "{key}");
            assert_eq!(read.description, recipe.description, "{key}");
            assert_eq!(read.group, recipe.group, "{key}");
        }
    }
}

#[test]
fn recipes_are_valid_and_found_by_key() {
    for recipe in TreeRecipe::all() {
        assert_eq!(recipe.tree.validate(), Ok(()), "{}", recipe.name);
        assert_eq!(TreeRecipe::named(&recipe.key), Some(recipe));
    }
    assert_eq!(TreeRecipe::named("maple"), None);
}

#[test]
fn partial_yaml_keeps_nested_defaults() {
    let options = tree_yaml(
        "tree:\n  \
           branch: { angle: { \"1\": 10 }, levels: 2 }\n  \
           trellis: { position: { z: 5 } }\n  \
           leaves: { billboard: single }\n",
    )
    .unwrap();

    let mut expected = TreeOptions::default();
    expected.branch.angle[1] = 10.0;
    expected.branch.levels = 2;
    expected.trellis.position = Vec3::new(0.0, 0.0, 5.0);
    expected.leaves.billboard = procgena_tree::Billboard::Single;
    assert_eq!(options, expected);
}

#[test]
fn bark_uv_mode_defaults_to_continuous_and_reads_from_yaml() {
    assert_eq!(TreeOptions::default().bark.uv_mode, BarkUvMode::Continuous);
    for recipe in common::tree_recipes() {
        assert_eq!(recipe.tree.bark.uv_mode, BarkUvMode::Continuous);
    }
    let options = tree_yaml("tree:\n  bark: { uv_mode: mirrored }\n").unwrap();
    assert_eq!(options.bark.uv_mode, BarkUvMode::Mirrored);
    let value = serde_json::to_value(&options).unwrap();
    assert_eq!(value["bark"]["uv_mode"], "mirrored");
}

/// Trees grow no fruit or flowers by default, and `placement.density` reads
/// from a file, with the other cluster settings at their defaults.
#[test]
fn cluster_density_reads_from_yaml() {
    let defaults = TreeOptions::default();
    assert_eq!(defaults.fruit, None);
    assert_eq!(defaults.flowers, None);

    let options = tree_yaml("tree:\n  fruit: { placement: { density: 1.5 } }\n").unwrap();
    let fruit = options.fruit.unwrap();
    assert_eq!(fruit.placement.density, 1.5);
    assert_eq!(fruit.fruit, FruitOptions::default());

    // The pussy willow recipe is leafless and places catkins by density.
    let willow = &common::tree_recipe("spring_pussy_willow").tree;
    assert_eq!(willow.leaves.count, 0);
    assert!(willow.fruit.as_ref().unwrap().placement.density > 0.0);
}

/// Read through a library, a tree file names its fruit by a fruit recipe
/// key and its flowers by a flower recipe key, or gives settings over a
/// `base` recipe; an unknown key is an error.
#[test]
fn fruit_reads_as_a_recipe_key_or_settings_over_a_base() {
    let options = tree_yaml("tree:\n  fruit: { fruit: apple }\n").unwrap();
    assert_eq!(options.fruit.unwrap().fruit, common::fruit("apple"));

    let options =
        tree_yaml("tree:\n  flowers: { fruit: { base: dogwood_bloom, maturity: 0.2 } }\n").unwrap();
    let flowers = options.flowers.unwrap().fruit;
    assert_eq!(flowers.maturity, 0.2);
    assert_eq!(flowers.item, common::flower("dogwood_bloom").item);

    assert!(tree_yaml("tree:\n  fruit: { fruit: quince }\n").is_err());
}

/// A tree's `fruit` names a fruit recipe and its `flowers` a flower recipe:
/// a recipe of the other kind is refused in each.
#[test]
fn fruit_and_flowers_each_name_their_own_kind() {
    let error = tree_yaml("tree:\n  fruit: { fruit: dogwood_bloom }\n").unwrap_err();
    assert!(error.to_string().contains("dogwood_bloom"), "{error}");
    let error = tree_yaml("tree:\n  flowers: { fruit: { base: apple } }\n").unwrap_err();
    assert!(error.to_string().contains("apple"), "{error}");
}

/// A fruit recipe key can only be looked up by a library: read without one,
/// it is refused.
#[test]
fn a_fruit_recipe_key_needs_a_library() {
    let error = TreeRecipe::from_yaml("test", "tree:\n  fruit: { fruit: apple }\n").unwrap_err();
    assert!(
        error
            .to_string()
            .contains("\"apple\" can't be looked up without a library"),
        "{error}"
    );
}

/// A tree writes back the fruit recipe it was read with, and its settings
/// in full once they are changed.
#[test]
fn fruit_writes_back_its_recipe_until_changed() {
    let mut options = tree_yaml("tree:\n  fruit: { fruit: apple }\n").unwrap();
    let mut value = serde_json::to_value(&options).unwrap();
    restore_references(&mut value);
    assert_eq!(value["fruit"]["fruit"], "apple");

    fruit(&mut options).fruit.settings_mut().maturity = 0.5;
    let value = serde_json::to_value(&options).unwrap();
    assert_eq!(value["fruit"]["fruit"]["maturity"], 0.5);
}

#[test]
fn unknown_settings_are_rejected() {
    let options = tree_yaml("tree:\n  default_seed: 4\n").unwrap();
    let expected = TreeOptions {
        default_seed: 4,
        ..TreeOptions::default()
    };
    assert_eq!(options, expected);

    for text in [
        "tree:\n  colour: 1\n",
        "tree:\n  branch: { extra: true }\n",
        "tree:\n  branch: { angle: { \"7\": 1 } }\n",
    ] {
        assert!(
            matches!(tree_yaml(text), Err(RecipeFileError::Setting { .. })),
            "{text}"
        );
    }
    assert!(matches!(
        tree_yaml("colour: 1\n"),
        Err(RecipeFileError::UnknownKey { .. })
    ));
}

#[test]
fn serde_deserialize_requires_complete_options() {
    let options = &common::tree_recipe("oak_medium").tree;
    let complete: TreeOptions =
        serde_json::from_str(&serde_json::to_string(options).unwrap()).unwrap();
    assert_eq!(&complete, options);

    assert!(serde_json::from_str::<TreeOptions>(r#"{ "default_seed": 4 }"#).is_err());
}

#[test]
fn wrong_types_are_errors() {
    for text in [
        "tree:\n  default_seed: \"12\"\n",
        "tree:\n  type: palm\n",
        "tree:\n  branch: { levels: -1 }\n",
    ] {
        assert!(
            matches!(tree_yaml(text), Err(RecipeFileError::Setting { .. })),
            "{text}"
        );
    }
    assert!(matches!(
        tree_yaml("tree: {"),
        Err(RecipeFileError::Yaml { .. })
    ));
    assert!(matches!(
        tree_yaml("not yaml settings"),
        Err(RecipeFileError::NotAMap { .. })
    ));
}

/// The seed is a whole number in the range of an `i32`.
#[test]
fn default_seed_is_a_whole_32_bit_number() {
    let seed = |text: &str| tree_yaml(text).map(|options| options.default_seed);
    assert_eq!(seed("tree:\n  default_seed: 26867\n"), Ok(26867));
    assert_eq!(seed("tree:\n  default_seed: -5\n"), Ok(-5));
    for text in [
        "tree:\n  default_seed: 3000000000\n",
        "tree:\n  default_seed: -2.7\n",
    ] {
        assert!(
            matches!(seed(text), Err(RecipeFileError::Setting { .. })),
            "{text}"
        );
    }
}

#[test]
fn too_many_levels_is_rejected() {
    let mut options = TreeOptions::default();
    options.branch.levels = 4;
    assert_eq!(
        options.validate(),
        Err(OptionsError::TooManyLevels { levels: 4 })
    );
    options.branch.levels = 3;
    assert_eq!(options.validate(), Ok(()));

    // A file with too many levels reports the same problem.
    assert!(matches!(
        tree_yaml("tree:\n  branch: { levels: 4 }\n"),
        Err(RecipeFileError::Invalid { .. })
    ));
}

#[test]
fn zero_sections_is_rejected_only_for_levels_in_use() {
    let mut options = TreeOptions::default();
    options.branch.levels = 1;
    options.branch.sections[1] = 0;
    assert_eq!(
        options.validate(),
        Err(OptionsError::ZeroSections { level: 1 })
    );

    // With levels 0 and 1 configured, a zero section count at level 2 is ignored.
    options.branch.sections[1] = 5;
    options.branch.sections[2] = 0;
    assert_eq!(options.validate(), Ok(()));
}

#[test]
fn zero_radius_is_rejected_only_for_levels_in_use() {
    let mut options = TreeOptions::default();
    options.branch.levels = 1;
    options.branch.radius[1] = 0.0;
    assert_eq!(
        options.validate(),
        Err(OptionsError::InvalidSetting {
            field: "branch.radius.1".to_owned(),
            requirement: "a finite value above 0",
        })
    );
    // Tree creation must also reject a zero radius at a configured level.
    assert!(Tree::new(options.clone()).is_err());

    // Level 2 is outside the configured depth, so its zero radius is allowed.
    options.branch.radius[1] = 0.5;
    options.branch.radius[2] = 0.0;
    assert_eq!(options.validate(), Ok(()));
}

#[test]
fn partial_fruit_and_flower_yaml_keeps_nested_defaults() {
    let options = tree_yaml(
        "tree:\n  \
           fruit: { fruit: { cluster: { arrangement: panicle, items: 40 }, maturity: 0.25 } }\n  \
           flowers: { placement: { count: 3 }, fruit: { facing: up, item: { kind: flower, petal_count: 6 } } }\n",
    )
    .unwrap();

    let mut expected = with_clusters();
    fruit(&mut expected).fruit.settings_mut().cluster.kind = ClusterKind::Panicle;
    fruit(&mut expected).fruit.settings_mut().cluster.items = 40;
    fruit(&mut expected).fruit.settings_mut().maturity = 0.25;
    flowers(&mut expected).placement.count = 3;
    flowers(&mut expected).fruit.settings_mut().facing = Facing::Up;
    flowers(&mut expected).fruit.settings_mut().item =
        ItemShape::Flower(procgena_tree::procgena_fruit::FlowerShape {
            petal_count: 6,
            ..Default::default()
        });
    assert_eq!(options, expected);
}

#[test]
fn fruit_and_flower_settings_round_trip() {
    let mut recipe = (*common::tree_recipe("oak_medium")).clone();
    recipe.tree.fruit = Some(AttachedFruit::default());
    recipe.tree.flowers = Some(AttachedFruit::new(
        common::flower("dogwood_bloom"),
        Default::default(),
    ));
    let options = &mut recipe.tree;
    fruit(options).placement.count = 4;
    fruit(options).fruit.settings_mut().facing = Facing::Outward;
    fruit(options).fruit.settings_mut().cluster.kind = ClusterKind::Umbel;
    fruit(options).default_slots = 3;
    flowers(options).placement.tips = 0.5;
    flowers(options).fruit.settings_mut().cluster.kind = ClusterKind::Catkin;
    flowers(options).fruit.settings_mut().maturity = 0.9;

    let (oak, apple) = (
        common::tree_recipe("oak_medium"),
        common::tree_recipe("apple"),
    );
    for base in [None, Some(&*oak), Some(&*apple)] {
        let text = recipe.to_yaml(base);
        assert_eq!(tree_yaml(&text).unwrap(), recipe.tree, "{text}");
    }

    // Serialized settings should use the documented file names and enum values.
    let value: Value = serde_json::to_value(&recipe.tree).unwrap();
    assert_eq!(value["fruit"]["fruit"]["facing"], "outward");
    assert_eq!(value["fruit"]["fruit"]["cluster"]["arrangement"], "umbel");
    assert_eq!(value["fruit"]["default_slots"], 3);
    assert_eq!(
        value["flowers"]["fruit"]["cluster"]["arrangement"],
        "catkin"
    );
    assert_eq!(value["flowers"]["fruit"]["item"]["kind"], "flower");
    assert!(value["flowers"]["placement"]["scale_variance"].is_number());
}

#[test]
fn fruit_and_flower_defaults_are_valid() {
    assert_eq!(TreeOptions::default().validate(), Ok(()));
    assert_eq!(with_clusters().validate(), Ok(()));
}

#[test]
fn leaf_flatten_must_be_between_0_and_1() {
    let mut options = TreeOptions::default();
    for (flatten, ok) in [
        (0.0, true),
        (1.0, true),
        (-0.1, false),
        (1.1, false),
        (f32::NAN, false),
    ] {
        options.leaves.flatten = flatten;
        let expected = if ok {
            Ok(())
        } else {
            Err(OptionsError::InvalidSetting {
                field: "leaves.flatten".to_owned(),
                requirement: "between 0 and 1",
            })
        };
        assert_eq!(options.validate(), expected, "{flatten}");
    }
    let options = tree_yaml("tree:\n  leaves: { flatten: 0.75 }\n").unwrap();
    assert_eq!(options.leaves.flatten, 0.75);
}

#[test]
fn out_of_range_fruit_and_flower_settings_are_rejected() {
    let invalid = |field: &str, requirement: &'static str| OptionsError::InvalidSetting {
        field: field.to_owned(),
        requirement,
    };
    let check = |change: fn(&mut TreeOptions), error: OptionsError| {
        let mut options = with_clusters();
        flowers(&mut options).fruit = common::flower("dogwood_bloom").into();
        change(&mut options);
        assert_eq!(options.validate(), Err(error));
    };
    // Placement and slot settings.
    check(
        |o| fruit(o).placement.tips = 1.5,
        invalid("fruit.placement.tips", "between 0 and 1"),
    );
    check(
        |o| flowers(o).placement.scale = 0.0,
        invalid("flowers.placement.scale", "a finite value above 0"),
    );
    check(
        |o| flowers(o).placement.scale_variance = 1.5,
        invalid("flowers.placement.scale_variance", "between 0 and 1"),
    );
    check(
        |o| fruit(o).default_slots = 0,
        invalid("fruit.default_slots", "between 1 and 256"),
    );

    // Cluster settings, named under their part's `fruit` key.
    check(
        |o| fruit(o).fruit.settings_mut().maturity = 1.5,
        invalid("fruit.fruit.maturity", "between 0 and 1"),
    );
    check(
        |o| flowers(o).fruit.settings_mut().maturity = -0.1,
        invalid("flowers.fruit.maturity", "between 0 and 1"),
    );
    check(
        |o| fruit(o).fruit.settings_mut().maturity = f32::NAN,
        invalid("fruit.fruit.maturity", "between 0 and 1"),
    );
    check(
        |o| fruit(o).fruit.settings_mut().size = -1.0,
        invalid("fruit.fruit.size", "a finite value of 0 or more"),
    );
    check(
        |o| flowers(o).fruit.settings_mut().cluster.stalk_length = f32::INFINITY,
        invalid(
            "flowers.fruit.cluster.stalk_length",
            "a finite value of 0 or more",
        ),
    );
    check(
        |o| flowers(o).fruit.settings_mut().size_variance = 1.5,
        invalid("flowers.fruit.size_variance", "between 0 and 1"),
    );
    check(
        |o| fruit(o).fruit.settings_mut().cluster.side_stalks = 0,
        invalid("fruit.fruit.cluster.side_stalks", "at least 1"),
    );
    check(
        |o| {
            if let ItemShape::Fruit(shape) = &mut fruit(o).fruit.settings_mut().item {
                shape.segments = 2;
            }
        },
        invalid("fruit.fruit.item.segments", "at least 3"),
    );
    check(
        |o| {
            if let ItemShape::Fruit(shape) = &mut fruit(o).fruit.settings_mut().item {
                shape.lobe_depth = 1.0;
            }
        },
        invalid("fruit.fruit.item.lobe_depth", "at least 0 and below 1"),
    );
    check(
        |o| {
            if let ItemShape::Flower(shape) = &mut flowers(o).fruit.settings_mut().item {
                shape.petal_count = 0;
            }
        },
        invalid("flowers.fruit.item.petal_count", "at least 1"),
    );
    check(
        |o| {
            if let ItemShape::Flower(shape) = &mut flowers(o).fruit.settings_mut().item {
                shape.cup = 2.0;
            }
        },
        invalid("flowers.fruit.item.cup", "between 0 and 1"),
    );

    // An invalid branch depth should be reported before an invalid fruit setting.
    check(
        |o| {
            o.branch.levels = 4;
            fruit(o).fruit.settings_mut().maturity = 2.0;
        },
        OptionsError::TooManyLevels { levels: 4 },
    );
}

#[test]
fn invalid_setting_message_names_the_field() {
    let mut options = with_clusters();
    fruit(&mut options).fruit.settings_mut().cluster.droop = 3.0;
    let message = options.validate().unwrap_err().to_string();
    assert_eq!(message, "fruit.fruit.cluster.droop must be between 0 and 1");
}
