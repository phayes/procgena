use std::collections::HashSet;

use super::*;
#[test]
fn keys_and_names_are_unique_and_named_finds_every_preset() {
    let (mut keys, mut names) = (HashSet::new(), HashSet::new());
    for preset in PlantPreset::all() {
        assert!(keys.insert(&preset.key), "plant key {} twice", preset.key);
        assert!(
            names.insert(&preset.name),
            "plant name {} twice",
            preset.name
        );
        assert_eq!(PlantPreset::named(&preset.key), Some(preset));
        assert!(!preset.description.is_empty(), "{}", preset.key);
    }
    assert!(PlantPreset::named("not_a_preset").is_none());
    // Keys are lower case; the constant's name is no other spelling of one.
    assert!(PlantPreset::named("FERN").is_none());
}

#[test]
fn a_plant_preset_is_its_plant_constant() {
    assert_eq!(PlantPreset::FERN.plant, PlantParams::FERN);
    assert_eq!(PlantPreset::MEADOW_GRASS.plant, PlantParams::MEADOW_GRASS);
    assert_eq!(PlantPreset::BROOM.plant, PlantParams::BROOM);
    assert_eq!(PlantPreset::FERN.key, "fern");
    assert_eq!(PlantPreset::FERN.group, "Ground cover");
    assert_eq!(PlantPreset::GRASSES[0], PlantPreset::MEADOW_GRASS);
}

#[test]
fn every_plant_has_a_finite_default_density() {
    for preset in PlantPreset::all() {
        assert!(preset.plant.density > 0. && preset.plant.density.is_finite());
    }
}
