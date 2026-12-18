//! Named mushroom settings, read from recipe files.
//!
//! A mushroom recipe is a `.mushroom.yml` file. The built-in ones are files
//! in procgena's assets folder (`assets/recipes/mushroom/`): read them
//! through a `procgena_core::library::Library`, which also finds the `base`
//! a file of your own names. [`MushroomRecipe::from_yaml`] reads a file that
//! gives its settings in full.

use std::borrow::Cow;

use crate::options::MushroomOptions;

/// A named, ready-made mushroom, loosely modelled on a real or storybook
/// species.
///
/// Clone its [`mushroom`](Self::mushroom) options and change what you like,
/// such as [`MushroomOptions::default_seed`] for a different mushroom of the
/// same species.
#[derive(Debug, Clone, PartialEq)]
pub struct MushroomRecipe {
    /// The recipe's key, such as `"fly_agaric"`, or a loaded file's name.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"Fly agaric"`.
    pub name: Cow<'static, str>,
    /// What the mushroom looks like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under, such as `"Mushrooms"`, or `"File"` for
    /// a file that names none.
    pub group: Cow<'static, str>,
    /// The mushroom's settings.
    pub mushroom: MushroomOptions,
}

procgena_core::recipe_type! {
    MushroomRecipe {
        mushroom: MushroomOptions,
        check: |options| options.validate().map_err(|error| error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::test_library::{library, recipe, recipes};

    /// Checks that the built-in recipes have unique names and valid
    /// settings.
    #[test]
    fn recipes_are_valid() {
        let mut names = HashSet::new();
        for recipe in recipes() {
            recipe
                .mushroom
                .validate()
                .unwrap_or_else(|e| panic!("{}: {e}", recipe.name));
            assert!(
                names.insert(recipe.name.clone()),
                "{} is listed twice",
                recipe.name
            );
        }
        assert_eq!(names.len(), 14);
    }

    /// Checks that every recipe survives a trip through a `.mushroom.yml`
    /// file, written against no base and against another recipe.
    #[test]
    fn every_recipe_reads_back_from_its_file() {
        let library = library();
        let bases = [recipe("fly_agaric"), recipe("porcini")];
        for recipe in recipes() {
            let text = recipe.to_yaml(None);
            let read = MushroomRecipe::from_yaml(&recipe.key, &text).unwrap();
            assert_eq!(read.mushroom, recipe.mushroom, "{}", recipe.key);
            assert_eq!(read.name, recipe.name);
            // Fly agaric has a cap texture and porcini a stem texture, so a
            // recipe without one must write it as an explicit null.
            for base in &bases {
                let text = recipe.to_yaml(Some(base));
                let read = library.read::<MushroomRecipe>(&recipe.key, &text).unwrap();
                assert_eq!(
                    read.mushroom, recipe.mushroom,
                    "{} on {}",
                    recipe.key, base.key
                );
            }
        }
    }
}
