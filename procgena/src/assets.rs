//! `procgena assets build|check|prune`: the files derived from the built-in
//! recipes, kept in the assets folder's `derived/`.
//!
//! - `build` makes every derived file that is missing or out of date.
//! - `check` lists the files that are missing, and the files no recipe
//!   wants any more, and fails if there are any.
//! - `prune` deletes the files no recipe wants any more.
//!
//! Each sort of derived file, such as library previews, has a [`Producer`]
//! listed in [`producers`]. Baked impostors, painted textures and Studio's
//! detailed models are made as they are used, not here: `build`, `check`
//! and `prune` leave the store's `impostors/`, `textures/` and `models/`
//! folders alone.

use procgena_core::derived::{DerivedFile, DerivedKey, DerivedStore};
use procgena_core::library::Library;

/// The folders of a store that hold baked impostors, painted textures and
/// Studio's detailed models, which this command leaves alone.
const LEFT_ALONE: [&str; 3] = ["impostors", "textures", "models"];

/// One file a [`Producer`] wants in the store: what
/// [`DerivedStore::file`] takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub folder: String,
    pub name: String,
    pub key: DerivedKey,
    pub ext: String,
}

/// Makes one sort of derived file, such as library previews.
pub trait Producer {
    /// What it makes, for messages, such as `"previews"`.
    fn label(&self) -> &str;
    /// Every file it makes from the recipes in `library`, each under the
    /// key of what it would be made from now.
    fn wanted(&self, library: &Library) -> Vec<Wanted>;
    /// The bytes of the file `wanted`, one of those [`wanted`](Self::wanted)
    /// listed.
    fn make(&self, library: &Library, wanted: &Wanted) -> Result<Vec<u8>, String>;
}

/// Every producer of derived files.
fn producers() -> Vec<Box<dyn Producer>> {
    vec![Box::new(crate::preview::Previews::default())]
}

/// Runs the command in `args`, the program's arguments after its name, if
/// they start with `assets`. Returns `None` for any other arguments, and
/// otherwise whether the command succeeded, after printing what it did.
pub fn run(args: &[String]) -> Option<bool> {
    let [first, rest @ ..] = args else {
        return None;
    };
    if first != "assets" {
        return None;
    }

    // The built-in recipes and their store.
    let library = crate::recipes::builtin_library();
    let Some(store) = library.derived() else {
        eprintln!("The built-in assets folder could not be read.");
        return Some(false);
    };
    let producers = producers();
    let report = match rest {
        [command] if command == "build" => build(&library, &store, &producers),
        [command] if command == "check" => check(&library, &store, &producers),
        [command] if command == "prune" => prune(&library, &store, &producers),
        _ => Err("usage: procgena assets build|check|prune".to_owned()),
    };
    Some(match report {
        Ok(text) => {
            println!("{text}");
            true
        }
        Err(text) => {
            eprintln!("{text}");
            false
        }
    })
}

/// Makes every wanted file that `store` doesn't have. Fails, after making
/// the rest, if any could not be made or saved.
fn build(
    library: &Library,
    store: &DerivedStore,
    producers: &[Box<dyn Producer>],
) -> Result<String, String> {
    let mut lines = Vec::new();
    let mut failed = false;
    for producer in producers {
        let (mut made, mut kept) = (0, 0);
        for wanted in producer.wanted(library) {
            if present(store, &wanted) {
                kept += 1;
                continue;
            }
            let saved = producer.make(library, &wanted).and_then(|bytes| {
                store
                    .write(
                        &wanted.folder,
                        &wanted.name,
                        wanted.key,
                        &wanted.ext,
                        &bytes,
                    )
                    .map_err(|e| e.to_string())
            });
            match saved {
                Ok(_) => made += 1,
                Err(error) => {
                    failed = true;
                    lines.push(format!("{}/{}: {error}", wanted.folder, wanted.name));
                }
            }
        }
        lines.push(format!(
            "{}: made {made}, already there {kept}",
            producer.label()
        ));
    }
    lines.push(format!("in {}", store.root().display()));
    let text = lines.join("\n");
    if failed { Err(text) } else { Ok(text) }
}

/// Lists the wanted files `store` doesn't have and the files in it nothing
/// wants. Fails if there are any.
fn check(
    library: &Library,
    store: &DerivedStore,
    producers: &[Box<dyn Producer>],
) -> Result<String, String> {
    let wanted = all_wanted(library, producers);
    let mut lines: Vec<String> = wanted
        .iter()
        .filter(|w| !present(store, w))
        .map(|w| format!("missing: {}/{}.{}.{}", w.folder, w.name, w.key, w.ext))
        .collect();
    lines.extend(
        unwanted(store, &wanted)
            .iter()
            .map(|f| format!("not wanted: {}", f.path.display())),
    );
    if lines.is_empty() {
        Ok(format!("{} files, all up to date", wanted.len()))
    } else {
        Err(lines.join("\n"))
    }
}

/// Deletes the files in `store` that nothing wants.
fn prune(
    library: &Library,
    store: &DerivedStore,
    producers: &[Box<dyn Producer>],
) -> Result<String, String> {
    let wanted = all_wanted(library, producers);
    let pruned = store
        .prune(|file| !is_unwanted(file, &wanted))
        .map_err(|e| e.to_string())?;
    Ok(format!(
        "deleted {} files, {} bytes, from {}",
        pruned.files,
        pruned.bytes,
        store.root().display()
    ))
}

/// Every file every producer wants.
fn all_wanted(library: &Library, producers: &[Box<dyn Producer>]) -> Vec<Wanted> {
    producers.iter().flat_map(|p| p.wanted(library)).collect()
}

/// Whether `store` has the file `wanted`.
fn present(store: &DerivedStore, wanted: &Wanted) -> bool {
    store
        .file(&wanted.folder, &wanted.name, wanted.key, &wanted.ext)
        .is_ok_and(|path| path.is_file())
}

/// The files in `store` that nothing in `wanted` names.
fn unwanted(store: &DerivedStore, wanted: &[Wanted]) -> Vec<DerivedFile> {
    store
        .list()
        .into_iter()
        .filter(|file| is_unwanted(file, wanted))
        .collect()
}

/// Whether `file` is outside the folders this command leaves alone and
/// nothing in `wanted` names it.
fn is_unwanted(file: &DerivedFile, wanted: &[Wanted]) -> bool {
    let left_alone = LEFT_ALONE.iter().any(|folder| {
        file.folder == *folder
            || file
                .folder
                .strip_prefix(folder)
                .is_some_and(|rest| rest.starts_with('/'))
    });
    !left_alone
        && !wanted.iter().any(|w| {
            w.folder == file.folder
                && w.name == file.name
                && Some(w.key) == file.key
                && w.ext == file.ext
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Makes `<name>.txt` holding its name for each of `names`, keyed by
    /// `revision`.
    struct Notes {
        names: Vec<&'static str>,
        revision: u64,
    }

    impl Producer for Notes {
        fn label(&self) -> &str {
            "notes"
        }
        fn wanted(&self, _: &Library) -> Vec<Wanted> {
            self.names
                .iter()
                .map(|name| Wanted {
                    folder: "notes".to_owned(),
                    name: (*name).to_owned(),
                    key: DerivedKey(self.revision),
                    ext: "txt".to_owned(),
                })
                .collect()
        }
        fn make(&self, _: &Library, wanted: &Wanted) -> Result<Vec<u8>, String> {
            Ok(wanted.name.as_bytes().to_vec())
        }
    }

    #[test]
    fn build_check_and_prune_follow_what_the_producers_want() {
        let root = std::env::temp_dir().join(format!("procgena-assets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = DerivedStore::new(&root);
        let library = Library::new();
        let notes = |names: Vec<&'static str>, revision| -> Vec<Box<dyn Producer>> {
            vec![Box::new(Notes { names, revision })]
        };

        // An impostor, a painted texture and a file for a recipe that is
        // gone.
        std::fs::create_dir_all(root.join("impostors")).unwrap();
        std::fs::write(root.join("impostors/0123456789abcdef.albedo.ktx2"), b"x").unwrap();
        store
            .write(
                "textures",
                "basalt-1k-orm",
                DerivedKey(3),
                "albedo.ktx2",
                b"x",
            )
            .unwrap();
        store
            .write("notes", "gone", DerivedKey(1), "txt", b"gone")
            .unwrap();

        // Building makes what is missing, and check then reports only the
        // file nothing wants.
        let producers = notes(vec!["a", "b"], 1);
        assert!(check(&library, &store, &producers).is_err());
        build(&library, &store, &producers).unwrap();
        let report = check(&library, &store, &producers).unwrap_err();
        assert!(
            report.contains("gone") && !report.contains("missing"),
            "{report}"
        );

        // Pruning deletes it and leaves the impostor and the texture.
        prune(&library, &store, &producers).unwrap();
        check(&library, &store, &producers).unwrap();
        assert!(
            root.join("impostors/0123456789abcdef.albedo.ktx2")
                .is_file()
        );
        let texture = store.file("textures", "basalt-1k-orm", DerivedKey(3), "albedo.ktx2");
        assert!(texture.unwrap().is_file());

        // A new revision is missing until built again, which replaces the old.
        let producers = notes(vec!["a", "b"], 2);
        assert!(check(&library, &store, &producers).is_err());
        let report = build(&library, &store, &producers).unwrap();
        assert!(report.contains("made 2"), "{report}");
        check(&library, &store, &producers).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn other_arguments_are_not_this_command() {
        assert_eq!(run(&[]), None);
        assert_eq!(run(&["--help".to_owned()]), None);
    }
}
