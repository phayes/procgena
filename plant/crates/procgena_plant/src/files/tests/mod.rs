use super::*;
use crate::test_library::{read, recipe, recipes};
fn srgb(Srgb([red, green, blue]): Srgb) -> (f32, f32, f32) {
    (red, green, blue)
}

/// The shipped files under `assets/<folder>` whose names end in
/// `.<extension>`, as (key, text) pairs.
fn shipped(folder: &str, extension: &str) -> Vec<(String, String)> {
    let dir = format!("{}/assets/{folder}", env!("CARGO_MANIFEST_DIR"));
    let suffix = format!(".{extension}");
    let mut files: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap_or_else(|error| panic!("{dir}: {error}"))
        .map(|entry| entry.unwrap().path())
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?.to_owned();
            let key = name.strip_suffix(&suffix)?.to_owned();
            let text = std::fs::read_to_string(&path).unwrap();
            Some((key, text))
        })
        .collect();
    files.sort();
    files
}

#[test]
fn every_plant_recipe_is_shipped_as_a_file_that_reads_back_as_it() {
    let files = shipped("plants", "plant.yml");
    for recipe in PlantRecipe::all() {
        let (_, text) = files
            .iter()
            .find(|(key, _)| *key == recipe.key)
            .unwrap_or_else(|| panic!("assets/plants has no {}.plant.yml", recipe.key));
        let read = PlantRecipe::from_yaml(&recipe.key, text)
            .unwrap_or_else(|e| panic!("{}: {e}", recipe.key));
        assert_eq!(read, *recipe, "{}", recipe.key);
    }
    for (key, _) in &files {
        assert!(
            PlantRecipe::named(key).is_some(),
            "assets/plants/{key}.plant.yml is no built-in recipe"
        );
    }
}

#[test]
fn colours_can_be_hex_as_artists_copy_them() {
    let value = plant(r##"{ head_color: "#ff8000" }"##).unwrap();
    let (r, g, b) = srgb(value.head_color);
    assert_eq!((r, b), (1., 0.));
    assert!((g - 128. / 255.).abs() < 1e-5);
}
fn odd_segment(k: f32) -> PlantSegment {
    PlantSegment {
        profile: 0.41 + k,
        stiffness: 0.13 + k,
        droop: 0.18 + k,
        twist: 0.17 + k,
        fold: 0.19 + k,
        root_color: Srgb::new(0.1 + k, 0.2, 0.3),
        tip_color: Srgb::new(0.4 + k, 0.5, 0.6),
    }
}

/// A plant whose every setting differs from every recipe's.
fn odd_plant() -> PlantParams {
    let level = |k: f32, arrangement| PlantBranches {
        count: 7 + k as u32,
        arrangement,
        attachment_start: 0.21 + k,
        length: 0.22 + k,
        length_envelope: 0.23 + k,
        width: 0.24 + k,
        angle: 0.25 + k,
        spread: 0.26 + k,
        segment: odd_segment(0.02 + k),
    };
    PlantParams {
        default_seed: 77,
        crowns_per_clump: 5,
        clump_radius: 0.31,
        density: 0.1,
        height: Vec2::new(0.11, 0.22),
        width: 0.011,
        lean: 0.12,
        stems_per_plant: 3,
        segment: odd_segment(0.0),
        levels: [
            level(0.0, PlantArrangement::Alternate),
            level(1.0 / 64.0, PlantArrangement::Opposite),
        ],
        root_occlusion: 0.14,
        translucency: 0.15,
        specular: 0.16,
        // Disable the head on branched plants while preserving its width and colour
        // settings.
        head_length: 0.0,
        head_width: 0.023,
        head_color: Srgb::new(0.7, 0.8, 0.9),
        tufts: 0.38,
        tuft_size: 0.39,
        accent: PlantAccent {
            share: 0.41,
            height: Vec2::new(0.42, 0.43),
            width: 0.044,
            lean: 0.45,
            translucency: 0.46,
            segment: odd_segment(0.03),
            head_length: 0.47,
            head_width: 0.048,
            head_color: Srgb::new(0.49, 0.5, 0.51),
        },
    }
}

#[test]
fn the_format_holds_every_setting_of_a_plant() {
    // Changing every setting before a round trip catches fields missing from the file
    // format, including nested plant, segment and branch settings.
    let plant = odd_plant();
    let text = plant.to_yaml();
    assert_eq!(PlantParams::from_yaml(&text).unwrap(), plant, "{text}");
    assert!(text.contains("alternate"), "arrangements by name: {text}");
    assert!(text.contains("default_seed: 77"), "{text}");
}

#[test]
fn serde_reads_and_writes_the_settings_a_file_holds() {
    // Through serde, the options read back equal, with the same layout as
    // the settings under a file's kind.
    let plant = odd_plant();
    let value = to_value(&plant);
    assert_eq!(from_value::<PlantParams>(value.clone(), "").unwrap(), plant);
    assert_eq!(value["default_seed"], 77);
}
#[test]
fn an_accent_names_only_what_differs() {
    let plant = read(
        "accented",
        "base: meadow_grass
plant:
  accent:
    share: 0.1
    height: [0.9, 1.2]
    head_length: 0.2
",
    )
    .unwrap()
    .plant;
    assert_eq!(plant.accent.share, 0.1);
    assert_eq!(plant.accent.height, Vec2::new(0.9, 1.2));
    assert_eq!(plant.accent.head_length, 0.2);
    assert_eq!(plant.accent.width, PlantAccent::NONE.width);
    assert_eq!(plant.accent.segment, PlantAccent::NONE.segment);

    // Written over a base, a plant names its accent only when it differs.
    let grass = recipe("meadow_grass");
    let accented = PlantRecipe {
        plant,
        ..(*grass).clone()
    };
    let lawn = recipe("lawn_grass");
    assert!(!lawn.to_yaml(Some(&grass)).contains("accent"));
    let text = accented.to_yaml(Some(&grass));
    assert!(text.contains("accent"), "{text}");
    assert!(!text.contains("width"), "only what differs: {text}");
    assert_eq!(read("meadow_grass", &text).unwrap(), accented);
}

#[test]
fn a_level_names_only_what_differs_from_its_base_level() {
    // Partial first-level overrides must preserve unspecified values from the base.
    let plant = PlantParams::from_yaml(
        "plant:
  levels:
    - count: 12
      arrangement: alternate
      segment: { profile: 0.8 }
",
    )
    .unwrap();
    let [first, second] = plant.levels;
    assert_eq!(first.count, 12);
    assert_eq!(first.arrangement, PlantArrangement::Alternate);
    assert_eq!(first.segment.profile, 0.8);
    assert_eq!(first.length, PlantBranches::NONE.length);
    assert_eq!(
        first.segment.stiffness,
        PlantBranches::NONE.segment.stiffness
    );
    assert_eq!(
        second,
        PlantBranches::NONE,
        "a level not given is the base's"
    );
}

/// Reads `settings` as the settings of a plant file.
fn plant(settings: &str) -> Result<PlantParams, PlantFileError> {
    PlantParams::from_yaml(&format!("plant: {settings}\n"))
}

#[test]
fn mistakes_are_reported() {
    assert!(matches!(
        read("mistake", "base: not_a_recipe"),
        Err(RecipeFileError::UnknownBase { .. })
    ));
    // Keys are lower case, with no other spellings.
    assert!(matches!(
        read("mistake", "base: FERN"),
        Err(RecipeFileError::UnknownBase { .. })
    ));
    assert!(matches!(
        plant("{ hieght: [0.1, 0.2] }"),
        Err(PlantFileError::File(_))
    ));
    // The base goes at the top of the file, not among the settings.
    assert!(matches!(
        plant("{ base: fern }"),
        Err(PlantFileError::File(_))
    ));
    for invalid in [
        "{ height: [-0.1, 0.2] }",
        "{ height: [0.0, 0.0] }",
        "{ crowns_per_clump: 0 }",
        "{ crowns_per_clump: 257 }",
        "{ crowns_per_clump: 33, stems_per_plant: 8 }",
        "{ clump_radius: 0 }",
        "{ stems_per_plant: 0 }",
        "{ stems_per_plant: 9 }",
        "{ tufts: 1.5 }",
        "{ tuft_size: 0.0 }",
        "{ segment: { profile: 1.5 } }",
        "{ levels: [{ count: 33 }] }",
        "{ levels: [{ count: 4, attachment_start: 1.0 }] }",
        "{ levels: [{ count: 4, angle: 1.2 }] }",
        "{ levels: [{ count: 4, spread: -0.1 }] }",
        "{ levels: [{ count: 4, length: -0.1 }] }",
        "{ levels: [{ count: 4, segment: { profile: -0.5 } }] }",
        "{ levels: [{ count: 4 }, { count: 3 }, { count: 2 }] }",
    ] {
        assert!(
            matches!(plant(invalid), Err(PlantFileError::Invalid(_))),
            "{invalid}"
        );
    }
    assert!(plant("{ levels: [{ count: 4 }, { count: 3 }] }").is_ok());
    for invalid in [
        "{ accent: { share: 1.5 } }",
        "{ accent: { share: 0.1, height: [0.0, 0.0] } }",
        "{ accent: { share: 0.1, width: 0.0 } }",
        "{ accent: { share: 0.1, head_length: 0.95 } }",
        "{ accent: { share: 0.1, segment: { profile: 2.0 } } }",
    ] {
        assert!(
            matches!(plant(invalid), Err(PlantFileError::Invalid(_))),
            "{invalid}"
        );
    }
}
#[test]
fn settings_the_plant_does_not_draw_are_kept_not_rejected() {
    // Saving and loading must preserve valid settings even when they currently
    // have no visible effect or the height limits are written in reverse order.
    for (text, check) in [
        // Keep the height limits in the order supplied.
        (
            "{ height: [0.5, 0.2] }",
            (|p: &PlantParams| p.height == Vec2::new(0.5, 0.2)) as fn(&PlantParams) -> bool,
        ),
        // Keep second-layer branch settings while the first layer is disabled.
        ("{ levels: [{ count: 0 }, { count: 3 }] }", |p| {
            p.levels[1].count == 3
        }),
        // Keep the head length while branches hide the head.
        ("{ head_length: 0.2, levels: [{ count: 4 }] }", |p| {
            p.head_length == 0.2
        }),
        // Keep the tuft size while the plant has no tufts.
        ("{ tufts: 0.0, tuft_size: 2.5 }", |p| p.tuft_size == 2.5),
    ] {
        let read = plant(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert!(check(&read), "{text}");
        assert_eq!(
            PlantParams::from_yaml(&read.to_yaml()).unwrap(),
            read,
            "{text}"
        );
    }
}

#[test]
fn every_recipe_reads_back_from_a_file_with_or_without_a_base() {
    let fern = recipe("fern");
    for recipe in recipes() {
        for base in [None, Some(&*fern)] {
            let text = recipe.to_yaml(base);
            let back =
                read(&recipe.key, &text).unwrap_or_else(|e| panic!("{}: {e}\n{text}", recipe.key));
            assert_eq!(back, *recipe, "{}\n{text}", recipe.key);
            if base.is_none() {
                let alone = PlantRecipe::from_yaml(&recipe.key, &text)
                    .unwrap_or_else(|e| panic!("{}: {e}\n{text}", recipe.key));
                assert_eq!(alone, *recipe, "{}\n{text}", recipe.key);
            }
        }
    }
}

#[test]
fn a_recipe_file_keeps_its_name_description_and_group() {
    let plant = read(
        "blue_fern",
        "base: fern\nname: Blue fern\ndescription: A fern, but blue.\n",
    )
    .unwrap();
    assert_eq!(plant.key, "blue_fern");
    assert_eq!(plant.name, "Blue fern");
    assert_eq!(plant.description, "A fern, but blue.");
    assert_eq!(plant.group, FILE_GROUP);
    assert_eq!(plant.plant, recipe("fern").plant);
    let again = PlantRecipe::from_yaml("blue_fern", &plant.to_yaml(None)).unwrap();
    assert_eq!(again, plant);
}
#[test]
fn the_default_seed_is_a_setting_like_any_other() {
    let plant = read("seeded", "base: fern\nplant:\n  default_seed: 12\n")
        .unwrap()
        .plant;
    assert_eq!(plant.default_seed, 12);
    assert_eq!(
        PlantParams {
            default_seed: 0,
            ..plant
        },
        recipe("fern").plant
    );
}
