//! The asset library: finding, listing and reading recipes by key.
//!
//! - [`Library`] holds the built-in recipes of every registered kind and a
//!   project's own recipe files over them, looked up together by kind and
//!   key. [`Library::load_assets`] reads the built-in recipe files from a
//!   folder of built-in assets. Both folders are laid out as
//!   `recipes/<kind>/<key>.<kind>.yml` (see [`recipe_path`]).
//!   [`Library::refresh`] reads them again and lists each [`Change`], and
//!   [`Library::search`] finds recipes of every kind. A library is cheap to
//!   clone and remembers the recipes it has read.
//! - [`Layer`] says where a recipe comes from, and [`Reference`] is how a
//!   file names another recipe: a bare key such as `pine_small`, or a
//!   namespace and a key such as `builtin:pine_small` (see [`BUILTIN`] and
//!   [`check_namespace`]). [`References`] tells a library where a kind's
//!   settings name other recipes.
//! - [`Problem`] is something wrong with a recipe folder that doesn't stop
//!   the rest of it from loading.
//! - [`assets_dir`] is the folder of built-in assets, and
//!   [`check_assets_manifest`] checks that a folder holds them.
//! - [`scan_recipes`] reads the recipe files under a `recipes` folder.
//! - [`SearchIndex`] searches and filters a list of assets in memory.
//!
//! A recipe file's `base` may name another recipe, and its settings may
//! refer to other recipes by key, such as a layer's trees. A project file
//! may name recipes of either layer; a built-in file names only built-in
//! recipes. A bare key works while one layer has it; when a project recipe
//! shares a built-in recipe's key, references write a namespace too:
//! `builtin:pine_small`, or the project's own, such as
//! `my_forest:pine_small`.

mod folder;
mod problem;
mod reference;
mod search;
mod store;

pub use folder::{
    ASSETS_ENV, FolderScan, ManifestError, RecipeFile, assets_dir, check_assets_manifest,
    scan_recipes,
};
pub use problem::Problem;
pub use reference::{
    BUILTIN, Layer, Reference, ReferenceSlot, References, check_namespace, expand_slot,
    setting_mut, slot_reference,
};
pub use search::{Counts, Query, SearchIndex, Searchable};
pub use store::{Change, ChangeType, Entry, Library, LibraryRecipe, LoadError, Use, recipe_path};

#[cfg(test)]
mod tests;
