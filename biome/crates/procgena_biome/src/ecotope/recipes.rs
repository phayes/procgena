//! Ecotope recipes: `.ecotope.yml` files.

use std::borrow::Cow;

use super::Ecotope;

/// A reusable set of keyed placement layers and asset entries.
///
/// A recipe is a `.ecotope.yml` file. The built-in ones are files in
/// procgena's assets folder (`assets/recipes/ecotope/`).
///
/// An entry that names a recipe, such as `stone: boulder`, can only be
/// read through a library: read files with
/// [`Library::read`](procgena_core::library::Library::read) or
/// [`Library::resolve`](procgena_core::library::Library::resolve).
/// [`from_yaml`](Self::from_yaml) reads only files whose entries give
/// their settings in full, and refuses a recipe reference.
#[derive(Debug, Clone, PartialEq)]
pub struct EcotopeRecipe {
    /// The recipe's key, such as `"pine_forest_floor"`, or a loaded file's
    /// name.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"Pine forest floor"`.
    pub name: Cow<'static, str>,
    /// What the Ecotope looks like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under, such as `"Forest"`, or `"File"` for a
    /// loaded file.
    pub group: Cow<'static, str>,
    /// The Ecotope itself.
    pub ecotope: Ecotope,
}

impl EcotopeRecipe {
    /// Write a standalone file if a simple diff would restore deleted keys.
    pub fn to_file(&self, base: Option<&Self>) -> String {
        use procgena_core::recipe::{diff, merge, to_value};
        let base = base.filter(|b| {
            let mut original = to_value(&b.ecotope);
            let edited = to_value(&self.ecotope);
            if let Some(change) = diff(&original, &edited) {
                merge(&mut original, change);
            }
            original == edited
        });
        self.to_yaml(base)
    }
}

procgena_core::recipe_type! {
    EcotopeRecipe {
        ecotope: Ecotope,
        references: super::file::REFERENCES,
        check: |ecotope| ecotope.validate().map_err(|error| error.to_string()),
    }
}
