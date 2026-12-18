//! Named terrain settings, read from recipe files.
//!
//! A terrain recipe is a `.terrain.yml` file. The built-in ones are files in
//! procgena's assets folder (`assets/recipes/terrain/`): read them through a
//! `procgena_core::library::Library`, which also finds the `base` a file of
//! your own names. [`TerrainRecipe::from_yaml`] reads a file that gives its
//! settings in full.
//!
//! The built-in recipes have no rivers and no roads: their
//! `features.rivers.density` is 0 and `features.roads.enabled` is off.
//! Their other river and road settings are tuned, so switching those two
//! back on gives rivers and roads that suit the land.

use std::borrow::Cow;

use crate::options::TerrainOptions;

/// A named terrain type with tuned settings.
///
/// Clone its [`terrain`](Self::terrain) options to customise them. The
/// built-in recipes use [`default_seed`](TerrainOptions::default_seed) 0.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainRecipe {
    /// The recipe's key, such as `"rolling_hills"`, or a loaded file's name.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"Rolling hills"`.
    pub name: Cow<'static, str>,
    /// What the land looks like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under, such as `"Land"`, or `"File"` for a
    /// file that names none.
    pub group: Cow<'static, str>,
    /// The terrain's settings.
    pub terrain: TerrainOptions,
}

procgena_core::recipe_type! {
    TerrainRecipe {
        terrain: TerrainOptions,
        check: |options| options.validate().map_err(|error| error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::test_library::{library, recipe, recipes};

    #[test]
    fn recipes_are_valid_and_listed_once() {
        let mut keys = HashSet::new();
        for recipe in recipes() {
            assert_eq!(recipe.terrain.validate(), Ok(()), "{}", recipe.name);
            assert!(
                keys.insert(recipe.key.clone()),
                "{} is listed twice",
                recipe.key
            );
        }
        let keys: Vec<String> = recipes().iter().map(|p| p.key.to_string()).collect();
        assert_eq!(
            keys,
            [
                "deep_ocean",
                "islands",
                "shallow_ocean",
                "tidal_flats",
                "badlands",
                "desert",
                "dunes",
                "mountains",
                "plains",
                "rolling_hills"
            ]
        );
    }

    /// Checks that every recipe survives a trip through a `.terrain.yml`
    /// file, written against no base and against another recipe.
    #[test]
    fn every_recipe_reads_back_from_its_file() {
        let library = library();
        let base = recipe("mountains");
        for recipe in recipes() {
            let text = recipe.to_yaml(None);
            let read = TerrainRecipe::from_yaml(&recipe.key, &text).unwrap();
            assert_eq!(read.terrain, recipe.terrain, "{}", recipe.key);
            assert_eq!(read.name, recipe.name);
            let text = recipe.to_yaml(Some(&*base));
            let read = library.read::<TerrainRecipe>(&recipe.key, &text).unwrap();
            assert_eq!(read.terrain, recipe.terrain, "{}", recipe.key);
        }
    }
}
