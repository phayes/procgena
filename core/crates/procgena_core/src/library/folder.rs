//! The folder of built-in assets, and reading the recipe files in a folder.

use std::ffi::OsString;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::{BUILTIN, Problem};

/// The environment variable that names the folder of built-in assets, in
/// place of the default one.
pub const ASSETS_ENV: &str = "PROCGENA_ASSETS";

/// The only `format` of the built-in assets' `procgena.yml` that
/// [`check_assets_manifest`] accepts.
const MANIFEST_FORMAT: u32 = 1;

/// The folder of built-in assets.
///
/// This is the folder [`ASSETS_ENV`] names when it is set and not empty,
/// and otherwise the `assets` folder of the procgena checkout this crate
/// was built from. The folder may not exist.
#[must_use]
pub fn assets_dir() -> PathBuf {
    choose_assets_dir(std::env::var_os(ASSETS_ENV))
}

/// The folder of built-in assets when [`ASSETS_ENV`] has the value `env`:
/// that folder when `env` is set and not empty, otherwise
/// [`checkout_assets_dir`].
fn choose_assets_dir(env: Option<OsString>) -> PathBuf {
    match env {
        Some(value) if !value.is_empty() => PathBuf::from(value),
        _ => checkout_assets_dir(),
    }
}

/// The `assets` folder of the procgena checkout this crate was built from,
/// three folders above this crate's manifest, with no `..` parts.
fn checkout_assets_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("procgena_core lives at core/crates/procgena_core in the checkout")
        .join("assets")
}

/// Why the built-in assets' `procgena.yml` was refused by
/// [`check_assets_manifest`].
#[derive(Debug)]
#[non_exhaustive]
pub enum ManifestError {
    /// The file could not be read.
    Io {
        /// The file.
        path: PathBuf,
        /// What the system reported.
        error: io::Error,
    },
    /// The file is not YAML with a whole-number `format` and a text `id`.
    Yaml {
        /// The file.
        path: PathBuf,
        /// What the YAML reader reported.
        message: String,
    },
    /// The file's `format` is not 1.
    Format {
        /// The file.
        path: PathBuf,
        /// The format it gives.
        format: u32,
    },
    /// The file's `id` is not `builtin`.
    Id {
        /// The file.
        path: PathBuf,
        /// The id it gives.
        id: String,
    },
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, error } => write!(
                f,
                "{}: {error}; point {ASSETS_ENV} at procgena's assets folder, \
                 which holds this file",
                path.display()
            ),
            Self::Yaml { path, message } => write!(
                f,
                "{}: {message}; the file must give `format: {MANIFEST_FORMAT}` \
                 and `id: {BUILTIN}`",
                path.display()
            ),
            Self::Format { path, format } => write!(
                f,
                "{}: format {format} is not one this build reads; \
                 write `format: {MANIFEST_FORMAT}`",
                path.display()
            ),
            Self::Id { path, id } => write!(
                f,
                "{}: id {id:?} is not the built-in assets' id; write `id: {BUILTIN}`, \
                 or point {ASSETS_ENV} at procgena's assets folder",
                path.display()
            ),
        }
    }
}

impl std::error::Error for ManifestError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { error, .. } => Some(error),
            _ => None,
        }
    }
}

/// The fields of `procgena.yml` that [`check_assets_manifest`] reads.
#[derive(Deserialize)]
struct ManifestFields {
    format: u32,
    id: String,
}

/// Checks that `assets` holds the built-in assets: that its
/// `procgena.yml` gives `format: 1` and `id: builtin`. Other fields are
/// not read.
///
/// # Errors
///
/// Returns a [`ManifestError`] naming the file and saying what to fix when
/// the file can't be read or read as YAML, or gives another format or id.
pub fn check_assets_manifest(assets: &Path) -> Result<(), ManifestError> {
    let path = assets.join("procgena.yml");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => return Err(ManifestError::Io { path, error }),
    };
    let fields: ManifestFields = match serde_saphyr::from_str(&text) {
        Ok(fields) => fields,
        Err(error) => {
            return Err(ManifestError::Yaml {
                path,
                message: error.to_string(),
            });
        }
    };
    if fields.format != MANIFEST_FORMAT {
        return Err(ManifestError::Format {
            path,
            format: fields.format,
        });
    }
    if fields.id != BUILTIN {
        return Err(ManifestError::Id {
            path,
            id: fields.id,
        });
    }
    Ok(())
}

/// One recipe file: what its name and place say it holds, and its text.
/// The text may not be a valid recipe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecipeFile {
    /// The kind, from the file's folder and its extension.
    pub kind: &'static str,
    /// The key, from the file's name. It may not be a valid key.
    pub key: String,
    /// Where the file is.
    pub path: PathBuf,
    /// The file's whole text.
    pub text: String,
}

/// What [`scan_recipes`] found in a `recipes` folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FolderScan {
    /// The recipe files, by kind folder and then file name.
    pub files: Vec<RecipeFile>,
    /// What was skipped, and why.
    pub problems: Vec<Problem>,
}

/// Reads every recipe file in `recipes`, laid out as
/// `recipes/<kind>/<key>.<kind>.yml`, for the given `kinds`.
///
/// A file or folder that can't be read or doesn't fit that layout is
/// listed in [`FolderScan::problems`] and skipped, as is a folder for a
/// kind not in `kinds`. Hidden files, `Thumbs.db` and `__MACOSX` are
/// ignored. A missing `recipes` folder gives an empty scan.
///
/// # Errors
///
/// Returns the error from reading the `recipes` folder itself.
pub fn scan_recipes(recipes: &Path, kinds: &[&'static str]) -> io::Result<FolderScan> {
    let mut scan = FolderScan::default();
    if !recipes.exists() {
        return Ok(scan);
    }

    let root = file_name(recipes);
    // Each kind's folder, in name order.
    for kind_path in sorted_entries(recipes)? {
        if !kind_path.is_dir() {
            scan.problems.push(Problem::Misplaced {
                expected: format!("{root}/<kind>/<key>.<kind>.yml"),
                path: kind_path,
            });
            continue;
        }
        let folder = file_name(&kind_path);
        let Some(kind) = kinds.iter().copied().find(|kind| *kind == folder) else {
            scan.problems.push(Problem::UnknownKind { path: kind_path });
            continue;
        };
        scan_kind(&root, &kind_path, kind, &mut scan);
    }
    Ok(scan)
}

/// Reads the recipe files of `kind` alone in `recipes`, from its folder
/// `recipes/<kind>`, as [`scan_recipes`] would read that folder. A missing
/// folder gives an empty scan.
pub(crate) fn scan_kind_folder(recipes: &Path, kind: &'static str) -> FolderScan {
    let mut scan = FolderScan::default();
    let kind_path = recipes.join(kind);
    if kind_path.is_dir() {
        scan_kind(&file_name(recipes), &kind_path, kind, &mut scan);
    }
    scan
}

/// Adds the recipe files in `kind_path`, the folder of `kind` inside the
/// `recipes` folder named `root`, to `scan`, with what was skipped.
fn scan_kind(root: &str, kind_path: &Path, kind: &'static str, scan: &mut FolderScan) {
    let files = match sorted_entries(kind_path) {
        Ok(files) => files,
        Err(error) => {
            scan.problems.push(Problem::Io {
                path: kind_path.to_owned(),
                message: error.to_string(),
            });
            return;
        }
    };

    // Each recipe file in it.
    let suffix = format!(".{kind}.yml");
    for path in files {
        let name = file_name(&path);
        let key = match name.strip_suffix(&suffix) {
            Some(key) if path.is_file() => key.to_owned(),
            _ => {
                scan.problems.push(Problem::Misplaced {
                    path,
                    expected: format!("{root}/{kind}/<key>{suffix}"),
                });
                continue;
            }
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => scan.files.push(RecipeFile {
                kind,
                key,
                path,
                text,
            }),
            Err(error) => scan.problems.push(Problem::Io {
                path,
                message: error.to_string(),
            }),
        }
    }
}

/// The entries of `folder` that a scan reads, in name order.
fn sorted_entries(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if !ignored(&file_name(&path)) {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

/// Whether a scan ignores files and folders named `name`: hidden ones and
/// those that operating systems and zip tools leave behind.
fn ignored(name: &str) -> bool {
    name.starts_with('.') || name == "Thumbs.db" || name == "__MACOSX"
}

/// The last part of `path`, or empty.
fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const KINDS: &[&str] = &["stone", "tree"];

    /// An empty temporary folder for the test `name`, unique to this
    /// process. Delete it with [`remove`] at the end of the test.
    fn temp_folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("procgena_library_{}_{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn remove(folder: &Path) {
        fs::remove_dir_all(folder).unwrap();
    }

    /// Writes `text` to `root/relative`, creating its folders.
    fn write(root: &Path, relative: &str, text: &str) -> PathBuf {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    fn file(kind: &'static str, key: &str, path: PathBuf, text: &str) -> RecipeFile {
        RecipeFile {
            kind,
            key: key.to_owned(),
            path,
            text: text.to_owned(),
        }
    }

    // assets_dir

    #[test]
    fn the_variable_names_the_folder_when_set() {
        assert_eq!(
            choose_assets_dir(Some(OsString::from("/elsewhere/assets"))),
            PathBuf::from("/elsewhere/assets")
        );
    }

    #[test]
    fn an_unset_or_empty_variable_gives_the_checkout_folder() {
        let checkout = checkout_assets_dir();
        assert_eq!(choose_assets_dir(None), checkout);
        assert_eq!(choose_assets_dir(Some(OsString::new())), checkout);
    }

    #[test]
    fn the_checkout_folder_is_the_assets_folder_without_dot_dot() {
        let checkout = checkout_assets_dir();
        assert!(checkout.is_absolute());
        assert!(
            checkout
                .components()
                .all(|part| part != std::path::Component::ParentDir),
            "{}",
            checkout.display()
        );
        assert!(checkout.join("procgena.yml").is_file());
        assert_eq!(
            fs::canonicalize(&checkout).unwrap(),
            fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../assets"))
                .unwrap()
        );
    }

    // Manifest

    #[test]
    fn the_checkout_manifest_is_accepted() {
        check_assets_manifest(&checkout_assets_dir()).unwrap();
    }

    #[test]
    fn a_manifest_needs_only_format_and_id() {
        let folder = temp_folder("manifest_minimal");
        write(
            &folder,
            "procgena.yml",
            "format: 1\nid: builtin\nother: [1, 2]\n",
        );
        check_assets_manifest(&folder).unwrap();
        remove(&folder);
    }

    #[test]
    fn a_missing_manifest_is_an_io_error() {
        let folder = temp_folder("manifest_missing");
        let error = check_assets_manifest(&folder).unwrap_err();
        assert!(
            matches!(&error, ManifestError::Io { path, error }
                if *path == folder.join("procgena.yml") && error.kind() == io::ErrorKind::NotFound),
            "{error:?}"
        );
        let message = error.to_string();
        assert!(message.contains("procgena.yml"), "{message}");
        assert!(message.contains(ASSETS_ENV), "{message}");
        remove(&folder);
    }

    #[test]
    fn a_manifest_without_an_id_is_a_yaml_error() {
        let folder = temp_folder("manifest_no_id");
        write(&folder, "procgena.yml", "format: 1\nname: Assets\n");
        let error = check_assets_manifest(&folder).unwrap_err();
        assert!(matches!(&error, ManifestError::Yaml { .. }), "{error:?}");
        let message = error.to_string();
        assert!(message.contains("procgena.yml"), "{message}");
        assert!(message.contains("id: builtin"), "{message}");
        remove(&folder);
    }

    #[test]
    fn a_manifest_that_is_not_yaml_is_a_yaml_error() {
        let folder = temp_folder("manifest_not_yaml");
        write(&folder, "procgena.yml", "format: [1\n");
        let error = check_assets_manifest(&folder).unwrap_err();
        assert!(matches!(&error, ManifestError::Yaml { .. }), "{error:?}");
        remove(&folder);
    }

    #[test]
    fn a_manifest_of_another_format_is_refused() {
        let folder = temp_folder("manifest_format");
        write(&folder, "procgena.yml", "format: 2\nid: builtin\n");
        let error = check_assets_manifest(&folder).unwrap_err();
        assert!(
            matches!(&error, ManifestError::Format { format: 2, .. }),
            "{error:?}"
        );
        let message = error.to_string();
        assert!(message.contains("procgena.yml"), "{message}");
        assert!(message.contains("format: 1"), "{message}");
        remove(&folder);
    }

    #[test]
    fn a_manifest_with_another_id_is_refused() {
        let folder = temp_folder("manifest_id");
        write(&folder, "procgena.yml", "format: 1\nid: my_forest\n");
        let error = check_assets_manifest(&folder).unwrap_err();
        assert!(
            matches!(&error, ManifestError::Id { id, .. } if id == "my_forest"),
            "{error:?}"
        );
        let message = error.to_string();
        assert!(message.contains("procgena.yml"), "{message}");
        assert!(message.contains("id: builtin"), "{message}");
        remove(&folder);
    }

    // scan_recipes

    #[test]
    fn a_missing_folder_gives_an_empty_scan() {
        let folder = temp_folder("scan_missing");
        let scan = scan_recipes(&folder.join("recipes"), KINDS).unwrap();
        assert_eq!(scan, FolderScan::default());
        remove(&folder);
    }

    #[test]
    fn a_recipes_file_in_place_of_the_folder_is_an_error() {
        let folder = temp_folder("scan_not_folder");
        let recipes = write(&folder, "recipes", "not a folder");
        assert!(scan_recipes(&recipes, KINDS).is_err());
        remove(&folder);
    }

    #[test]
    fn files_are_read_by_kind_folder_then_name() {
        let folder = temp_folder("scan_order");
        let recipes = folder.join("recipes");
        // Written out of order, so the scan has to sort them.
        let tall = write(&recipes, "tree/tall.tree.yml", "name: Tall\n");
        let ash = write(&recipes, "tree/ash.tree.yml", "name: Ash\n");
        let pebble = write(&recipes, "stone/pebble.stone.yml", "name: Pebble\n");
        let boulder = write(&recipes, "stone/boulder.stone.yml", "");

        let scan = scan_recipes(&recipes, KINDS).unwrap();
        assert_eq!(scan.problems, []);
        assert_eq!(
            scan.files,
            [
                file("stone", "boulder", boulder, ""),
                file("stone", "pebble", pebble, "name: Pebble\n"),
                file("tree", "ash", ash, "name: Ash\n"),
                file("tree", "tall", tall, "name: Tall\n"),
            ]
        );
        remove(&folder);
    }

    #[test]
    fn keys_and_text_are_not_checked() {
        let folder = temp_folder("scan_unchecked");
        let recipes = folder.join("recipes");
        let path = write(&recipes, "tree/Not A Key.tree.yml", ": not yaml [");

        let scan = scan_recipes(&recipes, KINDS).unwrap();
        assert_eq!(scan.problems, []);
        assert_eq!(
            scan.files,
            [file("tree", "Not A Key", path, ": not yaml [")]
        );
        remove(&folder);
    }

    #[test]
    fn ignored_names_are_skipped_at_every_level() {
        let folder = temp_folder("scan_ignored");
        let recipes = folder.join("recipes");
        write(&recipes, ".DS_Store", "");
        write(&recipes, "Thumbs.db", "");
        write(&recipes, "__MACOSX/tree/ash.tree.yml", "");
        write(&recipes, ".hidden/ash.tree.yml", "");
        write(&recipes, "tree/.DS_Store", "");
        write(&recipes, "tree/Thumbs.db", "");
        write(&recipes, "tree/.ash.tree.yml", "");
        write(&recipes, "tree/__MACOSX/ash.tree.yml", "");
        let ash = write(&recipes, "tree/ash.tree.yml", "");

        let scan = scan_recipes(&recipes, KINDS).unwrap();
        assert_eq!(scan.problems, []);
        assert_eq!(scan.files, [file("tree", "ash", ash, "")]);
        remove(&folder);
    }

    #[test]
    fn a_file_outside_a_kind_folder_is_misplaced() {
        let folder = temp_folder("scan_loose_file");
        let recipes = folder.join("recipes");
        let loose = write(&recipes, "ash.tree.yml", "");

        let scan = scan_recipes(&recipes, KINDS).unwrap();
        assert_eq!(scan.files, []);
        assert_eq!(
            scan.problems,
            [Problem::Misplaced {
                path: loose,
                expected: "recipes/<kind>/<key>.<kind>.yml".to_owned(),
            }]
        );
        remove(&folder);
    }

    #[test]
    fn a_folder_for_an_unknown_kind_is_skipped() {
        let folder = temp_folder("scan_unknown_kind");
        let recipes = folder.join("recipes");
        write(&recipes, "shrub/ash.shrub.yml", "");

        let scan = scan_recipes(&recipes, KINDS).unwrap();
        assert_eq!(scan.files, []);
        assert_eq!(
            scan.problems,
            [Problem::UnknownKind {
                path: recipes.join("shrub"),
            }]
        );
        remove(&folder);
    }

    #[test]
    fn a_file_named_for_another_kind_or_a_folder_is_misplaced() {
        let folder = temp_folder("scan_misplaced");
        let recipes = folder.join("recipes");
        let other_kind = write(&recipes, "tree/pebble.stone.yml", "");
        let no_kind = write(&recipes, "tree/readme.txt", "");
        let sub_folder = recipes.join("tree/nested.tree.yml");
        fs::create_dir_all(&sub_folder).unwrap();

        let scan = scan_recipes(&recipes, KINDS).unwrap();
        assert_eq!(scan.files, []);
        let expected = "recipes/tree/<key>.tree.yml".to_owned();
        assert_eq!(
            scan.problems,
            [
                Problem::Misplaced {
                    path: sub_folder,
                    expected: expected.clone(),
                },
                Problem::Misplaced {
                    path: other_kind,
                    expected: expected.clone(),
                },
                Problem::Misplaced {
                    path: no_kind,
                    expected,
                },
            ]
        );
        remove(&folder);
    }

    #[test]
    fn an_unreadable_file_is_an_io_problem() {
        let folder = temp_folder("scan_unreadable_file");
        let recipes = folder.join("recipes");
        // Not UTF-8, so it can't be read as text.
        let path = recipes.join("tree/bad.tree.yml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        let ash = write(&recipes, "tree/ash.tree.yml", "");

        let scan = scan_recipes(&recipes, KINDS).unwrap();
        assert_eq!(scan.files, [file("tree", "ash", ash, "")]);
        assert!(
            matches!(scan.problems.as_slice(), [Problem::Io { path: bad, .. }] if *bad == path),
            "{:?}",
            scan.problems
        );
        remove(&folder);
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_kind_folder_is_an_io_problem() {
        use std::os::unix::fs::PermissionsExt;

        let folder = temp_folder("scan_unreadable_folder");
        let recipes = folder.join("recipes");
        write(&recipes, "tree/ash.tree.yml", "");
        let pebble = write(&recipes, "stone/pebble.stone.yml", "");
        let tree = recipes.join("tree");
        fs::set_permissions(&tree, fs::Permissions::from_mode(0o000)).unwrap();
        let scan = scan_recipes(&recipes, KINDS);
        fs::set_permissions(&tree, fs::Permissions::from_mode(0o755)).unwrap();

        let scan = scan.unwrap();
        assert_eq!(scan.files, [file("stone", "pebble", pebble, "")]);
        assert!(
            matches!(scan.problems.as_slice(), [Problem::Io { path, .. }] if *path == tree),
            "{:?}",
            scan.problems
        );
        remove(&folder);
    }
}
