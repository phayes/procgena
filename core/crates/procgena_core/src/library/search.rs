//! Searching and filtering a list of assets in memory.

use std::collections::BTreeMap;

use super::{BUILTIN, Layer};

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
pub struct SearchIndex {
    records: Vec<Record>,
    /// The namespace of the project layer's assets, if it has one.
    project_namespace: Option<String>,
}

impl SearchIndex {
    /// Prepares `items` for searching. `project_namespace` is the namespace
    /// written before the keys of the project layer's assets, if it has
    /// one, such as `my_forest` in `my_forest:tall_pine`.
    #[must_use]
    pub fn new<'a>(
        items: impl IntoIterator<Item = Searchable<'a>>,
        project_namespace: Option<&str>,
    ) -> Self {
        let records = items.into_iter().map(Record::new).collect();
        Self {
            records,
            project_namespace: project_namespace.map(str::to_owned),
        }
    }

    /// The positions of the assets that match `query`, best first.
    ///
    /// Assets whose key matches come first, an exact key before a partial
    /// one, then those whose name or aliases match, then the rest. Equal
    /// matches, and every asset when the query has no words, keep the order
    /// of the list. A query that begins with a layer's namespace, such as
    /// `builtin:` or the project's, matches a key exactly only in that
    /// layer.
    #[must_use]
    pub fn search(&self, query: &Query) -> Vec<usize> {
        let text = Text::new(&query.text, self.project_namespace.as_deref());
        let words = text.words();

        // Rank every record that passes the filters and has every word.
        let mut hits: Vec<(Tier, usize)> = self
            .records
            .iter()
            .enumerate()
            .filter(|(_, record)| record.passes(query))
            .filter_map(|(position, record)| Some((record.tier(&text, &words)?, position)))
            .collect();

        // A stable sort keeps the list order within each tier.
        hits.sort_by_key(|&(tier, _)| tier);
        hits.into_iter().map(|(_, position)| position).collect()
    }

    /// How many assets each filter choice would show beside `query`.
    #[must_use]
    pub fn counts(&self, query: &Query) -> Counts {
        let text = Text::new(&query.text, self.project_namespace.as_deref());
        let words = text.words();
        let mut counts = Counts::default();

        for record in &self.records {
            // Each filter, and whether the record would pass all but one.
            let kind = record.passes_kind(query);
            let group = record.passes_group(query);
            let tags = record.passes_tags(query);
            let layer = record.passes_layer(query);
            let failed = [kind, group, tags, layer].iter().filter(|ok| !**ok).count();
            if failed > 1 || !record.matches(&words) {
                continue;
            }

            // Count each facet ignoring its own filter; tags only narrow.
            if group && tags && layer {
                bump(&mut counts.kinds, &record.kind);
            }
            if kind && tags && layer {
                bump(&mut counts.groups, &record.group);
            }
            if kind && group && tags {
                *counts.layers.entry(record.layer).or_default() += 1;
            }
            if failed == 0 {
                for tag in &record.tags {
                    bump(&mut counts.tags, tag);
                }
            }
        }
        counts
    }
}

/// How well an asset matches a query's words; lower ranks first.
type Tier = u8;

/// The query names the asset's key exactly.
const EXACT_KEY: Tier = 0;
/// The asset's key holds every word.
const KEY: Tier = 1;
/// The asset's name and aliases hold every word.
const NAME: Tier = 2;
/// The words are spread over the asset's fields.
const OTHER: Tier = 3;

/// One asset prepared for searching.
#[derive(Debug, Clone)]
struct Record {
    layer: Layer,
    kind: String,
    group: String,
    /// The asset's tags, sorted and without repeats.
    tags: Vec<String>,
    /// The folded words of the key.
    key: String,
    /// The folded words of the name and aliases.
    names: String,
    /// The folded words of the tags, group, kind and description.
    other: String,
}

impl Record {
    /// Keeps the filter values of `item` and folds its searchable text.
    fn new(item: Searchable<'_>) -> Self {
        let mut tags = item.tags.to_vec();
        tags.sort();
        tags.dedup();

        let names = std::iter::once(item.name).chain(item.aliases.iter().map(String::as_str));
        let other =
            item.tags
                .iter()
                .map(String::as_str)
                .chain([item.group, item.kind, item.description]);

        Self {
            layer: item.layer,
            kind: item.kind.to_owned(),
            group: item.group.to_owned(),
            tags,
            key: fold(std::iter::once(item.key)),
            names: fold(names),
            other: fold(other),
        }
    }

    /// Whether every one of `words` is inside a word of this asset.
    fn matches(&self, words: &[&str]) -> bool {
        words.iter().all(|word| {
            self.key.contains(word) || self.names.contains(word) || self.other.contains(word)
        })
    }

    /// This asset's rank for `text`, or `None` when it does not match.
    /// `words` must be `text.words()`.
    fn tier(&self, text: &Text, words: &[&str]) -> Option<Tier> {
        if !self.matches(words) {
            return None;
        }
        if words.is_empty() {
            return Some(OTHER);
        }

        let in_field = |field: &str| words.iter().all(|word| field.contains(word));
        let exact = self.key == text.folded && text.only.is_none_or(|layer| layer == self.layer);
        Some(if exact {
            EXACT_KEY
        } else if in_field(&self.key) {
            KEY
        } else if in_field(&self.names) {
            NAME
        } else {
            OTHER
        })
    }

    /// Whether this asset passes every filter of `query`.
    fn passes(&self, query: &Query) -> bool {
        self.passes_kind(query)
            && self.passes_group(query)
            && self.passes_tags(query)
            && self.passes_layer(query)
    }

    fn passes_kind(&self, query: &Query) -> bool {
        query.kinds.is_empty() || query.kinds.contains(&self.kind)
    }

    fn passes_group(&self, query: &Query) -> bool {
        query.groups.is_empty() || query.groups.contains(&self.group)
    }

    fn passes_tags(&self, query: &Query) -> bool {
        query.tags.iter().all(|tag| self.tags.contains(tag))
    }

    fn passes_layer(&self, query: &Query) -> bool {
        query.layers.is_empty() || query.layers.contains(&self.layer)
    }
}

/// A query's text, folded once.
struct Text {
    /// The folded words, separated by single spaces.
    folded: String,
    /// The layer whose namespace the text began with, so that only an
    /// asset of that layer can match its key exactly.
    only: Option<Layer>,
}

impl Text {
    /// Folds `text`, taking off a leading `builtin:`, or the project's
    /// namespace `project` and a colon, in any case.
    fn new(text: &str, project: Option<&str>) -> Self {
        let text = text.trim_start();
        let after = |namespace: &str| {
            text.get(..namespace.len())
                .filter(|prefix| prefix.eq_ignore_ascii_case(namespace))
                .and_then(|_| text[namespace.len()..].strip_prefix(':'))
        };
        let (rest, only) = match (after(BUILTIN), project.and_then(after)) {
            (Some(rest), _) => (rest, Some(Layer::BuiltIn)),
            (None, Some(rest)) => (rest, Some(Layer::Project)),
            (None, None) => (text, None),
        };
        Self {
            folded: fold(std::iter::once(rest)),
            only,
        }
    }

    /// The folded words, in order.
    fn words(&self) -> Vec<&str> {
        self.folded
            .split(' ')
            .filter(|word| !word.is_empty())
            .collect()
    }
}

/// Adds one to `key`'s count in `map`.
fn bump(map: &mut BTreeMap<String, usize>, key: &str) {
    if let Some(count) = map.get_mut(key) {
        *count += 1;
    } else {
        map.insert(key.to_owned(), 1);
    }
}

/// The words of `fields` in lower case without accents, separated by
/// single spaces. Anything other than a letter or digit separates words;
/// combining accents are dropped.
fn fold<'a>(fields: impl IntoIterator<Item = &'a str>) -> String {
    let mut out = String::new();
    for field in fields {
        let separate = |out: &mut String| {
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
        };
        separate(&mut out);
        for c in field.chars().flat_map(char::to_lowercase) {
            if ('\u{300}'..='\u{36f}').contains(&c) {
                continue;
            }
            if let Some(plain) = plain_latin(c) {
                out.push_str(plain);
            } else if c.is_alphanumeric() {
                out.push(c);
            } else {
                separate(&mut out);
            }
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

/// The plain letters for an accented or joined Latin letter from the
/// Latin-1 Supplement or Latin Extended-A, such as `ß` to `ss`.
fn plain_latin(c: char) -> Option<&'static str> {
    Some(match c {
        'ª' | 'à'..='å' | '\u{100}'..='\u{105}' => "a",
        'æ' => "ae",
        'ç' | '\u{106}'..='\u{10d}' => "c",
        'ð' | '\u{10e}'..='\u{111}' => "d",
        'è'..='ë' | '\u{112}'..='\u{11b}' => "e",
        '\u{11c}'..='\u{123}' => "g",
        '\u{124}'..='\u{127}' => "h",
        'ì'..='ï' | '\u{128}'..='\u{131}' => "i",
        '\u{132}'..='\u{133}' => "ij",
        '\u{134}'..='\u{135}' => "j",
        '\u{136}'..='\u{138}' => "k",
        '\u{139}'..='\u{142}' => "l",
        'ñ' | '\u{143}'..='\u{14b}' => "n",
        'º' | 'ò'..='ö' | 'ø' | '\u{14c}'..='\u{151}' => "o",
        '\u{152}'..='\u{153}' => "oe",
        '\u{154}'..='\u{159}' => "r",
        'ß' => "ss",
        '\u{15a}'..='\u{161}' | '\u{17f}' => "s",
        'þ' => "th",
        '\u{162}'..='\u{167}' => "t",
        'ù'..='ü' | '\u{168}'..='\u{173}' => "u",
        '\u{174}'..='\u{175}' => "w",
        'ý' | 'ÿ' | '\u{176}'..='\u{178}' => "y",
        '\u{179}'..='\u{17e}' => "z",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use std::hint::black_box;
    use std::time::Instant;

    use super::*;

    /// An asset that owns its fields, for building indexes in tests.
    #[derive(Debug, Clone)]
    struct Asset {
        layer: Layer,
        kind: String,
        key: String,
        name: String,
        group: String,
        description: String,
        tags: Vec<String>,
        aliases: Vec<String>,
    }

    /// A built-in asset with no tags or aliases.
    fn asset(kind: &str, key: &str, name: &str, group: &str, description: &str) -> Asset {
        Asset {
            layer: Layer::BuiltIn,
            kind: kind.to_owned(),
            key: key.to_owned(),
            name: name.to_owned(),
            group: group.to_owned(),
            description: description.to_owned(),
            tags: Vec::new(),
            aliases: Vec::new(),
        }
    }

    /// A built-in stone named `name` with an empty group and description.
    fn stone(key: &str, name: &str) -> Asset {
        asset("stone", key, name, "", "")
    }

    impl Asset {
        fn tags(mut self, tags: &[&str]) -> Self {
            self.tags = tags.iter().map(|&tag| tag.to_owned()).collect();
            self
        }

        fn aliases(mut self, aliases: &[&str]) -> Self {
            self.aliases = aliases.iter().map(|&alias| alias.to_owned()).collect();
            self
        }

        fn layer(mut self, layer: Layer) -> Self {
            self.layer = layer;
            self
        }

        fn searchable(&self) -> Searchable<'_> {
            Searchable {
                layer: self.layer,
                kind: &self.kind,
                key: &self.key,
                name: &self.name,
                group: &self.group,
                description: &self.description,
                tags: &self.tags,
                aliases: &self.aliases,
            }
        }
    }

    fn index(assets: &[Asset]) -> SearchIndex {
        SearchIndex::new(assets.iter().map(Asset::searchable), None)
    }

    fn find(assets: &[Asset], text: &str) -> Vec<usize> {
        index(assets).search(&Query::text(text))
    }

    fn counted<const N: usize>(pairs: [(&str, usize); N]) -> BTreeMap<String, usize> {
        pairs.into_iter().map(|(k, n)| (k.to_owned(), n)).collect()
    }

    #[test]
    fn finds_basalt_by_a_word_only_in_its_description() {
        let assets = [
            stone("granite", "Granite"),
            asset(
                "stone",
                "basalt",
                "Basalt",
                "Volcanic",
                "Dark, blocky columns.",
            ),
            asset("texture", "bark", "Bark", "Wood", "Rough and furrowed."),
        ];
        assert_eq!(find(&assets, "blocky"), [1]);
        assert_eq!(find(&assets, "Blocky columns"), [1]);
    }

    #[test]
    fn every_word_must_match_across_fields() {
        let assets = [
            asset(
                "stone",
                "river_stone",
                "River Stone",
                "Pebbles",
                "Smooth and grey.",
            )
            .tags(&["wet"])
            .aliases(&["brook rock"]),
            stone("river_bank", "River Bank"),
            stone("grey_slab", "Grey Slab"),
        ];
        assert_eq!(find(&assets, "river smooth"), [0]);
        assert_eq!(find(&assets, "wet brook pebbles stone"), [0]);
        assert_eq!(find(&assets, "river grey"), [0]);
        assert_eq!(find(&assets, "river sandy"), Vec::<usize>::new());
        assert_eq!(find(&assets, "river"), [0, 1]);
    }

    #[test]
    fn words_match_inside_an_asset_word_but_not_across_words() {
        let assets = [stone("river_stone", "River Stone")];
        assert_eq!(find(&assets, "iver ton"), [0]);
        assert_eq!(find(&assets, "riverstone"), Vec::<usize>::new());
        assert_eq!(find(&assets, "r_s"), [0]);
    }

    #[test]
    fn punctuation_and_spaces_split_words_alike() {
        let assets = [
            stone("other", "Other"),
            stone("river_stone", "River Stone"),
            stone("river-stone", "River-stone"),
        ];
        for text in [
            "river_stone",
            "river-stone",
            "river stone",
            " River.Stone! ",
        ] {
            assert_eq!(find(&assets, text), [1, 2], "{text:?}");
        }
    }

    #[test]
    fn folds_case_and_accents() {
        let assets = [
            stone("one", "Crème Brûlée").aliases(&["Straße"]),
            asset("stone", "two", "Two", "", "ÆTHER Œuvre Øresund"),
            stone("three", "İzmir Þing Łódź"),
            stone("four", "Cafe\u{301}"),
        ];
        for (text, expected) in [
            ("creme brulee", 0),
            ("CRÈME", 0),
            ("cre\u{300}me", 0),
            ("strasse", 0),
            ("STRASSE", 0),
            ("aether", 1),
            ("oeuvre", 1),
            ("oresund", 1),
            ("Ørésund", 1),
            ("izmir", 2),
            ("thing", 2),
            ("lodz", 2),
            ("café", 3),
            ("CAFE", 3),
        ] {
            assert_eq!(find(&assets, text), [expected], "{text:?}");
        }
    }

    #[test]
    fn ranks_exact_key_then_key_then_names_then_the_rest() {
        let assets = [
            asset("stone", "d", "D", "", "A stone of the hills."),
            stone("pile", "Stone Pile"),
            stone("stone_wall", "Wall"),
            stone("heap", "Heap").aliases(&["stone heap"]),
            stone("stone", "Plain"),
            stone("block", "Block").tags(&["stone"]),
        ];
        assert_eq!(find(&assets, "stone"), [4, 2, 1, 3, 0, 5]);
    }

    #[test]
    fn rank_takes_the_best_field_over_the_whole_query() {
        let assets = [
            asset("stone", "moss", "Moss", "", "A rock."),
            stone("moss_a", "Rock"),
            stone("other", "Moss rock"),
            stone("moss_rock", "Something"),
        ];
        // Both words in the key; both in the name; then words spread over
        // fields, in list order.
        assert_eq!(find(&assets, "mos roc"), [3, 2, 0, 1]);
    }

    #[test]
    fn equal_matches_keep_the_list_order() {
        let assets = [
            stone("granite_c", "C"),
            stone("granite_a", "A"),
            stone("granite_b", "B"),
        ];
        assert_eq!(find(&assets, "granite"), [0, 1, 2]);
        assert_eq!(find(&assets, "gran"), [0, 1, 2]);
    }

    #[test]
    fn a_query_without_words_lists_everything_in_order() {
        let assets = [
            stone("stone", "Stone"),
            stone("basalt", "Basalt"),
            asset("texture", "bark", "Bark", "", ""),
        ];
        for text in ["", "   ", " -_.,! "] {
            assert_eq!(find(&assets, text), [0, 1, 2], "{text:?}");
        }
    }

    #[test]
    fn a_builtin_reference_ranks_only_the_builtin_asset_first() {
        let assets = [
            stone("river_stone_big", "Big"),
            stone("river_stone", "Local").layer(Layer::Project),
            stone("river_stone", "Ours"),
        ];
        assert_eq!(find(&assets, "river_stone"), [1, 2, 0]);
        assert_eq!(find(&assets, "builtin:river_stone"), [2, 0, 1]);
        assert_eq!(find(&assets, "  BuiltIn:River_Stone"), [2, 0, 1]);
        // Only the built-in namespace is known; the prefix alone lists all.
        assert_eq!(find(&assets, "mine:river_stone"), Vec::<usize>::new());
        assert_eq!(find(&assets, "builtin:"), [0, 1, 2]);
    }

    #[test]
    fn each_documented_field_can_match() {
        let assets = [
            asset("kindword", "keyword", "nameword", "groupword", "descword")
                .tags(&["tagword"])
                .aliases(&["aliasword"]),
        ];
        for text in [
            "keyword",
            "nameword",
            "aliasword",
            "tagword",
            "groupword",
            "kindword",
            "descword",
        ] {
            assert_eq!(find(&assets, text), [0], "{text:?}");
        }
    }

    #[test]
    fn no_other_field_can_match() {
        let assets = [stone("a", "A"), stone("b", "B").layer(Layer::Project)];
        for text in ["builtin", "built", "project", "layer", "0", "1"] {
            assert_eq!(find(&assets, text), Vec::<usize>::new(), "{text:?}");
        }
    }

    #[test]
    fn filters_narrow_the_results() {
        let assets = [
            asset("stone", "basalt", "Basalt", "Rocks", "").tags(&["dark", "hard"]),
            asset("texture", "bark", "Bark", "Wood", "").tags(&["dark"]),
            asset("stone", "chalk", "Chalk", "Rocks", "").tags(&["light"]),
            asset("mushroom", "cep", "Cep", "Forest", "")
                .tags(&["dark", "hard"])
                .layer(Layer::Project),
        ];
        let index = index(&assets);
        let search = |query: Query| index.search(&query);

        assert_eq!(search(Query::default().kind("stone")), [0, 2]);
        assert_eq!(
            search(Query::default().kind("stone").kind("mushroom")),
            [0, 2, 3]
        );
        assert_eq!(search(Query::default().group("Wood")), [1]);
        assert_eq!(
            search(Query::default().group("Wood").group("Forest")),
            [1, 3]
        );
        assert_eq!(search(Query::default().tag("dark")), [0, 1, 3]);
        assert_eq!(search(Query::default().tag("dark").tag("hard")), [0, 3]);
        assert_eq!(search(Query::default().layer(Layer::Project)), [3]);
        assert_eq!(search(Query::default().layer(Layer::BuiltIn)), [0, 1, 2]);
        assert_eq!(search(Query::text("b").kind("stone").tag("dark")), [0]);

        // Filter values compare exactly.
        assert_eq!(search(Query::default().kind("Stone")), Vec::<usize>::new());
        assert_eq!(search(Query::default().group("rocks")), Vec::<usize>::new());
        assert_eq!(search(Query::default().tag("Dark")), Vec::<usize>::new());
    }

    #[test]
    fn counts_each_choice_beside_two_filters() {
        let assets = [
            asset("stone", "basalt", "Basalt", "Rocks", "grey").tags(&["dark", "volcanic"]),
            asset("stone", "granite", "Granite", "Rocks", "grey speckled")
                .tags(&["light"])
                .layer(Layer::Project),
            asset("stone", "river_pebble", "Pebble", "Pebbles", "grey").tags(&["wet"]),
            asset("texture", "rock_grey", "Rock", "Rocks", "").tags(&["dark"]),
            asset("stone", "marble", "Marble", "Rocks", "white").tags(&["light"]),
            asset("texture", "gravel", "Gravel", "Pebbles", "grey"),
            asset("stone", "slate", "Slate", "Rocks", "grey").tags(&["dark", "dark"]),
        ];
        let index = index(&assets);

        let query = Query::text("grey").kind("stone").group("Rocks");
        assert_eq!(index.search(&query), [0, 1, 6]);
        assert_eq!(
            index.counts(&query),
            Counts {
                kinds: counted([("stone", 3), ("texture", 1)]),
                groups: counted([("Pebbles", 1), ("Rocks", 3)]),
                tags: counted([("dark", 2), ("light", 1), ("volcanic", 1)]),
                layers: [(Layer::Project, 1), (Layer::BuiltIn, 2)].into(),
            }
        );

        let by_layer = query.clone().layer(Layer::BuiltIn);
        assert_eq!(index.search(&by_layer), [0, 6]);
        assert_eq!(
            index.counts(&by_layer),
            Counts {
                kinds: counted([("stone", 2), ("texture", 1)]),
                groups: counted([("Pebbles", 1), ("Rocks", 2)]),
                tags: counted([("dark", 2), ("volcanic", 1)]),
                layers: [(Layer::Project, 1), (Layer::BuiltIn, 2)].into(),
            }
        );

        let query = query.tag("dark");
        assert_eq!(index.search(&query), [0, 6]);
        assert_eq!(
            index.counts(&query),
            Counts {
                kinds: counted([("stone", 2), ("texture", 1)]),
                groups: counted([("Rocks", 2)]),
                tags: counted([("dark", 2), ("volcanic", 1)]),
                layers: [(Layer::BuiltIn, 2)].into(),
            }
        );
    }

    #[test]
    fn an_empty_index_finds_nothing() {
        let index = SearchIndex::default();
        assert_eq!(index.search(&Query::default()), Vec::<usize>::new());
        assert_eq!(index.counts(&Query::text("stone")), Counts::default());
    }

    /// Times building, searching and counting 2,000 made-up assets.
    /// Run with `--release -- --ignored --nocapture`.
    #[test]
    #[ignore = "timing only; prints the result"]
    fn time_two_thousand_assets() {
        const WORDS: [&str; 16] = [
            "river", "stone", "dark", "mossy", "pine", "bark", "crème", "cliff", "grey", "wet",
            "volcanic", "smooth", "forest", "leaf", "small", "big",
        ];
        const KINDS: [&str; 6] = ["stone", "texture", "flora", "mushroom", "deadwood", "clump"];
        let mut rng = crate::Rng::new(7);
        let mut pick = |n: usize| (rng.next_u32() as usize) % n;
        let mut words = |n: usize| {
            (0..n)
                .map(|_| WORDS[pick(WORDS.len())])
                .collect::<Vec<_>>()
                .join(" ")
        };
        let assets: Vec<Asset> = (0..2_000)
            .map(|i| {
                let key = format!("{}_{i}", words(2).replace(' ', "_"));
                let name = words(2);
                let description = words(12);
                let tags: Vec<String> = words(3).split(' ').map(str::to_owned).collect();
                let kind = KINDS[i % KINDS.len()];
                let group = format!("Group {}", i % 23);
                let mut a =
                    asset(kind, &key, &name, &group, &description).aliases(&[words(2).as_str()]);
                a.tags = tags;
                a
            })
            .collect();

        let start = Instant::now();
        let index = black_box(SearchIndex::new(assets.iter().map(Asset::searchable), None));
        println!("new: {:?}", start.elapsed());

        const RUNS: u32 = 200;
        for text in [
            "",
            "s",
            "stone",
            "dark river",
            "creme cliff wet",
            "builtin:river_stone_7",
            "zzz",
        ] {
            let query = Query::text(text);
            let start = Instant::now();
            let mut found = 0;
            for _ in 0..RUNS {
                found = black_box(index.search(black_box(&query))).len();
            }
            let search = start.elapsed() / RUNS;
            let start = Instant::now();
            for _ in 0..RUNS {
                black_box(index.counts(black_box(&query)));
            }
            let counts = start.elapsed() / RUNS;
            println!("{text:?}: {found} found, search {search:?}, counts {counts:?}");
        }
    }
}
