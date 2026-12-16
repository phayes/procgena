//! Searching and filtering a list of assets in memory.

use std::collections::BTreeMap;

use crate::recipe::Layer;

/// What a search can match about one asset.
#[derive(Debug, Clone, Copy)]
pub struct Searchable<'a> {
    /// The layer the asset is in.
    pub layer: Layer,
    /// Its kind, such as `"stone"`.
    pub kind: &'a str,
    /// Its key, such as `"river_stone"`.
    pub key: &'a str,
    /// Its display name.
    pub name: &'a str,
    /// The group it is listed under.
    pub group: &'a str,
    /// What it looks like.
    pub description: &'a str,
    /// Its tags.
    pub tags: &'a [String],
    /// Other names people use for it.
    pub aliases: &'a [String],
}

/// What to look for: words, and filters to narrow them.
///
/// The default query matches everything. An asset matches when it passes
/// every filter and every word of `text` is in its key, name, aliases,
/// tags, group, kind or description. Words match anywhere inside a word of
/// the asset, whatever their case and accents.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    /// The words to look for, separated by spaces or punctuation.
    pub text: String,
    /// Only these kinds; any kind when empty.
    pub kinds: Vec<String>,
    /// Only these groups; any group when empty.
    pub groups: Vec<String>,
    /// Only assets with every one of these tags.
    pub tags: Vec<String>,
    /// Only these layers; any layer when empty.
    pub layers: Vec<Layer>,
}

impl Query {
    /// A query for the words of `text`, with no filters.
    #[must_use]
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// This query, also accepting assets of `kind`.
    #[must_use]
    pub fn kind(mut self, kind: impl Into<String>) -> Self {
        self.kinds.push(kind.into());
        self
    }

    /// This query, also accepting assets in `group`.
    #[must_use]
    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.groups.push(group.into());
        self
    }

    /// This query, for assets that also have `tag`.
    #[must_use]
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.push(tag.into());
        self
    }

    /// This query, also accepting assets in `layer`.
    #[must_use]
    pub fn layer(mut self, layer: Layer) -> Self {
        self.layers.push(layer);
        self
    }
}

/// How many assets each filter choice would show.
///
/// Each count is the number of assets the query would give with that
/// choice as the only one in its filter, and the text and other filters
/// unchanged. For a tag, which narrows a query further, it is the number
/// of the query's results that have the tag. Choices that would show
/// nothing are left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counts {
    /// By kind.
    pub kinds: BTreeMap<String, usize>,
    /// By group.
    pub groups: BTreeMap<String, usize>,
    /// By tag.
    pub tags: BTreeMap<String, usize>,
    /// By layer.
    pub layers: BTreeMap<Layer, usize>,
}

/// A list of assets prepared for searching. Assets are named by their
/// position in the list it was made from.
#[derive(Debug, Clone, Default)]
pub struct SearchIndex {}

impl SearchIndex {
    /// Prepares `items` for searching.
    #[must_use]
    pub fn new<'a>(items: impl IntoIterator<Item = Searchable<'a>>) -> Self {
        let _ = items.into_iter();
        todo!()
    }

    /// The positions of the assets that match `query`, best first.
    ///
    /// Assets whose key matches come first, an exact key before a partial
    /// one, then those whose name or aliases match, then the rest. Equal
    /// matches, and every asset when the query has no words, keep the order
    /// of the list.
    #[must_use]
    pub fn search(&self, query: &Query) -> Vec<usize> {
        let _ = query;
        todo!()
    }

    /// How many assets each filter choice would show beside `query`.
    #[must_use]
    pub fn counts(&self, query: &Query) -> Counts {
        let _ = query;
        todo!()
    }
}
