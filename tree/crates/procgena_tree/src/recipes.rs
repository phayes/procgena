//! Named trees covering several species and sizes, read from recipe files:
//! the recipes from ez-tree, plus trees that grow fruit or flowers.
//!
//! A tree recipe is a `.tree.yml` file. The built-in ones are files in
//! procgena's assets folder (`assets/recipes/tree/`): read them through a
//! `procgena_core::library::Library` with the fruit and flower kinds
//! registered too, which also finds the `base` a file of your own names
//! and the fruit and flower recipes it names. [`TreeRecipe::from_yaml`]
//! reads a file that gives its settings in full and names no recipe.

use std::borrow::Cow;

use crate::options::TreeOptions;

/// A named, ready-made tree.
///
/// Clone its [`tree`](Self::tree) options to customise them.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeRecipe {
    /// The recipe's key, such as `"oak_small"`, or a loaded file's name.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"Oak Small"`.
    pub name: Cow<'static, str>,
    /// What the tree looks like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under, such as `"Oak"`, or `"File"` for a
    /// file that names none.
    pub group: Cow<'static, str>,
    /// The tree's settings.
    pub tree: TreeOptions,
}

procgena_core::recipe_type! {
    TreeRecipe {
        tree: TreeOptions,
        references: procgena_core::library::References {
            slots: crate::attached::fruit_slots,
        },
        check: |options| options.validate().map_err(|error| error.to_string()),
    }
}

/// The keys of the 13 built-in tree recipes whose settings match ez-tree's
/// own recipes, in ez-tree display order. They grow no fruit or flowers.
/// Their shapes differ from ez-tree's, since this crate draws its own
/// random numbers.
pub const EZ_TREE_KEYS: [&str; 13] = [
    "ash_small",
    "ash_medium",
    "ash_large",
    "aspen_small",
    "aspen_medium",
    "aspen_large",
    "bush_1",
    "bush_2",
    "bush_3",
    "pine_small",
    "pine_medium",
    "pine_large",
    "trellis",
];
