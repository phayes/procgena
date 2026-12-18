//! Named clump settings, read from recipe files.
//!
//! A clump recipe is a `.clump.yml` file. The built-in ones are files in
//! procgena's assets folder (`assets/recipes/clump/`): read them through a
//! `procgena_core::library::Library`, which also finds the `base` a file of
//! your own names. [`ClumpRecipe::from_yaml`] reads a file that gives its
//! settings in full.

use std::borrow::Cow;

use crate::options::ClumpOptions;

/// A named, ready-made kind of clump, such as a snow cap or moss cushions.
///
/// Clone its [`clump`](Self::clump) options and change what you need, or
/// pass the recipe to [`Clump::from_recipe`](crate::Clump::from_recipe).
///
/// The built-in recipes suit rocks about one to three metres across.
/// Change [`ClumpOptions::scale`] for smaller or larger inputs.
#[derive(Debug, Clone, PartialEq)]
pub struct ClumpRecipe {
    /// The recipe's key, such as `"fresh_snow_cap"`, or a loaded file's name.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"Fresh Snow Cap"`.
    pub name: Cow<'static, str>,
    /// What the clump looks like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under, such as `"Snow"`, or `"File"` for a
    /// file that names none.
    pub group: Cow<'static, str>,
    /// The clump's settings.
    pub clump: ClumpOptions,
}

procgena_core::recipe_type! {
    ClumpRecipe {
        clump: ClumpOptions,
        check: |options| options.validate().map_err(|error| error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_library::{library, recipe, recipes};

    #[test]
    fn recipes_are_valid_and_named() {
        let keys: Vec<String> = recipes().iter().map(|p| p.key.to_string()).collect();
        assert_eq!(
            keys,
            [
                "burl",
                "moss_cushions",
                "moss_patches",
                "dirty_snow_cap",
                "fresh_snow_cap",
            ]
        );
        for recipe in recipes() {
            recipe.clump.validate().unwrap();
        }
        assert!(library().resolve::<ClumpRecipe>("glacier").is_err());
    }

    #[test]
    fn default_options_are_the_fresh_snow_cap() {
        assert_eq!(ClumpOptions::default(), recipe("fresh_snow_cap").clump);
    }

    #[test]
    fn fresh_snow_is_untextured_white_dirty_snow() {
        let fresh = &recipe("fresh_snow_cap").clump;
        assert_eq!(fresh.material.texture, None);
        assert_eq!(fresh.material.color, [1.0; 3]);
        let mut dirty = recipe("dirty_snow_cap").clump.clone();
        dirty.material.texture = None;
        assert_eq!(*fresh, dirty);
    }

    #[test]
    fn every_recipe_reads_back_from_its_file() {
        let library = library();
        let other = recipe("burl");
        for recipe in recipes() {
            let text = recipe.to_yaml(None);
            assert_eq!(
                ClumpRecipe::from_yaml(&recipe.key, &text).unwrap().clump,
                recipe.clump,
                "{}: {text}",
                recipe.key
            );
            let text = recipe.to_yaml(Some(&other));
            assert_eq!(
                library
                    .read::<ClumpRecipe>(&recipe.key, &text)
                    .unwrap()
                    .clump,
                recipe.clump,
                "{} over {}: {text}",
                recipe.key,
                other.key
            );
        }
    }
}
