//! Finding built-in assets: the folder they live in, and searching them.
//!
//! - [`assets_dir`] is the folder of built-in assets.
//! - [`scan_recipes`] reads the recipe files under a `recipes` folder.
//! - [`SearchIndex`] searches and filters a list of assets in memory.

mod folder;
mod search;

pub use folder::{
    ASSETS_ENV, FolderScan, ManifestError, RecipeFile, assets_dir, check_assets_manifest,
    scan_recipes,
};
pub use search::{Counts, Query, SearchIndex, Searchable};
