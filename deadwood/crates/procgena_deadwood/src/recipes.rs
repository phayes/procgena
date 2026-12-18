//! Named dead wood settings, read from recipe files.
//!
//! A dead wood recipe is a `.deadwood.yml` file. The built-in ones are files
//! in procgena's assets folder (`assets/recipes/deadwood/`): read them
//! through a `procgena_core::library::Library`, which also finds the `base`
//! a file of your own names. [`DeadwoodRecipe::from_yaml`] reads a file that
//! gives its settings in full.

use std::borrow::Cow;

use crate::options::DeadwoodOptions;

/// A named, ready-made piece of dead wood, such as a log brought down by
/// wind or a rotten stump.
///
/// Clone its [`deadwood`](Self::deadwood) options to edit them, or pass the
/// recipe to [`crate::Piece::from_recipe`]. Change
/// [`DeadwoodOptions::default_seed`] for another piece in the same style.
#[derive(Debug, Clone, PartialEq)]
pub struct DeadwoodRecipe {
    /// The recipe's key, such as `"fresh_cut_log"`, or a loaded file's name.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"Fresh cut log"`.
    pub name: Cow<'static, str>,
    /// What the piece looks like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under, such as `"Logs"`, or `"File"` for a
    /// file that names none.
    pub group: Cow<'static, str>,
    /// The piece's settings.
    pub deadwood: DeadwoodOptions,
}

procgena_core::recipe_type! {
    DeadwoodRecipe {
        deadwood: DeadwoodOptions,
        check: |options| options.validate().map_err(|error| error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::test_library::{library, recipe, recipes};

    /// Checks that the built-in recipes have unique, non-empty names and
    /// valid settings.
    #[test]
    fn recipes_are_valid_and_named() {
        let mut names = HashSet::new();
        for recipe in recipes() {
            recipe
                .deadwood
                .validate()
                .unwrap_or_else(|e| panic!("{}: {e}", recipe.name));
            assert!(!recipe.name.is_empty());
            assert!(
                names.insert(recipe.name.clone()),
                "{} is listed twice",
                recipe.name
            );
        }
        assert_eq!(names.len(), 16);
    }

    /// Checks that every recipe survives a trip through a `.deadwood.yml`
    /// file, written against no base and against another recipe.
    #[test]
    fn every_recipe_reads_back_from_its_file() {
        let library = library();
        let base = recipe("birch_log");
        for recipe in recipes() {
            let text = recipe.to_yaml(None);
            let read = DeadwoodRecipe::from_yaml(&recipe.key, &text).unwrap();
            assert_eq!(read.deadwood, recipe.deadwood, "{}", recipe.key);
            assert_eq!(read.name, recipe.name);
            let text = recipe.to_yaml(Some(&*base));
            let read = library.read::<DeadwoodRecipe>(&recipe.key, &text).unwrap();
            assert_eq!(read.deadwood, recipe.deadwood, "{}", recipe.key);
        }
    }
}
