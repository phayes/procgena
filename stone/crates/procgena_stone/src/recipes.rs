//! Named rocks, read from recipe files.
//!
//! A stone recipe is a `.stone.yml` file. The built-in ones are files in
//! procgena's assets folder (`assets/recipes/stone/`): read them through a
//! `procgena_core::library::Library`, which also finds the `base` a file of
//! your own names. [`StoneRecipe::from_yaml`] reads a file that gives its
//! settings in full.

use std::borrow::Cow;

use crate::options::StoneOptions;

/// A named, ready-made rock, from small pebbles to large cliff fragments.
///
/// Clone its [`stone`](Self::stone) options to customise the size, shape or
/// material, and change [`StoneOptions::default_seed`] to generate a
/// different rock with the same style.
#[derive(Debug, Clone, PartialEq)]
pub struct StoneRecipe {
    /// The recipe's key, such as `"river_stone"`, or a loaded file's name.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"River Stone"`.
    pub name: Cow<'static, str>,
    /// What the rock looks like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under, such as `"Large"`, or `"File"` for a
    /// file that names none.
    pub group: Cow<'static, str>,
    /// The rock's settings.
    pub stone: StoneOptions,
}

procgena_core::recipe_type! {
    StoneRecipe {
        stone: StoneOptions,
        check: |options| options.validate().map_err(|error| error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::test_library::{library, recipe, recipes};
    use crate::{Stone, TEXTURE_SETS};

    /// Checks that the built-in recipes have unique keys and names, valid
    /// settings and known textures.
    #[test]
    fn every_recipe_is_valid_and_listed_once() {
        let recipes = recipes();
        assert_eq!(recipes.len(), 13);
        let mut keys = HashSet::new();
        let mut names = HashSet::new();
        for recipe in &recipes {
            let options = &recipe.stone;
            assert_eq!(options.validate(), Ok(()), "{}", recipe.name);
            assert!(keys.insert(&recipe.key), "{} is listed twice", recipe.key);
            assert!(
                names.insert(&recipe.name),
                "{} is listed twice",
                recipe.name
            );
            assert!(
                TEXTURE_SETS.contains(&options.material.texture.as_str()),
                "{} uses an unknown texture set",
                recipe.name
            );
        }
    }

    /// Checks that every recipe produces a nonempty rock at reduced test detail.
    #[test]
    fn every_recipe_makes_a_rock() {
        for recipe in recipes() {
            let mut options = recipe.stone.clone();
            options.mesh.game_level = crate::StoneDetail::new(32, crate::TextureSize::Size512);
            let stone = Stone::new(options).unwrap();
            assert!(
                stone.mesh().triangle_count() > 100,
                "{} is empty",
                recipe.name
            );
        }
    }

    /// Checks that every recipe survives a trip through a `.stone.yml` file,
    /// written against no base and against another recipe.
    #[test]
    fn every_recipe_reads_back_from_its_file() {
        let library = library();
        let boulder = recipe("boulder");
        for recipe in recipes() {
            let text = recipe.to_yaml(None);
            let read = StoneRecipe::from_yaml(&recipe.key, &text).unwrap();
            assert_eq!(read.stone, recipe.stone, "{}", recipe.key);
            assert_eq!(read.name, recipe.name);
            let text = recipe.to_yaml(Some(&boulder));
            let read = library.read::<StoneRecipe>(&recipe.key, &text).unwrap();
            assert_eq!(read.stone, recipe.stone, "{}", recipe.key);
        }
    }
}
