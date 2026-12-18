//! Derived files: pictures, textures and other files made from recipes,
//! kept on disk so they need not be made again.
//!
//! A [`DerivedKey`] names everything a file was made from, built with a
//! [`KeyBuilder`]. A [`DerivedStore`] is one folder of derived files: the
//! built-in assets' `derived/` (see [`Library::derived`]) or a project's
//! `.cache/derived/`. Inside it, a file lives at
//! `<folder>/<name>.<key>.<ext>`, such as
//! `previews/flora/tg_sugar_maple.0123456789abcdef.png`. A file whose key
//! no longer matches what its recipe would make is stale: the reader makes
//! it again and [`write`](DerivedStore::write)s it, which replaces the stale
//! copy.
//!
//! Every file is written under a temporary name and then renamed, so
//! several programs can share a folder and none reads half a file.
//!
//! [`Library::derived`]: crate::library::Library::derived

use std::fmt;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

use crate::ContentHasher;

/// What a derived file was made from, as a hash: two files with the same
/// key hold the same bytes. Written as 16 lower-case hexadecimal digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DerivedKey(pub u64);

impl fmt::Display for DerivedKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

impl DerivedKey {
    /// The key written as `text`: exactly 16 lower-case hexadecimal digits.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.len() == 16 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        hex.then(|| u64::from_str_radix(text, 16).ok().map(Self))
            .flatten()
    }
}

/// Builds a [`DerivedKey`] from everything that changes a derived file's
/// bytes. Add all of them, in the same order every time:
///
/// - the recipe's full settings, as read through a library, so that the
///   recipes it refers to are included ([`settings`](Self::settings));
/// - the seed and output settings, such as the picture's size
///   ([`bytes`](Self::bytes));
/// - the text of the shaders that make it ([`shaders`](Self::shaders)).
///
/// Code that makes the file on the CPU is covered by the `revision` passed
/// to [`new`](Self::new): raise it whenever that code changes the result.
#[derive(Debug, Clone)]
pub struct KeyBuilder {
    hasher: ContentHasher,
}

impl KeyBuilder {
    /// Starts the key of a file of the sort `what`, such as `"preview"`,
    /// made by code at revision `revision`.
    #[must_use]
    pub fn new(what: &str, revision: u32) -> Self {
        let mut hasher = ContentHasher::new();
        hasher.write_str("procgena derived file");
        hasher.write_str(what);
        hasher.write_u32(revision);
        Self { hasher }
    }

    /// Adds settings, such as a recipe's. The order of a map's entries
    /// doesn't matter; whether a number was written as `1` or `1.0` does.
    #[must_use]
    pub fn settings(mut self, value: &Value) -> Self {
        write_value(&mut self.hasher, value);
        self
    }

    /// Adds any other input, such as a seed or a size as bytes.
    #[must_use]
    pub fn bytes(mut self, part: &[u8]) -> Self {
        self.hasher.write_bytes(part);
        self
    }

    /// Adds the text of the shaders that make the file.
    #[must_use]
    pub fn shaders(mut self, sources: &[&str]) -> Self {
        self.hasher.write_usize(sources.len());
        for source in sources {
            self.hasher.write_str(source);
        }
        self
    }

    /// The key.
    #[must_use]
    pub fn finish(&self) -> DerivedKey {
        DerivedKey(self.hasher.finish())
    }
}

/// Writes `value` into `hasher`, each kind of value with its own tag and
/// each map's entries in key order.
fn write_value(hasher: &mut ContentHasher, value: &Value) {
    match value {
        Value::Null => hasher.write_u32(0),
        Value::Bool(b) => {
            hasher.write_u32(1);
            hasher.write_bool(*b);
        }
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                hasher.write_u32(2);
                hasher.write_i64(i);
            } else if let Some(u) = n.as_u64() {
                hasher.write_u32(3);
                hasher.write_u64(u);
            } else {
                hasher.write_u32(4);
                hasher.write_f64(n.as_f64().unwrap_or(f64::NAN));
            }
        }
        Value::String(s) => {
            hasher.write_u32(5);
            hasher.write_str(s);
        }
        Value::Array(items) => {
            hasher.write_u32(6);
            hasher.write_usize(items.len());
            for item in items {
                write_value(hasher, item);
            }
        }
        Value::Object(map) => {
            hasher.write_u32(7);
            hasher.write_usize(map.len());
            let mut entries: Vec<_> = map.iter().collect();
            entries.sort_unstable_by(|a, b| a.0.cmp(b.0));
            for (key, item) in entries {
                hasher.write_str(key);
                write_value(hasher, item);
            }
        }
    }
}

/// One folder of derived files. See the [module](self) documentation for
/// how files are named.
///
/// Every method that takes a `folder`, `name` and `ext` checks them and
/// fails with [`io::ErrorKind::InvalidInput`] unless:
/// - `folder` is a relative path of plain names, such as `previews/flora`;
/// - `name` is one or more ASCII letters, digits, `_` and `-`, such as
///   `tg_sugar_maple` or `tg_sugar_maple-s42`. Two files meant to exist
///   side by side, such as two seeds or two sizes of one recipe, need
///   different names, since writing one replaces the other;
/// - `ext` is one or more lower-case ASCII letters, digits and `.`, not
///   starting or ending with `.`, such as `png` or `albedo.ktx2`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedStore {
    root: PathBuf,
}

/// A file in a [`DerivedStore`], as [`DerivedStore::list`] finds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedFile {
    /// The folder it's in, relative to the store, with `/` between names,
    /// such as `previews/flora`.
    pub folder: String,
    /// Its name, the part of the file name before the first `.`.
    pub name: String,
    /// Its key, if the file name has one after the name. Files written by
    /// other code, such as baked impostors (`<key>.albedo.ktx2`), have none.
    pub key: Option<DerivedKey>,
    /// The rest of the file name, such as `png` or `albedo.ktx2`.
    pub ext: String,
    /// Its size in bytes.
    pub bytes: u64,
    /// Where it is.
    pub path: PathBuf,
}

/// What [`DerivedStore::prune`] deleted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pruned {
    /// How many files it deleted.
    pub files: usize,
    /// Their total size in bytes.
    pub bytes: u64,
}

impl DerivedStore {
    /// The store in the folder `root`, which need not exist yet.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The store of the built-in assets folder `assets`: its `derived/`.
    #[must_use]
    pub fn builtin(assets: &Path) -> Self {
        Self::new(assets.join("derived"))
    }

    /// The store of the project in the folder `project`: its
    /// `.cache/derived/`.
    #[must_use]
    pub fn project(project: &Path) -> Self {
        Self::new(project.join(".cache").join("derived"))
    }

    /// The store's folder.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Where the file `name` with key `key` goes: `<folder>/<name>.<key>.<ext>`
    /// in the store. It may not exist.
    pub fn file(
        &self,
        folder: &str,
        name: &str,
        key: DerivedKey,
        ext: &str,
    ) -> io::Result<PathBuf> {
        check(folder, name, ext)?;
        Ok(self.root.join(folder).join(format!("{name}.{key}.{ext}")))
    }

    /// The bytes of the file `name` with key `key`, if the store has it.
    /// `None` too if it can't be read.
    #[must_use]
    pub fn read(&self, folder: &str, name: &str, key: DerivedKey, ext: &str) -> Option<Vec<u8>> {
        fs::read(self.file(folder, name, key, ext).ok()?).ok()
    }

    /// Saves `bytes` as the file `name` with key `key`, creating its
    /// folder, and deletes the files of the same folder, name and `ext`
    /// with other keys. Returns where it was saved.
    ///
    /// The file appears whole or not at all. Fails if the folder can't be
    /// made or the file can't be written; failing to delete an older file
    /// is not an error.
    pub fn write(
        &self,
        folder: &str,
        name: &str,
        key: DerivedKey,
        ext: &str,
        bytes: &[u8],
    ) -> io::Result<PathBuf> {
        let path = self.file(folder, name, key, ext)?;
        let dir = path.parent().unwrap_or(&self.root).to_owned();
        fs::create_dir_all(&dir)?;
        write_whole(&dir, &path, bytes)?;

        // The older keys of the same file are stale now.
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let file_name = entry.file_name().to_string_lossy().into_owned();
                let Some(found) = parse_name(&file_name) else {
                    continue;
                };
                if found.0 == name && found.2 == ext && found.1.is_some_and(|k| k != key) {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
        Ok(path)
    }

    /// Every file in the store, sorted by path. Temporary files of a write
    /// in progress are left out. Empty if the store's folder doesn't exist.
    #[must_use]
    pub fn list(&self) -> Vec<DerivedFile> {
        let mut files = Vec::new();
        list_folder(&self.root, "", &mut files);
        files.sort_by(|a, b| a.path.cmp(&b.path));
        files
    }

    /// Deletes every file [`list`](Self::list) finds that `keep` refuses.
    /// Folders left empty stay. Stops at the first file it can't delete,
    /// and fails with what the system reported.
    pub fn prune(&self, mut keep: impl FnMut(&DerivedFile) -> bool) -> io::Result<Pruned> {
        let mut pruned = Pruned::default();
        for file in self.list() {
            if keep(&file) {
                continue;
            }
            fs::remove_file(&file.path)?;
            pruned.files += 1;
            pruned.bytes += file.bytes;
        }
        Ok(pruned)
    }
}

/// Checks a file's folder, name and extension, as [`DerivedStore`]
/// describes.
fn check(folder: &str, name: &str, ext: &str) -> io::Result<()> {
    let plain_folder = !folder.is_empty()
        && Path::new(folder)
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
    let plain_name = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    let plain_ext = !ext.is_empty()
        && !ext.starts_with('.')
        && !ext.ends_with('.')
        && ext
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.');
    if plain_folder && plain_name && plain_ext {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("not a derived file name: {folder}/{name}.<key>.{ext}"),
        ))
    }
}

/// Writes `bytes` to `path` in the folder `dir` through a temporary file
/// there, so the file appears whole.
fn write_whole(dir: &Path, path: &Path, bytes: &[u8]) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let part = dir.join(format!(".derived-{}-{id}.part", std::process::id()));
    if let Err(error) = fs::write(&part, bytes).and_then(|()| fs::rename(&part, path)) {
        let _ = fs::remove_file(&part);
        return Err(error);
    }
    Ok(())
}

/// A file name's name, key and extension: `<name>.<key>.<ext>`, or
/// `<name>.<ext>` with no key. `None` for a file name starting with `.`
/// or without a `.`.
fn parse_name(file: &str) -> Option<(&str, Option<DerivedKey>, &str)> {
    if file.starts_with('.') {
        return None;
    }
    let (name, rest) = file.split_once('.')?;
    if let Some((key, ext)) = rest.split_once('.')
        && let Some(key) = DerivedKey::parse(key)
    {
        return Some((name, Some(key), ext));
    }
    Some((name, None, rest))
}

/// Adds the files under `dir`, whose path in the store is `folder`, to
/// `files`.
fn list_folder(dir: &Path, folder: &str, files: &mut Vec<DerivedFile>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            let inner = if folder.is_empty() {
                file_name
            } else {
                format!("{folder}/{file_name}")
            };
            list_folder(&entry.path(), &inner, files);
        } else if kind.is_file()
            && let Some((name, key, ext)) = parse_name(&file_name)
        {
            files.push(DerivedFile {
                folder: folder.to_owned(),
                name: name.to_owned(),
                key,
                ext: ext.to_owned(),
                bytes: entry.metadata().map_or(0, |m| m.len()),
                path: entry.path(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn store(name: &str) -> DerivedStore {
        let root =
            std::env::temp_dir().join(format!("procgena-derived-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        DerivedStore::new(root)
    }

    #[test]
    fn a_key_covers_every_input_but_not_the_order_of_a_map() {
        let key = |settings: Value, seed: u64, shader: &str| {
            KeyBuilder::new("preview", 1)
                .settings(&settings)
                .bytes(&seed.to_le_bytes())
                .shaders(&[shader])
                .finish()
        };
        let base = key(json!({"a": 1, "b": [true, "x"]}), 7, "fn main() {}");
        assert_eq!(
            base,
            key(json!({"b": [true, "x"], "a": 1}), 7, "fn main() {}")
        );
        assert_ne!(
            base,
            key(json!({"a": 2, "b": [true, "x"]}), 7, "fn main() {}")
        );
        assert_ne!(
            base,
            key(json!({"a": 1, "b": [true, "x"]}), 8, "fn main() {}")
        );
        assert_ne!(
            base,
            key(json!({"a": 1, "b": [true, "x"]}), 7, "fn main() { }")
        );
        assert_ne!(
            KeyBuilder::new("preview", 1).finish(),
            KeyBuilder::new("preview", 2).finish()
        );
        assert_eq!(DerivedKey::parse(&base.to_string()), Some(base));
        assert_eq!(DerivedKey::parse("0123"), None);
    }

    #[test]
    fn writing_a_file_replaces_its_older_keys_only() {
        let store = store("write");
        let (old, new) = (DerivedKey(1), DerivedKey(2));
        store
            .write("previews/flora", "maple", old, "png", b"old")
            .unwrap();
        store
            .write("previews/flora", "maple-s2", old, "png", b"seed 2")
            .unwrap();
        store
            .write("previews/flora", "maple", old, "json", b"{}")
            .unwrap();
        let path = store
            .write("previews/flora", "maple", new, "png", b"new")
            .unwrap();
        assert_eq!(
            path,
            store
                .root()
                .join("previews/flora/maple.0000000000000002.png")
        );

        // The new key is read; the old one is gone, but other names and
        // extensions stay.
        assert_eq!(
            store.read("previews/flora", "maple", new, "png").unwrap(),
            b"new"
        );
        assert_eq!(store.read("previews/flora", "maple", old, "png"), None);
        let names: Vec<_> = store
            .list()
            .into_iter()
            .map(|f| format!("{}/{}.{}", f.folder, f.name, f.ext))
            .collect();
        assert_eq!(
            names,
            [
                "previews/flora/maple-s2.png",
                "previews/flora/maple.json",
                "previews/flora/maple.png",
            ]
        );
        fs::remove_dir_all(store.root()).unwrap();
    }

    #[test]
    fn listing_finds_files_without_keys_and_skips_temporary_ones() {
        let store = store("list");
        let impostors = store.root().join("impostors");
        fs::create_dir_all(&impostors).unwrap();
        fs::write(impostors.join("0123456789abcdef.albedo.ktx2"), b"1234").unwrap();
        fs::write(impostors.join(".derived-1-0.part"), b"half").unwrap();
        let files = store.list();
        assert_eq!(files.len(), 1);
        let file = &files[0];
        assert_eq!(
            (
                file.folder.as_str(),
                file.name.as_str(),
                file.key,
                file.ext.as_str(),
                file.bytes
            ),
            ("impostors", "0123456789abcdef", None, "albedo.ktx2", 4)
        );
        fs::remove_dir_all(store.root()).unwrap();
    }

    #[test]
    fn pruning_deletes_what_is_not_kept() {
        let store = store("prune");
        store
            .write("previews/stone", "boulder", DerivedKey(1), "png", b"12")
            .unwrap();
        store
            .write("previews/stone", "pebble", DerivedKey(1), "png", b"345")
            .unwrap();
        let pruned = store.prune(|file| file.name == "boulder").unwrap();
        assert_eq!(pruned, Pruned { files: 1, bytes: 3 });
        assert_eq!(store.list().len(), 1);
        assert_eq!(store.prune(|_| true).unwrap(), Pruned::default());
        fs::remove_dir_all(store.root()).unwrap();
    }

    #[test]
    fn names_outside_the_rules_are_refused() {
        let store = store("names");
        let key = DerivedKey(1);
        for (folder, name, ext) in [
            ("../up", "maple", "png"),
            ("/abs", "maple", "png"),
            ("", "maple", "png"),
            ("previews", "map.le", "png"),
            ("previews", "", "png"),
            ("previews", "maple", ".png"),
            ("previews", "maple", "PNG"),
        ] {
            let error = store.file(folder, name, key, ext).unwrap_err();
            assert_eq!(
                error.kind(),
                io::ErrorKind::InvalidInput,
                "{folder} {name} {ext}"
            );
        }
        assert!(store.write("../up", "maple", key, "png", b"").is_err());
        assert!(!store.root().exists());
        assert_eq!(
            DerivedStore::project(Path::new("/p")).root(),
            Path::new("/p/.cache/derived")
        );
    }
}
