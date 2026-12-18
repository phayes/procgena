use std::collections::HashSet;

use crate::test_library::{library, recipe, recipes};
use crate::{PlantParams, PlantRecipe};

#[test]
fn the_built_in_plants_have_unique_keys_and_names_and_a_description() {
    let recipes = recipes();
    assert_eq!(recipes.len(), 29);
    let (mut keys, mut names) = (HashSet::new(), HashSet::new());
    for recipe in &recipes {
        assert!(keys.insert(&recipe.key), "plant key {} twice", recipe.key);
        assert!(
            names.insert(&recipe.name),
            "plant name {} twice",
            recipe.name
        );
        assert!(!recipe.description.is_empty(), "{}", recipe.key);
    }
    assert!(library().resolve::<PlantRecipe>("not_a_recipe").is_err());
    // Keys are lower case, with no other spellings.
    assert!(library().resolve::<PlantRecipe>("FERN").is_err());
}

#[test]
fn the_built_in_meadow_grass_is_the_default_plant() {
    let grass = recipe("meadow_grass");
    assert_eq!(grass.plant, PlantParams::MEADOW_GRASS);
    assert_eq!(grass.plant, PlantParams::default());
    assert_eq!(grass.group, "Grasses");
}

#[test]
fn every_plant_has_a_finite_default_density() {
    for recipe in recipes() {
        assert!(recipe.plant.density > 0. && recipe.plant.density.is_finite());
    }
}
