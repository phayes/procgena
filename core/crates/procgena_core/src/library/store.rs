//! The library itself: the built-in recipes and a project's recipes,
//! looked up together by key.

use std::fmt;
use std::io;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;

use super::folder::scan_recipes;
use super::reference::qualify_builtin_references;
use super::{BUILTIN, Layer, Problem, Reference, References, check_namespace};
use crate::ChildKey;
use crate::recipe::{
    Document, Recipe, RecipeFileError, RecipeMeta, diff, from_value, merge, to_value,
};

/// A recipe found in a [`Library`]: a built-in one, or one read from a
/// project file. Use it as a `&P`.
#[derive(Debug)]
pub enum RecipeRef<P: 'static> {
    /// A built-in recipe.
    BuiltIn(&'static P),
    /// A recipe read from a project file.
    Owned(Arc<P>),
}

impl<P> RecipeRef<P> {
    /// The layer the recipe comes from.
    #[must_use]
    pub fn layer(&self) -> Layer {
        match self {
            Self::BuiltIn(_) => Layer::BuiltIn,
            Self::Owned(_) => Layer::Project,
        }
    }
}

impl<P> Clone for RecipeRef<P> {
    fn clone(&self) -> Self {
        match self {
            Self::BuiltIn(recipe) => Self::BuiltIn(recipe),
            Self::Owned(recipe) => Self::Owned(Arc::clone(recipe)),
        }
    }
}

impl<P> Deref for RecipeRef<P> {
    type Target = P;

    fn deref(&self) -> &P {
        match self {
            Self::BuiltIn(recipe) => recipe,
            Self::Owned(recipe) => recipe,
        }
    }
}

/// One recipe as the library lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The layer it comes from.
    pub layer: Layer,
    /// Its key.
    pub key: String,
    /// Its display name.
    pub name: String,
    /// What it looks like, or empty.
    pub description: String,
    /// The group it is listed under.
    pub group: String,
    /// The reference to its base recipe, as its file writes it. `None` for
    /// built-in recipes and files without a base.
    pub base: Option<String>,
    /// Words to find it by, from its own file. Empty for built-in recipes.
    pub tags: Vec<String>,
    /// Other names to find it by, from its own file. Empty for built-in
    /// recipes.
    pub aliases: Vec<String>,
}

/// A recipe file in a library's project layer.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectRecipe {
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

/// What the library knows about one kind of recipe.
#[derive(Clone, Copy)]
struct KindEntry {
    kind: &'static str,
    builtin_entries: fn() -> Vec<Entry>,
    builtin_value: fn(&str) -> Option<Value>,
    default_value: fn() -> Value,
    references: References,
}

/// The built-in recipes of `P`, as library entries.
fn builtin_entries<P: Recipe>() -> Vec<Entry> {
    P::all()
        .map(|recipe| Entry {
            layer: Layer::BuiltIn,
            key: recipe.key().to_owned(),
            name: recipe.name().to_owned(),
            description: recipe.description().to_owned(),
            group: recipe.group().to_owned(),
            base: None,
            tags: Vec::new(),
            aliases: Vec::new(),
        })
        .collect()
}

/// The settings tree of the built-in recipe `key` of `P`.
fn builtin_value<P: Recipe>(key: &str) -> Option<Value> {
    P::named(key).map(|recipe| to_value(recipe.options()))
}

/// The settings tree of `P`'s default options.
fn default_value<P: Recipe>() -> Value {
    to_value(&P::Options::default())
}

/// The built-in recipes of every registered kind, and one project's recipe
/// files over them, looked up by kind and key.
///
/// Register each recipe type with [`register`](Self::register), then add a
/// project with [`load_folder`](Self::load_folder) or
/// [`add`](Self::add). Project recipes may name other project recipes as
/// their `base`, and refer to them from their settings. Built-in recipes
/// only ever refer to built-in recipes.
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
#[derive(Default)]
pub struct Library {
    kinds: Vec<KindEntry>,
    namespace: Option<String>,
    project: Vec<ProjectRecipe>,
    load_problems: Vec<Problem>,
}

impl fmt::Debug for Library {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Library")
            .field("kinds", &self.kinds().collect::<Vec<_>>())
            .field("namespace", &self.namespace)
            .field("project", &self.project)
            .field("load_problems", &self.load_problems)
            .finish()
    }
}

impl Library {
    /// A library with no kinds and no project.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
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

    /// Adds the recipe type `P`, with its built-in recipes.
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
        self.kinds.push(KindEntry {
            kind: P::KIND,
            builtin_entries: builtin_entries::<P>,
            builtin_value: builtin_value::<P>,
            default_value: default_value::<P>,
            references: P::references(),
        });
        self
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
    pub fn add_recipe(&mut self, recipe: ProjectRecipe) -> Result<(), Problem> {
        if self.kind(recipe.kind).is_none() {
            return Err(Problem::UnknownKind {
                path: recipe.path.unwrap_or_else(|| PathBuf::from(recipe.kind)),
            });
        }
        if let Err(error) = ChildKey::new(recipe.key.as_str()) {
            return Err(Problem::BadKey {
                path: recipe.path,
                key: recipe.key,
                error,
            });
        }
        self.insert(recipe);
        Ok(())
    }

    /// Splits the text of a recipe file into a project recipe, checking
    /// its kind and key.
    fn parse_file(
        &self,
        kind: &str,
        key: &str,
        text: &str,
        path: Option<PathBuf>,
    ) -> Result<ProjectRecipe, Problem> {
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
        Ok(ProjectRecipe {
            kind,
            key: key.to_owned(),
            path,
            document,
        })
    }

    /// Adds a recipe to the project layer, replacing one of the same kind
    /// and key.
    fn insert(&mut self, recipe: ProjectRecipe) {
        match self
            .project
            .iter_mut()
            .find(|old| old.kind == recipe.kind && old.key == recipe.key)
        {
            Some(old) => *old = recipe,
            None => self.project.push(recipe),
        }
    }

    /// Removes the project recipe `key` of kind `kind`, and returns it.
    pub fn remove(&mut self, kind: &str, key: &str) -> Option<ProjectRecipe> {
        let index = self
            .project
            .iter()
            .position(|recipe| recipe.kind == kind && recipe.key == key)?;
        Some(self.project.remove(index))
    }

    /// Replaces the project layer with the recipe files in `recipes`, a
    /// project's `recipes` folder.
    ///
    /// Files are read from `recipes/<kind>/<key>.<kind>.yml`. A file or
    /// folder that can't be read, or doesn't fit that layout, is listed in
    /// [`problems`](Self::problems) and skipped. `.DS_Store`, `Thumbs.db`,
    /// `__MACOSX` and other names starting with a dot are ignored. A
    /// missing folder gives an empty project.
    ///
    /// # Errors
    ///
    /// Returns the error reading `recipes` itself; the project layer is
    /// empty then.
    pub fn load_folder(&mut self, recipes: &Path) -> io::Result<()> {
        self.project.clear();
        self.load_problems.clear();

        // Read the folder, then add each file that fits the layout.
        let kinds: Vec<&'static str> = self.kinds().collect();
        let scan = scan_recipes(recipes, &kinds)?;
        let mut problems = scan.problems;
        for file in scan.files {
            if let Err(problem) = self.add(file.kind, &file.key, &file.text, Some(file.path)) {
                problems.push(problem);
            }
        }

        // List the problems in the order the folder is laid out.
        problems.sort_by(|a, b| a.path().cmp(&b.path()));
        self.load_problems = problems;
        Ok(())
    }

    /// The project layer's recipes, in the order added.
    #[must_use]
    pub fn project(&self) -> &[ProjectRecipe] {
        &self.project
    }

    /// The project recipe `key` of kind `kind`, if any.
    #[must_use]
    pub fn project_recipe(&self, kind: &str, key: &str) -> Option<&ProjectRecipe> {
        self.project
            .iter()
            .find(|recipe| recipe.kind == kind && recipe.key == key)
    }

    /// What is wrong with the project: the problems found by the last
    /// [`load_folder`](Self::load_folder), listed by path, then every key
    /// that a project recipe shares with a built-in one.
    #[must_use]
    pub fn problems(&self) -> Vec<Problem> {
        let mut problems = self.load_problems.clone();
        for recipe in &self.project {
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

    fn has_builtin(&self, kind: &str, key: &str) -> bool {
        self.kind(kind)
            .is_some_and(|entry| (entry.builtin_value)(key).is_some())
    }

    /// Every recipe of kind `kind`: the project's, in the order added, then
    /// the built-in ones in catalogue order. Empty for an unregistered
    /// kind.
    ///
    /// A project recipe whose file has no `name` is listed by its key, and
    /// one with no `group` under [`FILE_GROUP`](crate::recipe::FILE_GROUP).
    #[must_use]
    pub fn entries(&self, kind: &str) -> Vec<Entry> {
        let Some(entry) = self.kind(kind) else {
            return Vec::new();
        };
        let mut entries: Vec<Entry> = self
            .project
            .iter()
            .filter(|recipe| recipe.kind == kind)
            .map(|recipe| {
                let meta = RecipeMeta::from_document(&recipe.key, &recipe.document);
                Entry {
                    layer: Layer::Project,
                    key: meta.key,
                    name: meta.name,
                    description: meta.description,
                    group: meta.group,
                    base: recipe.document.base.clone(),
                    tags: meta.tags,
                    aliases: meta.aliases,
                }
            })
            .collect();
        entries.extend((entry.builtin_entries)());
        entries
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
        let has = |layer: &Layer| match layer {
            Layer::Project => self.project_recipe(kind, parsed.key).is_some(),
            Layer::BuiltIn => (entry.builtin_value)(parsed.key).is_some(),
        };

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
    /// or its namespace and key when another layer has the key too.
    /// Project recipes come first.
    fn known_references(&self, kind: &str) -> Vec<String> {
        let entries = self.entries(kind);
        entries
            .iter()
            .map(|entry| {
                let shared = entries
                    .iter()
                    .filter(|other| other.key == entry.key)
                    .count()
                    > 1;
                if shared {
                    self.qualified(entry.layer, &entry.key)
                } else {
                    entry.key.clone()
                }
            })
            .collect()
    }

    /// The full settings tree of the recipe of kind `kind` that `reference`
    /// names, in file form: its file's settings laid over its base's, down
    /// to a built-in recipe or the defaults. References to other recipes in
    /// it are kept as written, except that references a built-in recipe
    /// wrote without a namespace get `builtin:` in front, so they keep
    /// naming built-in recipes.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`find`](Self::find) for the reference and for
    /// every `base` in the chain (an unknown base as
    /// [`RecipeFileError::UnknownBase`]), and
    /// [`RecipeFileError::BaseCycle`] when the chain loops.
    pub fn settings(&self, kind: &str, reference: &str) -> Result<Value, RecipeFileError> {
        let (layer, key) = self.find(kind, reference)?;
        self.settings_of(kind, layer, &key, &mut Vec::new())
    }

    /// The full settings tree of `document`, a file of kind `kind` named
    /// `key`, laid over its base through this library the way
    /// [`settings`](Self::settings) does. The document need not be in the
    /// library, such as one about to be saved.
    ///
    /// # Errors
    ///
    /// As for [`settings`](Self::settings).
    pub fn document_settings(
        &self,
        kind: &str,
        key: &str,
        document: &Document,
    ) -> Result<Value, RecipeFileError> {
        self.over_base(kind, key, document, &mut Vec::new())
    }

    fn settings_of(
        &self,
        kind: &str,
        layer: Layer,
        key: &str,
        chain: &mut Vec<String>,
    ) -> Result<Value, RecipeFileError> {
        let entry = self.kind_or_error(kind)?;
        match layer {
            Layer::BuiltIn => {
                let mut value =
                    (entry.builtin_value)(key).ok_or_else(|| RecipeFileError::UnknownRecipe {
                        kind: entry.kind.to_owned(),
                        key: key.to_owned(),
                        known: self.known_references(entry.kind),
                    })?;
                qualify_builtin_references(&entry.references, &mut value);
                Ok(value)
            }
            Layer::Project => {
                let recipe = self.project_recipe(kind, key).ok_or_else(|| {
                    RecipeFileError::UnknownRecipe {
                        kind: entry.kind.to_owned(),
                        key: key.to_owned(),
                        known: self.known_references(entry.kind),
                    }
                })?;
                self.over_base(kind, key, &recipe.document, chain)
            }
        }
    }

    /// `document`'s settings laid over its base's full settings, with the
    /// keys of the project recipes being laid in `chain`.
    fn over_base(
        &self,
        kind: &str,
        key: &str,
        document: &Document,
        chain: &mut Vec<String>,
    ) -> Result<Value, RecipeFileError> {
        let entry = self.kind_or_error(kind)?;

        // A key already being laid closes a loop.
        if chain.iter().any(|seen| seen == key) {
            let mut keys = chain.clone();
            keys.push(key.to_owned());
            return Err(RecipeFileError::BaseCycle {
                kind: entry.kind.to_owned(),
                keys,
            });
        }

        // The base's settings, or the defaults.
        chain.push(key.to_owned());
        let base = match &document.base {
            Some(base) => self
                .find_base(entry.kind, base, key)
                .and_then(|(layer, base)| self.settings_of(entry.kind, layer, &base, chain)),
            None => Ok((entry.default_value)()),
        };
        chain.pop();
        let mut value = base?;

        // This file's settings over them.
        if let Some(settings) = &document.settings {
            merge(&mut value, settings.clone());
        }
        Ok(value)
    }

    /// Finds the `base` of the project file `key`, as that file writes it:
    /// the project first, but never the file itself. Reports an unknown
    /// key as [`RecipeFileError::UnknownBase`].
    fn find_base(
        &self,
        kind: &str,
        base: &str,
        key: &str,
    ) -> Result<(Layer, String), RecipeFileError> {
        self.find_in(kind, base, Some(Layer::Project), Some(key))
            .map_err(|error| match error {
                RecipeFileError::UnknownRecipe { key, known, .. } => {
                    RecipeFileError::UnknownBase { key, known }
                }
                other => other,
            })
    }

    /// The text of the project recipe file `key` of kind `kind` for
    /// `document`, whose `settings` are the recipe's full settings in file
    /// form (as [`settings`](Self::settings) gives them, edited). Its
    /// `base` is read as that file would read it: the project first, but
    /// never the file itself.
    ///
    /// The file names the document's `base`, name, description and group
    /// as given, and holds only the settings that differ from the base's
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
                let (layer, base) = self.find_base(entry.kind, base, key)?;
                self.settings_of(entry.kind, layer, &base, &mut Vec::new())?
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

    /// The built-in recipe at the root of the `base` chain of `document`,
    /// the project file `key`, if the chain ends in one.
    fn root_builtin<P: Recipe>(&self, key: &str, document: &Document) -> Option<&'static P> {
        P::named(&self.chain_root(P::KIND, key, document)?)
    }

    /// The key of the built-in recipe that the recipe of kind `kind` named
    /// by `reference` is written over, through its whole `base` chain: the
    /// recipe itself for a built-in one. `None` for a reference that names
    /// no single recipe, and for a project recipe whose chain ends without
    /// a built-in base or loops.
    #[must_use]
    pub fn builtin_root(&self, kind: &str, reference: &str) -> Option<String> {
        match self.find(kind, reference).ok()? {
            (Layer::BuiltIn, key) => Some(key),
            (Layer::Project, key) => {
                let document = &self.project_recipe(kind, &key)?.document;
                self.chain_root(kind, &key, document)
            }
        }
    }

    /// The key of the built-in recipe at the root of the `base` chain of
    /// `document`, the project file `key` of kind `kind`.
    fn chain_root(&self, kind: &str, key: &str, document: &Document) -> Option<String> {
        let mut file = key.to_owned();
        let mut base = document.base.clone();
        let mut steps = 0;
        while let Some(reference) = base {
            let (layer, found) = self.find_base(kind, &reference, &file).ok()?;
            match layer {
                Layer::BuiltIn => return Some(found),
                Layer::Project => {
                    base = self.project_recipe(kind, &found)?.document.base.clone();
                    file = found;
                }
            }
            // A loop is reported when the settings are laid; stop here.
            steps += 1;
            if steps > self.project.len() {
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

    /// The recipe of type `P` that `reference` names (see [`Reference`]):
    /// a built-in recipe as it is, or a project recipe read from its file
    /// through this library, with its base and the recipes it refers to
    /// found here too. The recipe's key never includes the namespace.
    ///
    /// A project recipe takes the fields its type inherits from a base
    /// (see [`catalogue!`](crate::catalogue)'s `inherit`) from the built-in
    /// recipe at the root of its `base` chain.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`settings`](Self::settings), the errors of
    /// expanding the recipes it refers to, and the errors of reading and
    /// checking its options, as [`read`](crate::recipe::read) does.
    pub fn resolve<P: Recipe>(&self, reference: &str) -> Result<RecipeRef<P>, RecipeFileError> {
        let found = self.find(P::KIND, reference)?;
        self.resolve_found(found)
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
    ) -> Result<RecipeRef<P>, RecipeFileError> {
        let found = self.find_from(P::KIND, reference, from)?;
        self.resolve_found(found)
    }

    /// The recipe of type `P` found as `(layer, key)`.
    fn resolve_found<P: Recipe>(
        &self,
        (layer, key): (Layer, String),
    ) -> Result<RecipeRef<P>, RecipeFileError> {
        match layer {
            Layer::BuiltIn => P::named(&key).map(RecipeRef::BuiltIn).ok_or_else(|| {
                RecipeFileError::UnknownRecipe {
                    kind: P::KIND.to_owned(),
                    key: key.clone(),
                    known: self.known_references(P::KIND),
                }
            }),
            Layer::Project => {
                let recipe = self
                    .project_recipe(P::KIND, &key)
                    .expect("find found the project recipe");
                self.build::<P>(&key, &recipe.document)
                    .map(|recipe| RecipeRef::Owned(Arc::new(recipe)))
            }
        }
    }

    /// Reads a recipe of type `P` from the text of a file, like
    /// [`read`](crate::recipe::read), but with its `base` and the recipes it refers
    /// to looked up in this library. `key` is the recipe's key; the file
    /// need not be in the library.
    ///
    /// # Errors
    ///
    /// As for [`resolve`](Self::resolve), and errors splitting the text as
    /// [`Document::parse`] gives them.
    pub fn read<P: Recipe>(&self, key: &str, text: &str) -> Result<P, RecipeFileError> {
        let document = Document::parse(P::KIND, text)?;
        self.build(key, &document)
    }

    /// The options of a file of type `P` named `key` holding `document`,
    /// with its base and references found in this library.
    fn build<P: Recipe>(&self, key: &str, document: &Document) -> Result<P, RecipeFileError> {
        // The full settings, with references replaced by what they name.
        let mut value = self.document_settings(P::KIND, key, document)?;
        (P::references().expand)(&mut value, self).map_err(|error| error.at(P::KIND))?;

        // Read and check the options.
        let options: P::Options = from_value(value, P::KIND)?;
        P::check(&options).map_err(|message| RecipeFileError::Invalid { message })?;
        let meta = RecipeMeta::from_document(key, document);
        Ok(P::from_parts(
            meta,
            options,
            self.root_builtin::<P>(key, document),
        ))
    }

    /// Every recipe that uses the recipe `key` of kind `kind` in `layer`
    /// directly: as its `base`, or by a reference in its settings.
    ///
    /// A recipe's references are those in its full settings, so references
    /// it takes from its base count as its own, read in the namespace of
    /// the file that wrote them. Built-in recipes never use project
    /// recipes. A reference that names no single recipe, and a project
    /// recipe whose settings can't be laid, are skipped.
    #[must_use]
    pub fn used_by(&self, kind: &str, layer: Layer, key: &str) -> Vec<Use> {
        let target = Some((layer, key.to_owned()));
        let names =
            |reference: &str| self.find_from(kind, reference, Layer::Project).ok() == target;
        let mut uses = Vec::new();

        // Project recipes: their base, then the references in their settings.
        for recipe in &self.project {
            let base_is_it = || {
                recipe
                    .document
                    .base
                    .as_deref()
                    .is_some_and(|base| self.find_base(kind, base, &recipe.key).ok() == target)
            };
            if recipe.kind == kind && base_is_it() {
                uses.push(Use {
                    layer: Layer::Project,
                    kind: recipe.kind,
                    key: recipe.key.clone(),
                    path: None,
                });
            }
            let Some(entry) = self.kind(recipe.kind) else {
                continue;
            };
            let Ok(settings) =
                self.settings_of(recipe.kind, Layer::Project, &recipe.key, &mut Vec::new())
            else {
                continue;
            };
            for slot in (entry.references.slots)(&settings) {
                if slot.kind == kind && names(&slot.reference) {
                    uses.push(Use {
                        layer: Layer::Project,
                        kind: recipe.kind,
                        key: recipe.key.clone(),
                        path: Some(slot.path),
                    });
                }
            }
        }

        // Built-in recipes refer only to built-in recipes, with or without
        // the namespace.
        if layer == Layer::BuiltIn && self.has_builtin(kind, key) {
            for entry in &self.kinds {
                for builtin in (entry.builtin_entries)() {
                    let Some(settings) = (entry.builtin_value)(&builtin.key) else {
                        continue;
                    };
                    for slot in (entry.references.slots)(&settings) {
                        let parsed = Reference::parse(&slot.reference).ok();
                        let names_it = parsed.is_some_and(|reference| {
                            reference.key == key
                                && reference
                                    .namespace
                                    .is_none_or(|namespace| namespace == BUILTIN)
                        });
                        if slot.kind == kind && names_it {
                            uses.push(Use {
                                layer: Layer::BuiltIn,
                                kind: entry.kind,
                                key: builtin.key.clone(),
                                path: Some(slot.path),
                            });
                        }
                    }
                }
            }
        }
        uses
    }
}

/// Where the file of the project recipe `key` of kind `kind` goes, in a
/// project's `recipes` folder: `recipes/<kind>/<key>.<kind>.yml`.
#[must_use]
pub fn recipe_path(recipes: &Path, kind: &str, key: &str) -> PathBuf {
    recipes.join(kind).join(format!("{key}.{kind}.yml"))
}
