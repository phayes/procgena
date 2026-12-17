//! Layers, namespaces and references: how one recipe names another.

use std::fmt;
use std::sync::Arc;

use serde_json::Value;

use super::Library;
use crate::ChildKey;
use crate::recipe::{Recipe, RecipeFileError, merge, to_value};

/// Where a recipe in a [`Library`] comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Layer {
    /// A recipe file in the open project.
    Project,
    /// One of procgena's built-in recipes.
    BuiltIn,
}

impl Layer {
    /// Every layer, in the order [`Library::entries`] lists them.
    pub const ALL: [Self; 2] = [Self::Project, Self::BuiltIn];
}

/// The namespace of the built-in recipes, as in `builtin:pine_small`. No
/// project or bundle may take it as its own.
pub const BUILTIN: &str = "builtin";

/// Checks that `namespace` can name a project or bundle in references: a
/// valid key (lower case, digits and underscores, starting with a letter,
/// at most [`CHILD_KEY_MAX_LEN`](crate::CHILD_KEY_MAX_LEN) bytes) other
/// than [`BUILTIN`].
///
/// # Errors
///
/// Returns [`RecipeFileError::BadNamespace`] saying what is wrong.
pub fn check_namespace(namespace: &str) -> Result<(), RecipeFileError> {
    let bad = |message: String| RecipeFileError::BadNamespace {
        namespace: namespace.to_owned(),
        message,
    };
    if namespace == BUILTIN {
        return Err(bad(format!(
            "{BUILTIN:?} is reserved for the built-in recipes"
        )));
    }
    ChildKey::new(namespace).map_err(|error| bad(error.to_string()))?;
    Ok(())
}

/// A reference to a recipe as files write it: a bare key such as
/// `pine_small`, or a namespace and a key such as `builtin:pine_small` or
/// `my_forest:tall_pine`.
///
/// The namespace is [`BUILTIN`] for built-in recipes, and the project's
/// (later a bundle's) namespace for its recipes. A bare key finds the
/// recipe in whichever layer has it; write the namespace only when two
/// layers have the key. The namespace is never part of the recipe's own
/// key, so it never reaches seeds or child keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reference<'a> {
    /// The namespace written before the key, if any.
    pub namespace: Option<&'a str>,
    /// The recipe's key.
    pub key: &'a str,
}

impl<'a> Reference<'a> {
    /// Reads a reference as a file writes it: `key` or `namespace:key`.
    ///
    /// # Errors
    ///
    /// Returns [`RecipeFileError::BadReference`] when the text has more than
    /// one `:`, or an empty namespace or key.
    pub fn parse(text: &'a str) -> Result<Self, RecipeFileError> {
        let bad = |message: &str| RecipeFileError::BadReference {
            text: text.to_owned(),
            message: message.to_owned(),
        };
        let (namespace, key) = match text.split_once(':') {
            None => (None, text),
            Some((namespace, key)) => (Some(namespace), key),
        };
        if key.contains(':') {
            return Err(bad("write at most one namespace, as in builtin:pine_small"));
        }
        if key.is_empty() || namespace.is_some_and(str::is_empty) {
            return Err(bad(
                "write a key, or a namespace and a key, as in builtin:pine_small",
            ));
        }
        Ok(Self { namespace, key })
    }

    /// The reference `namespace:key`.
    #[must_use]
    pub fn qualified(namespace: &str, key: &str) -> String {
        format!("{namespace}:{key}")
    }
}

impl fmt::Display for Reference<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.namespace {
            Some(namespace) => write!(f, "{namespace}:{}", self.key),
            None => write!(f, "{}", self.key),
        }
    }
}

/// How one kind's settings refer to recipes of other kinds by key, such as
/// a layer naming its trees. Returned by [`Recipe::references`].
#[derive(Debug, Clone, Copy)]
pub struct References {
    /// Lists the references in a full settings tree of this kind (its
    /// file's settings laid over its base), with where each one is.
    pub slots: fn(&Value) -> Vec<ReferenceSlot>,
    /// Replaces every reference in a full settings tree of this kind with
    /// the settings it names, looked up in the library, so the tree reads
    /// with [`from_value`](crate::recipe::from_value) without a library.
    /// Errors name the setting's path within the tree, such as
    /// `trees.0.tree` (see [`RecipeFileError::at`]); the library puts the
    /// kind in front.
    pub expand: fn(&mut Value, &Library) -> Result<(), RecipeFileError>,
}

impl References {
    /// For kinds whose settings refer to no other recipe.
    pub const NONE: Self = Self {
        slots: |_| Vec::new(),
        expand: |_, _| Ok(()),
    };
}

/// One reference to a recipe inside another recipe's settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceSlot {
    /// Where the reference is, as a dotted path under the kind, such as
    /// `trees.0.tree`.
    pub path: String,
    /// The kind of recipe referred to, such as `"tree"`.
    pub kind: &'static str,
    /// The reference as written, such as `pine_small` or
    /// `builtin:pine_small` (see [`Reference`]).
    pub reference: String,
}

/// The reference a settings slot holds: the slot's text, or the `base` of
/// a map of settings. `None` for a map without a `base` and anything else.
#[must_use]
pub fn slot_reference(slot: &Value) -> Option<&str> {
    match slot {
        Value::String(text) => Some(text),
        Value::Object(map) => map.get("base").and_then(Value::as_str),
        _ => None,
    }
}

/// Replaces the reference in `slot` with the full settings it names, and
/// returns the recipe it names.
///
/// A key gives the recipe's settings. A map with a `base` key gives the
/// rest of the map laid over the base recipe's settings. A map without a
/// `base`, and anything else, is left as it is and gives `None`.
///
/// The reference is read as a project file writes it (see
/// [`Library::resolve_from`]): a bare key names the project's recipe when
/// the project has one. References a built-in recipe wrote already name
/// their namespace in a settings tree from [`Library::settings`].
///
/// # Errors
///
/// Returns the library's error when the reference names no recipe, or
/// names one that can't be read, and [`RecipeFileError::Setting`] at
/// `base` when `base` isn't text.
pub fn expand_slot<P: Recipe>(
    slot: &mut Value,
    library: &Library,
) -> Result<Option<Arc<P>>, RecipeFileError> {
    match slot {
        Value::String(text) => {
            let recipe = library.resolve_from::<P>(text, Layer::Project)?;
            *slot = to_value(recipe.options());
            Ok(Some(recipe))
        }
        Value::Object(map) => match map.remove("base") {
            None => Ok(None),
            Some(Value::String(text)) => {
                let recipe = library.resolve_from::<P>(&text, Layer::Project)?;
                let mut full = to_value(recipe.options());
                merge(&mut full, slot.take());
                *slot = full;
                Ok(Some(recipe))
            }
            Some(_) => Err(RecipeFileError::Setting {
                path: "base".to_owned(),
                message: format!("must be a {} recipe key", P::KIND),
            }),
        },
        _ => Ok(None),
    }
}

/// Writes [`BUILTIN`] before every bare reference in `value`, a built-in
/// recipe's settings of a kind whose references `references` describes,
/// so the references a built-in recipe wrote keep naming built-in recipes
/// when project recipes share their keys.
pub(super) fn qualify_builtin_references(references: &References, value: &mut Value) {
    for slot in (references.slots)(value) {
        if slot.reference.contains(':') {
            continue;
        }
        let qualified = Value::String(Reference::qualified(BUILTIN, &slot.reference));
        match setting_mut(value, &slot.path) {
            Some(text @ Value::String(_)) => *text = qualified,
            Some(Value::Object(map)) => {
                map.insert("base".to_owned(), qualified);
            }
            _ => {}
        }
    }
}

/// The setting at the dotted `path` in the settings tree `value`, such as
/// [`ReferenceSlot::path`]'s `trees.0.tree`: map keys, and list indices
/// written as plain numbers. `None` when the tree has no setting there.
pub fn setting_mut<'a>(value: &'a mut Value, path: &str) -> Option<&'a mut Value> {
    path.split('.')
        .try_fold(value, |value, segment| match value {
            Value::Object(map) => map.get_mut(segment),
            Value::Array(items) => items.get_mut(segment.parse::<usize>().ok()?),
            _ => None,
        })
}
