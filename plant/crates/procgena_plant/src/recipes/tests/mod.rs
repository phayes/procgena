use std::collections::HashSet;

use super::*;
#[test]
fn keys_and_names_are_unique_and_named_finds_every_recipe() {
    let (mut keys, mut names) = (HashSet::new(), HashSet::new());
    for recipe in PlantRecipe::all() {
        assert!(keys.insert(&recipe.key), "plant key {} twice", recipe.key);
        assert!(
            names.insert(&recipe.name),
            "plant name {} twice",
            recipe.name
        );
        assert_eq!(PlantRecipe::named(&recipe.key), Some(recipe));
        assert!(!recipe.description.is_empty(), "{}", recipe.key);
    }
    assert!(PlantRecipe::named("not_a_recipe").is_none());
    // Keys are lower case; the constant's name is no other spelling of one.
    assert!(PlantRecipe::named("FERN").is_none());
}

#[test]
fn a_plant_recipe_is_its_plant_constant() {
    assert_eq!(PlantRecipe::FERN.plant, PlantParams::FERN);
    assert_eq!(PlantRecipe::MEADOW_GRASS.plant, PlantParams::MEADOW_GRASS);
    assert_eq!(PlantRecipe::BROOM.plant, PlantParams::BROOM);
    assert_eq!(PlantRecipe::FERN.key, "fern");
    assert_eq!(PlantRecipe::FERN.group, "Ground cover");
    assert_eq!(PlantRecipe::GRASSES[0], PlantRecipe::MEADOW_GRASS);
}

#[test]
fn every_plant_has_a_finite_default_density() {
    for recipe in PlantRecipe::all() {
        assert!(recipe.plant.density > 0. && recipe.plant.density.is_finite());
    }
}
