//! Why a recipe file could not be read.

use std::fmt;

/// Why a recipe file could not be read.
///
/// Every variant's message says what to fix. Settings are named by their
/// path in the file, such as `tree.branch.length`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RecipeFileError {
    /// The text is not valid YAML. The message gives the line and column.
    Yaml {
        /// What the YAML reader reported.
        message: String,
    },
    /// The file, or the settings under its kind, is not a map of settings.
    NotAMap {
        /// The part that should be a map: the file's kind, or `"file"`.
        path: String,
    },
    /// The file has a top-level key it doesn't know.
    UnknownKey {
        /// The key the file gave.
        key: String,
        /// The keys a file may have.
        expected: Vec<String>,
    },
    /// `base` names no built-in recipe.
    UnknownBase {
        /// The key the file gave.
        key: String,
        /// Every built-in recipe's key.
        known: Vec<String>,
    },
    /// The file names a `base`, but its kind keeps no built-in recipes in
    /// code, so only a [`Library`](crate::library::Library) can find the
    /// base: read the file with
    /// [`Library::read`](crate::library::Library::read) instead.
    BaseNeedsLibrary {
        /// The file's kind, such as `"fruit"`.
        kind: String,
        /// The base the file gave.
        key: String,
    },
    /// A setting is unknown, missing or of the wrong type.
    Setting {
        /// Where the setting is, such as `tree.branch.length`.
        path: String,
        /// What is wrong with it.
        message: String,
    },
    /// The settings were read, but break a rule of the options, such as a
    /// value out of range.
    Invalid {
        /// What the options' own check reported.
        message: String,
    },
    /// A reference names no recipe of its kind in a
    /// [`Library`](crate::library::Library).
    UnknownRecipe {
        /// The kind of recipe looked for, such as `"tree"`.
        kind: String,
        /// The reference as written.
        key: String,
        /// Every key a reference of this kind may name.
        known: Vec<String>,
    },
    /// A bare key names recipes in more than one layer of a
    /// [`Library`](crate::library::Library), such as a project recipe with a
    /// built-in recipe's key. Write one of `choices` instead.
    Ambiguous {
        /// The kind of recipe looked for.
        kind: String,
        /// The key as written.
        key: String,
        /// The references that name each recipe, such as
        /// `builtin:pine_small` and `my_forest:pine_small`.
        choices: Vec<String>,
    },
    /// A reference is not a key, nor a namespace and a key, or names a
    /// namespace no layer has; see [`Reference`](crate::library::Reference).
    BadReference {
        /// The reference as written.
        text: String,
        /// What is wrong with it.
        message: String,
    },
    /// A project or bundle namespace can't be used, such as `builtin`,
    /// which is reserved for the built-in recipes.
    BadNamespace {
        /// The namespace given.
        namespace: String,
        /// What is wrong with it.
        message: String,
    },
    /// A chain of `base` recipes leads back to a recipe already in it.
    BaseCycle {
        /// The kind of the recipes.
        kind: String,
        /// The keys of the chain, ending with the one seen twice.
        keys: Vec<String>,
    },
    /// Recipes that refer to each other, through their settings or their
    /// bases, lead back to a recipe already being read.
    ReferenceCycle {
        /// The recipes, each as `kind/key`, ending with the one seen twice.
        recipes: Vec<String>,
    },
    /// The [`Library`](crate::library::Library) has no recipe type registered for
    /// this kind.
    UnknownKind {
        /// The kind asked for.
        kind: String,
    },
}

impl fmt::Display for RecipeFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Yaml { message } => write!(f, "{message}"),
            Self::NotAMap { path } => write!(f, "{path} must be a map of settings"),
            Self::UnknownKey { key, expected } => write!(
                f,
                "unknown key {key:?}; a recipe file may have {}",
                expected.join(", ")
            ),
            Self::UnknownBase { key, known } => write!(
                f,
                "unknown base recipe {key:?}; valid keys are {}",
                known.join(", ")
            ),
            Self::BaseNeedsLibrary { kind, key } => write!(
                f,
                "base {key:?} names a {kind} recipe that only a library can find: read the \
                 file through a library (Library::read)"
            ),
            Self::Setting { path, message } => write!(f, "{path}: {message}"),
            Self::Invalid { message } => write!(f, "{message}"),
            Self::UnknownRecipe { kind, key, known } => write!(
                f,
                "unknown {kind} recipe {key:?}; valid keys are {}",
                known.join(", ")
            ),
            Self::Ambiguous { kind, key, choices } => write!(
                f,
                "{key:?} names more than one {kind} recipe; write {}",
                choices.join(" or ")
            ),
            Self::BadReference { text, message } => write!(f, "{text:?}: {message}"),
            Self::BadNamespace { namespace, message } => {
                write!(f, "namespace {namespace:?}: {message}")
            }
            Self::BaseCycle { kind, keys } => write!(
                f,
                "the {kind} recipes' bases form a loop: {}",
                keys.join(" → ")
            ),
            Self::ReferenceCycle { recipes } => write!(
                f,
                "these recipes refer to each other in a loop: {}",
                recipes.join(" → ")
            ),
            Self::UnknownKind { kind } => write!(f, "no recipe kind is named {kind:?}"),
        }
    }
}

impl std::error::Error for RecipeFileError {}

impl RecipeFileError {
    /// The error as found at the setting `path`, such as
    /// `layers.pines`: a [`Setting`](Self::Setting) error's path is put
    /// under it, and any other error becomes a `Setting` error at `path`
    /// with its message. An empty `path` leaves the error as it is.
    #[must_use]
    pub fn at(self, path: &str) -> Self {
        match self {
            _ if path.is_empty() => self,
            Self::Setting {
                path: inner,
                message,
            } => Self::Setting {
                path: format!("{path}.{inner}"),
                message,
            },
            other => Self::Setting {
                path: path.to_owned(),
                message: other.to_string(),
            },
        }
    }
}
