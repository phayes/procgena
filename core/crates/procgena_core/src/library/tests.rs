#![allow(
    dead_code,
    reason = "the recipe types here have functions only some tests use"
)]

use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::*;
use crate::recipe::{Document, FILE_GROUP, Recipe, RecipeFileError, to_value};

/// A rock's settings. A pile's rock given as settings without a base
/// leaves out what it doesn't change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RockOptions {
    size: f32,
    rough: bool,
}

impl Default for RockOptions {
    fn default() -> Self {
        Self {
            size: 1.0,
            rough: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RockRecipe {
    key: Cow<'static, str>,
    name: Cow<'static, str>,
    description: Cow<'static, str>,
    group: Cow<'static, str>,
    rock: RockOptions,
}

crate::recipe_type! {
    RockRecipe {
        rock: RockOptions,
        check: |options| {
            if options.size < 0.0 {
                return Err("size must not be negative".to_owned());
            }
            Ok(())
        },
    }
}

/// The built-in boulder's text.
const BOULDER: &str =
    "name: Boulder\ndescription: A big rock.\ngroup: Large\nrock:\n  size: 2.5\n  rough: true\n";

/// The built-in pebble's text.
const PEBBLE: &str =
    "name: Pebble\ndescription: A small rock.\ngroup: Small\nrock:\n  size: 0.1\n  rough: false\n";

/// The built-in cairn's text.
const CAIRN: &str = "name: Cairn\ndescription: Stacked rocks.\ngroup: Piles\npile:\n  rocks:\n  \
                     - size: 1.0\n    rough: false\n";

/// A built-in recipe file of `kind` with `key` and `text`.
fn builtin_file(kind: &'static str, key: &str, text: &str) -> RecipeFile {
    RecipeFile {
        kind,
        key: key.to_owned(),
        path: format!("recipes/{kind}/{key}.{kind}.yml").into(),
        text: text.to_owned(),
    }
}

/// The built-in rocks and piles: a boulder, a pebble and a cairn.
fn builtin_files() -> Vec<RecipeFile> {
    vec![
        builtin_file("rock", "boulder", BOULDER),
        builtin_file("rock", "pebble", PEBBLE),
        builtin_file("pile", "cairn", CAIRN),
    ]
}

/// A pile of rocks: each rock is a rock recipe's key, or settings laid
/// over one.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PileOptions {
    rocks: Vec<Rock>,
}

/// One rock of a pile: its settings, and the reference they were linked
/// from, if any. Written back as a link when it was read from one.
#[derive(Debug, Clone, PartialEq)]
struct Rock {
    reference: Option<Value>,
    options: RockOptions,
}

impl From<RockOptions> for Rock {
    fn from(options: RockOptions) -> Self {
        Self {
            reference: None,
            options,
        }
    }
}

impl std::ops::Deref for Rock {
    type Target = RockOptions;
    fn deref(&self) -> &RockOptions {
        &self.options
    }
}

impl PartialEq<RockOptions> for Rock {
    fn eq(&self, other: &RockOptions) -> bool {
        self.options == *other
    }
}

impl Serialize for Rock {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match &self.reference {
            Some(reference) => link(reference.clone(), to_value(&self.options)).serialize(s),
            None => self.options.serialize(s),
        }
    }
}

impl<'de> Deserialize<'de> for Rock {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let value = Value::deserialize(d)?;
        let (reference, settings) = match read_link(&value).map_err(D::Error::custom)? {
            Some((reference, settings)) => (Some(reference.clone()), settings.clone()),
            None => (None, value),
        };
        let options = serde_json::from_value(settings).map_err(D::Error::custom)?;
        Ok(Self { reference, options })
    }
}

#[derive(Debug, Clone, PartialEq)]
struct PileRecipe {
    key: Cow<'static, str>,
    name: Cow<'static, str>,
    description: Cow<'static, str>,
    group: Cow<'static, str>,
    pile: PileOptions,
}

/// The rock slots of a pile's settings.
fn pile_slots(settings: &Value) -> Vec<ReferenceSlot> {
    let Some(Value::Array(rocks)) = settings.get("rocks") else {
        return Vec::new();
    };
    rocks
        .iter()
        .enumerate()
        .filter_map(|(i, rock)| {
            Some(ReferenceSlot {
                path: format!("rocks.{i}"),
                kind: "rock",
                reference: slot_reference(rock)?.to_owned(),
            })
        })
        .collect()
}

crate::recipe_type! {
    PileRecipe {
        pile: PileOptions,
        references: References { slots: pile_slots },
        check: |_| Ok(()),
    }
}

/// A library of rocks and piles holding [`builtin_files`].
fn library() -> Library {
    let mut library = Library::new();
    library.register::<RockRecipe>().register::<PileRecipe>();
    library.load_builtin_files(builtin_files());
    library
}

/// A recipe of `P` read on its own from `text`, as the built-in `key`.
fn recipe<P: Recipe>(key: &str, text: &str) -> P {
    crate::recipe::read(key, text).unwrap()
}

#[test]
fn a_project_recipe_can_be_the_base_of_another() {
    let mut library = library();
    library
        .add("rock", "tall", "base: boulder\nrock:\n  size: 5.0\n", None)
        .unwrap();
    library
        .add(
            "rock",
            "taller",
            "base: tall\nname: Taller\nrock:\n  rough: false\n",
            None,
        )
        .unwrap();

    let taller = library.resolve::<RockRecipe>("taller").unwrap();
    assert_eq!(library.find("rock", "taller").unwrap().0, Layer::Project);
    assert_eq!(
        taller.rock,
        RockOptions {
            size: 5.0,
            rough: false
        }
    );
    assert_eq!(taller.name, "Taller");
    assert_eq!(taller.group, FILE_GROUP);

    // A built-in recipe resolves to its file.
    let boulder = library.resolve::<RockRecipe>("boulder").unwrap();
    assert_eq!(*boulder, recipe::<RockRecipe>("boulder", BOULDER));
}

#[test]
fn a_recipe_without_a_base_inherits_defaults() {
    let mut library = library();
    library
        .add("rock", "plain", "rock:\n  size: 3.0\n", None)
        .unwrap();
    let plain = library.resolve::<RockRecipe>("plain").unwrap();
    assert_eq!(
        plain.rock,
        RockOptions {
            size: 3.0,
            rough: false
        }
    );
}

#[test]
fn a_loop_of_bases_is_an_error_naming_the_chain() {
    let mut library = library();
    library.add("rock", "a", "base: b\n", None).unwrap();
    library.add("rock", "b", "base: a\n", None).unwrap();
    let error = library.resolve::<RockRecipe>("a").unwrap_err();
    assert_eq!(
        error,
        RecipeFileError::BaseCycle {
            kind: "rock".to_owned(),
            keys: vec!["a".to_owned(), "b".to_owned(), "a".to_owned()],
        }
    );
}

#[test]
fn an_unknown_base_lists_every_layer_s_keys() {
    let mut library = library();
    library.add("rock", "mine", "base: nope\n", None).unwrap();
    let error = library.resolve::<RockRecipe>("mine").unwrap_err();
    assert_eq!(
        error,
        RecipeFileError::UnknownBase {
            key: "nope".to_owned(),
            known: vec!["mine".to_owned(), "boulder".to_owned(), "pebble".to_owned()],
        }
    );
}

#[test]
fn a_key_in_two_layers_is_named_with_its_namespace() {
    let mut library = library();
    library.set_namespace("quarry").unwrap();
    library
        .add(
            "rock",
            "boulder",
            "base: builtin:boulder\nrock:\n  size: 7.0\n",
            None,
        )
        .unwrap();

    // The bare key is ambiguous, and the shared key is listed.
    let error = library.resolve::<RockRecipe>("boulder").unwrap_err();
    assert_eq!(
        error,
        RecipeFileError::Ambiguous {
            kind: "rock".to_owned(),
            key: "boulder".to_owned(),
            choices: vec!["quarry:boulder".to_owned(), "builtin:boulder".to_owned()],
        }
    );
    assert_eq!(
        library.problems(),
        vec![Problem::SharedKey {
            kind: "rock",
            key: "boulder".to_owned(),
            choices: vec!["quarry:boulder".to_owned(), "builtin:boulder".to_owned()],
        }]
    );

    // Each layer is reached by its namespace; the key never includes it.
    let mine = library.resolve::<RockRecipe>("quarry:boulder").unwrap();
    assert_eq!((mine.rock.size, mine.key.as_ref()), (7.0, "boulder"));
    let builtin = library.resolve::<RockRecipe>("builtin:boulder").unwrap();
    assert_eq!(builtin.rock.size, 2.5);

    // A namespace no layer has, and a key a namespace lacks, are errors.
    let error = library.resolve::<RockRecipe>("other:boulder").unwrap_err();
    assert!(error.to_string().contains("quarry, builtin"), "{error}");
    assert!(matches!(
        library.resolve::<RockRecipe>("quarry:pebble"),
        Err(RecipeFileError::UnknownRecipe { .. })
    ));

    // Unknown keys list shared keys with their namespaces.
    let error = library.resolve::<RockRecipe>("gravel").unwrap_err();
    let RecipeFileError::UnknownRecipe { known, .. } = error else {
        panic!("expected an unknown recipe, got {error:?}");
    };
    assert_eq!(known, ["quarry:boulder", "builtin:boulder", "pebble"]);
}

#[test]
fn builtin_is_not_a_project_namespace() {
    let mut library = library();
    for bad in [BUILTIN, "My Project", ""] {
        let error = library.set_namespace(bad).unwrap_err();
        assert!(
            matches!(error, RecipeFileError::BadNamespace { .. }),
            "{bad}"
        );
    }
    assert!(
        check_namespace(BUILTIN)
            .unwrap_err()
            .to_string()
            .contains("reserved")
    );
    assert_eq!(library.namespace(Layer::Project), None);
    assert_eq!(library.namespace(Layer::BuiltIn), Some(BUILTIN));
}

#[test]
fn references_parse_with_at_most_one_namespace() {
    let reference = Reference::parse("builtin:boulder").unwrap();
    assert_eq!(reference.namespace, Some(BUILTIN));
    assert_eq!(reference.key, "boulder");
    assert_eq!(reference.to_string(), "builtin:boulder");
    assert_eq!(Reference::parse("boulder").unwrap().namespace, None);
    for bad in ["a:b:c", ":boulder", "builtin:", ""] {
        assert!(
            matches!(
                Reference::parse(bad),
                Err(RecipeFileError::BadReference { .. })
            ),
            "{bad}"
        );
    }
}

#[test]
fn references_resolve_through_the_library() {
    let mut library = library();
    library
        .add("rock", "tall", "base: boulder\nrock:\n  size: 5.0\n", None)
        .unwrap();
    library
        .add(
            "pile",
            "heap",
            "pile:\n  rocks:\n    - tall\n    - { base: pebble, rough: true }\n    - { size: 4.0 }\n",
            None,
        )
        .unwrap();

    let heap = library.resolve::<PileRecipe>("heap").unwrap();
    assert_eq!(
        heap.pile.rocks,
        [
            RockOptions {
                size: 5.0,
                rough: true
            },
            RockOptions {
                size: 0.1,
                rough: true
            },
            RockOptions {
                size: 4.0,
                rough: false
            },
        ]
    );

    // The file form keeps the references as written.
    let settings = library.settings("pile", "heap").unwrap();
    assert_eq!(settings["rocks"][0], "tall");
}

#[test]
fn a_bad_reference_names_its_setting() {
    let mut library = library();
    library
        .add("pile", "heap", "pile:\n  rocks: [nope]\n", None)
        .unwrap();
    let error = library.resolve::<PileRecipe>("heap").unwrap_err();
    let RecipeFileError::Setting { path, message } = error else {
        panic!("expected a setting error, got {error:?}");
    };
    assert_eq!(path, "pile.rocks.0");
    assert!(
        message.contains("unknown rock recipe \"nope\""),
        "{message}"
    );
}

#[test]
fn unlinked_settings_read_a_file_whose_reference_names_nothing() {
    let mut library = library();
    library
        .add("pile", "heap", "pile:\n  rocks: [nope]\n", None)
        .unwrap();
    library
        .add(
            "pile",
            "new_cairn",
            "base: cairn\npile:\n  rocks: [nope]\n",
            None,
        )
        .unwrap();
    library
        .add("pile", "on_heap", "base: heap\n", None)
        .unwrap();
    assert!(library.settings("pile", "heap").is_err());
    assert_eq!(
        library.unlinked_settings("pile", "heap").unwrap(),
        serde_json::json!({"rocks": ["nope"]})
    );
    // The file's own settings lie over a good base's, unchecked...
    assert!(library.settings("pile", "new_cairn").is_err());
    assert_eq!(
        library.unlinked_settings("pile", "new_cairn").unwrap(),
        serde_json::json!({"rocks": ["nope"]})
    );
    // ...but a base is read in full, so a broken base still fails.
    assert!(library.unlinked_settings("pile", "on_heap").is_err());
    assert!(library.unlinked_settings("pile", "no_such_pile").is_err());
}

#[test]
fn used_by_lists_bases_and_references() {
    let mut library = library();
    library
        .add("rock", "tall", "base: boulder\n", None)
        .unwrap();
    library.add("rock", "taller", "base: tall\n", None).unwrap();
    library.set_namespace("quarry").unwrap();
    library
        .add(
            "pile",
            "heap",
            "pile:\n  rocks: [pebble, quarry:tall]\n",
            None,
        )
        .unwrap();
    library
        .add("pile", "bigger_heap", "base: heap\n", None)
        .unwrap();

    let uses = library.used_by("rock", Layer::Project, "tall");
    let found: Vec<(&str, &str, Option<&str>)> = uses
        .iter()
        .map(|used| (used.kind, used.key.as_str(), used.path.as_deref()))
        .collect();
    assert_eq!(
        found,
        [
            ("rock", "taller", None),
            ("pile", "heap", Some("rocks.1")),
            ("pile", "bigger_heap", Some("rocks.1")),
        ]
    );
    let pebble: Vec<String> = library
        .used_by("rock", Layer::BuiltIn, "pebble")
        .into_iter()
        .map(|used| used.key)
        .collect();
    assert_eq!(pebble, ["heap", "bigger_heap"]);
    assert!(library.used_by("rock", Layer::Project, "pebble").is_empty());
}

#[test]
fn entries_list_the_project_before_the_built_ins() {
    let mut library = library();
    library
        .add(
            "rock",
            "tall",
            "base: boulder\nname: Tall\ngroup: Mine\n",
            None,
        )
        .unwrap();
    let entries = library.entries("rock");
    let keys: Vec<(Layer, &str, &str)> = entries
        .iter()
        .map(|entry| (entry.layer, entry.key.as_str(), entry.group.as_str()))
        .collect();
    assert_eq!(
        keys,
        [
            (Layer::Project, "tall", "Mine"),
            (Layer::BuiltIn, "boulder", "Large"),
            (Layer::BuiltIn, "pebble", "Small"),
        ]
    );
    assert_eq!(entries[0].base.as_deref(), Some("boulder"));
}

#[test]
fn entries_list_each_file_s_own_tags_and_aliases() {
    let mut library = library();
    library
        .add(
            "rock",
            "tall",
            "base: boulder\ntags: [granite, tall]\naliases: [big_rock]\n",
            None,
        )
        .unwrap();
    library
        .add("rock", "taller", "base: tall\nrock:\n  size: 9.0\n", None)
        .unwrap();
    let entries = library.entries("rock");
    let lists: Vec<(&str, &[String], &[String])> = entries
        .iter()
        .map(|entry| {
            (
                entry.key.as_str(),
                entry.tags.as_slice(),
                entry.aliases.as_slice(),
            )
        })
        .collect();

    // `taller` does not take its base's tags, and built-ins have none.
    let tall_tags = ["granite".to_owned(), "tall".to_owned()];
    let tall_aliases = ["big_rock".to_owned()];
    assert_eq!(
        lists,
        [
            ("tall", &tall_tags[..], &tall_aliases[..]),
            ("taller", &[][..], &[][..]),
            ("boulder", &[][..], &[][..]),
            ("pebble", &[][..], &[][..]),
        ]
    );
    let taller = library.project_recipe("rock", "taller").unwrap();
    assert!(taller.document.tags.is_empty() && taller.document.aliases.is_empty());

    // Tags change no settings.
    assert_eq!(
        library.settings("rock", "tall").unwrap(),
        library.settings("rock", "boulder").unwrap()
    );
}

#[test]
fn adding_rejects_bad_keys_unknown_kinds_and_bad_text() {
    let mut library = library();
    assert!(matches!(
        library.add("rock", "Tall-Rock", "", None),
        Err(Problem::BadKey { .. })
    ));
    assert!(matches!(
        library.add("tree", "tall", "", None),
        Err(Problem::UnknownKind { .. })
    ));
    assert!(matches!(
        library.add("rock", "tall", "colour: red\n", None),
        Err(Problem::Unreadable { .. })
    ));
    assert!(library.project().is_empty());
}

/// A new, empty folder for one test.
fn temp_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "procgena_library_store_{}_{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_recipes_folder_loads_and_reports_what_it_skips() {
    let recipes = temp_folder("load");
    let write = |path: &str, text: &str| {
        let path = recipes.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("rock/tall.rock.yml", "base: boulder\nrock:\n  size: 5.0\n");
    write("rock/notes.txt", "hello");
    write("rock/Big.rock.yml", "");
    write("rock/.DS_Store", "");
    write("pile/heap.pile.yml", "pile:\n  rocks: [tall]\n");
    write("weird/thing.weird.yml", "");
    write("README.md", "");

    let mut library = library();
    library.load_folder(&recipes).unwrap();

    // The recipes that fit are read.
    let keys: Vec<(&str, &str)> = library
        .project()
        .iter()
        .map(|recipe| (recipe.kind, recipe.key.as_str()))
        .collect();
    assert_eq!(keys, [("pile", "heap"), ("rock", "tall")]);
    assert_eq!(
        library.project_recipe("rock", "tall").unwrap().path,
        Some(recipe_path(&recipes, "rock", "tall"))
    );
    let heap = library.resolve::<PileRecipe>("heap").unwrap();
    assert_eq!(heap.pile.rocks[0].size, 5.0);

    // The rest is reported, and dot files are ignored.
    let problems = library.problems();
    assert_eq!(problems.len(), 4, "{problems:#?}");
    assert!(matches!(&problems[0], Problem::Misplaced { path, .. } if path.ends_with("README.md")));
    assert!(matches!(&problems[1], Problem::BadKey { key, .. } if key == "Big"));
    assert!(matches!(&problems[2], Problem::Misplaced { path, .. } if path.ends_with("notes.txt")));
    assert!(matches!(&problems[3], Problem::UnknownKind { path } if path.ends_with("weird")));

    // A missing folder is an empty project.
    library.load_folder(&recipes.join("missing")).unwrap();
    assert!(library.project().is_empty());
    assert!(library.problems().is_empty());
    std::fs::remove_dir_all(&recipes).unwrap();
}

#[test]
fn a_file_is_written_as_differences_from_its_project_base() {
    let mut library = library();
    library
        .add("rock", "tall", "base: boulder\nrock:\n  size: 5.0\n", None)
        .unwrap();

    // An edited copy of `tall`'s full settings, saved over `tall`.
    let mut settings = library.settings("rock", "tall").unwrap();
    settings["rough"] = Value::Bool(false);
    let document = Document {
        base: Some("tall".to_owned()),
        name: Some("Smooth".to_owned()),
        settings: Some(settings),
        ..Document::default()
    };
    let text = library.file_text("rock", "smooth", &document).unwrap();
    assert_eq!(text, "base: tall\nname: Smooth\nrock:\n  rough: false\n");
    assert_eq!(
        library.file_text("rock", "smooth", &document).unwrap(),
        text
    );

    // It reads back to the same settings.
    library.add("rock", "smooth", &text, None).unwrap();
    let smooth = library.resolve::<RockRecipe>("smooth").unwrap();
    assert_eq!(
        smooth.rock,
        RockOptions {
            size: 5.0,
            rough: false
        }
    );

    // Nothing differing writes no settings.
    let same = Document {
        base: Some("tall".to_owned()),
        settings: Some(library.settings("rock", "tall").unwrap()),
        ..Document::default()
    };
    assert_eq!(
        library.file_text("rock", "same", &same).unwrap(),
        "base: tall\n"
    );
}

#[test]
fn a_file_s_references_look_in_its_own_layer_first() {
    let mut library = library();
    library.set_namespace("quarry").unwrap();

    // The project's own pebble, beside the built-in one; a bare `base`
    // naming the file's own key skips the file itself.
    library
        .add("rock", "pebble", "base: pebble\nrock:\n  size: 0.5\n", None)
        .unwrap();
    let mine = library.resolve::<RockRecipe>("quarry:pebble").unwrap();
    assert_eq!(mine.rock.size, 0.5);

    // A project file's bare key names the project's pebble...
    library
        .add("pile", "heap", "pile:\n  rocks: [pebble, boulder]\n", None)
        .unwrap();
    let heap = library.resolve::<PileRecipe>("heap").unwrap();
    assert_eq!(heap.pile.rocks[0].size, 0.5);
    assert_eq!(heap.pile.rocks[1].size, 2.5);

    // "Used by" reads the file's references the same way.
    let used = library.used_by("rock", Layer::Project, "pebble");
    let users: Vec<(&str, Option<&str>)> = used
        .iter()
        .map(|used| (used.key.as_str(), used.path.as_deref()))
        .collect();
    assert_eq!(users, [("heap", Some("rocks.0"))]);

    // A general lookup of the bare key is still ambiguous.
    assert!(matches!(
        library.resolve::<RockRecipe>("pebble"),
        Err(RecipeFileError::Ambiguous { .. })
    ));
}

#[test]
fn a_document_not_in_the_library_reads_over_project_bases() {
    let mut library = library();
    library
        .add("rock", "tall", "base: boulder\nrock:\n  size: 5.0\n", None)
        .unwrap();
    let rock: RockRecipe = library
        .read("draft", "base: tall\nrock:\n  rough: false\n")
        .unwrap();
    assert_eq!(
        rock.rock,
        RockOptions {
            size: 5.0,
            rough: false
        }
    );
}

#[test]
fn a_number_written_by_hand_as_a_whole_number_matches_its_float() {
    // A hand-written base says `5`; the edited settings, read back from
    // typed options, say `5.0`. Saving over the base writes nothing for it.
    let mut library = library();
    library
        .add("rock", "tall", "rock:\n  size: 5\n", None)
        .unwrap();
    let mut settings = library.settings("rock", "tall").unwrap();
    settings["size"] = serde_json::json!(5.0);
    let copy = Document {
        base: Some("tall".to_owned()),
        settings: Some(settings),
        ..Document::default()
    };
    assert_eq!(
        library.file_text("rock", "copy", &copy).unwrap(),
        "base: tall\n"
    );
}

#[test]
fn a_chain_s_built_in_root_and_the_base_a_new_file_writes() {
    let mut library = library();
    library.set_namespace("quarry").unwrap();
    library
        .add("rock", "tall", "base: boulder\n", None)
        .unwrap();
    library.add("rock", "taller", "base: tall\n", None).unwrap();
    library.add("rock", "plain", "", None).unwrap();
    library
        .add("rock", "pebble", "base: pebble\n", None)
        .unwrap();

    // The built-in at the root of each chain.
    let root = |reference| library.builtin_root("rock", reference);
    assert_eq!(root("taller").as_deref(), Some("boulder"));
    assert_eq!(root("builtin:boulder").as_deref(), Some("boulder"));
    assert_eq!(root("quarry:pebble").as_deref(), Some("pebble"));
    assert_eq!(root("plain"), None);
    assert_eq!(root("nope"), None);

    // A new file names its base bare unless the project would read the
    // bare key as another recipe.
    let base = |layer, key| library.base_for("rock", "copy", layer, key);
    assert_eq!(base(Layer::Project, "tall"), "tall");
    assert_eq!(base(Layer::BuiltIn, "boulder"), "boulder");
    assert_eq!(base(Layer::BuiltIn, "pebble"), "builtin:pebble");
    assert_eq!(base(Layer::Project, "pebble"), "pebble");
    // Saving over itself, the bare key skips the file and means the
    // built-in.
    assert_eq!(
        library.base_for("rock", "pebble", Layer::BuiltIn, "pebble"),
        "pebble"
    );
}

/// A folder of built-in assets for one test, holding a valid manifest and
/// each `(path, text)` in `files` under `recipes`.
fn assets_folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let assets = temp_folder(name);
    std::fs::write(assets.join("procgena.yml"), "format: 1\nid: builtin\n").unwrap();
    std::fs::create_dir_all(assets.join("recipes")).unwrap();
    for (path, text) in files {
        let path = assets.join("recipes").join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    assets
}

/// The keys of `kind`'s entries in `layer`, in order.
fn keys(library: &Library, kind: &str, layer: Layer) -> Vec<String> {
    library
        .entries(kind)
        .into_iter()
        .filter(|entry| entry.layer == layer)
        .map(|entry| entry.key)
        .collect()
}

const GRANITE: &str = "name: Granite\ngroup: Hard\nrock:\n  size: 3.0\n  rough: true\n";

#[test]
fn loading_an_assets_folder_replaces_every_built_in() {
    let assets = assets_folder("folder_only", &[("rock/granite.rock.yml", GRANITE)]);
    let mut library = library();
    library.load_assets(&assets).unwrap();

    // Rocks come from the folder, and the files loaded before are gone.
    assert_eq!(keys(&library, "rock", Layer::BuiltIn), ["granite"]);
    assert!(matches!(
        library.resolve::<RockRecipe>("boulder"),
        Err(RecipeFileError::UnknownRecipe { .. })
    ));
    let granite = library.resolve::<RockRecipe>("granite").unwrap();
    assert_eq!(library.find("rock", "granite").unwrap().0, Layer::BuiltIn);
    assert_eq!(
        (granite.name.as_ref(), granite.group.as_ref()),
        ("Granite", "Hard")
    );
    assert_eq!(
        granite.rock,
        RockOptions {
            size: 3.0,
            rough: true
        }
    );

    // Piles have no folder, so there are none.
    assert!(keys(&library, "pile", Layer::BuiltIn).is_empty());
    assert!(matches!(
        library.resolve::<PileRecipe>("cairn"),
        Err(RecipeFileError::UnknownRecipe { .. })
    ));
    assert!(library.problems().is_empty());
    std::fs::remove_dir_all(&assets).unwrap();
}

/// What a library holds for rocks and piles, as compared by
/// [`kinds_registered_after_loading_the_assets_read_their_folders`].
fn holdings(library: &Library) -> (Vec<Entry>, Vec<Entry>, Vec<Problem>, Value, Value) {
    (
        library.entries("rock"),
        library.entries("pile"),
        library.problems(),
        library.settings("rock", "granite").unwrap(),
        library.settings("pile", "cairn").unwrap(),
    )
}

#[test]
fn kinds_registered_after_loading_the_assets_read_their_folders() {
    let assets = assets_folder(
        "register_late",
        &[
            ("rock/granite.rock.yml", GRANITE),
            ("rock/broken.rock.yml", "rock: [\n"),
            ("rock/notes.txt", "hello"),
            ("pile/cairn.pile.yml", CAIRN),
            ("moss/green.moss.yml", ""),
        ],
    );
    let mut first = library();
    first.load_assets(&assets).unwrap();
    let mut late = Library::new();
    late.load_assets(&assets).unwrap();
    late.register::<RockRecipe>().register::<PileRecipe>();

    // The same recipes and problems, whichever came first.
    assert_eq!(holdings(&late), holdings(&first));
    assert_eq!(keys(&late, "rock", Layer::BuiltIn), ["granite"]);
    assert_eq!(late.problems().len(), 2);
    std::fs::remove_dir_all(&assets).unwrap();
}

#[test]
fn a_kind_registered_late_without_a_folder_has_no_built_ins() {
    let assets = assets_folder("register_late_none", &[("rock/granite.rock.yml", GRANITE)]);
    let mut library = Library::new();
    library.load_assets(&assets).unwrap();
    library.register::<PileRecipe>().register::<RockRecipe>();
    assert!(keys(&library, "pile", Layer::BuiltIn).is_empty());
    assert_eq!(keys(&library, "rock", Layer::BuiltIn), ["granite"]);
    std::fs::remove_dir_all(&assets).unwrap();

    // Built-in files given directly aren't read again from anywhere.
    let mut given = Library::new();
    given.register::<RockRecipe>();
    given.load_builtin_files(vec![builtin_file("rock", "granite", GRANITE)]);
    given.register::<PileRecipe>();
    assert_eq!(keys(&given, "rock", Layer::BuiltIn), ["granite"]);
    assert!(keys(&given, "pile", Layer::BuiltIn).is_empty());
}

#[test]
fn a_built_in_file_s_base_names_another_built_in() {
    let assets = assets_folder(
        "builtin_bases",
        &[
            ("rock/granite.rock.yml", GRANITE),
            (
                "rock/big_granite.rock.yml",
                "base: granite\nrock:\n  size: 6.0\n",
            ),
            (
                "rock/huge_granite.rock.yml",
                "base: builtin:big_granite\nrock:\n  size: 9.0\n",
            ),
            ("rock/selfish.rock.yml", "base: selfish\n"),
            ("rock/foreign.rock.yml", "base: quarry:granite\n"),
            ("rock/loop_a.rock.yml", "base: loop_b\n"),
            ("rock/loop_b.rock.yml", "base: loop_a\n"),
            ("rock/lost.rock.yml", "base: nope\n"),
        ],
    );
    let mut library = library();
    library.load_assets(&assets).unwrap();

    // A project recipe with the base's key doesn't change built-in chains.
    library.set_namespace("quarry").unwrap();
    library
        .add("rock", "granite", "rock:\n  size: 100.0\n", None)
        .unwrap();
    let big = library.resolve::<RockRecipe>("big_granite").unwrap();
    assert_eq!(
        big.rock,
        RockOptions {
            size: 6.0,
            rough: true
        }
    );
    assert_eq!(
        library.settings("rock", "huge_granite").unwrap(),
        serde_json::json!({ "size": 9.0, "rough": true })
    );

    // A base naming the file itself, another namespace, an unknown key or
    // a loop is an error.
    let error = library.resolve::<RockRecipe>("selfish").unwrap_err();
    let RecipeFileError::UnknownBase { key, known } = error else {
        panic!("expected an unknown base, got {error:?}");
    };
    assert_eq!(key, "selfish");
    assert!(!known.contains(&"selfish".to_owned()) && known.contains(&"granite".to_owned()));
    assert!(matches!(
        library.resolve::<RockRecipe>("foreign"),
        Err(RecipeFileError::BadReference { .. })
    ));
    assert!(matches!(
        library.resolve::<RockRecipe>("lost"),
        Err(RecipeFileError::UnknownBase { .. })
    ));
    assert_eq!(
        library.resolve::<RockRecipe>("loop_a").unwrap_err(),
        RecipeFileError::BaseCycle {
            kind: "rock".to_owned(),
            keys: vec![
                "loop_a".to_owned(),
                "loop_b".to_owned(),
                "loop_a".to_owned()
            ],
        }
    );

    // The built-in root is the first built-in a chain reaches.
    library
        .add("rock", "taller", "base: huge_granite\n", None)
        .unwrap();
    let root = |reference| library.builtin_root("rock", reference);
    assert_eq!(root("big_granite").as_deref(), Some("big_granite"));
    assert_eq!(root("taller").as_deref(), Some("huge_granite"));

    // A new file names a built-in base bare unless the project shares it.
    let base = |key| library.base_for("rock", "copy", Layer::BuiltIn, key);
    assert_eq!(base("big_granite"), "big_granite");
    assert_eq!(base("granite"), "builtin:granite");

    // "Used by" lists built-ins written over a built-in.
    let users = |layer, key| -> Vec<(Layer, String, Option<String>)> {
        library
            .used_by("rock", layer, key)
            .into_iter()
            .map(|used| (used.layer, used.key, used.path))
            .collect()
    };
    assert_eq!(
        users(Layer::BuiltIn, "granite"),
        [(Layer::BuiltIn, "big_granite".to_owned(), None)]
    );
    assert_eq!(
        users(Layer::BuiltIn, "huge_granite"),
        [(Layer::Project, "taller".to_owned(), None)]
    );
    assert!(users(Layer::Project, "granite").is_empty());
    std::fs::remove_dir_all(&assets).unwrap();
}

#[test]
fn a_project_recipe_can_take_a_folder_built_in_s_key_as_its_base() {
    let assets = assets_folder(
        "same_key",
        &[("rock/pebble.rock.yml", "rock:\n  size: 0.2\n")],
    );
    let mut library = library();
    library.load_assets(&assets).unwrap();
    library.set_namespace("quarry").unwrap();
    library
        .add(
            "rock",
            "pebble",
            "base: pebble\nrock:\n  rough: true\n",
            None,
        )
        .unwrap();

    let mine = library.resolve::<RockRecipe>("quarry:pebble").unwrap();
    assert_eq!(
        mine.rock,
        RockOptions {
            size: 0.2,
            rough: true
        }
    );
    assert_eq!(
        library.builtin_root("rock", "quarry:pebble").as_deref(),
        Some("pebble")
    );
    let builtin = library.resolve::<RockRecipe>("builtin:pebble").unwrap();
    assert_eq!(builtin.rock.size, 0.2);
    std::fs::remove_dir_all(&assets).unwrap();
}

#[test]
fn references_in_a_built_in_file_stay_built_in() {
    let assets = assets_folder(
        "builtin_references",
        &[
            ("rock/granite.rock.yml", GRANITE),
            (
                "pile/quarry_heap.pile.yml",
                "pile:\n  rocks: [granite, { base: granite, rough: false }]\n",
            ),
        ],
    );
    let mut library = library();
    library.load_assets(&assets).unwrap();
    library
        .add("rock", "granite", "rock:\n  size: 100.0\n", None)
        .unwrap();

    // The project's granite doesn't replace the one the built-in names.
    let heap = library.resolve::<PileRecipe>("quarry_heap").unwrap();
    assert_eq!(
        heap.pile.rocks,
        [
            RockOptions {
                size: 3.0,
                rough: true
            },
            RockOptions {
                size: 3.0,
                rough: false
            },
        ]
    );
    let settings = library.settings("pile", "quarry_heap").unwrap();
    assert_eq!(settings["rocks"][0], "builtin:granite");

    // "Used by" finds the references in the built-in file.
    let paths: Vec<(Layer, &str, Option<String>)> = library
        .used_by("rock", Layer::BuiltIn, "granite")
        .into_iter()
        .map(|used| (used.layer, used.kind, used.path))
        .collect();
    assert_eq!(
        paths,
        [
            (Layer::BuiltIn, "pile", Some("rocks.0".to_owned())),
            (Layer::BuiltIn, "pile", Some("rocks.1".to_owned())),
        ]
    );
    std::fs::remove_dir_all(&assets).unwrap();
}

#[test]
fn entries_are_sorted_and_list_a_built_in_file_s_base_tags_and_aliases() {
    let assets = assets_folder(
        "entries",
        &[
            (
                "rock/b.rock.yml",
                "name: beta\ngroup: G\ntags: [grey]\naliases: [bee]\n",
            ),
            ("rock/a.rock.yml", "name: Alpha\ngroup: G\nbase: b\n"),
            ("rock/c.rock.yml", "name: alpha\ngroup: G\n"),
            ("rock/z.rock.yml", "group: A\n"),
        ],
    );
    let mut library = library();
    library.load_assets(&assets).unwrap();
    library
        .add("rock", "mine", "name: Mine\ngroup: Z\n", None)
        .unwrap();
    library
        .add("rock", "early", "name: Early\ngroup: Z\n", None)
        .unwrap();

    // The project first, then the built-ins; each by group, then by name
    // ignoring case, then by key.
    let entries = library.entries("rock");
    let order: Vec<(Layer, &str)> = entries
        .iter()
        .map(|entry| (entry.layer, entry.key.as_str()))
        .collect();
    assert_eq!(
        order,
        [
            (Layer::Project, "early"),
            (Layer::Project, "mine"),
            (Layer::BuiltIn, "z"),
            (Layer::BuiltIn, "a"),
            (Layer::BuiltIn, "c"),
            (Layer::BuiltIn, "b"),
        ]
    );
    let a = &entries[3];
    assert_eq!(a.base.as_deref(), Some("b"));
    assert!(a.tags.is_empty() && a.aliases.is_empty());
    let b = &entries[5];
    assert_eq!(
        (b.tags.as_slice(), b.aliases.as_slice()),
        (&["grey".to_owned()][..], &["bee".to_owned()][..])
    );
    std::fs::remove_dir_all(&assets).unwrap();
}

#[test]
fn problems_list_the_built_in_folder_s_then_the_project_s() {
    let assets = assets_folder(
        "problems",
        &[
            ("rock/granite.rock.yml", GRANITE),
            ("rock/Bad.rock.yml", ""),
            ("rock/notes.txt", ""),
            ("tree/oak.tree.yml", ""),
        ],
    );
    let project = temp_folder("problems_project");
    std::fs::create_dir_all(project.join("rock")).unwrap();
    std::fs::write(project.join("rock/Worse.rock.yml"), "").unwrap();
    std::fs::write(project.join("rock/granite.rock.yml"), "").unwrap();

    let mut library = library();
    library.load_assets(&assets).unwrap();
    library.load_folder(&project).unwrap();
    let problems = library.problems();
    assert_eq!(problems.len(), 4, "{problems:#?}");
    assert!(matches!(&problems[0], Problem::BadKey { key, .. } if key == "Bad"));
    assert!(matches!(&problems[1], Problem::Misplaced { path, .. } if path.ends_with("notes.txt")));
    assert!(matches!(&problems[2], Problem::BadKey { key, .. } if key == "Worse"));
    assert!(matches!(&problems[3], Problem::SharedKey { key, .. } if key == "granite"));
    std::fs::remove_dir_all(&assets).unwrap();
    std::fs::remove_dir_all(&project).unwrap();
}

#[test]
fn the_built_in_folder_of_an_unregistered_kind_is_skipped_quietly() {
    let assets = assets_folder(
        "unknown_builtin",
        &[
            ("rock/granite.rock.yml", GRANITE),
            ("tree/oak.tree.yml", ""),
        ],
    );
    let mut library = library();
    library.load_assets(&assets).unwrap();
    assert!(library.problems().is_empty(), "{:#?}", library.problems());
    assert_eq!(keys(&library, "rock", Layer::BuiltIn), ["granite"]);

    // A refresh doesn't list it either.
    library.refresh().unwrap();
    assert!(library.problems().is_empty(), "{:#?}", library.problems());
    std::fs::remove_dir_all(&assets).unwrap();
}

#[test]
fn a_project_folder_of_an_unregistered_kind_is_a_problem() {
    let project = temp_folder("unknown_project");
    write_file(&project, "rock/tall.rock.yml", "rock:\n  size: 5.0\n");
    write_file(&project, "tree/oak.tree.yml", "");
    let mut library = library();
    library.load_folder(&project).unwrap();
    assert!(matches!(
        library.problems().as_slice(),
        [Problem::UnknownKind { path }] if path.ends_with("tree")
    ));
    std::fs::remove_dir_all(&project).unwrap();
}

#[test]
fn a_refused_assets_folder_leaves_the_library_as_it_was() {
    let good = assets_folder("refused_good", &[("rock/granite.rock.yml", GRANITE)]);
    let mut library = library();
    library.load_assets(&good).unwrap();
    let before = library.entries("rock");

    // Another id in the manifest.
    let other = assets_folder("refused_id", &[("rock/basalt.rock.yml", "")]);
    std::fs::write(other.join("procgena.yml"), "format: 1\nid: mine\n").unwrap();
    assert!(matches!(
        library.load_assets(&other),
        Err(LoadError::Manifest(ManifestError::Id { .. }))
    ));

    // A `recipes` file in place of the folder.
    let broken = assets_folder("refused_recipes", &[]);
    std::fs::remove_dir_all(broken.join("recipes")).unwrap();
    std::fs::write(broken.join("recipes"), "").unwrap();
    assert!(matches!(
        library.load_assets(&broken),
        Err(LoadError::Folder { .. })
    ));

    assert_eq!(library.entries("rock"), before);
    for folder in [good, other, broken] {
        std::fs::remove_dir_all(folder).unwrap();
    }
}

#[test]
fn loading_built_ins_again_replaces_them() {
    let first = assets_folder("again_first", &[("rock/granite.rock.yml", GRANITE)]);
    let second = assets_folder(
        "again_second",
        &[
            ("rock/pebble.rock.yml", PEBBLE),
            ("pile/heap.pile.yml", "pile:\n  rocks: [pebble]\n"),
        ],
    );
    let mut library = library();
    library.load_assets(&first).unwrap();
    library.load_assets(&second).unwrap();

    // Only the second folder's recipes are built in.
    assert_eq!(keys(&library, "rock", Layer::BuiltIn), ["pebble"]);
    assert_eq!(keys(&library, "pile", Layer::BuiltIn), ["heap"]);
    let heap = library.resolve::<PileRecipe>("heap").unwrap();
    assert_eq!(heap.pile.rocks[0].size, 0.1);

    // Files given directly; a kind given no files has no built-ins.
    library.load_builtin_files(vec![RecipeFile {
        kind: "pile",
        key: "stack".to_owned(),
        path: PathBuf::from("stack.pile.yml"),
        text: "name: Stack\n".to_owned(),
    }]);
    assert!(keys(&library, "rock", Layer::BuiltIn).is_empty());
    assert_eq!(keys(&library, "pile", Layer::BuiltIn), ["stack"]);
    for folder in [first, second] {
        std::fs::remove_dir_all(folder).unwrap();
    }
}

/// A library can be shared between threads and cloned.
const _: fn() = || {
    fn shareable<T: Send + Sync + Clone>() {}
    shareable::<Library>();
};

/// The rock sizes of the pile `key` as `library` reads it.
fn pile_sizes(library: &Library, key: &str) -> Vec<f32> {
    let pile = library.resolve::<PileRecipe>(key).unwrap();
    pile.pile.rocks.iter().map(|rock| rock.size).collect()
}

#[test]
fn a_recipe_read_twice_is_the_same_until_the_library_changes() {
    let mut library = library();
    library
        .add("rock", "tall", "base: boulder\nrock:\n  size: 5.0\n", None)
        .unwrap();
    let first = library.resolve::<RockRecipe>("tall").unwrap();
    let again = library.resolve::<RockRecipe>("tall").unwrap();
    assert!(Arc::ptr_eq(&first, &again));
    let builtin = library.resolve::<RockRecipe>("boulder").unwrap();
    assert!(Arc::ptr_eq(
        &builtin,
        &library
            .resolve_from::<RockRecipe>("boulder", Layer::Project)
            .unwrap()
    ));

    // Each change forgets what was read.
    let changes: [&dyn Fn(&mut Library); 4] = [
        &|library| library.add("rock", "other", "", None).unwrap(),
        &|library| {
            library.remove("rock", "other");
        },
        &|library| library.set_namespace("quarry").unwrap(),
        &|library| {
            library.load_builtin_files(builtin_files());
        },
    ];
    let mut last = first;
    for change in changes {
        change(&mut library);
        let now = library.resolve::<RockRecipe>("tall").unwrap();
        assert!(!Arc::ptr_eq(&last, &now));
        assert_eq!(*last, *now);
        last = now;
    }

    // Registering a kind forgets too.
    let mut rocks = Library::new();
    rocks.register::<RockRecipe>();
    rocks.load_builtin_files(vec![builtin_file("rock", "pebble", PEBBLE)]);
    let before = rocks.resolve::<RockRecipe>("pebble").unwrap();
    rocks.register::<PileRecipe>();
    assert!(!Arc::ptr_eq(
        &before,
        &rocks.resolve::<RockRecipe>("pebble").unwrap()
    ));
}

#[test]
fn errors_are_not_remembered() {
    let mut library = library();
    library
        .add("rock", "tall", "base: granite\n", None)
        .unwrap();
    assert!(library.resolve::<RockRecipe>("tall").is_err());
    library
        .add("rock", "granite", "rock:\n  size: 3.0\n", None)
        .unwrap();
    assert_eq!(
        library.resolve::<RockRecipe>("tall").unwrap().rock.size,
        3.0
    );
}

#[test]
fn editing_a_recipe_changes_the_recipes_that_use_it() {
    let mut library = library();
    library
        .add("rock", "tall", "base: boulder\nrock:\n  size: 5.0\n", None)
        .unwrap();
    library
        .add("pile", "heap", "pile:\n  rocks: [tall, pebble]\n", None)
        .unwrap();
    assert_eq!(pile_sizes(&library, "heap"), [5.0, 0.1]);
    library
        .add("rock", "tall", "base: boulder\nrock:\n  size: 6.0\n", None)
        .unwrap();
    assert_eq!(pile_sizes(&library, "heap"), [6.0, 0.1]);
}

#[test]
fn a_clone_and_its_original_change_apart() {
    let mut original = library();
    original
        .add("rock", "tall", "rock:\n  size: 5.0\n", None)
        .unwrap();
    let first = original.resolve::<RockRecipe>("tall").unwrap();

    // A clone shares what was read until it changes.
    let mut copy = original.clone();
    assert!(Arc::ptr_eq(
        &first,
        &copy.resolve::<RockRecipe>("tall").unwrap()
    ));

    // Changing the copy leaves the original as it was.
    copy.add("rock", "tall", "rock:\n  size: 7.0\n", None)
        .unwrap();
    copy.set_namespace("quarry").unwrap();
    assert_eq!(copy.resolve::<RockRecipe>("tall").unwrap().rock.size, 7.0);
    assert!(Arc::ptr_eq(
        &first,
        &original.resolve::<RockRecipe>("tall").unwrap()
    ));
    assert_eq!(original.namespace(Layer::Project), None);

    // And changing the original leaves the copy as it was.
    original.remove("rock", "tall");
    original
        .add("rock", "gravel", "rock:\n  size: 0.05\n", None)
        .unwrap();
    assert!(original.resolve::<RockRecipe>("tall").is_err());
    assert_eq!(copy.resolve::<RockRecipe>("tall").unwrap().rock.size, 7.0);
    assert!(copy.resolve::<RockRecipe>("gravel").is_err());
    assert_eq!(copy.namespace(Layer::Project), Some("quarry"));
}

/// Writes `text` to `root/relative`, creating its folders.
fn write_file(root: &std::path::Path, relative: &str, text: &str) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// The changes as `(layer, kind, key, what)`.
fn changed(changes: &[Change]) -> Vec<(Layer, &str, &str, ChangeType)> {
    changes
        .iter()
        .map(|change| (change.layer, change.kind, change.key.as_str(), change.what))
        .collect()
}

#[test]
fn refreshing_reports_what_was_added_changed_and_removed() {
    let assets = assets_folder(
        "refresh",
        &[
            ("rock/granite.rock.yml", GRANITE),
            ("rock/basalt.rock.yml", "rock:\n  size: 2.0\n"),
        ],
    );
    let project = temp_folder("refresh_project");
    write_file(
        &project,
        "rock/tall.rock.yml",
        "base: granite\nrock:\n  size: 5.0\n",
    );
    write_file(
        &project,
        "pile/heap.pile.yml",
        "pile:\n  rocks: [granite]\n",
    );
    let mut library = library();
    library.load_assets(&assets).unwrap();
    library.load_folder(&project).unwrap();
    library
        .add("rock", "unsaved", "rock:\n  size: 4.0\n", None)
        .unwrap();
    assert!(library.refresh().unwrap().is_empty());
    assert_eq!(pile_sizes(&library, "heap"), [3.0]);

    // Built-ins: one changed, one removed, one added. The project: a
    // comment-only edit and a new file.
    let recipes = assets.join("recipes");
    write_file(
        &recipes,
        "rock/granite.rock.yml",
        &GRANITE.replace("3.0", "4.5"),
    );
    std::fs::remove_file(recipes.join("rock/basalt.rock.yml")).unwrap();
    write_file(&recipes, "rock/marble.rock.yml", "rock:\n  size: 1.5\n");
    write_file(
        &project,
        "rock/tall.rock.yml",
        "# taller than granite\nbase: granite\nrock:\n  size: 5.0   # metres\n",
    );
    write_file(&project, "rock/new.rock.yml", "");
    let changes = library.refresh().unwrap();
    assert_eq!(
        changed(&changes),
        [
            (Layer::Project, "rock", "new", ChangeType::Added),
            (Layer::BuiltIn, "rock", "basalt", ChangeType::Removed),
            (Layer::BuiltIn, "rock", "granite", ChangeType::Changed),
            (Layer::BuiltIn, "rock", "marble", ChangeType::Added),
        ]
    );

    // Recipes that use a changed one read it anew, and "used by" finds them.
    assert_eq!(pile_sizes(&library, "heap"), [4.5]);
    let users: Vec<String> = library
        .used_by("rock", Layer::BuiltIn, "granite")
        .into_iter()
        .map(|used| used.key)
        .collect();
    assert_eq!(users, ["heap", "tall"]);

    // A recipe added without a file stays.
    assert!(library.project_recipe("rock", "unsaved").is_some());
    for folder in [assets, project] {
        std::fs::remove_dir_all(folder).unwrap();
    }
}

#[test]
fn refreshing_covers_a_kind_registered_after_loading_the_assets() {
    let assets = assets_folder("refresh_late", &[("rock/granite.rock.yml", GRANITE)]);
    let mut library = Library::new();
    library.load_assets(&assets).unwrap();
    library.register::<RockRecipe>();
    assert!(library.refresh().unwrap().is_empty());

    // An edit and a new file in the late kind's folder are seen.
    let recipes = assets.join("recipes");
    write_file(
        &recipes,
        "rock/granite.rock.yml",
        &GRANITE.replace("3.0", "4.5"),
    );
    write_file(&recipes, "rock/marble.rock.yml", "rock:\n  size: 1.5\n");
    assert_eq!(
        changed(&library.refresh().unwrap()),
        [
            (Layer::BuiltIn, "rock", "granite", ChangeType::Changed),
            (Layer::BuiltIn, "rock", "marble", ChangeType::Added),
        ]
    );
    assert_eq!(
        library.resolve::<RockRecipe>("granite").unwrap().rock.size,
        4.5
    );
    std::fs::remove_dir_all(assets).unwrap();
}

#[test]
fn a_file_that_can_no_longer_be_read_is_removed_with_a_problem() {
    let project = temp_folder("refresh_unreadable");
    write_file(&project, "rock/tall.rock.yml", "rock:\n  size: 5.0\n");
    let mut library = library();
    library.load_folder(&project).unwrap();
    write_file(&project, "rock/tall.rock.yml", "rock: [\n");
    let changes = library.refresh().unwrap();
    assert_eq!(
        changed(&changes),
        [(Layer::Project, "rock", "tall", ChangeType::Removed)]
    );
    assert!(matches!(
        library.problems().as_slice(),
        [Problem::Unreadable { key, .. }] if key == "tall"
    ));
    std::fs::remove_dir_all(project).unwrap();
}

#[test]
fn a_failed_refresh_changes_nothing() {
    let assets = assets_folder("refresh_failed", &[("rock/granite.rock.yml", GRANITE)]);
    let project = temp_folder("refresh_failed_project");
    write_file(&project, "rock/tall.rock.yml", "rock:\n  size: 5.0\n");
    let mut library = library();
    library.load_assets(&assets).unwrap();
    library.load_folder(&project).unwrap();
    let tall = library.resolve::<RockRecipe>("tall").unwrap();

    // A refused manifest, with a project edit waiting.
    write_file(&project, "rock/tall.rock.yml", "rock:\n  size: 9.0\n");
    std::fs::write(assets.join("procgena.yml"), "format: 1\nid: mine\n").unwrap();
    assert!(matches!(library.refresh(), Err(LoadError::Manifest(_))));
    assert!(Arc::ptr_eq(
        &tall,
        &library.resolve::<RockRecipe>("tall").unwrap()
    ));

    // A project folder that can't be read.
    std::fs::write(assets.join("procgena.yml"), "format: 1\nid: builtin\n").unwrap();
    std::fs::remove_dir_all(&project).unwrap();
    std::fs::write(&project, "").unwrap();
    assert!(matches!(library.refresh(), Err(LoadError::Folder { .. })));
    assert!(Arc::ptr_eq(
        &tall,
        &library.resolve::<RockRecipe>("tall").unwrap()
    ));
    assert_eq!(keys(&library, "rock", Layer::BuiltIn), ["granite"]);
    std::fs::remove_file(&project).unwrap();
    std::fs::remove_dir_all(assets).unwrap();
}

#[test]
fn search_lists_every_kind_and_ranks_by_namespace() {
    let mut library = library();
    library.set_namespace("quarry").unwrap();
    library
        .add(
            "rock",
            "boulder",
            "name: My boulder\nrock:\n  size: 7.0\n",
            None,
        )
        .unwrap();

    // Every kind, in the order registered, each as `entries` lists it.
    let all: Vec<(&str, Layer, &str)> = library
        .search(&Query::default())
        .into_iter()
        .map(|entry| (entry.kind, entry.layer, entry.key.as_str()))
        .collect();
    assert_eq!(
        all,
        [
            ("rock", Layer::Project, "boulder"),
            ("rock", Layer::BuiltIn, "boulder"),
            ("rock", Layer::BuiltIn, "pebble"),
            ("pile", Layer::BuiltIn, "cairn"),
        ]
    );

    // A namespace ranks its own layer's recipe with the key first.
    let first = |text: &str| {
        let found = library.search(&Query::text(text));
        (found[0].layer, found[0].key.clone())
    };
    assert_eq!(
        first("builtin:boulder"),
        (Layer::BuiltIn, "boulder".to_owned())
    );
    assert_eq!(
        first("quarry:boulder"),
        (Layer::Project, "boulder".to_owned())
    );
    let counts = library.counts(&Query::default());
    assert_eq!(counts.layers[&Layer::Project], 1);
    assert_eq!(counts.kinds["pile"], 1);

    // The index follows changes.
    library.add("rock", "gravel", "", None).unwrap();
    assert_eq!(library.search(&Query::text("gravel"))[0].key, "gravel");
}

#[test]
fn a_link_gives_back_its_reference_or_its_settings() {
    use serde_json::json;
    let settings = json!({ "size": 5.0, "rough": true });
    let pair = link(json!("tall"), settings.clone());
    assert_eq!(link_parts(&pair), Some((&json!("tall"), &settings)));

    let mut saved = pair.clone();
    restore_references(&mut saved);
    assert_eq!(saved, json!("tall"));
    let mut drawn = pair;
    fill_in_references(&mut drawn);
    assert_eq!(drawn, settings);
}

#[test]
fn links_are_replaced_inside_lists_maps_and_other_links() {
    use serde_json::json;
    let inner = link(json!("pebble"), json!({ "size": 0.1 }));
    let outer = link(json!("heap"), json!({ "rocks": [inner.clone()] }));
    let mut value = json!({
        "rocks": [link(json!("boulder"), json!({ "size": 2.5 })), { "size": 1.0 }],
        "pile": { "main": outer },
    });

    let mut saved = value.clone();
    restore_references(&mut saved);
    assert_eq!(
        saved,
        json!({ "rocks": ["boulder", { "size": 1.0 }], "pile": { "main": "heap" } })
    );

    fill_in_references(&mut value);
    assert_eq!(
        value,
        json!({
            "rocks": [{ "size": 2.5 }, { "size": 1.0 }],
            "pile": { "main": { "rocks": [{ "size": 0.1 }] } },
        })
    );
}

#[test]
fn only_a_map_with_exactly_both_keys_is_a_link() {
    use serde_json::json;
    let pair = link(json!("tall"), json!({ "size": 5.0 }));
    let Value::Object(map) = &pair else {
        panic!("a link is a map");
    };
    let mut not_links = Vec::new();
    for key in map.keys() {
        let mut one = map.clone();
        one.remove(key);
        not_links.push(Value::Object(one));
    }
    let mut extra = map.clone();
    extra.insert("size".to_owned(), json!(1.0));
    not_links.push(Value::Object(extra));
    not_links.extend([
        json!({ "size": 5.0, "rough": true }),
        json!(["tall", { "size": 5.0 }]),
        json!("tall"),
        Value::Null,
    ]);

    for value in not_links {
        assert_eq!(link_parts(&value), None, "{value}");
        let mut restored = value.clone();
        restore_references(&mut restored);
        assert_eq!(restored, value);
        let mut filled = value.clone();
        fill_in_references(&mut filled);
        assert_eq!(filled, value);
    }
}

#[test]
fn reading_a_link_refuses_one_that_is_malformed() {
    use serde_json::json;
    let settings = json!({ "size": 5.0 });
    assert_eq!(
        read_link(&link(json!("tall"), settings.clone())),
        Ok(Some((&json!("tall"), &settings)))
    );
    for plain in [
        json!("tall"),
        json!({ "base": "tall", "size": 5.0 }),
        Value::Null,
    ] {
        assert_eq!(read_link(&plain), Ok(None), "{plain}");
    }
    for malformed in [
        json!({ "$reference": "tall" }),
        json!({ "$resolved": { "size": 5.0 } }),
        json!({ "$reference": "tall", "$resolved": {}, "size": 1.0 }),
    ] {
        let error = read_link(&malformed).unwrap_err();
        assert!(error.contains("`$reference` and `$resolved`"), "{error}");
    }
}

/// A ring of rings: each names the next ring, as a key or a link.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RingOptions {
    size: f32,
    next: Option<Value>,
}

#[derive(Debug, Clone, PartialEq)]
struct RingRecipe {
    key: Cow<'static, str>,
    name: Cow<'static, str>,
    description: Cow<'static, str>,
    group: Cow<'static, str>,
    ring: RingOptions,
}

/// The ring a ring's settings name next, if any.
fn ring_slots(settings: &Value) -> Vec<ReferenceSlot> {
    slot_reference(&settings["next"])
        .map(|reference| ReferenceSlot {
            path: "next".to_owned(),
            kind: "ring",
            reference: reference.to_owned(),
        })
        .into_iter()
        .collect()
}

crate::recipe_type! {
    RingRecipe {
        ring: RingOptions,
        references: References { slots: ring_slots },
        check: |_| Ok(()),
    }
}

/// A library with rocks and piles, and a pile `heap` of a project rock,
/// a built-in rock with a change, and a rock given inline.
fn heap_library() -> Library {
    let mut library = library();
    library
        .add("rock", "tall", "base: boulder\nrock:\n  size: 5.0\n", None)
        .unwrap();
    library
        .add(
            "pile",
            "heap",
            "pile:\n  rocks: [tall, { base: pebble, rough: true }, { size: 4.0 }]\n",
            None,
        )
        .unwrap();
    library
}

#[test]
fn a_recipe_holds_links_beside_what_its_author_wrote() {
    use serde_json::json;
    let library = heap_library();
    let heap = library.resolve::<PileRecipe>("heap").unwrap();
    let rocks: Vec<(Option<Value>, RockOptions)> = heap
        .pile
        .rocks
        .iter()
        .map(|rock| (rock.reference.clone(), rock.options.clone()))
        .collect();
    let rock = |size, rough| RockOptions { size, rough };
    assert_eq!(
        rocks,
        [
            (Some(json!("tall")), rock(5.0, true)),
            (
                Some(json!({ "base": "pebble", "rough": true })),
                rock(0.1, true)
            ),
            (None, rock(4.0, false)),
        ]
    );

    // Its typed settings write the links back out with both halves.
    let written = to_value(&heap.pile);
    assert_eq!(
        written["rocks"][0],
        link(json!("tall"), json!({ "size": 5.0, "rough": true }))
    );

    // Its full settings, and its saved file, hold the references.
    let settings = library.settings("pile", "heap").unwrap();
    assert_eq!(
        settings,
        json!({ "rocks": ["tall", { "base": "pebble", "rough": true }, { "size": 4.0, "rough": false }] })
    );
    let document = Document {
        settings: Some(settings),
        ..Document::default()
    };
    let text = library.file_text("pile", "heap", &document).unwrap();
    assert!(!text.contains('$'), "{text}");
    assert!(text.contains("- tall"), "{text}");
}

#[test]
fn a_built_in_reference_names_the_built_in_when_the_project_has_its_key() {
    use serde_json::json;
    let mut library = library();
    library
        .add("rock", "boulder", "rock:\n  size: 100.0\n", None)
        .unwrap();
    library
        .add(
            "pile",
            "heap",
            "pile:\n  rocks: [builtin:boulder, boulder]\n",
            None,
        )
        .unwrap();
    let heap = library.resolve::<PileRecipe>("heap").unwrap();
    assert_eq!(heap.pile.rocks[0].reference, Some(json!("builtin:boulder")));
    assert_eq!(heap.pile.rocks[0].size, 2.5);
    assert_eq!(heap.pile.rocks[1].size, 100.0);
    let settings = library.settings("pile", "heap").unwrap();
    assert_eq!(settings["rocks"], json!(["builtin:boulder", "boulder"]));
}

#[test]
fn a_slots_changes_are_read_and_checked_again() {
    let mut library = library();
    library
        .add(
            "pile",
            "bad",
            "pile:\n  rocks: [{ base: pebble, size: -1.0 }]\n",
            None,
        )
        .unwrap();
    let error = library
        .resolve::<PileRecipe>("bad")
        .unwrap_err()
        .to_string();
    assert!(error.starts_with("pile.rocks.0"), "{error}");
    assert!(error.contains("size must not be negative"), "{error}");

    library
        .add(
            "pile",
            "wrong",
            "pile:\n  rocks: [{ base: pebble, size: big }]\n",
            None,
        )
        .unwrap();
    let error = library
        .resolve::<PileRecipe>("wrong")
        .unwrap_err()
        .to_string();
    assert!(error.starts_with("pile.rocks.0"), "{error}");
    assert!(!error.contains('$'), "{error}");
}

#[test]
fn relinking_follows_an_edited_reference() {
    use serde_json::json;
    let library = heap_library();
    let heap = library.resolve::<PileRecipe>("heap").unwrap();
    let mut value = to_value(&heap.pile);

    // A link replaced by a plain name, and a link whose reference changed.
    value["rocks"][0] = json!("pebble");
    value["rocks"][1]["$reference"] = json!({ "base": "boulder", "rough": false });
    library.relink("pile", &mut value).unwrap();
    assert_eq!(
        value["rocks"][0],
        link(json!("pebble"), json!({ "size": 0.1, "rough": false }))
    );
    assert_eq!(
        value["rocks"][1],
        link(
            json!({ "base": "boulder", "rough": false }),
            json!({ "size": 2.5, "rough": false })
        )
    );
    assert_eq!(value["rocks"][2], json!({ "size": 4.0, "rough": false }));
    let relinked: PileOptions = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(relinked.rocks[1].size, 2.5);

    // A reference that names nothing changes nothing.
    let before = value.clone();
    value["rocks"][0] = json!("nope");
    let mut edited = value.clone();
    let error = library.relink("pile", &mut edited).unwrap_err();
    assert!(error.to_string().starts_with("rocks.0"), "{error}");
    assert_eq!(edited, value);
    assert_ne!(edited, before);
}

#[test]
fn recipes_that_refer_to_each_other_in_a_loop_are_an_error() {
    let mut library = Library::new();
    library.register::<RingRecipe>();
    library.load_builtin_files(vec![builtin_file(
        "ring",
        "plain_ring",
        "name: Plain ring\ndescription: A ring on its own.\ngroup: Rings\n",
    )]);
    library
        .add("ring", "a", "ring:\n  next: b\n", None)
        .unwrap();
    library
        .add("ring", "b", "ring:\n  next: a\n", None)
        .unwrap();
    let error = library.resolve::<RingRecipe>("a").unwrap_err();
    let RecipeFileError::Setting { path, message } = &error else {
        panic!("expected an error at a setting, got {error:?}");
    };
    assert!(path.starts_with("ring.next"), "{path}");
    assert!(message.contains("ring/a → ring/b → ring/a"), "{message}");

    // A ring that names one outside the loop reads.
    library
        .add("ring", "c", "ring:\n  next: plain_ring\n", None)
        .unwrap();
    assert!(library.resolve::<RingRecipe>("c").is_ok());
}

#[test]
fn the_assets_folder_lists_its_cards_and_where_they_go() {
    let sha = "bc686eb3b783e83ebe65786c1742f6a1ee803d64e1bac5c56468908b758e7d44";
    let assets = assets_folder("cards", &[("rock/granite.rock.yml", GRANITE)]);
    std::fs::create_dir_all(assets.join("textures")).unwrap();
    let list = format!(
        r#"{{"baseUrl": "https://example.com/tree/", "cards": [{{"files": [
            {{"path": "leaves/ash-color-bc7.ktx2", "bytes": 5, "sha256": "{sha}"}}]}}]}}"#
    );
    std::fs::write(assets.join("textures/cards.json"), list).unwrap();
    let mut library = library();
    library.load_assets(&assets).unwrap();
    assert!(library.problems().is_empty());

    // The card, its URL, and the file it goes in.
    let card = library.card("leaves/ash-color-bc7.ktx2").unwrap();
    assert_eq!(
        card.url,
        "https://example.com/tree/leaves/ash-color-bc7.ktx2"
    );
    assert_eq!(card.sha256, sha);
    assert_eq!(
        library.card_file(card),
        Some(assets.join("textures/leaves/ash-color-bc7.ktx2"))
    );
    assert_eq!(library.cards().len(), 1);

    // Its derived files go in its derived/ folder.
    assert_eq!(
        library.derived().unwrap().root(),
        assets.join("derived").as_path()
    );

    // A list that can't be read is a problem, and lists no cards.
    std::fs::write(assets.join("textures/cards.json"), "[]").unwrap();
    library.refresh().unwrap();
    assert!(library.cards().is_empty());
    assert!(matches!(
        library.problems().as_slice(),
        [Problem::Io { path, .. }] if path.ends_with("textures/cards.json")
    ));

    // Built-in files given without a folder have no cards.
    library.load_builtin_files(builtin_files());
    assert!(library.cards().is_empty());
    std::fs::remove_dir_all(&assets).unwrap();
}
