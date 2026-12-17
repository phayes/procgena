//! What can be wrong with a project's recipes.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::KeyError;
use crate::recipe::RecipeFileError;

/// Something wrong with a folder of recipes, the project's or the built-in
/// one, found while reading it or by
/// [`Library::problems`](super::Library::problems). The rest of the folder
/// still reads.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Problem {
    /// A file or folder could not be read.
    Io {
        /// The file or folder.
        path: PathBuf,
        /// What the system reported.
        message: String,
    },
    /// A kind folder names no kind of recipe this library knows.
    UnknownKind {
        /// The folder.
        path: PathBuf,
    },
    /// A file in a kind folder isn't named `<key>.<kind>.yml` for that
    /// folder's kind, or isn't in a kind folder at all.
    Misplaced {
        /// The file.
        path: PathBuf,
        /// What its name and place should be, such as
        /// `recipes/tree/<key>.tree.yml`.
        expected: String,
    },
    /// A file's name gives a key that isn't a valid key.
    BadKey {
        /// The file, if the recipe came from one.
        path: Option<PathBuf>,
        /// The key.
        key: String,
        /// What is wrong with it.
        error: KeyError,
    },
    /// A file could not be read as a recipe file. Recipes that only fail
    /// when their settings are read, such as an unknown `base`, are listed
    /// and report their error when resolved.
    Unreadable {
        /// The file, if the recipe came from one.
        path: Option<PathBuf>,
        /// The recipe's kind.
        kind: &'static str,
        /// The recipe's key.
        key: String,
        /// Why it could not be read.
        error: Box<RecipeFileError>,
    },
    /// Recipes of one kind in two layers share a key, such as a project
    /// recipe with a built-in recipe's key. A reference to the bare key is
    /// then an error; write one of `choices` instead, or rename one recipe.
    SharedKey {
        /// The kind of the recipes.
        kind: &'static str,
        /// The key they share.
        key: String,
        /// The references that name each one, such as
        /// `builtin:pine_small` and `my_forest:pine_small`.
        choices: Vec<String>,
    },
}

impl Problem {
    /// The file or folder the problem is about, if it names one.
    /// [`SharedKey`](Self::SharedKey) and recipes added without a file
    /// name none.
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        match self {
            Self::Io { path, .. } | Self::UnknownKind { path } | Self::Misplaced { path, .. } => {
                Some(path)
            }
            Self::BadKey { path, .. } | Self::Unreadable { path, .. } => path.as_deref(),
            Self::SharedKey { .. } => None,
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, message } => write!(f, "{}: {message}", path.display()),
            Self::UnknownKind { path } => {
                write!(f, "{}: no kind of recipe has this name", path.display())
            }
            Self::Misplaced { path, expected } => write!(
                f,
                "{}: not a recipe file here; recipe files are {expected}",
                path.display()
            ),
            Self::BadKey { path, key, error } => match path {
                Some(path) => write!(f, "{}: key {key:?}: {error}", path.display()),
                None => write!(f, "key {key:?}: {error}"),
            },
            Self::Unreadable {
                path,
                kind,
                key,
                error,
            } => match path {
                Some(path) => write!(f, "{}: {error}", path.display()),
                None => write!(f, "{kind} recipe {key:?}: {error}"),
            },
            Self::SharedKey { kind, key, choices } => write!(
                f,
                "{key:?} names more than one {kind} recipe; references to it must write {}",
                choices.join(" or ")
            ),
        }
    }
}
