//! The [`Recipe`] trait, and reading and writing whole recipes.

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::RecipeFileError;
use super::document::{Document, FILE_GROUP};
use super::merge::{diff, from_value, merge, to_value};
use crate::library::{References, restore_references};

/// A named, ready-made set of options, read from a `.<kind>.yml` file.
///
/// Each generator crate implements this for its recipe type, such as a
/// tree recipe, so its recipes can be read from and written to
/// `.<kind>.yml` files with [`read`] and [`write`](fn@write), and held in a
/// [`Library`](crate::library::Library).
pub trait Recipe: Sized + Send + Sync + 'static {
    /// The options the recipe holds.
    type Options: Serialize + DeserializeOwned + Default;

    /// The file kind, such as `"tree"`: files are named
    /// `<key>.<kind>.yml`, and hold the options under this key.
    const KIND: &'static str;

    /// The recipe's key, such as `"pine_medium"`: lower case with
    /// underscores, unique among the recipes of its kind in a layer.
    fn key(&self) -> &str;

    /// A short display name, such as `"Pine Medium"`.
    fn name(&self) -> &str;

    /// What the recipe looks like, in a sentence or two.
    fn description(&self) -> &str;

    /// The group the recipe is listed under, such as `"Conifer"`.
    fn group(&self) -> &str;

    /// The recipe's options.
    fn options(&self) -> &Self::Options;

    /// The recipe's options, taken out of the recipe.
    fn into_options(self) -> Self::Options;

    /// Builds a recipe from its name parts and options, as read from a file.
    ///
    /// `base` is always `None`.
    fn from_parts(meta: RecipeMeta, options: Self::Options, base: Option<&'static Self>) -> Self;

    /// Checks options read from a file, such as values that must be in
    /// range. The default accepts everything.
    ///
    /// # Errors
    ///
    /// Returns a message saying what is wrong; [`read`] reports it as
    /// [`RecipeFileError::Invalid`].
    fn check(options: &Self::Options) -> Result<(), String> {
        let _ = options;
        Ok(())
    }

    /// How this kind's settings refer to recipes of other kinds by key,
    /// such as a layer naming its trees. A [`Library`](crate::library::Library)
    /// uses it to link each reference to the settings it names before the
    /// options are read, so the options must accept a link there (see
    /// [`References`]), and to answer which recipes use a recipe. The
    /// default refers to nothing.
    fn references() -> References {
        References::NONE
    }
}

/// A recipe's name parts, as read from a file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecipeMeta {
    /// The key, from the file's name.
    pub key: String,
    /// The display name: the file's `name`, or the key.
    pub name: String,
    /// The file's `description`, or empty.
    pub description: String,
    /// The file's `group`, or [`FILE_GROUP`].
    pub group: String,
    /// The file's own `tags`, not its base's.
    pub tags: Vec<String>,
    /// The file's own `aliases`, not its base's.
    pub aliases: Vec<String>,
}

impl RecipeMeta {
    /// The name parts of the recipe file `key` that holds `document`. A file
    /// without a `name` is named by its key, one without a `description`
    /// gets an empty one, and one without a `group` is listed under
    /// [`FILE_GROUP`].
    #[must_use]
    pub fn from_document(key: &str, document: &Document) -> Self {
        Self {
            key: key.to_owned(),
            name: document.name.clone().unwrap_or_else(|| key.to_owned()),
            description: document.description.clone().unwrap_or_default(),
            group: document
                .group
                .clone()
                .unwrap_or_else(|| FILE_GROUP.to_owned()),
            tags: document.tags.clone(),
            aliases: document.aliases.clone(),
        }
    }
}

/// Reads a recipe from the text of a `.<kind>.yml` file.
///
/// `key` is the recipe's key, usually the file name without `.<kind>.yml`;
/// it is not read from the text. The file's settings are laid over the
/// options' defaults (see the crate docs for how), and then checked with
/// [`Recipe::check`].
///
/// Only a file that gives its settings in full can be read this way: one
/// that names a `base` needs the recipes around it, so read it with
/// [`Library::read`](crate::library::Library::read) instead.
///
/// # Errors
///
/// Returns a [`RecipeFileError`] for text that isn't YAML, keys or settings
/// the file can't have, and settings that fail [`Recipe::check`]. A file
/// that names any `base` is a [`RecipeFileError::BaseNeedsLibrary`].
pub fn read<P: Recipe>(key: &str, text: &str) -> Result<P, RecipeFileError> {
    let document = Document::parse(P::KIND, text)?;
    let meta = RecipeMeta::from_document(key, &document);
    if let Some(base) = &document.base {
        return Err(RecipeFileError::BaseNeedsLibrary {
            kind: P::KIND.to_owned(),
            key: base.clone(),
        });
    }

    // Lay the file's settings over the defaults, then read and check the options.
    let mut value = to_value(&P::Options::default());
    restore_references(&mut value);
    if let Some(settings) = document.settings {
        merge(&mut value, settings);
    }
    let options: P::Options = from_value(value, P::KIND)?;
    P::check(&options).map_err(|message| RecipeFileError::Invalid { message })?;
    Ok(P::from_parts(meta, options, None))
}

/// Writes a recipe as the text of a `.<kind>.yml` file that [`read`] reads
/// back to equal options, name, description and group.
///
/// With a `base`, the file names it and holds only the settings that
/// differ from it; without one, only those that differ from the options'
/// defaults. The key is not written: it is the file's name. The group is
/// left out when it is [`FILE_GROUP`]. A recipe carries no tags or
/// aliases, so none are written. The text is written afresh, so saving it
/// over a file drops that file's comments, layout, tags and aliases.
///
/// Settings that hold links (see [`link`](crate::library::link)) are
/// written with the references their authors wrote, never the links.
#[must_use]
pub fn write<P: Recipe>(recipe: &P, base: Option<&P>) -> String {
    let file_value = |options: &P::Options| {
        let mut value = to_value(options);
        restore_references(&mut value);
        value
    };
    let base_value = match base {
        Some(base) => file_value(base.options()),
        None => file_value(&P::Options::default()),
    };
    let document = Document {
        base: base.map(|base| base.key().to_owned()),
        name: Some(recipe.name().to_owned()),
        description: (!recipe.description().is_empty()).then(|| recipe.description().to_owned()),
        group: (recipe.group() != FILE_GROUP).then(|| recipe.group().to_owned()),
        tags: Vec::new(),
        aliases: Vec::new(),
        settings: diff(&base_value, &file_value(recipe.options())),
    };
    document.to_yaml(P::KIND)
}
