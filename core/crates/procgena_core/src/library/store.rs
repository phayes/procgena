//! The library itself: the built-in recipes and a project's recipes,
//! looked up together by key.

use std::any::{Any, TypeId};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use serde_json::Value;

use super::folder::{
    ManifestError, RecipeFile, check_assets_manifest, scan_kind_folder, scan_recipes,
};
use super::link::{link, restore_references};
use super::reference::qualify_builtin_references;
use super::search::{Counts, Query, SearchIndex, Searchable};
use super::{
    BUILTIN, Layer, Problem, Reference, ReferenceSlot, References, check_namespace, setting_mut,
};
use crate::ChildKey;
use crate::recipe::{
    Document, Recipe, RecipeFileError, RecipeMeta, diff, from_value, merge, to_value,
};

/// One recipe as the library lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The layer it comes from.
    pub layer: Layer,
    /// Its kind, such as `"tree"`.
    pub kind: &'static str,
    /// Its key.
    pub key: String,
    /// Its display name.
    pub name: String,
    /// What it looks like, or empty.
    pub description: String,
    /// The group it is listed under.
    pub group: String,
    /// The reference to its base recipe, as its file writes it. `None` for
    /// files without a base, and for built-in recipes of a kind the library
    /// has no folder of built-in assets for.
    pub base: Option<String>,
    /// Words to find it by, from its own file. Empty for built-in recipes
    /// of a kind the library has no folder of built-in assets for.
    pub tags: Vec<String>,
    /// Other names to find it by, from its own file. Empty for built-in
    /// recipes of a kind the library has no folder of built-in assets for.
    pub aliases: Vec<String>,
}

/// A recipe file in a library, split into its parts.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryRecipe {
    /// The kind, such as `"tree"`.
    pub kind: &'static str,
    /// The key, from the file's name.
    pub key: String,
    /// The file it was read from, or `None` for text added without one.
    pub path: Option<PathBuf>,
    /// The file's parts.
    pub document: Document,
}

/// How one recipe uses another, as [`Library::used_by`] reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    /// The layer of the recipe that uses it.
    pub layer: Layer,
    /// The kind of the recipe that uses it.
    pub kind: &'static str,
    /// The key of the recipe that uses it.
    pub key: String,
    /// `None` when the recipe is written over it as its `base`; otherwise
    /// the path of the setting that refers to it, such as `trees.0.tree`.
    pub path: Option<String>,
}

/// What changed in a library when [`Library::refresh`] read its folders
/// again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The layer of the recipe that changed.
    pub layer: Layer,
    /// Its kind.
    pub kind: &'static str,
    /// Its key.
    pub key: String,
    /// How it changed.
    pub what: ChangeType,
}

/// How a recipe changed, in a [`Change`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChangeType {
    /// The recipe is new.
    Added,
    /// The recipe's file says something different.
    Changed,
    /// The recipe is gone, or its file can no longer be read.
    Removed,
}

/// Why a library refused to read a folder of recipes. The library is
/// unchanged then.
#[derive(Debug)]
#[non_exhaustive]
pub enum LoadError {
    /// The built-in assets' `procgena.yml` was refused.
    Manifest(ManifestError),
    /// A `recipes` folder exists but could not be read.
    Folder {
        /// The `recipes` folder.
        path: PathBuf,
        /// What the system reported.
        error: io::Error,
    },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Manifest(error) => error.fmt(f),
            Self::Folder { path, error } => write!(f, "{}: {error}", path.display()),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Manifest(error) => Some(error),
            Self::Folder { error, .. } => Some(error),
        }
    }
}

/// The recipe files of one layer, in the order added, found by kind and
/// key, with what was wrong reading them and the folder they came from.
#[derive(Debug, Clone, Default)]
struct RecipeSet {
    list: Vec<LibraryRecipe>,
    /// Each file's place in `list`, by kind and then key.
    index: HashMap<&'static str, HashMap<String, usize>>,
    /// What was wrong with the folder, listed by path.
    problems: Vec<Problem>,
    /// The folder the files were last read from, if any.
    folder: Option<PathBuf>,
}

/// What a library has worked out and remembers until it changes: the
/// recipes it has read, and its search index.
#[derive(Default)]
struct Memory {
    /// Each recipe read, by its type, layer and key.
    recipes: Mutex<HashMap<(TypeId, Layer, String), Remembered>>,
    search: OnceLock<Search>,
}

/// A typed recipe a library has read, as `Arc<P>` for its recipe type `P`.
type Remembered = Arc<dyn Any + Send + Sync>;

/// Every recipe of a library, as [`Library::search`] lists them, prepared
/// for searching.
struct Search {
    entries: Vec<Entry>,
    index: SearchIndex,
}

impl RecipeSet {
    fn get(&self, kind: &str, key: &str) -> Option<&LibraryRecipe> {
        let &place = self.index.get(kind)?.get(key)?;
        Some(&self.list[place])
    }

    /// Adds `recipe`, replacing one of the same kind and key in its place.
    fn insert(&mut self, recipe: LibraryRecipe) {
        let keys = self.index.entry(recipe.kind).or_default();
        match keys.get(&recipe.key) {
            Some(&place) => self.list[place] = recipe,
            None => {
                keys.insert(recipe.key.clone(), self.list.len());
                self.list.push(recipe);
            }
        }
    }

    fn remove(&mut self, kind: &str, key: &str) -> Option<LibraryRecipe> {
        let place = self.index.get_mut(kind)?.remove(key)?;
        let recipe = self.list.remove(place);
        // The files after it each move down one place.
        for keys in self.index.values_mut() {
            for later in keys.values_mut().filter(|later| **later > place) {
                *later -= 1;
            }
        }
        Some(recipe)
    }

    fn of_kind<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a LibraryRecipe> + 'a {
        self.list.iter().filter(move |recipe| recipe.kind == kind)
    }
}

/// What the library knows about one kind of recipe.
#[derive(Clone, Copy)]
struct KindEntry {
    kind: &'static str,
    default_value: fn() -> Value,
    references: References,
    code_entries: fn() -> Vec<Entry>,
    code_value: fn(&str) -> Option<Value>,
    /// The typed settings of a recipe of this kind, written back out with
    /// links: see [`typed_value`].
    typed: fn(&Library, Layer, &str, &mut Chain, Via) -> Result<Value, RecipeFileError>,
    /// Settings read and checked as this kind's options, and written back
    /// out: see [`checked_value`].
    check: fn(Value) -> Result<Value, RecipeFileError>,
}

/// The recipes being read, outermost first, each with how it was reached,
/// so that a recipe met again is reported as a loop.
type Chain = Vec<(&'static str, Layer, String, Via)>;

/// How a recipe being read was reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Via {
    /// Asked for directly.
    Start,
    /// As the `base` of the recipe before it.
    Base,
    /// By a reference in the settings of the recipe before it.
    Reference,
}

/// The error for the recipe `key` of kind `kind`, reached as `via`, which
/// `looped` (the end of a [`Chain`]) starts with: a loop of bases, or of
/// references.
fn cycle(
    looped: &[(&'static str, Layer, String, Via)],
    kind: &str,
    key: &str,
    via: Via,
) -> RecipeFileError {
    let by_base = via == Via::Base && looped[1..].iter().all(|(.., via)| *via == Via::Base);
    if by_base {
        let mut keys: Vec<String> = looped.iter().map(|(_, _, key, _)| key.clone()).collect();
        keys.push(key.to_owned());
        return RecipeFileError::BaseCycle {
            kind: kind.to_owned(),
            keys,
        };
    }
    let mut recipes: Vec<String> = looped
        .iter()
        .map(|(kind, _, key, _)| format!("{kind}/{key}"))
        .collect();
    recipes.push(format!("{kind}/{key}"));
    RecipeFileError::ReferenceCycle { recipes }
}

/// The settings tree of `P`'s default options, as a file writes them.
fn default_value<P: Recipe>() -> Value {
    let mut value = to_value(&P::Options::default());
    restore_references(&mut value);
    value
}

/// The options of the recipe `key` of `P`'s kind in `layer`, read through
/// `library` and written back out, references as links.
fn typed_value<P: Recipe>(
    library: &Library,
    layer: Layer,
    key: &str,
    chain: &mut Chain,
    via: Via,
) -> Result<Value, RecipeFileError> {
    let recipe = library.resolve_found::<P>((layer, key.to_owned()), chain, via)?;
    Ok(to_value(recipe.options()))
}

/// `value` read and checked as `P`'s options, and written back out.
fn checked_value<P: Recipe>(value: Value) -> Result<Value, RecipeFileError> {
    let options: P::Options = from_value(value, P::KIND)?;
    P::check(&options).map_err(|message| RecipeFileError::Invalid { message })?;
    Ok(to_value(&options))
}

/// The recipes of one kind as the library lists them: by group, then by
/// name ignoring case, then by key.
fn sort_entries(entries: &mut [Entry]) {
    entries.sort_by_cached_key(|entry| {
        (
            entry.group.clone(),
            entry.name.to_lowercase(),
            entry.key.clone(),
        )
    });
}

/// `recipe`, a file in `layer`, as the library lists it.
fn file_entry(layer: Layer, recipe: &LibraryRecipe) -> Entry {
    let meta = RecipeMeta::from_document(&recipe.key, &recipe.document);
    Entry {
        layer,
        kind: recipe.kind,
        key: meta.key,
        name: meta.name,
        description: meta.description,
        group: meta.group,
        base: recipe.document.base.clone(),
        tags: meta.tags,
        aliases: meta.aliases,
    }
}

/// The built-in recipes of every registered kind, and one project's recipe
/// files over them, looked up by kind and key.
///
/// Register each recipe type with [`register`](Self::register). Load the
/// built-in recipe files with [`load_assets`](Self::load_assets): a kind
/// with a folder there takes its built-in recipes from that folder only,
/// and a kind without one takes them from its type's code catalogue. Then
/// add a project with [`load_folder`](Self::load_folder) or
/// [`add`](Self::add).
///
/// A recipe file may name another recipe as its `base`, and refer to other
/// recipes from its settings. A project file may name recipes of either
/// layer. A built-in file only ever names built-in recipes.
///
/// Each layer has a namespace: [`BUILTIN`] for the built-in recipes, and
/// the project's own (see [`set_namespace`](Self::set_namespace)). A
/// reference may be a bare key, which works while only one layer has it,
/// or a namespace and a key, such as `builtin:pine_small` (see
/// [`Reference`]). A project recipe may share a built-in recipe's key;
/// [`problems`](Self::problems) lists every key shared this way, since a
/// general lookup of the bare key fails.
///
/// References inside recipe files resolve first in the namespace of the
/// file that wrote them: names in a built-in recipe always mean built-in
/// recipes (the settings of a built-in recipe come with `builtin:` written
/// before them), and a project file's bare keys name the project's recipes
/// when it has them (see [`find_from`](Self::find_from)).
///
/// A library remembers each recipe it has read, and its search index,
/// until it changes. Cloning one is cheap: the clone shares the recipes and
/// what is remembered until either copy changes, and changing one copy
/// never changes the other.
#[derive(Clone, Default)]
pub struct Library {
    kinds: Arc<Vec<KindEntry>>,
    namespace: Option<String>,
    project: Arc<RecipeSet>,
    /// The kinds whose built-in recipes come from `builtin`.
    builtin_kinds: Arc<HashSet<&'static str>>,
    builtin: Arc<RecipeSet>,
    memory: Arc<Memory>,
}

impl fmt::Debug for Library {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Library")
            .field("kinds", &self.kinds().collect::<Vec<_>>())
            .field("namespace", &self.namespace)
            .field("project", &self.project)
            .field("builtin_kinds", &self.builtin_kinds)
            .field("builtin", &self.builtin)
            .finish_non_exhaustive()
    }
}

impl Library {
    /// A library with no kinds and no project.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Forgets the recipes this copy has read and its search index, before
    /// it changes. Other copies keep theirs.
    fn forget(&mut self) {
        self.memory = Arc::default();
    }

    /// Sets the namespace that references write before a project recipe's
    /// key, such as `my_forest` in `my_forest:tall_pine`. Without one,
    /// project recipes are found only by bare keys.
    ///
    /// # Errors
    ///
    /// Returns [`RecipeFileError::BadNamespace`] for a namespace
    /// [`check_namespace`] refuses, such as [`BUILTIN`]; the namespace is
    /// unchanged then.
    pub fn set_namespace(&mut self, namespace: &str) -> Result<(), RecipeFileError> {
        check_namespace(namespace)?;
        self.forget();
        self.namespace = Some(namespace.to_owned());
        Ok(())
    }

    /// The namespace of `layer`'s recipes in references, if it has one.
    #[must_use]
    pub fn namespace(&self, layer: Layer) -> Option<&str> {
        match layer {
            Layer::BuiltIn => Some(BUILTIN),
            Layer::Project => self.namespace.as_deref(),
        }
    }

    /// The reference that names the recipe `key` in `layer` in any
    /// library state: `namespace:key`, or the bare key for a layer
    /// without a namespace.
    fn qualified(&self, layer: Layer, key: &str) -> String {
        match self.namespace(layer) {
            Some(namespace) => Reference::qualified(namespace, key),
            None => key.to_owned(),
        }
    }

    /// Adds the recipe type `P`.
    ///
    /// Its built-in recipes follow the same rule whether it is registered
    /// before or after [`load_assets`](Self::load_assets): when the folder
    /// of built-in assets that was loaded has a folder for its kind, they
    /// are the files there and nothing else; otherwise they are those of its
    /// code catalogue. Registering after `load_assets` reads that kind's
    /// folder at once. Built-in files given with
    /// [`load_builtin_files`](Self::load_builtin_files) are not read again.
    ///
    /// # Panics
    ///
    /// Panics if a type of the same kind is already registered.
    pub fn register<P: Recipe>(&mut self) -> &mut Self {
        assert!(
            self.kind(P::KIND).is_none(),
            "recipe kind {} is registered twice",
            P::KIND
        );
        self.forget();
        Arc::make_mut(&mut self.kinds).push(KindEntry {
            kind: P::KIND,
            default_value: default_value::<P>,
            references: P::references(),
            code_entries: code_entries::<P>,
            code_value: code_value::<P>,
            typed: typed_value::<P>,
            check: checked_value::<P>,
        });
        self.load_kind_assets(P::KIND);
        self
    }

    /// Takes the built-in recipes of `kind`, registered after
    /// [`load_assets`](Self::load_assets), from its folder in the folder of
    /// built-in assets loaded, as `load_assets` would have.
    fn load_kind_assets(&mut self, kind: &'static str) {
        let Some(assets) = &self.builtin.folder else {
            return;
        };
        let recipes = assets.join("recipes");
        let folder = recipes.join(kind);
        if !folder.is_dir() {
            return;
        }
        let scan = scan_kind_folder(&recipes, kind);

        // Add what reading the folder found to the layer's problems.
        let mut problems: Vec<Problem> = self
            .builtin
            .problems
            .iter()
            .cloned()
            .chain(scan.problems)
            .collect();
        let mut recipes = Vec::new();
        for file in scan.files {
            match self.parse_file(file.kind, &file.key, &file.text, Some(file.path)) {
                Ok(recipe) => recipes.push(recipe),
                Err(problem) => problems.push(problem),
            }
        }

        // Add the files, listing the problems in the order the folder is laid out.
        problems.sort_by(|a, b| a.path().cmp(&b.path()));
        let builtin = Arc::make_mut(&mut self.builtin);
        for recipe in recipes {
            builtin.insert(recipe);
        }
        builtin.problems = problems;
        Arc::make_mut(&mut self.builtin_kinds).insert(kind);
    }

    /// Every registered kind, in the order registered.
    pub fn kinds(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.kinds.iter().map(|kind| kind.kind)
    }

    fn kind(&self, kind: &str) -> Option<&KindEntry> {
        self.kinds.iter().find(|entry| entry.kind == kind)
    }

    fn kind_or_error(&self, kind: &str) -> Result<&KindEntry, RecipeFileError> {
        self.kind(kind).ok_or_else(|| RecipeFileError::UnknownKind {
            kind: kind.to_owned(),
        })
    }

    /// Replaces the built-in recipe files with those in `assets`, a folder
    /// of built-in assets, laid out as `recipes/<kind>/<key>.<kind>.yml`.
    ///
    /// Each kind with a folder there takes its built-in recipes from that
    /// folder, and nowhere else; the other kinds take theirs from their code
    /// catalogues. This holds for kinds registered later too: the library
    /// reads a kind's folder when [`register`](Self::register) adds it, so
    /// the order of the calls doesn't matter.
    ///
    /// The folder holds the recipes of every kind, and a library may
    /// register only some of them: the folder of a kind it doesn't register
    /// is skipped without a problem. Any other file or folder that can't be
    /// read, or doesn't fit that layout, is listed in
    /// [`problems`](Self::problems) and skipped, as
    /// [`load_folder`](Self::load_folder) does for a project.
    ///
    /// [`refresh`](Self::refresh) reads the folder again.
    ///
    /// # Errors
    ///
    /// Returns [`LoadError::Manifest`] when
    /// [`check_assets_manifest`](super::check_assets_manifest) refuses the
    /// folder, and [`LoadError::Folder`] when its `recipes` folder can't be
    /// read. The library is unchanged then.
    pub fn load_assets(&mut self, assets: &Path) -> Result<(), LoadError> {
        let (kinds, builtin) = self.read_assets(assets)?;
        self.forget();
        self.builtin_kinds = Arc::new(kinds);
        self.builtin = Arc::new(builtin);
        Ok(())
    }

    /// Replaces the built-in recipe files with `files`, as
    /// [`load_assets`](Self::load_assets) does with the files it reads.
    /// [`refresh`](Self::refresh) leaves them as they are.
    ///
    /// Each registered kind in `kinds`, and each kind a file has, takes its
    /// built-in recipes from `files` only, even when none of them is of
    /// that kind. A file that isn't a recipe file of a registered kind is
    /// listed in [`problems`](Self::problems) and skipped.
    pub fn load_builtin_files(&mut self, kinds: &[&str], files: Vec<RecipeFile>) {
        let (kinds, builtin) = self.read_files(kinds, files, Vec::new());
        self.forget();
        self.builtin_kinds = Arc::new(kinds);
        self.builtin = Arc::new(builtin);
    }

    /// The built-in layer that the folder of built-in assets `assets`
    /// holds: the kinds it has folders for, and its files.
    fn read_assets(&self, assets: &Path) -> Result<(HashSet<&'static str>, RecipeSet), LoadError> {
        check_assets_manifest(assets).map_err(LoadError::Manifest)?;
        let recipes = assets.join("recipes");
        let kinds: Vec<&'static str> = self.kinds().collect();
        let mut scan = scan_recipes(&recipes, &kinds).map_err(|error| LoadError::Folder {
            path: recipes.clone(),
            error,
        })?;

        // The folder holds every kind; one this library doesn't know is skipped quietly.
        scan.problems
            .retain(|problem| !matches!(problem, Problem::UnknownKind { .. }));
        let folders: Vec<&'static str> = kinds
            .into_iter()
            .filter(|kind| recipes.join(kind).is_dir())
            .collect();
        let (kinds, mut builtin) = self.read_files(&folders, scan.files, scan.problems);
        builtin.folder = Some(assets.to_owned());
        Ok((kinds, builtin))
    }

    /// The built-in layer that `files` make, for `kinds` and the kinds of
    /// `files`, with `problems` already found reading them.
    fn read_files(
        &self,
        kinds: &[&str],
        files: Vec<RecipeFile>,
        mut problems: Vec<Problem>,
    ) -> (HashSet<&'static str>, RecipeSet) {
        let mut builtin_kinds: HashSet<&'static str> = kinds
            .iter()
            .filter_map(|kind| self.kind(kind))
            .map(|entry| entry.kind)
            .collect();
        let mut builtin = RecipeSet::default();
        for file in files {
            if let Some(entry) = self.kind(file.kind) {
                builtin_kinds.insert(entry.kind);
            }
            match self.parse_file(file.kind, &file.key, &file.text, Some(file.path)) {
                Ok(recipe) => builtin.insert(recipe),
                Err(problem) => problems.push(problem),
            }
        }

        // List the problems in the order the folder is laid out.
        problems.sort_by(|a, b| a.path().cmp(&b.path()));
        builtin.problems = problems;
        (builtin_kinds, builtin)
    }

    /// The project layer that the `recipes` folder of a project holds.
    fn read_project(&self, recipes: &Path) -> io::Result<RecipeSet> {
        let kinds: Vec<&'static str> = self.kinds().collect();
        let scan = scan_recipes(recipes, &kinds)?;
        let mut project = RecipeSet {
            folder: Some(recipes.to_owned()),
            ..RecipeSet::default()
        };
        let mut problems = scan.problems;
        for file in scan.files {
            match self.parse_file(file.kind, &file.key, &file.text, Some(file.path)) {
                Ok(recipe) => project.insert(recipe),
                Err(problem) => problems.push(problem),
            }
        }

        // List the problems in the order the folder is laid out.
        problems.sort_by(|a, b| a.path().cmp(&b.path()));
        project.problems = problems;
        Ok(project)
    }

    /// Reads again the folders given to [`load_assets`](Self::load_assets)
    /// and [`load_folder`](Self::load_folder), and returns every recipe
    /// that was added, changed or removed, sorted by layer, kind and key.
    ///
    /// A recipe changes when its file says something different once read:
    /// an edit that leaves the file's time alone counts, and one that only
    /// changes comments or layout doesn't. A file that could be read before
    /// and can't now is removed, and [`problems`](Self::problems) says why.
    /// Project recipes added without a file stay. Recipes written over a
    /// changed recipe, or referring to it, read differently too without
    /// being listed; [`used_by`](Self::used_by) finds them.
    ///
    /// # Errors
    ///
    /// As for [`load_assets`](Self::load_assets), and
    /// [`LoadError::Folder`] when the project's `recipes` folder can't be
    /// read. The library is unchanged then.
    pub fn refresh(&mut self) -> Result<Vec<Change>, LoadError> {
        // Read both folders before changing anything.
        let builtin = match &self.builtin.folder {
            Some(assets) => Some(self.read_assets(assets)?),
            None => None,
        };
        let project = match &self.project.folder {
            Some(recipes) => {
                let mut project =
                    self.read_project(recipes)
                        .map_err(|error| LoadError::Folder {
                            path: recipes.clone(),
                            error,
                        })?;
                for recipe in self.project.list.iter().filter(|r| r.path.is_none()) {
                    project.insert(recipe.clone());
                }
                Some(project)
            }
            None => None,
        };

        // Replace the layers, and compare each with what it was.
        let before = self.clone();
        self.forget();
        if let Some((kinds, builtin)) = builtin {
            self.builtin_kinds = Arc::new(kinds);
            self.builtin = Arc::new(builtin);
        }
        if let Some(project) = project {
            self.project = Arc::new(project);
        }
        let mut changes = Vec::new();
        for layer in Layer::ALL {
            let old = before.documents(layer);
            let new = self.documents(layer);
            for (key, document) in &new {
                let what = match old.get(key) {
                    None => ChangeType::Added,
                    Some(old) if old != document => ChangeType::Changed,
                    Some(_) => continue,
                };
                changes.push((layer, key.clone(), what));
            }
            for key in old.keys().filter(|key| !new.contains_key(*key)) {
                changes.push((layer, key.clone(), ChangeType::Removed));
            }
        }
        changes.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        Ok(changes
            .into_iter()
            .map(|(layer, (kind, key), what)| Change {
                layer,
                kind,
                key,
                what,
            })
            .collect())
    }

    /// Every recipe of `layer`, by kind and key, with its file's parts:
    /// `None` for one from a code catalogue.
    fn documents(&self, layer: Layer) -> HashMap<(&'static str, String), Option<&Document>> {
        match layer {
            Layer::Project => self
                .project
                .list
                .iter()
                .map(|recipe| ((recipe.kind, recipe.key.clone()), Some(&recipe.document)))
                .collect(),
            Layer::BuiltIn => self
                .kinds
                .iter()
                .flat_map(|entry| {
                    self.builtin_keys(entry).into_iter().map(|key| {
                        let file = self.builtin.get(entry.kind, &key);
                        ((entry.kind, key), file.map(|file| &file.document))
                    })
                })
                .collect(),
        }
    }

    /// Adds the text of a recipe file to the project layer, replacing a
    /// project recipe of the same kind and key.
    ///
    /// `path` is the file it came from, if any, kept for messages and
    /// saving. The file is split into its parts now; its settings are read
    /// when the recipe is resolved.
    ///
    /// # Errors
    ///
    /// As for [`add_recipe`](Self::add_recipe), and [`Problem::Unreadable`]
    /// for text that isn't a recipe file. The project is unchanged then.
    pub fn add(
        &mut self,
        kind: &str,
        key: &str,
        text: &str,
        path: Option<PathBuf>,
    ) -> Result<(), Problem> {
        let recipe = self.parse_file(kind, key, text, path)?;
        self.add_recipe(recipe)
    }

    /// Adds a recipe to the project layer, replacing a project recipe of
    /// the same kind and key.
    ///
    /// # Errors
    ///
    /// Returns [`Problem::UnknownKind`] for an unregistered kind and
    /// [`Problem::BadKey`] for a key that isn't a valid [`ChildKey`]. The
    /// project is unchanged then.
    pub fn add_recipe(&mut self, recipe: LibraryRecipe) -> Result<(), Problem> {
        let Some(entry) = self.kind(recipe.kind) else {
            return Err(Problem::UnknownKind {
                path: recipe.path.unwrap_or_else(|| PathBuf::from(recipe.kind)),
            });
        };
        if let Err(error) = ChildKey::new(recipe.key.as_str()) {
            return Err(Problem::BadKey {
                path: recipe.path,
                key: recipe.key,
                error,
            });
        }
        let kind = entry.kind;
        self.forget();
        Arc::make_mut(&mut self.project).insert(LibraryRecipe { kind, ..recipe });
        Ok(())
    }

    /// Splits the text of a recipe file into its parts, checking its kind
    /// and key.
    fn parse_file(
        &self,
        kind: &str,
        key: &str,
        text: &str,
        path: Option<PathBuf>,
    ) -> Result<LibraryRecipe, Problem> {
        let Some(entry) = self.kind(kind) else {
            return Err(Problem::UnknownKind {
                path: path.unwrap_or_else(|| PathBuf::from(kind)),
            });
        };
        let kind = entry.kind;
        if let Err(error) = ChildKey::new(key) {
            return Err(Problem::BadKey {
                path,
                key: key.to_owned(),
                error,
            });
        }
        let document = Document::parse(kind, text).map_err(|error| Problem::Unreadable {
            path: path.clone(),
            kind,
            key: key.to_owned(),
            error: Box::new(error),
        })?;
        Ok(LibraryRecipe {
            kind,
            key: key.to_owned(),
            path,
            document,
        })
    }

    /// Removes the project recipe `key` of kind `kind`, and returns it.
    pub fn remove(&mut self, kind: &str, key: &str) -> Option<LibraryRecipe> {
        self.project.get(kind, key)?;
        self.forget();
        Arc::make_mut(&mut self.project).remove(kind, key)
    }

    /// Replaces the project layer with the recipe files in `recipes`, a
    /// project's `recipes` folder.
    ///
    /// Files are read from `recipes/<kind>/<key>.<kind>.yml`. A file or
    /// folder that can't be read, or doesn't fit that layout, is listed in
    /// [`problems`](Self::problems) and skipped; so is the folder of a kind
    /// this library doesn't register. `.DS_Store`, `Thumbs.db`,
    /// `__MACOSX` and other names starting with a dot are ignored. A
    /// missing folder gives an empty project. [`refresh`](Self::refresh)
    /// reads the folder again.
    ///
    /// # Errors
    ///
    /// Returns the error reading `recipes` itself; the project layer is
    /// empty then.
    pub fn load_folder(&mut self, recipes: &Path) -> io::Result<()> {
        self.forget();
        self.project = Arc::new(RecipeSet {
            folder: Some(recipes.to_owned()),
            ..RecipeSet::default()
        });
        self.project = Arc::new(self.read_project(recipes)?);
        Ok(())
    }

    /// The project layer's recipes, in the order added.
    #[must_use]
    pub fn project(&self) -> &[LibraryRecipe] {
        &self.project.list
    }

    /// The project recipe `key` of kind `kind`, if any.
    #[must_use]
    pub fn project_recipe(&self, kind: &str, key: &str) -> Option<&LibraryRecipe> {
        self.project.get(kind, key)
    }

    /// What is wrong with the recipes: the problems found by the last
    /// [`load_assets`](Self::load_assets), then those found by the last
    /// [`load_folder`](Self::load_folder), each listed by path, then every
    /// key that a project recipe shares with a built-in one.
    ///
    /// A project folder of a kind this library doesn't register is a
    /// [`Problem::UnknownKind`]. The built-in folder's are not, since it
    /// holds every kind and a library may register only some.
    #[must_use]
    pub fn problems(&self) -> Vec<Problem> {
        let mut problems = self.builtin.problems.clone();
        problems.extend(self.project.problems.iter().cloned());
        for recipe in &self.project.list {
            if self.has_builtin(recipe.kind, &recipe.key) {
                problems.push(Problem::SharedKey {
                    kind: recipe.kind,
                    key: recipe.key.clone(),
                    choices: Layer::ALL
                        .iter()
                        .map(|&layer| self.qualified(layer, &recipe.key))
                        .collect(),
                });
            }
        }
        problems
    }

    /// Whether `layer` has the recipe `key` of the kind `entry` describes.
    fn has(&self, layer: Layer, entry: &KindEntry, key: &str) -> bool {
        match layer {
            Layer::Project => self.project.get(entry.kind, key).is_some(),
            Layer::BuiltIn if self.code_backed(entry.kind) => (entry.code_value)(key).is_some(),
            Layer::BuiltIn => self.builtin.get(entry.kind, key).is_some(),
        }
    }

    fn has_builtin(&self, kind: &str, key: &str) -> bool {
        self.kind(kind)
            .is_some_and(|entry| self.has(Layer::BuiltIn, entry, key))
    }

    /// The built-in recipes of the kind `entry` describes, as the library
    /// lists them, in no particular order.
    fn builtin_entries(&self, entry: &KindEntry) -> Vec<Entry> {
        if self.code_backed(entry.kind) {
            return (entry.code_entries)();
        }
        self.builtin
            .of_kind(entry.kind)
            .map(|recipe| file_entry(Layer::BuiltIn, recipe))
            .collect()
    }

    /// Every recipe of kind `kind`: the project's, then the built-in ones,
    /// each sorted by group, then by name ignoring case, then by key. Empty
    /// for an unregistered kind.
    ///
    /// A recipe whose file has no `name` is listed by its key, and one with
    /// no `group` under [`FILE_GROUP`](crate::recipe::FILE_GROUP).
    #[must_use]
    pub fn entries(&self, kind: &str) -> Vec<Entry> {
        let Some(entry) = self.kind(kind) else {
            return Vec::new();
        };
        let mut entries: Vec<Entry> = self
            .project
            .of_kind(entry.kind)
            .map(|recipe| file_entry(Layer::Project, recipe))
            .collect();
        sort_entries(&mut entries);
        let mut builtin = self.builtin_entries(entry);
        sort_entries(&mut builtin);
        entries.extend(builtin);
        entries
    }

    /// The recipes of every kind that match `query`, best first (see
    /// [`SearchIndex::search`]). Equal matches keep the order of the kinds
    /// as registered, and of [`entries`](Self::entries) within each kind.
    ///
    /// A query that begins with a namespace, such as `builtin:pine` or the
    /// project's `my_forest:pine`, ranks that layer's recipe with the key
    /// first.
    #[must_use]
    pub fn search(&self, query: &Query) -> Vec<&Entry> {
        let search = self.search_index();
        search
            .index
            .search(query)
            .into_iter()
            .map(|position| &search.entries[position])
            .collect()
    }

    /// How many recipes each filter choice would show beside `query` (see
    /// [`SearchIndex::counts`]).
    #[must_use]
    pub fn counts(&self, query: &Query) -> Counts {
        self.search_index().index.counts(query)
    }

    /// Every recipe, prepared for searching once and then remembered.
    fn search_index(&self) -> &Search {
        self.memory.search.get_or_init(|| {
            let entries: Vec<Entry> = self.kinds().flat_map(|kind| self.entries(kind)).collect();
            let items = entries.iter().map(|entry| Searchable {
                layer: entry.layer,
                kind: entry.kind,
                key: &entry.key,
                name: &entry.name,
                group: &entry.group,
                description: &entry.description,
                tags: &entry.tags,
                aliases: &entry.aliases,
            });
            let index = SearchIndex::new(items, self.namespace(Layer::Project));
            Search { entries, index }
        })
    }

    /// Finds the recipe of kind `kind` that `reference` names (see
    /// [`Reference`]), and returns its layer and key.
    ///
    /// # Errors
    ///
    /// Returns [`RecipeFileError::UnknownKind`] for an unregistered kind,
    /// [`RecipeFileError::BadReference`] for a reference that doesn't parse
    /// or names no layer's namespace, [`RecipeFileError::UnknownRecipe`]
    /// when the layers looked in lack the key, and
    /// [`RecipeFileError::Ambiguous`] when a bare key is in more than one
    /// layer.
    pub fn find(&self, kind: &str, reference: &str) -> Result<(Layer, String), RecipeFileError> {
        self.find_in(kind, reference, None, None)
    }

    /// Finds the recipe of kind `kind` that `reference` names as a file in
    /// layer `from` writes it, and returns its layer and key.
    ///
    /// A file sees its own layer first: a bare key that `from` has names
    /// that layer's recipe, and only a key `from` lacks is looked up in
    /// every layer, as [`find`](Self::find) does. A reference with a
    /// namespace names that layer whatever file wrote it.
    ///
    /// # Errors
    ///
    /// As for [`find`](Self::find).
    pub fn find_from(
        &self,
        kind: &str,
        reference: &str,
        from: Layer,
    ) -> Result<(Layer, String), RecipeFileError> {
        self.find_in(kind, reference, Some(from), None)
    }

    /// [`find`](Self::find) for a reference written in a file of layer
    /// `from`, if any. A bare key equal to `except` skips `from`, so a
    /// file's `base` never names the file itself.
    fn find_in(
        &self,
        kind: &str,
        reference: &str,
        from: Option<Layer>,
        except: Option<&str>,
    ) -> Result<(Layer, String), RecipeFileError> {
        let entry = self.kind_or_error(kind)?;
        let parsed = Reference::parse(reference)?;
        let has = |layer: &Layer| self.has(*layer, entry, parsed.key);

        // A bare key the writing file's own layer has.
        let skip_own = except == Some(parsed.key);
        if let (None, Some(layer)) = (parsed.namespace, from)
            && !skip_own
            && has(&layer)
        {
            return Ok((layer, parsed.key.to_owned()));
        }

        // The layers to look in: the one named, or all of them.
        let layers: Vec<Layer> = match parsed.namespace {
            None => Layer::ALL
                .into_iter()
                .filter(|&layer| !(skip_own && Some(layer) == from))
                .collect(),
            Some(namespace) => {
                let layer = Layer::ALL
                    .into_iter()
                    .find(|&layer| self.namespace(layer) == Some(namespace))
                    .ok_or_else(|| RecipeFileError::BadReference {
                        text: reference.to_owned(),
                        message: format!(
                            "no recipes have the namespace {namespace:?}; the namespaces are {}",
                            self.namespaces().join(", ")
                        ),
                    })?;
                vec![layer]
            }
        };

        // The layers that have the key.
        let found: Vec<Layer> = layers.into_iter().filter(has).collect();
        match found.as_slice() {
            [layer] => Ok((*layer, parsed.key.to_owned())),
            [] => Err(RecipeFileError::UnknownRecipe {
                kind: entry.kind.to_owned(),
                key: reference.to_owned(),
                known: self.known_references(entry.kind),
            }),
            _ => Err(RecipeFileError::Ambiguous {
                kind: entry.kind.to_owned(),
                key: reference.to_owned(),
                choices: found
                    .iter()
                    .map(|&layer| self.qualified(layer, parsed.key))
                    .collect(),
            }),
        }
    }

    /// Every layer's namespace, for messages.
    fn namespaces(&self) -> Vec<String> {
        Layer::ALL
            .iter()
            .filter_map(|&layer| self.namespace(layer))
            .map(str::to_owned)
            .collect()
    }

    /// The reference that names each recipe of kind `kind`: its bare key,
    /// or its namespace and key when another layer has the key too. In the
    /// order of [`entries`](Self::entries).
    fn known_references(&self, kind: &str) -> Vec<String> {
        let entries = self.entries(kind);
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for entry in &entries {
            *counts.entry(entry.key.as_str()).or_default() += 1;
        }
        entries
            .iter()
            .map(|entry| {
                if counts[entry.key.as_str()] > 1 {
                    self.qualified(entry.layer, &entry.key)
                } else {
                    entry.key.clone()
                }
            })
            .collect()
    }

    /// The full settings tree of the recipe of kind `kind` that `reference`
    /// names, in file form: every setting of its options as the recipe
    /// reads them, including those its base, or a short file's own reader,
    /// fills in. References to other recipes in it are written as their
    /// authors wrote them, never as links, except that references a
    /// built-in recipe wrote without a namespace get `builtin:` in front,
    /// so they keep naming built-in recipes.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`find`](Self::find) for the reference and for
    /// every `base` in the chain (an unknown base as
    /// [`RecipeFileError::UnknownBase`]), [`RecipeFileError::BaseCycle`]
    /// when the chain loops, and the errors of
    /// [`resolve`](Self::resolve) reading the recipe.
    pub fn settings(&self, kind: &str, reference: &str) -> Result<Value, RecipeFileError> {
        let (layer, key) = self.find(kind, reference)?;
        self.full(kind, layer, &key, &mut Vec::new(), Via::Start)
    }

    /// The settings tree of the recipe of kind `kind` that `reference`
    /// names, as its file gives them: its own settings laid over its base's
    /// full settings. Cheaper than [`settings`](Self::settings), for a quick
    /// look at a recipe's own settings, such as how many layers an Ecotope
    /// has.
    ///
    /// Unlike [`settings`](Self::settings), the references to other recipes
    /// in it are neither followed nor checked, so one may name no recipe at
    /// all, and the recipe's own settings aren't completed or checked by
    /// its type: a setting the file leaves out may be missing, and one may
    /// be invalid. Its `base` is still read in full. References a built-in
    /// recipe wrote without a namespace get `builtin:` in front.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`find`](Self::find) for the reference, and of
    /// reading its `base` chain as [`settings`](Self::settings) does.
    pub fn unlinked_settings(&self, kind: &str, reference: &str) -> Result<Value, RecipeFileError> {
        let (layer, key) = self.find(kind, reference)?;
        self.settings_of(kind, layer, &key, &mut Vec::new())
    }

    /// The full settings tree of `document`, a project file of kind `kind`
    /// named `key`, in file form as [`settings`](Self::settings) gives
    /// it: its settings laid over its base's full settings, read and
    /// checked. The document need not be in the library, such as one about
    /// to be saved.
    ///
    /// # Errors
    ///
    /// As for [`settings`](Self::settings), and the errors reading and
    /// checking the document's settings as the kind's options.
    pub fn document_settings(
        &self,
        kind: &str,
        key: &str,
        document: &Document,
    ) -> Result<Value, RecipeFileError> {
        let entry = self.kind_or_error(kind)?;
        let mut chain = Vec::new();
        let value = self.over_base(entry, Layer::Project, key, document, &mut chain)?;
        let mut full = self
            .complete(entry, value, &mut chain)
            .map_err(|error| error.at(entry.kind))?;
        restore_references(&mut full);
        Ok(full)
    }

    /// The full settings of the recipe `key` of kind `kind` in `layer`, in
    /// file form, reached as `via` from the recipes in `chain`.
    fn full(
        &self,
        kind: &str,
        layer: Layer,
        key: &str,
        chain: &mut Chain,
        via: Via,
    ) -> Result<Value, RecipeFileError> {
        let entry = self.kind_or_error(kind)?;
        let mut value = (entry.typed)(self, layer, key, chain, via)?;
        restore_references(&mut value);
        Ok(value)
    }

    /// `value`, settings of the kind `entry` describes in file form, with
    /// every reference linked, read and checked as the kind's options, and
    /// written back out.
    fn complete(
        &self,
        entry: &KindEntry,
        mut value: Value,
        chain: &mut Chain,
    ) -> Result<Value, RecipeFileError> {
        self.link_slots(entry.references.slots, &mut value, chain)?;
        (entry.check)(value)
    }

    /// Replaces each reference `slots` finds in `value` with a link to the
    /// full settings it names, with the slot's own changes laid over them.
    /// A reference inside another one is linked as part of it. Errors name
    /// the slot's path.
    fn link_slots(
        &self,
        slots: fn(&Value) -> Vec<ReferenceSlot>,
        value: &mut Value,
        chain: &mut Chain,
    ) -> Result<(), RecipeFileError> {
        let mut slots = slots(value);
        slots.sort_by_key(|slot| slot.path.matches('.').count());
        let mut linked: Vec<String> = Vec::new();
        for slot in slots {
            let inside = |outer: &String| {
                slot.path
                    .strip_prefix(outer.as_str())
                    .is_some_and(|rest| rest.starts_with('.'))
            };
            if linked.iter().any(inside) {
                continue;
            }
            let Some(authored) = setting_mut(value, &slot.path) else {
                continue;
            };
            let settings = self
                .slot_settings(&slot, authored, chain)
                .map_err(|error| error.at(&slot.path))?;
            *authored = link(authored.take(), settings);
            linked.push(slot.path);
        }
        Ok(())
    }

    /// The full settings `slot` names, as links in its kind's typed
    /// settings: the recipe's, or with the changes in `authored`, a map
    /// with a `base`, laid over them and checked again.
    fn slot_settings(
        &self,
        slot: &ReferenceSlot,
        authored: &Value,
        chain: &mut Chain,
    ) -> Result<Value, RecipeFileError> {
        let entry = self.kind_or_error(slot.kind)?;
        let (layer, key) = self.find_from(slot.kind, &slot.reference, Layer::Project)?;
        let changes = authored
            .as_object()
            .map(|map| {
                let mut map = map.clone();
                map.remove("base");
                map
            })
            .filter(|map| !map.is_empty());
        match changes {
            None => (entry.typed)(self, layer, &key, chain, Via::Reference),
            Some(changes) => {
                let mut value = self.full(slot.kind, layer, &key, chain, Via::Reference)?;
                merge(&mut value, Value::Object(changes));
                self.complete(entry, value, chain)
            }
        }
    }

    /// Links again the references in `value`, settings of a recipe of kind
    /// `kind` that hold links (see [`link`](super::link)), after an edit:
    /// a link replaced by a plain reference, or a link whose reference was
    /// changed while its settings were not, is linked to the settings its
    /// reference names now. References are read as a project file's are.
    ///
    /// # Errors
    ///
    /// Returns [`RecipeFileError::UnknownKind`] for an unregistered kind,
    /// and the errors of reading what a reference names, at the
    /// reference's path. `value` is unchanged then.
    pub fn relink(&self, kind: &str, value: &mut Value) -> Result<(), RecipeFileError> {
        let entry = self.kind_or_error(kind)?;
        let mut relinked = value.clone();
        restore_references(&mut relinked);
        self.link_slots(entry.references.slots, &mut relinked, &mut Vec::new())?;
        *value = relinked;
        Ok(())
    }

    /// The settings tree of the recipe `key` of kind `kind` in `layer`
    /// before it is read: its file's settings laid over its base's full
    /// settings, references as written, reached from the recipes in
    /// `chain`.
    fn settings_of(
        &self,
        kind: &str,
        layer: Layer,
        key: &str,
        chain: &mut Chain,
    ) -> Result<Value, RecipeFileError> {
        let entry = self.kind_or_error(kind)?;
        let unknown = || RecipeFileError::UnknownRecipe {
            kind: entry.kind.to_owned(),
            key: key.to_owned(),
            known: self.known_references(entry.kind),
        };
        match layer {
            Layer::BuiltIn => {
                let mut value = if self.code_backed(entry.kind) {
                    (entry.code_value)(key).ok_or_else(unknown)?
                } else {
                    let recipe = self.builtin.get(entry.kind, key).ok_or_else(unknown)?;
                    self.over_base(entry, Layer::BuiltIn, key, &recipe.document, chain)?
                };
                qualify_builtin_references(&entry.references, &mut value);
                Ok(value)
            }
            Layer::Project => {
                let recipe = self.project.get(entry.kind, key).ok_or_else(unknown)?;
                self.over_base(entry, Layer::Project, key, &recipe.document, chain)
            }
        }
    }

    /// `document`'s settings laid over its base's full settings, for the
    /// file `key` in `layer` of the kind `entry` describes, reached from
    /// the recipes in `chain`.
    fn over_base(
        &self,
        entry: &KindEntry,
        layer: Layer,
        key: &str,
        document: &Document,
        chain: &mut Chain,
    ) -> Result<Value, RecipeFileError> {
        // The base's full settings, or the defaults.
        let mut value = match &document.base {
            Some(base) => {
                let (layer, base) = self.find_base(entry.kind, base, layer, key)?;
                self.full(entry.kind, layer, &base, chain, Via::Base)?
            }
            None => (entry.default_value)(),
        };

        // This file's settings over them.
        if let Some(settings) = &document.settings {
            merge(&mut value, settings.clone());
        }
        Ok(value)
    }

    /// Finds the `base` of the file `key` in `layer`, as that file writes
    /// it, never the file itself. A project file looks in the project
    /// first; a built-in file looks only at built-in recipes. Reports an
    /// unknown key as [`RecipeFileError::UnknownBase`].
    fn find_base(
        &self,
        kind: &str,
        base: &str,
        layer: Layer,
        key: &str,
    ) -> Result<(Layer, String), RecipeFileError> {
        let found = match layer {
            Layer::Project => self.find_in(kind, base, Some(Layer::Project), Some(key)),
            Layer::BuiltIn => self.find_builtin_base(kind, base, key),
        };
        found.map_err(|error| match error {
            RecipeFileError::UnknownRecipe { key, known, .. } => {
                RecipeFileError::UnknownBase { key, known }
            }
            other => other,
        })
    }

    /// Finds the `base` of the built-in file `key`: a bare key or one with
    /// [`BUILTIN`] before it, naming another built-in recipe.
    fn find_builtin_base(
        &self,
        kind: &str,
        base: &str,
        key: &str,
    ) -> Result<(Layer, String), RecipeFileError> {
        let entry = self.kind_or_error(kind)?;
        let parsed = Reference::parse(base)?;
        if parsed
            .namespace
            .is_some_and(|namespace| namespace != BUILTIN)
        {
            return Err(RecipeFileError::BadReference {
                text: base.to_owned(),
                message: format!(
                    "a built-in recipe's base must be another built-in recipe: write a key, \
                     or {BUILTIN}: and a key"
                ),
            });
        }
        if parsed.key != key && self.has(Layer::BuiltIn, entry, parsed.key) {
            return Ok((Layer::BuiltIn, parsed.key.to_owned()));
        }
        let mut known: Vec<String> = self
            .builtin_entries(entry)
            .into_iter()
            .filter(|other| other.key != key)
            .map(|other| other.key)
            .collect();
        known.sort();
        Err(RecipeFileError::UnknownRecipe {
            kind: entry.kind.to_owned(),
            key: base.to_owned(),
            known,
        })
    }

    /// The text of the project recipe file `key` of kind `kind` for
    /// `document`, whose `settings` are the recipe's full settings in file
    /// form (as [`settings`](Self::settings) gives them, edited). Its
    /// `base` is read as that file would read it: the project first, but
    /// never the file itself.
    ///
    /// The file names the document's `base`, name, description, group,
    /// tags and aliases as given, and holds only the settings that differ from the base's
    /// full settings, or from the defaults without a base, in the order the
    /// settings are declared. The same document always gives the same text.
    /// Comments and layout of a file the text replaces are not kept.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`settings`](Self::settings) for the base.
    pub fn file_text(
        &self,
        kind: &str,
        key: &str,
        document: &Document,
    ) -> Result<String, RecipeFileError> {
        let entry = self.kind_or_error(kind)?;
        let base = match &document.base {
            Some(base) => {
                let (layer, base) = self.find_base(entry.kind, base, Layer::Project, key)?;
                self.full(entry.kind, layer, &base, &mut Vec::new(), Via::Start)?
            }
            None => (entry.default_value)(),
        };
        let differences = Document {
            settings: document
                .settings
                .as_ref()
                .and_then(|settings| diff(&base, settings)),
            ..document.clone()
        };
        Ok(differences.to_yaml(entry.kind))
    }

    /// The key of the built-in recipe that the recipe of kind `kind` named
    /// by `reference` is written over: the first built-in recipe its
    /// `base` chain reaches, and the recipe itself for a built-in one.
    /// `None` for a reference that names no single recipe, and for a
    /// project recipe whose chain ends without a built-in base or loops.
    #[must_use]
    pub fn builtin_root(&self, kind: &str, reference: &str) -> Option<String> {
        match self.find(kind, reference).ok()? {
            (Layer::BuiltIn, key) => Some(key),
            (Layer::Project, key) => {
                let document = &self.project.get(kind, &key)?.document;
                self.chain_root(kind, &key, document)
            }
        }
    }

    /// The key of the first built-in recipe in the `base` chain of
    /// `document`, the project file `key` of kind `kind`.
    fn chain_root(&self, kind: &str, key: &str, document: &Document) -> Option<String> {
        let mut file = key.to_owned();
        let mut base = document.base.clone();
        let mut steps = 0;
        while let Some(reference) = base {
            let (layer, found) = self
                .find_base(kind, &reference, Layer::Project, &file)
                .ok()?;
            match layer {
                Layer::BuiltIn => return Some(found),
                Layer::Project => {
                    base = self.project.get(kind, &found)?.document.base.clone();
                    file = found;
                }
            }
            // A loop is reported when the settings are laid; stop here.
            steps += 1;
            if steps > self.project.list.len() {
                return None;
            }
        }
        None
    }

    /// The `base` a new project file named `new_key` of kind `kind` writes
    /// to be written over the recipe `key` in `layer`: the bare key when
    /// that file would read it back as that recipe, and otherwise the key
    /// with its layer's namespace, such as `builtin:pine_small` when the
    /// project has its own `pine_small`.
    #[must_use]
    pub fn base_for(&self, kind: &str, new_key: &str, layer: Layer, key: &str) -> String {
        let target = Ok((layer, key.to_owned()));
        if self.find_in(kind, key, Some(Layer::Project), Some(new_key)) == target {
            return key.to_owned();
        }
        self.qualified(layer, key)
    }

    /// The recipe of type `P` that `reference` names (see [`Reference`]),
    /// read from its full settings through this library, with its base and
    /// the recipes it refers to found here too. The recipe's key never
    /// includes the namespace. [`find`](Self::find) gives its layer.
    ///
    /// Each reference in its settings (see [`References`]) is read as a
    /// [`link`](super::link): the reference as written, beside the full
    /// settings it names with the reference's own changes laid over them,
    /// so the recipe can be drawn, and written back to a file, without a
    /// library.
    ///
    /// The library remembers the recipe: asking again gives the same `Arc`
    /// until the library changes. Errors are not remembered.
    ///
    /// A recipe takes the fields its type inherits from a base (see
    /// [`catalogue!`](crate::catalogue)'s `inherit`) from the code
    /// catalogue's recipe at the root of its `base` chain, and has their
    /// defaults when the chain reaches none.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`settings`](Self::settings), the errors of
    /// reading the recipes it refers to (at the referring setting's path),
    /// [`RecipeFileError::ReferenceCycle`] when they lead back to a recipe
    /// being read, and the errors of reading and checking its options, as
    /// [`read`](crate::recipe::read) does.
    pub fn resolve<P: Recipe>(&self, reference: &str) -> Result<Arc<P>, RecipeFileError> {
        let found = self.find(P::KIND, reference)?;
        self.resolve_found(found, &mut Vec::new(), Via::Start)
    }

    /// [`resolve`](Self::resolve) for a reference written in a file of
    /// layer `from`, which sees its own layer first (see
    /// [`find_from`](Self::find_from)).
    ///
    /// # Errors
    ///
    /// As for [`resolve`](Self::resolve).
    pub fn resolve_from<P: Recipe>(
        &self,
        reference: &str,
        from: Layer,
    ) -> Result<Arc<P>, RecipeFileError> {
        let found = self.find_from(P::KIND, reference, from)?;
        self.resolve_found(found, &mut Vec::new(), Via::Start)
    }

    /// The recipe of type `P` found as `(layer, key)`, reached as `via`
    /// from the recipes in `chain`: the one read before, or one read now
    /// and remembered.
    fn resolve_found<P: Recipe>(
        &self,
        (layer, key): (Layer, String),
        chain: &mut Chain,
        via: Via,
    ) -> Result<Arc<P>, RecipeFileError> {
        let remembered = |recipes: &HashMap<_, Remembered>, name| {
            recipes
                .get(name)
                .and_then(|recipe| Arc::clone(recipe).downcast::<P>().ok())
        };
        let name = (TypeId::of::<P>(), layer, key);
        let recipes = || {
            self.memory
                .recipes
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
        };
        if let Some(recipe) = remembered(&recipes(), &name) {
            return Ok(recipe);
        }

        // Read it without the lock, since reading resolves the recipes it
        // refers to; keep the first copy if another thread read it too.
        let recipe = Arc::new(self.read_found::<P>(layer, &name.2, chain, via)?);
        let mut recipes = recipes();
        if let Some(first) = remembered(&recipes, &name) {
            return Ok(first);
        }
        recipes.insert(name, Arc::clone(&recipe) as Remembered);
        Ok(recipe)
    }

    /// Reads the recipe of type `P` found as `(layer, key)`, reached as
    /// `via` from the recipes in `chain`. A recipe already in `chain`
    /// closes a loop: [`RecipeFileError::BaseCycle`] when only bases lead
    /// back to it, and [`RecipeFileError::ReferenceCycle`] otherwise.
    fn read_found<P: Recipe>(
        &self,
        layer: Layer,
        key: &str,
        chain: &mut Chain,
        via: Via,
    ) -> Result<P, RecipeFileError> {
        let same = |(kind, l, k, _): &(&str, Layer, String, Via)| {
            *kind == P::KIND && *l == layer && k == key
        };
        if let Some(start) = chain.iter().position(same) {
            return Err(cycle(&chain[start..], P::KIND, key, via));
        }
        chain.push((P::KIND, layer, key.to_owned(), via));
        let read = self.read_in_chain::<P>(layer, key, chain);
        chain.pop();
        read
    }

    /// Reads the recipe of type `P` found as `(layer, key)`, the last of
    /// the recipes in `chain`.
    fn read_in_chain<P: Recipe>(
        &self,
        layer: Layer,
        key: &str,
        chain: &mut Chain,
    ) -> Result<P, RecipeFileError> {
        let key = key.to_owned();
        let value = self.settings_of(P::KIND, layer, &key, chain)?;
        let (meta, base) = match layer {
            Layer::BuiltIn if self.code_backed(P::KIND) => {
                let recipe = P::named(&key).expect("settings_of found the code recipe");
                (code_meta(recipe), Some(recipe))
            }
            Layer::BuiltIn => {
                let recipe = self.builtin.get(P::KIND, &key);
                let document = &recipe.expect("settings_of found the file").document;
                (RecipeMeta::from_document(&key, document), None)
            }
            Layer::Project => {
                let recipe = self.project.get(P::KIND, &key);
                let document = &recipe.expect("settings_of found the file").document;
                let meta = RecipeMeta::from_document(&key, document);
                (meta, self.root_builtin::<P>(&key, document))
            }
        };
        self.finish(value, meta, base, chain)
    }

    /// Reads a recipe of type `P` from the text of a file, like
    /// [`read`](crate::recipe::read), but with its `base` and the recipes
    /// it refers to looked up in this library as a project file's are.
    /// `key` is the recipe's key; the file need not be in the library.
    ///
    /// # Errors
    ///
    /// As for [`resolve`](Self::resolve), and errors splitting the text as
    /// [`Document::parse`] gives them.
    pub fn read<P: Recipe>(&self, key: &str, text: &str) -> Result<P, RecipeFileError> {
        let document = Document::parse(P::KIND, text)?;
        let entry = self.kind_or_error(P::KIND)?;
        let mut chain = Vec::new();
        let value = self.over_base(entry, Layer::Project, key, &document, &mut chain)?;
        let meta = RecipeMeta::from_document(key, &document);
        self.finish(
            value,
            meta,
            self.root_builtin::<P>(key, &document),
            &mut chain,
        )
    }

    /// The recipe of type `P` with the full settings `value`, its name
    /// parts and the code catalogue's recipe it inherits fields from, read
    /// from the recipes in `chain`.
    fn finish<P: Recipe>(
        &self,
        mut value: Value,
        meta: RecipeMeta,
        base: Option<&'static P>,
        chain: &mut Chain,
    ) -> Result<P, RecipeFileError> {
        // References replaced by links to what they name.
        self.link_slots(P::references().slots, &mut value, chain)
            .map_err(|error| error.at(P::KIND))?;

        // Read and check the options.
        let options: P::Options = from_value(value, P::KIND)?;
        P::check(&options).map_err(|message| RecipeFileError::Invalid { message })?;
        Ok(P::from_parts(meta, options, base))
    }

    /// Every recipe that uses the recipe `key` of kind `kind` in `layer`
    /// directly: as its `base`, or by a reference in its settings. Project
    /// recipes come first.
    ///
    /// A recipe's references are those in its full settings, so references
    /// it takes from its base count as its own, read in the namespace of
    /// the file that wrote them. Built-in recipes never use project
    /// recipes. A reference that names no single recipe, and a recipe
    /// whose settings can't be laid, are skipped.
    #[must_use]
    pub fn used_by(&self, kind: &str, layer: Layer, key: &str) -> Vec<Use> {
        let target = Some((layer, key.to_owned()));
        let mut uses = Vec::new();

        // How the recipe `user` of the kind `entry` describes, in
        // `user_layer`, uses the target: as its base, then by each
        // reference in its settings that `names` accepts.
        let mut uses_in =
            |entry: &KindEntry, user_layer: Layer, user: &str, names: &dyn Fn(&str) -> bool| {
                let file = match user_layer {
                    Layer::Project => self.project.get(entry.kind, user),
                    Layer::BuiltIn => self.builtin.get(entry.kind, user),
                };
                let base = file.and_then(|file| file.document.base.as_deref());
                let base_is_it = entry.kind == kind
                    && base.is_some_and(|base| {
                        self.find_base(kind, base, user_layer, user).ok() == target
                    });
                if base_is_it {
                    uses.push(Use {
                        layer: user_layer,
                        kind: entry.kind,
                        key: user.to_owned(),
                        path: None,
                    });
                }
                let Ok(settings) = self.settings_of(entry.kind, user_layer, user, &mut Vec::new())
                else {
                    return;
                };
                for slot in (entry.references.slots)(&settings) {
                    if slot.kind == kind && names(&slot.reference) {
                        uses.push(Use {
                            layer: user_layer,
                            kind: entry.kind,
                            key: user.to_owned(),
                            path: Some(slot.path),
                        });
                    }
                }
            };

        // Project recipes, reading references as a project file does.
        let names_in_project =
            |reference: &str| self.find_from(kind, reference, Layer::Project).ok() == target;
        for recipe in &self.project.list {
            if let Some(entry) = self.kind(recipe.kind) {
                uses_in(entry, Layer::Project, &recipe.key, &names_in_project);
            }
        }

        // Built-in recipes use only built-in recipes, with or without the
        // namespace.
        if layer == Layer::BuiltIn && self.has_builtin(kind, key) {
            let names_builtin = |reference: &str| {
                Reference::parse(reference).is_ok_and(|reference| {
                    reference.key == key
                        && reference
                            .namespace
                            .is_none_or(|namespace| namespace == BUILTIN)
                })
            };
            for entry in self.kinds.iter() {
                for builtin in self.builtin_keys(entry) {
                    uses_in(entry, Layer::BuiltIn, &builtin, &names_builtin);
                }
            }
        }
        uses
    }
}

/// Built-in recipes of kinds without a folder of built-in assets, taken
/// from each recipe type's code catalogue. Everything that reads a code
/// catalogue is here.
impl Library {
    /// Whether `kind`'s built-in recipes come from its code catalogue.
    fn code_backed(&self, kind: &str) -> bool {
        !self.builtin_kinds.contains(kind)
    }

    /// The keys of the built-in recipes of the kind `entry` describes.
    fn builtin_keys(&self, entry: &KindEntry) -> Vec<String> {
        if self.code_backed(entry.kind) {
            return (entry.code_entries)()
                .into_iter()
                .map(|entry| entry.key)
                .collect();
        }
        self.builtin
            .of_kind(entry.kind)
            .map(|recipe| recipe.key.clone())
            .collect()
    }

    /// The code catalogue's recipe at the root of the `base` chain of
    /// `document`, the project file `key`, if the chain ends in one.
    fn root_builtin<P: Recipe>(&self, key: &str, document: &Document) -> Option<&'static P> {
        if !self.code_backed(P::KIND) {
            return None;
        }
        P::named(&self.chain_root(P::KIND, key, document)?)
    }
}

/// The recipes of `P`'s code catalogue, as library entries.
fn code_entries<P: Recipe>() -> Vec<Entry> {
    P::all()
        .map(|recipe| {
            let meta = code_meta(recipe);
            Entry {
                layer: Layer::BuiltIn,
                kind: P::KIND,
                key: meta.key,
                name: meta.name,
                description: meta.description,
                group: meta.group,
                base: None,
                tags: meta.tags,
                aliases: meta.aliases,
            }
        })
        .collect()
}

/// The settings tree of the recipe `key` of `P`'s code catalogue, as a
/// file writes them.
fn code_value<P: Recipe>(key: &str) -> Option<Value> {
    P::named(key).map(|recipe| {
        let mut value = to_value(recipe.options());
        restore_references(&mut value);
        value
    })
}

/// The name parts of `recipe`, from a code catalogue.
fn code_meta<P: Recipe>(recipe: &P) -> RecipeMeta {
    RecipeMeta {
        key: recipe.key().to_owned(),
        name: recipe.name().to_owned(),
        description: recipe.description().to_owned(),
        group: recipe.group().to_owned(),
        ..RecipeMeta::default()
    }
}

/// Where the file of the project recipe `key` of kind `kind` goes, in a
/// project's `recipes` folder: `recipes/<kind>/<key>.<kind>.yml`.
#[must_use]
pub fn recipe_path(recipes: &Path, kind: &str, key: &str) -> PathBuf {
    recipes.join(kind).join(format!("{key}.{kind}.yml"))
}
