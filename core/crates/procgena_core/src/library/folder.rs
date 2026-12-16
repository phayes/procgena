//! The folder of built-in assets, and reading the recipe files in a folder.

use std::io;
use std::path::{Path, PathBuf};

use crate::recipe::Problem;

/// The environment variable that names the folder of built-in assets, in
/// place of the default one.
pub const ASSETS_ENV: &str = "PROCGENA_ASSETS";

/// The folder of built-in assets.
///
/// This is the folder [`ASSETS_ENV`] names when it is set and not empty,
/// and otherwise the `assets` folder of the procgena checkout this crate
/// was built from. The folder may not exist.
#[must_use]
pub fn assets_dir() -> PathBuf {
    todo!()
}

/// One recipe file: what its name and place say it holds, and its text.
/// The text may not be a valid recipe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecipeFile {
    /// The kind, from the file's folder and its extension.
    pub kind: &'static str,
    /// The key, from the file's name. It may not be a valid key.
    pub key: String,
    /// Where the file is.
    pub path: PathBuf,
    /// The file's whole text.
    pub text: String,
}

/// What [`scan_recipes`] found in a `recipes` folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FolderScan {
    /// The recipe files, by kind folder and then file name.
    pub files: Vec<RecipeFile>,
    /// What was skipped, and why.
    pub problems: Vec<Problem>,
}

/// Reads every recipe file in `recipes`, laid out as
/// `recipes/<kind>/<key>.<kind>.yml`, for the given `kinds`.
///
/// A file or folder that can't be read or doesn't fit that layout is
/// listed in [`FolderScan::problems`] and skipped, as is a folder for a
/// kind not in `kinds`. Hidden files, `Thumbs.db` and `__MACOSX` are
/// ignored. A missing `recipes` folder gives an empty scan.
///
/// # Errors
///
/// Returns the error from reading the `recipes` folder itself.
pub fn scan_recipes(recipes: &Path, kinds: &[&'static str]) -> io::Result<FolderScan> {
    let _ = (recipes, kinds);
    todo!()
}
