//! Studio projects use the shared recipe library and format-1 manifest.
//! Only editable families participate in external change detection.
use crate::recipes::{builtin_library, kinds};
use procgena_core::library::{Change, Library, LoadError, Problem, check_namespace, recipe_path};
use procgena_core::recipe::{Document, RecipeFileError};
use procgena_core::{CHILD_KEY_MAX_LEN, ChildKey, DEFAULT_BASE_SEED};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::hash::{DefaultHasher, Hasher};
use std::io;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

/// The project file format this studio reads and writes.
pub const FORMAT: u32 = 1;

/// The project file's name, at the project folder's root.
pub const MANIFEST: &str = "procgena.yml";

/// What `.gitignore` holds in a new project.
const GITIGNORE: &str = ".cache/\n";

/// A project's `procgena.yml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// The project format; only [`FORMAT`] is read.
    pub format: u32,
    /// The project's namespace: what references write before a key to
    /// name this project's recipe, as in `my_forest:tall_pine`. Lower
    /// case, digits and underscores; never `builtin`.
    pub id: String,
    /// The project's display name.
    pub name: String,
    /// The base seed of everything in the project: the shapes of its plants
    /// and stones, and its Worlds. [`DEFAULT_BASE_SEED`] if the file gives
    /// none.
    #[serde(default, skip_serializing_if = "is_default_base")]
    pub base_seed: u32,
    /// The author's version of the project, in any form.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// What the project holds, in a sentence or two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The licence its recipes are shared under, as an SPDX id such as
    /// `CC0-1.0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub licence: Option<String>,
    /// Who made it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub authors: Vec<String>,
    /// The procgena version that last exported it as a bundle, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made_with: Option<String>,
    /// The recipes an exported bundle was made from, such as
    /// `biome/alpine`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roots: Vec<String>,
}

/// Whether a project file can leave out the base seed `seed`.
fn is_default_base(seed: &u32) -> bool {
    *seed == DEFAULT_BASE_SEED
}

/// Why a project could not be opened or a recipe could not be saved.
#[derive(Debug)]
pub enum ProjectError {
    /// A file or folder could not be read or written.
    Io {
        /// The file or folder.
        path: PathBuf,
        /// What the system reported.
        error: io::Error,
    },
    /// `procgena.yml` is not a project file this studio reads.
    Manifest {
        /// What is wrong with it.
        message: String,
    },
    /// The folder to make a new project in is not empty.
    NotEmpty(PathBuf),
    ChangedOnDisk,
    /// The key is not a valid recipe key.
    BadKey(String),
    /// A project recipe of the kind already has the key. Choose another,
    /// such as [`Project::free_key`] gives.
    KeyTaken {
        /// The kind.
        kind: String,
        /// The key.
        key: String,
    },
    /// The project has no recipe of the kind with the key to update.
    NotInProject {
        /// The kind.
        kind: String,
        /// The key.
        key: String,
    },
    /// The recipe's settings could not be written over its base.
    Recipe(RecipeFileError),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, error } => write!(f, "{}: {error}", path.display()),
            Self::ChangedOnDisk => write!(
                f,
                "Recipes changed on disk. Choose Reload from the project menu to keep your drafts."
            ),
            Self::Manifest { message } => write!(f, "{MANIFEST}: {message}"),
            Self::NotEmpty(path) => write!(
                f,
                "{} is not empty; choose an empty folder for a new project",
                path.display()
            ),
            Self::BadKey(key) => write!(
                f,
                "{key:?} is not a valid key: use lower-case letters, digits and underscores, \
                 starting with a letter, at most {CHILD_KEY_MAX_LEN} bytes"
            ),
            Self::KeyTaken { kind, key } => {
                write!(f, "the project already has a {kind} recipe named {key:?}")
            }
            Self::NotInProject { kind, key } => {
                write!(f, "the project has no {kind} recipe {key:?}")
            }
            Self::Recipe(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for ProjectError {}

/// An open project: its folder, its `procgena.yml`, and its recipes over
/// the built-in ones.
#[derive(Debug)]
pub struct Project {
    root: PathBuf,
    recipes: PathBuf,
    manifest: Manifest,
    library: Library,
    /// Content fingerprints as last read, including edits that keep the same timestamp.
    stamps: Vec<(PathBuf, Option<u64>)>,
}

/// A library with every kind of recipe the studio can save.
impl Project {
    /// Makes a new project in the folder `root`, which may be missing or
    /// empty, and opens it. `id` is its namespace (see [`Manifest::id`])
    /// and `name` its display name.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::Manifest`] for an `id` that can't be a
    /// namespace, such as `builtin`; [`ProjectError::NotEmpty`] if `root`
    /// holds anything; and [`ProjectError::Io`] if the files can't be
    /// written.
    pub fn create(root: &Path, id: &str, name: &str) -> Result<Self, ProjectError> {
        let io = |path: &Path| {
            let path = path.to_owned();
            move |error| ProjectError::Io { path, error }
        };
        check_namespace(id).map_err(|error| ProjectError::Manifest {
            message: format!("id: {error}"),
        })?;

        // An empty folder, or none yet.
        if root.exists() && std::fs::read_dir(root).map_err(io(root))?.next().is_some() {
            return Err(ProjectError::NotEmpty(root.to_owned()));
        }

        // The project file, the recipes folder and what git ignores.
        let manifest = Manifest {
            format: FORMAT,
            id: id.to_owned(),
            name: name.to_owned(),
            base_seed: DEFAULT_BASE_SEED,
            version: None,
            description: None,
            licence: None,
            authors: Vec::new(),
            made_with: None,
            roots: Vec::new(),
        };
        let recipes = root.join("recipes");
        std::fs::create_dir_all(&recipes).map_err(io(&recipes))?;
        write_file(&root.join(MANIFEST), &manifest_text(&manifest))?;
        write_file(&root.join(".gitignore"), GITIGNORE)?;
        Self::open(root)
    }

    /// Opens the project in the folder `root`.
    ///
    /// Recipe files that can't be read are listed in
    /// [`problems`](Self::problems); the rest of the project opens.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::Io`] if `procgena.yml` or the recipes folder
    /// can't be read, and [`ProjectError::Manifest`] if `procgena.yml` isn't
    /// a project file of [`FORMAT`] or its `id` can't be a namespace, such
    /// as `builtin`.
    pub fn open(root: &Path) -> Result<Self, ProjectError> {
        let manifest = read_manifest(root)?;
        let mut library = builtin_library();
        library
            .set_namespace(&manifest.id)
            .map_err(|error| ProjectError::Manifest {
                message: format!("id: {error}"),
            })?;
        let mut project = Self {
            root: root.to_owned(),
            recipes: root.join("recipes"),
            manifest,
            library,
            stamps: Vec::new(),
        };
        project.reload()?;
        Ok(project)
    }

    /// Opens the project in `root`, or makes one there with `id` and `name`
    /// if the folder has no `procgena.yml`.
    ///
    /// # Errors
    ///
    /// As for [`create`](Self::create) and [`open`](Self::open).
    pub fn open_or_create(root: &Path, id: &str, name: &str) -> Result<Self, ProjectError> {
        if root.join(MANIFEST).exists() {
            Self::open(root)
        } else {
            Self::create(root, id, name)
        }
    }

    /// The project's folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The project's `procgena.yml`.
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Changes the project's [base seed](Manifest::base_seed) and saves it in
    /// `procgena.yml`. The file is written whole: comments and layout it had
    /// are lost.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::Io`] or [`ProjectError::Manifest`] if
    /// `procgena.yml` can't be read or written. The base seed is unchanged
    /// then.
    pub fn set_base_seed(&mut self, base_seed: u32) -> Result<(), ProjectError> {
        // Keep what another program has changed in the file.
        let manifest = Manifest {
            base_seed,
            ..read_manifest(&self.root)?
        };
        write_file(&self.root.join(MANIFEST), &manifest_text(&manifest))?;
        self.manifest.base_seed = base_seed;
        Ok(())
    }

    /// The folder containing the loaded project's recipes.
    pub fn recipes(&self) -> &Path {
        &self.recipes
    }

    /// The project's recipes over the built-in ones.
    pub fn library(&self) -> &Library {
        &self.library
    }

    /// What is wrong with the project's recipes: files that can't be read
    /// or are misplaced, and keys a newer built-in recipe now has too.
    pub fn problems(&self) -> Vec<Problem> {
        self.library
            .problems()
            .into_iter()
            .filter(|problem| !matches!(problem, Problem::UnknownKind { .. }))
            .collect()
    }

    /// Reads the recipes folder again.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::Io`] if the recipes folder can't be read.
    pub fn reload(&mut self) -> Result<(), ProjectError> {
        let recipes = &self.recipes;
        self.library
            .load_folder(recipes)
            .map_err(|error| ProjectError::Io {
                path: recipes.clone(),
                error,
            })?;
        self.stamps = stamps(recipes);
        Ok(())
    }

    /// Reads the built-in assets folder and the recipes folder again, and
    /// returns every recipe that was added, changed or removed (see
    /// [`Library::refresh`]).
    ///
    /// # Errors
    ///
    /// Why a folder can't be read; the library is unchanged then.
    pub fn refresh(&mut self) -> Result<Vec<Change>, LoadError> {
        let changes = self.library.refresh()?;
        self.stamps = stamps(&self.recipes);
        Ok(changes)
    }

    /// Whether a recipe file was added, removed or changed since the
    /// project last read or wrote its recipes, such as by a text editor or
    /// `git pull`.
    pub fn changed_on_disk(&self) -> bool {
        stamps(self.recipes()) != self.stamps
    }

    /// Whether `key` is a valid recipe key that no recipe of kind `kind`
    /// has, in the project or built in, so a bare reference to it stays
    /// unambiguous.
    pub fn is_free(&self, kind: &str, key: &str) -> bool {
        ChildKey::new(key).is_ok()
            && self
                .library
                .entries(kind)
                .iter()
                .all(|entry| entry.key != key)
    }

    /// The first free key of kind `kind` made from `stem`: `stem` itself,
    /// then `stem_2`, `stem_3` and so on, shortened to fit a key's length.
    /// A stem that can't start a key, such as an empty one, gives keys
    /// made from `recipe`.
    pub fn free_key(&self, kind: &str, stem: &str) -> String {
        let stem = if ChildKey::new(stem).is_ok() {
            stem
        } else {
            "recipe"
        };
        if self.is_free(kind, stem) {
            return stem.to_owned();
        }
        (2..)
            .map(|n| {
                let suffix = format!("_{n}");
                let keep = stem.len().min(CHILD_KEY_MAX_LEN - suffix.len());
                format!("{}{suffix}", stem[..keep].trim_end_matches('_'))
            })
            .find(|key| self.is_free(kind, key))
            .expect("some numbered key is free")
    }

    /// Saves a new project recipe of kind `kind` named `key`, holding
    /// `document`, whose settings are the recipe's full settings, and
    /// returns its file.
    ///
    /// The file holds only what differs from the document's `base`. The key
    /// may be a built-in recipe's; bare references to it then become
    /// ambiguous, and [`problems`](Self::problems) lists it.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::BadKey`] for a key that isn't valid,
    /// [`ProjectError::KeyTaken`] for a project recipe's key,
    /// [`ProjectError::Recipe`] if the base can't be found, and
    /// [`ProjectError::Io`] if the file can't be written.
    pub fn save_new(
        &mut self,
        kind: &str,
        key: &str,
        document: &Document,
    ) -> Result<PathBuf, ProjectError> {
        if ChildKey::new(key).is_err() {
            return Err(ProjectError::BadKey(key.to_owned()));
        }
        if self.library.project_recipe(kind, key).is_some()
            || recipe_path(self.recipes(), kind, key).exists()
        {
            return Err(ProjectError::KeyTaken {
                kind: kind.to_owned(),
                key: key.to_owned(),
            });
        }
        self.write(kind, key, document)
    }

    /// Saves the project recipe `key` of kind `kind` again, holding
    /// `document`, whose settings are the recipe's full settings, and
    /// returns its file. The file is written whole: comments and layout it
    /// had are lost.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::NotInProject`] if the project has no such
    /// recipe, [`ProjectError::Recipe`] if the base can't be found, and
    /// [`ProjectError::Io`] if the file can't be written.
    pub fn update(
        &mut self,
        kind: &str,
        key: &str,
        document: &Document,
    ) -> Result<PathBuf, ProjectError> {
        if self.library.project_recipe(kind, key).is_none() {
            return Err(ProjectError::NotInProject {
                kind: kind.to_owned(),
                key: key.to_owned(),
            });
        }
        self.write(kind, key, document)
    }

    /// Writes the file of the recipe `key` and adds it to the library.
    fn write(
        &mut self,
        kind: &str,
        key: &str,
        document: &Document,
    ) -> Result<PathBuf, ProjectError> {
        if self.changed_on_disk() {
            return Err(ProjectError::ChangedOnDisk);
        }
        let text = self
            .library
            .file_text(kind, key, document)
            .map_err(ProjectError::Recipe)?;
        let path = recipe_path(self.recipes(), kind, key);
        write_file(&path, &text)?;
        self.library
            .add(kind, key, &text, Some(path.clone()))
            .expect("a file the library wrote reads back");
        self.stamps = stamps(self.recipes());
        Ok(path)
    }
}

/// Reads the project file in the folder `root`.
fn read_manifest(root: &Path) -> Result<Manifest, ProjectError> {
    let path = root.join(MANIFEST);
    let text =
        std::fs::read_to_string(&path).map_err(|error| ProjectError::Io { path, error })?;
    let manifest: Manifest =
        serde_saphyr::from_str(&text).map_err(|error| ProjectError::Manifest {
            message: error.to_string(),
        })?;
    if manifest.format != FORMAT {
        return Err(ProjectError::Manifest {
            message: format!(
                "format {} is not one this studio reads; it reads format {FORMAT}",
                manifest.format
            ),
        });
    }
    Ok(manifest)
}

/// The text of the project file that holds `manifest`.
fn manifest_text(manifest: &Manifest) -> String {
    serde_saphyr::to_string(manifest).expect("a manifest always writes as YAML")
}

/// Writes `text` to `path`, making its folder if needed, through a
/// temporary file so a failed write never leaves half a file.
fn write_file(path: &Path, text: &str) -> Result<(), ProjectError> {
    let io = |error| ProjectError::Io {
        path: path.to_owned(),
        error,
    };
    crate::files::write(path, text.as_bytes()).map_err(io)
}

/// Only files editable by this studio can invalidate its library.
/// In particular, Finder metadata and other generators' files are unrelated.
fn stamps(recipes: &Path) -> Vec<(PathBuf, Option<u64>)> {
    let mut paths: Vec<_> = kinds()
        .flat_map(|kind| {
            std::fs::read_dir(recipes.join(kind))
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path())
                .filter(move |path| {
                    path.is_file()
                        && path
                            .file_name()
                            .and_then(|name| name.to_str())
                            .is_some_and(|name| {
                                !name.starts_with('.') && name.ends_with(&format!(".{kind}.yml"))
                            })
                })
        })
        .map(|path| {
            let fingerprint = std::fs::read(&path).ok().map(|bytes| {
                let mut hash = DefaultHasher::new();
                hash.write(&bytes);
                hash.finish()
            });
            (path, fingerprint)
        })
        .collect();
    paths.sort();
    paths
}
