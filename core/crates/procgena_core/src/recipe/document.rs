//! A recipe file split into its parts.

use serde_json::{Map, Value};

use super::RecipeFileError;
use super::merge::to_yaml;

/// The group a recipe read from a file is listed under when the file
/// gives none.
pub const FILE_GROUP: &str = "File";

/// The keys a recipe file has besides its kind.
const META_KEYS: [&str; 6] = ["base", "name", "description", "group", "tags", "aliases"];

/// A recipe file's parts, before its settings are laid over a base.
///
/// Build one with [`Document::parse`], or by hand to write a file with
/// [`Document::to_yaml`]. Every part may be missing; missing lists are
/// empty.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Document {
    /// The key of the built-in recipe the settings are laid over.
    pub base: Option<String>,
    /// The recipe's display name.
    pub name: Option<String>,
    /// What the recipe looks like, in a sentence or two.
    pub description: Option<String>,
    /// The group the recipe is listed under.
    pub group: Option<String>,
    /// Words to find the recipe by, such as `"conifer"`. They belong to
    /// this file alone: a recipe does not take its base's tags, and tags
    /// never change the settings.
    pub tags: Vec<String>,
    /// Other names to find the recipe by, such as an old key. Like tags,
    /// they belong to this file alone and never change the settings.
    pub aliases: Vec<String>,
    /// The settings under the file's kind: a map, or `None` when the file
    /// changes nothing.
    pub settings: Option<Value>,
}

impl Document {
    /// Splits the text of a `.<kind>.yml` file into its parts.
    ///
    /// `kind` is the key the settings sit under, such as `"tree"`. An
    /// empty file is a document with every part missing.
    ///
    /// # Errors
    ///
    /// Returns [`RecipeFileError::Yaml`] for text that isn't YAML,
    /// [`RecipeFileError::NotAMap`] when the file or its settings aren't
    /// maps, [`RecipeFileError::UnknownKey`] for a top-level key other than
    /// `base`, `name`, `description`, `group`, `tags`, `aliases` and
    /// `kind`, and [`RecipeFileError::Setting`] when one of the first four
    /// isn't text, or `tags` or `aliases` isn't a list of text. The error's
    /// path names the bad item, such as `tags.2`.
    pub fn parse(kind: &str, text: &str) -> Result<Self, RecipeFileError> {
        let value: Value = serde_saphyr::from_str(text).map_err(|error| RecipeFileError::Yaml {
            message: error.to_string(),
        })?;
        let mut map = match value {
            Value::Null => Map::new(),
            Value::Object(map) => map,
            _ => {
                return Err(RecipeFileError::NotAMap {
                    path: "file".to_owned(),
                });
            }
        };

        // Every top-level key must be known.
        if let Some(key) = map
            .keys()
            .find(|key| key.as_str() != kind && !META_KEYS.contains(&key.as_str()))
        {
            let mut expected: Vec<String> = META_KEYS.iter().map(|key| (*key).to_owned()).collect();
            expected.push(kind.to_owned());
            return Err(RecipeFileError::UnknownKey {
                key: key.clone(),
                expected,
            });
        }

        // Split off the text parts, then the settings.
        let mut text_part = |key: &str| match map.remove(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(text)) => Ok(Some(text)),
            Some(_) => Err(RecipeFileError::Setting {
                path: key.to_owned(),
                message: "must be text".to_owned(),
            }),
        };
        let base = text_part("base")?;
        let name = text_part("name")?;
        let description = text_part("description")?;
        let group = text_part("group")?;
        let tags = text_list(map.remove("tags"), "tags")?;
        let aliases = text_list(map.remove("aliases"), "aliases")?;
        let settings = match map.remove(kind) {
            None | Some(Value::Null) => None,
            Some(settings @ Value::Object(_)) => Some(settings),
            Some(_) => {
                return Err(RecipeFileError::NotAMap {
                    path: kind.to_owned(),
                });
            }
        };
        Ok(Self {
            base,
            name,
            description,
            group,
            tags,
            aliases,
            settings,
        })
    }

    /// Writes the document as the text of a `.<kind>.yml` file, which
    /// [`parse`](Self::parse) reads back to an equal document.
    ///
    /// Missing parts and empty lists are left out.
    #[must_use]
    pub fn to_yaml(&self, kind: &str) -> String {
        let mut map = Map::new();
        let parts = [
            ("base", &self.base),
            ("name", &self.name),
            ("description", &self.description),
            ("group", &self.group),
        ];
        for (key, part) in parts {
            if let Some(text) = part {
                map.insert(key.to_owned(), Value::String(text.clone()));
            }
        }
        for (key, list) in [("tags", &self.tags), ("aliases", &self.aliases)] {
            if !list.is_empty() {
                let items = list.iter().cloned().map(Value::String).collect();
                map.insert(key.to_owned(), Value::Array(items));
            }
        }
        if let Some(settings) = &self.settings {
            map.insert(kind.to_owned(), settings.clone());
        }
        if map.is_empty() {
            return String::new();
        }
        to_yaml(&Value::Object(map))
    }
}

/// Reads the top-level list `key` of a file: empty when missing or null.
///
/// # Errors
///
/// Returns [`RecipeFileError::Setting`] at `key` when the value isn't a
/// list, or at `key.<index>` for an item that isn't text.
fn text_list(value: Option<Value>, key: &str) -> Result<Vec<String>, RecipeFileError> {
    let items = match value {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(items)) => items,
        Some(_) => {
            return Err(RecipeFileError::Setting {
                path: key.to_owned(),
                message: "must be a list of text".to_owned(),
            });
        }
    };
    items
        .into_iter()
        .enumerate()
        .map(|(index, item)| match item {
            Value::String(text) => Ok(text),
            _ => Err(RecipeFileError::Setting {
                path: format!("{key}.{index}"),
                message: "must be text".to_owned(),
            }),
        })
        .collect()
}
