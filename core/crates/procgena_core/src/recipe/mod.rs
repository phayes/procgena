//! Recipes and recipe files for every procgena level.
//!
//! A recipe is a named, ready-made set of options: a tree, a stone, a
//! layer of trees, a Terrain. Each generator crate lists its built-in
//! recipes in a catalogue and implements [`Recipe`] for its recipe type.
//! This module reads and writes those recipes as YAML files, so people can
//! keep their own variants next to their game and comment them.
//!
//! # The file format
//!
//! A file is named `<key>.<kind>.yml`, such as `tall_pine.tree.yml`. The key
//! comes from the file name; the kind says what the file holds. A file
//! names a built-in recipe as its `base` and gives only what differs:
//!
//! ```yaml
//! # tall_pine.tree.yml
//! base: pine_medium        # optional: a built-in recipe's key
//! name: Tall pine          # optional: the key when not given
//! description: A pine stretched to twice its height.   # optional
//! group: My trees          # optional: "File" when not given
//! tags: [conifer, tall]    # optional: words to find the recipe by
//! aliases: [big_pine]      # optional: other names to find it by
//! tree:                    # the options, under the file's kind
//!   branch:
//!     length:
//!       "0": 10.0
//! ```
//!
//! How the settings under the kind are laid over the base:
//!
//! - **Groups of settings merge key by key.** Setting `branch.length."0"`
//!   changes only that one value and keeps the rest of the base's branch
//!   settings.
//! - **Lists replace the base's list whole.** To change one item of a list,
//!   such as one tree in a layer, write out the whole list.
//! - **A group with a different `kind` replaces the base's group whole.**
//!   Switching a setting from one kind to another, such as a sawn end to an
//!   axe-cut one, starts that group afresh, so settings of the old kind do
//!   not linger. The key `kind` is kept for this: an options type whose
//!   setting is a plain value named `kind` writes it under another name.
//! - Without a `base`, the settings are laid over the options' defaults.
//!
//! `name`, `description` and `group` are not taken from the base either,
//! and neither are `tags` and `aliases`: each file lists its own. Tags and
//! aliases only help people find a recipe; they never change its settings,
//! its seeds or its content hash.
//!
//! A setting the options don't have, or a value of the wrong type, is an
//! error that names the setting's path, such as `tree.branch.lengths`.
//!
//! # Reading and writing
//!
//! [`catalogue!`](crate::catalogue) declares a crate's built-in recipes and implements
//! [`Recipe`] for them. [`read`] turns a file's text into a recipe, and
//! [`write`](fn@write) turns a recipe into a file's text, writing only what differs
//! from a base. Writing always produces a fresh file: comments and layout
//! in a file it replaces are lost.
//! Formats that need more than this, such as layer files that refer to
//! asset recipes by key, build on [`Document`], [`merge`], [`to_value`],
//! [`from_value`], [`diff`] and [`to_yaml`].
//!
//! # Projects
//!
//! A [`Registry`] holds the built-in recipes of every registered kind and a
//! project's own recipe files, from a folder laid out as
//! `recipes/<kind>/<key>.<kind>.yml`. A project file's `base` may name
//! another project recipe, and its settings may refer to project recipes
//! by key, such as a layer's trees. A bare key works while one layer has
//! it; when a project recipe shares a built-in recipe's key, references
//! write a namespace too: `builtin:pine_small`, or the project's own, such
//! as `my_forest:pine_small`.

mod catalogue;
mod document;
mod error;
mod file;
mod merge;
mod registry;

pub use document::{Document, FILE_GROUP};
pub use error::RecipeFileError;
pub use file::{Recipe, RecipeMeta, groups, read, write};
pub use merge::{diff, from_value, merge, to_value, to_yaml};
pub use registry::{
    BUILTIN, Entry, Layer, Problem, ProjectRecipe, RecipeRef, Reference, ReferenceSlot, References,
    Registry, Use, check_namespace, expand_slot, recipe_path, slot_reference,
};

#[cfg(test)]
mod registry_tests;
#[cfg(test)]
mod tests;
