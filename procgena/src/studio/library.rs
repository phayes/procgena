//! Per-recipe drafts. View and lighting state never enter the history.
//!
//! Studio lists the library's recipes as they are, and reads a recipe in
//! full, as a [`Draft`], only when it is opened.
use super::project::Project;
use crate::preview::SavedPicture;
use crate::recipes::{Biomes, RecipeId, builtin_library, resolve, validate};
use procgena_biome::BiomeRecipe;
use procgena_core::DEFAULT_BASE_SEED;
use procgena_core::derived::DerivedStore;
use procgena_core::library::{
    Entry, Layer, Library as CoreLibrary, Query, SearchIndex, Searchable, link_parts,
    restore_references,
};
use procgena_core::recipe::Document;
use procgena_core::recipe::{diff, merge};
use procgena_gpu::Specimen;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// The group of the built-in recipes in the Studio collection.
pub const STUDIO_GROUP: &str = "Studio";

/// The recipe Studio opens first, when it is in the library.
const FIRST: (&str, &str) = ("flora", "tg_english_oak_full");

/// A change that can be undone or made again.
struct Step<T> {
    /// When the change was first made. Later changes have larger numbers,
    /// whether they changed a draft or the project.
    made: u64,
    /// What to go back to: the value before the change if it can be undone,
    /// or after it if it can be made again.
    value: T,
}

/// The number for something that happens now, larger than every one before.
fn now() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

/// The changes made to the project's base seed since it was opened.
#[derive(Default)]
struct SeedHistory {
    undo: Vec<Step<u32>>,
    redo: Vec<Step<u32>>,
    /// When a change was last undone.
    undone: u64,
    /// The base seed shown during a drag, which isn't saved yet.
    dragged: Option<u32>,
}

pub struct Draft {
    pub name: String,
    pub key: String,
    pub group: String,
    pub description: String,
    /// Words to find the recipe by, from its file.
    pub tags: Vec<String>,
    /// Other names for the recipe, such as a plant's botanical name.
    pub aliases: Vec<String>,
    pub builtin: bool,
    pub detached: bool,
    pub imported: bool,
    pub saved: Specimen,
    pub current: Specimen,
    undo: Vec<Step<Specimen>>,
    redo: Vec<Step<Specimen>>,
    start: Option<Specimen>,
}

impl Draft {
    pub(super) fn new(p: Entry, value: Specimen) -> Self {
        Self {
            name: p.name,
            key: p.key,
            group: p.group,
            description: p.description,
            tags: p.tags,
            aliases: p.aliases,
            builtin: p.layer == Layer::BuiltIn,
            detached: false,
            imported: false,
            saved: value.clone(),
            current: value,
            undo: Vec::new(),
            redo: Vec::new(),
            start: None,
        }
    }
    // Reapply only unsaved differences. An inherited setting changed by
    // the parent must follow it even when another control has been edited.
    // A World is checked against `biomes`. The differences hold only
    // references (see `settle_links`), so the result is linked again
    // through `core`: a link never mixes the new and the old settings.
    fn rebase(&mut self, saved: Specimen, biomes: &Biomes, core: &CoreLibrary) {
        if self.saved == saved {
            return;
        }
        let before = &self.saved;
        let apply = |v: &mut Specimen| {
            let mut next = saved.clone();
            if let Some(delta) = diff(&before.value, &v.value) {
                let value = std::sync::Arc::make_mut(&mut next.value);
                merge(value, delta);
                if core.relink(next.kind, value).is_err() {
                    return;
                }
            }
            if validate(&next, biomes).is_ok() {
                *v = next;
            }
        };
        apply(&mut self.current);
        self.undo
            .iter_mut()
            .chain(&mut self.redo)
            .map(|step| &mut step.value)
            .chain(&mut self.start)
            .for_each(apply);
        self.saved = saved;
    }
    /// Whether the draft is a built-in recipe of the Studio collection:
    /// variations of other built-ins, listed under the group `Studio`.
    pub fn in_studio_collection(&self) -> bool {
        self.builtin && self.group == STUDIO_GROUP
    }
    pub fn can_update(&self) -> bool {
        !self.builtin && !self.detached
    }
    pub fn dirty(&self) -> bool {
        self.current != self.saved
    }
    /// Whether this draft has edits to undo.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    /// Whether this draft has undone edits to make again.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    /// When the newest change was made, whether it has been undone or not.
    fn newest(&self) -> Option<u64> {
        let undo = self.undo.last().map(|step| step.made);
        let redo = self.redo.first().map(|step| step.made);
        undo.max(redo)
    }
    pub fn adjusting(&self) -> bool {
        self.start.is_some()
    }

    // A drag can span many egui frames. Commit only on release.
    pub fn edit(&mut self, value: Specimen, dragging: bool) {
        if self.current != value {
            self.start.get_or_insert(self.current.clone());
            self.current = value;
        }
        if !dragging
            && let Some(old) = self.start.take()
            && old != self.current
        {
            self.undo.push(Step {
                made: now(),
                value: old,
            });
            self.redo.clear();
        }
    }
    /// Undoes the last edit to this draft. The user's Undo is
    /// [`Library::undo`], which knows the base seed too.
    pub fn undo(&mut self) {
        self.edit(self.current.clone(), false);
        if let Some(mut step) = self.undo.pop() {
            std::mem::swap(&mut self.current, &mut step.value);
            self.redo.push(step);
        }
    }
    /// Makes the last undone edit to this draft again. The user's Redo is
    /// [`Library::redo`].
    pub fn redo(&mut self) {
        if let Some(mut step) = self.redo.pop() {
            std::mem::swap(&mut self.current, &mut step.value);
            self.undo.push(step);
        }
    }
}

/// What Studio lists about one recipe, whether it is open or not.
pub struct Listed<'a> {
    pub kind: &'static str,
    pub key: &'a str,
    pub name: &'a str,
    pub group: &'a str,
    pub description: &'a str,
    pub tags: &'a [String],
    pub aliases: &'a [String],
    /// Whether it is a built-in recipe.
    pub builtin: bool,
    /// Its draft, if it has been opened.
    pub draft: Option<&'a Draft>,
}

impl Listed<'_> {
    /// Whether it is a built-in recipe of the Studio collection.
    pub fn in_studio_collection(&self) -> bool {
        self.builtin && self.group == STUDIO_GROUP
    }
    /// Whether it has been opened and edited.
    pub fn dirty(&self) -> bool {
        self.draft.is_some_and(Draft::dirty)
    }
}

/// What the plant filters know about a flora recipe: its TreeGen species
/// profile, if it names one, and its height in metres.
#[derive(Clone, Copy)]
pub struct Plant {
    pub profile: Option<&'static Value>,
    pub height: f64,
}

/// Which thumbnails a change in the library may have made out of date.
#[derive(Debug, Default, PartialEq)]
pub enum Stale {
    /// None.
    #[default]
    Nothing,
    /// Any of them.
    All,
}

pub struct Library {
    /// Every recipe of the library, in the library's order.
    entries: Vec<Entry>,
    /// The position of each recipe of the library in `entries`.
    index: HashMap<RecipeId, usize>,
    /// The drafts opened so far.
    drafts: HashMap<RecipeId, Draft>,
    /// The drafts that aren't in the library, in the order they were
    /// made: TreeGen imports, and recipes whose file was removed.
    loose: Vec<RecipeId>,
    /// The number the next loose draft takes.
    next_loose: u32,
    /// The open draft being edited.
    active: RecipeId,
    pub project: Option<Project>,
    seeds: SeedHistory,
    pub note: String,
    /// The Biomes a World can name, built-in and project, as last saved, or
    /// why the built-in ones couldn't be read.
    pub biomes: Biomes,
    /// The built-in recipes, when no project is open.
    builtin: Option<CoreLibrary>,
    /// The plant facts read so far, of recipes that aren't open.
    plants: HashMap<RecipeId, Plant>,
    /// Which thumbnails are out of date since [`take_stale`](Self::take_stale)
    /// was last called.
    stale: Stale,
}

/// The name of the recipe `entry` lists.
fn id_of(entry: &Entry) -> RecipeId {
    RecipeId::Recipe {
        kind: entry.kind,
        layer: entry.layer,
        key: entry.key.clone(),
    }
}

impl Library {
    /// The recipe library the drafts are read from: the open project's, or
    /// the built-in recipes alone when no project is open.
    pub fn core(&self) -> &CoreLibrary {
        match (&self.project, &self.builtin) {
            (Some(project), _) => project.library(),
            (None, Some(builtin)) => builtin,
            (None, None) => unreachable!("an open library has a project or the built-in recipes"),
        }
    }

    /// The Biomes a World can name, or none if they couldn't be read: see
    /// [`biomes`](Self::biomes) for why.
    pub fn biome_list(&self) -> &[BiomeRecipe] {
        self.biomes.as_deref().unwrap_or(&[])
    }

    /// Opens the project in `root`, making one there if needed, or the
    /// built-in recipes alone without a root or when the project can't be
    /// opened. [`note`](Self::note) says what went wrong. One recipe is
    /// opened and active: the English oak if the library has it.
    pub fn open(root: Option<&Path>) -> Self {
        let mut lib = Self::empty();
        let mut issues = Vec::new();
        if let Some(root) = root {
            let name = root
                .file_name()
                .and_then(|s| s.to_str())
                .filter(|s| *s != "default" && !s.trim().is_empty())
                .unwrap_or("Default");
            let id = slug(name);
            let id = if procgena_core::library::check_namespace(&id).is_ok() {
                &id
            } else {
                "project"
            };
            match Project::open_or_create(root, id, name) {
                Ok(p) => {
                    issues.extend(p.problems().into_iter().map(|e| e.to_string()));
                    lib.project = Some(p);
                }
                Err(e) => issues.push(e.to_string()),
            }
        }
        if lib.project.is_none() {
            lib.builtin = Some(builtin_library());
        }
        lib.start(issues);
        lib
    }

    /// Studio's library over `core` alone, with no project, for tests that
    /// need built-in recipes of their own.
    #[cfg(test)]
    pub fn of_builtin(core: CoreLibrary) -> Self {
        let mut lib = Self::empty();
        lib.builtin = Some(core);
        lib.start(Vec::new());
        lib
    }

    /// A library with nothing open yet.
    fn empty() -> Self {
        Self {
            entries: Vec::new(),
            index: HashMap::new(),
            drafts: HashMap::new(),
            loose: Vec::new(),
            next_loose: 0,
            active: RecipeId::Loose(u32::MAX),
            project: None,
            seeds: SeedHistory::default(),
            note: String::new(),
            biomes: Ok(Vec::new()),
            builtin: None,
            plants: HashMap::new(),
            stale: Stale::Nothing,
        }
    }

    /// Lists the recipes of the project or built-in library just set, and
    /// opens the first one; `issues` and any problem doing so go in the
    /// note.
    fn start(&mut self, mut issues: Vec<String>) {
        let lib = self;
        lib.biomes = crate::recipes::biomes(lib.core(), &mut issues);
        lib.list();

        // The first recipe, or the first one that can be read.
        let first = RecipeId::recipe(FIRST.0, FIRST.1, true);
        let candidates: Vec<RecipeId> = std::iter::once(first)
            .filter(|id| lib.index.contains_key(id))
            .chain(lib.entries.iter().map(id_of))
            .collect();
        for id in candidates {
            match lib.activate(id) {
                Ok(()) => break,
                Err(err) => issues.push(err),
            }
        }
        lib.note = issues.join("\n");
    }

    /// Lists the library's recipes again.
    fn list(&mut self) {
        let core = self.core();
        let entries: Vec<Entry> = core.kinds().flat_map(|kind| core.entries(kind)).collect();
        self.index = entries
            .iter()
            .enumerate()
            .map(|(i, entry)| (id_of(entry), i))
            .collect();
        self.entries = entries;
    }

    /// Every recipe of the library, in the library's order.
    #[cfg(test)]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The drafts that aren't recipes of the library, oldest first.
    #[cfg(test)]
    pub fn loose(&self) -> &[RecipeId] {
        &self.loose
    }

    /// Every recipe Studio lists: the drafts that aren't in the library,
    /// then the library's recipes in its order.
    pub fn ids(&self) -> impl Iterator<Item = RecipeId> + '_ {
        self.loose
            .iter()
            .cloned()
            .chain(self.entries.iter().map(id_of))
    }

    /// The library's recipe named `id`, if it has one.
    pub fn entry(&self, id: &RecipeId) -> Option<&Entry> {
        self.index.get(id).map(|&i| &self.entries[i])
    }

    /// What Studio lists about the recipe `id`, or `None` if it lists no
    /// such recipe.
    pub fn listed(&self, id: &RecipeId) -> Option<Listed<'_>> {
        let draft = self.drafts.get(id);
        if let Some(entry) = self.entry(id) {
            return Some(Listed {
                kind: entry.kind,
                key: &entry.key,
                name: &entry.name,
                group: &entry.group,
                description: &entry.description,
                tags: &entry.tags,
                aliases: &entry.aliases,
                builtin: entry.layer == Layer::BuiltIn,
                draft,
            });
        }
        let draft = draft?;
        Some(Listed {
            kind: draft.current.kind,
            key: &draft.key,
            name: &draft.name,
            group: &draft.group,
            description: &draft.description,
            tags: &draft.tags,
            aliases: &draft.aliases,
            builtin: draft.builtin,
            draft: Some(draft),
        })
    }

    /// The library's recipes of kind `kind` a picker offers, each with its
    /// draft if it has been opened.
    pub fn pickable<'a>(
        &'a self,
        kind: &'a str,
    ) -> impl Iterator<Item = (&'a Entry, Option<&'a Draft>)> + 'a {
        self.entries
            .iter()
            .filter(move |entry| entry.kind == kind)
            .map(|entry| (entry, self.drafts.get(&id_of(entry))))
    }

    /// The recipe of kind `kind` named `key`: the built-in one if
    /// `builtin`, else the project's. `None` if the library has none.
    pub fn find(&self, kind: &str, key: &str, builtin: bool) -> Option<RecipeId> {
        let entry = self
            .entries
            .iter()
            .find(|e| e.kind == kind && e.key == key && (e.layer == Layer::BuiltIn) == builtin)?;
        Some(id_of(entry))
    }

    /// The reference a picker writes for the recipe `entry` lists: its key,
    /// or `builtin:` and its key for a built-in recipe whose key a project
    /// recipe of its kind has too, since a bare key names the project's.
    pub fn reference(&self, entry: &Entry) -> String {
        let builtin = entry.layer == Layer::BuiltIn;
        if builtin && self.find(entry.kind, &entry.key, false).is_some() {
            procgena_core::library::Reference::qualified(
                procgena_core::library::BUILTIN,
                &entry.key,
            )
        } else {
            entry.key.clone()
        }
    }

    /// The first recipe of the library, in its order, with the key `key`
    /// and of kind `kind` if one is given: a project recipe before a
    /// built-in one of the same kind.
    pub fn find_any(&self, kind: Option<&str>, key: &str) -> Option<RecipeId> {
        let entry = self
            .entries
            .iter()
            .find(|e| e.key == key && kind.is_none_or(|kind| kind == e.kind))?;
        Some(id_of(entry))
    }

    /// The draft of the recipe of kind `kind` named `key`, built-in if
    /// `builtin`, opened if need be.
    ///
    /// # Panics
    ///
    /// If there is no such recipe, or it can't be read.
    #[cfg(test)]
    pub fn open_key(&mut self, kind: &str, key: &str, builtin: bool) -> &Draft {
        let id = self
            .find(kind, key, builtin)
            .unwrap_or_else(|| panic!("no recipe {kind} / {key}"));
        self.open_draft(&id).unwrap()
    }

    /// The recipes Studio lists that match `query`, best first. The drafts
    /// that aren't in the library come first.
    pub fn search(&self, query: &Query) -> Vec<RecipeId> {
        let loose: Vec<&Draft> = self.loose.iter().map(|id| &self.drafts[id]).collect();
        let index = SearchIndex::new(
            loose.iter().map(|d| Searchable {
                layer: Layer::Project,
                kind: d.current.kind,
                key: &d.key,
                name: &d.name,
                group: &d.group,
                description: &d.description,
                tags: &d.tags,
                aliases: &d.aliases,
            }),
            None,
        );
        index
            .search(query)
            .into_iter()
            .map(|i| self.loose[i].clone())
            .chain(self.core().search(query).into_iter().map(id_of))
            .collect()
    }

    /// The open draft named `id`, if it has been opened.
    pub fn draft(&self, id: &RecipeId) -> Option<&Draft> {
        self.drafts.get(id)
    }

    /// The draft of the recipe `id`, read from the library the first time.
    ///
    /// # Errors
    ///
    /// If Studio lists no such recipe, or it can't be read.
    pub fn open_draft(&mut self, id: &RecipeId) -> Result<&mut Draft, String> {
        if !self.drafts.contains_key(id) {
            let entry = self
                .entry(id)
                .cloned()
                .ok_or_else(|| format!("No recipe {id:?}"))?;
            let specimen = resolve(self.core(), entry.kind, &entry.key, entry.layer)
                .map_err(|err| format!("{} / {}  {err}", entry.kind, entry.key))?;
            self.drafts.insert(id.clone(), Draft::new(entry, specimen));
        }
        Ok(self.drafts.get_mut(id).unwrap())
    }

    /// The open project's base seed, or the default one when no project is
    /// open. During a drag, the one the drag has reached.
    pub fn base_seed(&self) -> u32 {
        self.seeds.dragged.unwrap_or_else(|| self.saved_base_seed())
    }

    fn saved_base_seed(&self) -> u32 {
        let project = self.project.as_ref();
        project.map_or(DEFAULT_BASE_SEED, |p| p.manifest().base_seed)
    }

    /// Changes the open project's base seed. While `dragging`, the change is
    /// only shown. Without it, the change is saved in `procgena.yml` and
    /// becomes one step to undo, however long the drag was. If it can't be
    /// saved, this returns `false`, the base seed goes back to the saved one
    /// and [`note`](Self::note) says why.
    pub fn set_base_seed(&mut self, seed: u32, dragging: bool) -> bool {
        if dragging {
            self.seeds.dragged = Some(seed);
            return true;
        }

        // Save it, unless it is back where it was.
        self.seeds.dragged = None;
        let old = self.saved_base_seed();
        if seed == old {
            return true;
        }
        if !self.save_base_seed(seed) {
            return false;
        }

        // The base seed belongs to every recipe, so no undone change to any
        // of them can be made again.
        self.seeds.undo.push(Step {
            made: now(),
            value: old,
        });
        self.seeds.redo.clear();
        for draft in self.drafts.values_mut() {
            draft.redo.clear();
        }
        true
    }

    /// Whether the base seed was saved. If not, the note says why.
    fn save_base_seed(&mut self, seed: u32) -> bool {
        let Some(project) = &mut self.project else {
            return false;
        };
        let result = project.set_base_seed(seed);
        if let Err(error) = &result {
            self.note = error.to_string();
        }
        result.is_ok()
    }

    /// When the change to the base seed that Redo would make again was made.
    /// `None` if there is none, or any draft was edited since.
    fn seed_to_redo(&self) -> Option<u64> {
        let edited = self.drafts.values().filter_map(Draft::newest).max();
        let step = self.seeds.redo.last()?;
        (edited < Some(self.seeds.undone)).then_some(step.made)
    }

    /// Whether [`undo`](Self::undo) has a change to undo.
    pub fn can_undo(&self) -> bool {
        self.current().can_undo() || !self.seeds.undo.is_empty()
    }

    /// Whether [`redo`](Self::redo) has a change to make again.
    pub fn can_redo(&self) -> bool {
        self.current().can_redo() || self.seed_to_redo().is_some()
    }

    /// Undoes the last change to the open draft or to the project's base
    /// seed, whichever was made later. If a drag of the base seed is still
    /// going and can't be saved, this only ends the drag, and
    /// [`note`](Self::note) says why.
    pub fn undo(&mut self) {
        // End any drag, so that it is the step undone.
        if !self.set_base_seed(self.base_seed(), false) {
            return;
        }
        let draft = self.selected();
        draft.edit(draft.current.clone(), false);

        // Take the later one.
        let draft = draft.undo.last().map(|step| step.made);
        let seed = self.seeds.undo.last().map(|step| step.made);
        if seed <= draft {
            self.selected().undo();
            return;
        }
        if self.seed_to_redo().is_none() {
            self.seeds.redo.clear();
        }
        let current = self.saved_base_seed();
        if let Some(value) = self.seeds.undo.last().map(|step| step.value)
            && self.save_base_seed(value)
            && let Some(step) = self.seeds.undo.pop()
        {
            self.seeds.undone = now();
            self.seeds.redo.push(Step {
                value: current,
                ..step
            });
        }
    }

    /// Makes the change that [`undo`](Self::undo) last undid again.
    pub fn redo(&mut self) {
        // Changes are made again in the order they were first made.
        let draft = self.current().redo.last().map(|step| step.made);
        let seed = self.seed_to_redo();
        let Some(seed) = seed.filter(|seed| draft.is_none_or(|draft| *seed < draft)) else {
            self.selected().redo();
            return;
        };
        let current = self.saved_base_seed();
        if let Some(value) = self.seeds.redo.last().map(|step| step.value)
            && self.save_base_seed(value)
        {
            self.seeds.redo.pop();
            self.seeds.undo.push(Step {
                made: seed,
                value: current,
            });
        }
    }

    /// Where the picture of the recipe `id`'s saved settings `spec` is kept:
    /// the built-in assets' derived files for a built-in recipe, the
    /// project's cache for a project recipe. `None` for a draft that isn't
    /// a recipe of the library, a kind whose pictures aren't saved, or
    /// settings that can't be read.
    pub fn saved_picture(&self, id: &RecipeId, spec: &Specimen) -> Option<SavedPicture> {
        let RecipeId::Recipe { layer, key, .. } = id else {
            return None;
        };
        let store = match layer {
            Layer::BuiltIn => self.core().derived()?,
            Layer::Project => DerivedStore::project(self.project.as_ref()?.root()),
        };
        SavedPicture::new(store, self.core(), key, spec).ok()
    }

    /// The saved settings of the recipe `id`, as its thumbnail draws it:
    /// its draft's if it is open, else read from the library. `None` if it
    /// can't be read.
    pub fn saved(&self, id: &RecipeId) -> Option<Specimen> {
        if let Some(draft) = self.drafts.get(id) {
            return Some(draft.saved.clone());
        }
        let entry = self.entry(id)?;
        resolve(self.core(), entry.kind, &entry.key, entry.layer).ok()
    }

    /// What the plant filters know about the flora recipe `id`: from its
    /// current settings if it is open, else from its file's own settings,
    /// without reading it in full.
    pub fn plant(&mut self, id: &RecipeId) -> Plant {
        let from = |recipe: &Value| {
            let profile = recipe["species"].as_str().and_then(procgena_flora::profile);
            let height = recipe["height"]
                .as_f64()
                .or_else(|| profile.and_then(|p| p["settings"]["height"].as_f64()))
                .unwrap_or_default();
            Plant { profile, height }
        };
        if let Some(draft) = self.drafts.get(id) {
            return from(&draft.current.value["recipe"]);
        }
        if let Some(plant) = self.plants.get(id) {
            return *plant;
        }
        let none = Plant {
            profile: None,
            height: 0.,
        };
        let plant = match id {
            RecipeId::Recipe { kind, layer, key } if *kind == "flora" => {
                let core = self.core();
                let reference = match core.namespace(*layer) {
                    Some(namespace) => procgena_core::library::Reference::qualified(namespace, key),
                    None => key.clone(),
                };
                core.unlinked_settings(kind, &reference)
                    .map_or(none, |settings| from(&settings["recipe"]))
            }
            _ => none,
        };
        self.plants.insert(id.clone(), plant);
        plant
    }

    /// Opens the recipe `id` and makes it the active one, with its parent
    /// opened too.
    ///
    /// # Errors
    ///
    /// As for [`open_draft`](Self::open_draft); the active recipe is
    /// unchanged then.
    pub fn activate(&mut self, id: RecipeId) -> Result<(), String> {
        self.open_draft(&id)?;
        self.active = id;
        self.open_base();
        Ok(())
    }

    /// The active recipe.
    pub fn active(&self) -> &RecipeId {
        &self.active
    }

    /// Opens the active draft's parent, if it has one.
    fn open_base(&mut self) {
        if let Some(id) = self.base_id()
            && let Err(err) = self.open_draft(&id)
        {
            self.note = err;
        }
    }

    pub fn current(&self) -> &Draft {
        &self.drafts[&self.active]
    }

    /// A TreeGen file is a source for a new draft. Save always writes a
    /// project recipe, so loading the same JSON twice is harmless.
    pub fn import_treegen(
        &mut self,
        path: &Path,
        accept_base: impl FnOnce() -> bool,
    ) -> Result<RecipeId, String> {
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        use std::io::Read;
        let mut text = String::new();
        file.take(3 * 1024 * 1024 + 1)
            .read_to_string(&mut text)
            .map_err(|e| e.to_string())?;
        let imported = procgena_flora::import_treegen_base(&text)?;
        if imported.omitted_shader && !accept_base() {
            return Err("TreeGen import cancelled.".into());
        }
        let species = &imported.options.recipe.species;
        let name = path.file_stem().and_then(|n| n.to_str()).unwrap_or(species);
        let entry = Entry {
            layer: Layer::Project,
            kind: "flora",
            key: format!("@treegen/{}", self.next_loose),
            name: name.to_owned(),
            description: format!("{species} from a TreeGen plant file."),
            group: "TreeGen imports".into(),
            base: None,
            tags: Vec::new(),
            aliases: Vec::new(),
        };
        let settings = procgena_core::recipe::to_value(&imported.options);
        let specimen = Specimen::new("flora", settings);
        validate(&specimen, &self.biomes)?;
        let mut draft = Draft::new(entry, specimen);
        draft.detached = true;
        draft.imported = true;
        self.note = imported.diagnostics.join("\n");
        Ok(self.add_loose(draft))
    }

    /// Keeps `draft`, which isn't a recipe of the library, under a new name.
    fn add_loose(&mut self, draft: Draft) -> RecipeId {
        let id = RecipeId::Loose(self.next_loose);
        self.next_loose += 1;
        self.drafts.insert(id.clone(), draft);
        self.loose.push(id.clone());
        id
    }

    /// The active draft's saved parent, if it has one. An unsaved edit to
    /// a different draft must never change the controls on this one.
    fn base_id(&self) -> Option<RecipeId> {
        let item = self.current();
        let kind = item.current.kind;
        if !item.can_update() {
            return None;
        }
        let r = self.project.as_ref()?.library();
        let base = r
            .project_recipe(kind, &item.key)?
            .document
            .base
            .as_deref()?;
        let (layer, key) = if base == item.key {
            (Layer::BuiltIn, item.key.clone())
        } else {
            r.find_from(kind, base, Layer::Project).ok()?
        };
        Some(RecipeId::Recipe { kind, layer, key })
    }

    /// Return the saved parent. An unsaved edit to a different draft
    /// must never change the controls on this one.
    pub fn base(&self) -> Option<&Draft> {
        self.drafts.get(&self.base_id()?)
    }
    pub fn selected(&mut self) -> &mut Draft {
        self.drafts.get_mut(&self.active).unwrap()
    }
    pub fn dirty(&self) -> bool {
        self.drafts.values().any(Draft::dirty)
    }
    /// The open drafts with unsaved edits.
    pub fn dirty_drafts(&self) -> impl Iterator<Item = &Draft> {
        self.drafts.values().filter(|d| d.dirty())
    }

    /// Which thumbnails are out of date since the last call, which this
    /// clears.
    pub fn take_stale(&mut self) -> Stale {
        std::mem::take(&mut self.stale)
    }

    /// Built-in drafts have no project dependencies. Let the
    /// user try an idea first and choose a destination afterwards.
    pub fn switch_project(&mut self, root: &Path) -> Result<(), String> {
        if self
            .drafts
            .values()
            .any(|d| !d.builtin && !d.imported && d.dirty())
        {
            return Err("Save or reset edits to project recipes before switching folders".into());
        }
        let mut fresh = Self::open(Some(root));
        if fresh.project.is_none() {
            return Err(fresh.note);
        }
        fresh.next_loose = self.next_loose;

        // TreeGen imports and built-in drafts come along, history and all.
        for id in std::mem::take(&mut self.loose) {
            let draft = self.drafts.remove(&id).unwrap();
            if draft.imported {
                fresh.drafts.insert(id.clone(), draft);
                fresh.loose.push(id.clone());
                if id == self.active {
                    fresh.active = id;
                }
            }
        }
        for (id, draft) in self.drafts.drain() {
            if draft.builtin && fresh.index.contains_key(&id) {
                fresh.drafts.insert(id.clone(), draft);
                if id == self.active {
                    fresh.active = id;
                }
            }
        }
        fresh.open_base();
        fresh.stale = Stale::All;
        *self = fresh;
        Ok(())
    }

    /// Reads the library's folders again, built-in and project, keeping
    /// edits and history. The disk value becomes the new comparison and
    /// reset target. A draft whose recipe was removed is kept, detached,
    /// if it has edits, and can be saved as new.
    pub fn refresh(&mut self) {
        let changes = match (&mut self.project, &mut self.builtin) {
            (Some(project), _) => project.refresh().map_err(|e| e.to_string()),
            (None, Some(builtin)) => builtin.refresh().map_err(|e| e.to_string()),
            (None, None) => unreachable!("an open library has a project or the built-in recipes"),
        };
        let changes = match changes {
            Ok(changes) => changes,
            Err(err) => {
                self.note = err;
                return;
            }
        };
        let mut issues: Vec<String> = match &self.project {
            Some(project) => project.problems().iter().map(|e| e.to_string()).collect(),
            None => Vec::new(),
        };
        if !changes.is_empty() {
            // Every open recipe is read again: a change reaches the recipes
            // that use it, and the library can't name all of those.
            self.biomes = crate::recipes::biomes(self.core(), &mut issues);
            self.list();
            self.plants.clear();
            self.stale = Stale::All;
            let ids: Vec<RecipeId> = self
                .drafts
                .keys()
                .filter(|id| !self.loose.contains(id))
                .cloned()
                .collect();
            for id in ids {
                self.reread(id, &mut issues);
            }
            if !self.drafts.contains_key(&self.active) {
                let first = self.ids().next().unwrap();
                if let Err(err) = self.activate(first) {
                    issues.push(err);
                }
            }
            self.open_base();
        }
        self.note = if issues.is_empty() {
            "Reloaded recipes. Unsaved edits kept. Reset restores the disk version.".into()
        } else {
            issues.join("\n")
        };
    }

    /// Reads the open draft `id` again after a reload, keeping its edits.
    /// A draft whose recipe is gone is detached if it has edits, and
    /// dropped otherwise.
    fn reread(&mut self, id: RecipeId, issues: &mut Vec<String>) {
        let RecipeId::Recipe { kind, layer, key } = &id else {
            return;
        };
        if self.index.contains_key(&id) {
            match resolve(self.core(), kind, key, *layer) {
                Ok(saved) => {
                    let mut draft = self.drafts.remove(&id).unwrap();
                    draft.rebase(saved, &self.biomes, self.core());
                    self.drafts.insert(id, draft);
                }
                Err(err) => issues.push(format!("{kind} / {key}  {err}")),
            }
            return;
        }
        let mut draft = self.drafts.remove(&id).unwrap();
        if draft.dirty() {
            draft.detached = true;
            let loose = self.add_loose(draft);
            if id == self.active {
                self.active = loose;
            }
        }
    }

    pub fn save(&mut self, name: Option<&str>) -> Result<(), String> {
        let Self {
            project,
            drafts,
            active,
            biomes,
            loose,
            ..
        } = self;
        let project = project.as_mut().ok_or("Open a project to save")?;
        let item = drafts.get_mut(active).unwrap();
        let kind = item.current.kind;
        validate(&item.current, biomes)?;
        let new_key = name.map(|n| project.free_key(kind, &slug(n)));
        let key = new_key.as_deref().unwrap_or(&item.key);
        let library = project.library();
        let mut doc = if new_key.is_some() {
            let layer = if item.builtin {
                Layer::BuiltIn
            } else {
                Layer::Project
            };
            Document {
                base: (!item.detached).then(|| library.base_for(kind, key, layer, &item.key)),
                name: name.map(|n| n.trim().to_string()),
                description: Some(item.description.clone()),
                group: Some(item.group.clone()),
                ..Default::default()
            }
        } else {
            if !item.can_update() {
                return Err("Save as a new recipe to keep these edits".into());
            }
            library
                .project_recipe(kind, key)
                .ok_or("Missing project recipe")?
                .document
                .clone()
        };
        // A map diff cannot remove inherited keys. In that case save a
        // standalone recipe so removed candidates, layers and entries stay removed.
        doc.settings = Some(crate::recipes::document_value(&item.current));
        if matches!(
            kind,
            crate::recipes::WORLD | crate::recipes::ECOTOPE | crate::recipes::BIOME
        ) && doc.base.is_some()
            && library
                .document_settings(kind, key, &doc)
                .map_err(|e| e.to_string())?
                != *doc.settings.as_ref().unwrap()
        {
            doc.base = None;
        }
        if kind == crate::recipes::BIOME {
            // Recheck references against the destination before writing.
            let text = library
                .file_text(kind, key, &doc)
                .map_err(|e| e.to_string())?;
            library
                .read::<procgena_biome::BiomeFile>(key, &text)
                .map_err(|e| e.to_string())?;
        }
        let path = if new_key.is_some() {
            project.save_new(kind, key, &doc)
        } else {
            project.update(kind, key, &doc)
        }
        .map_err(|e| e.to_string())?;
        if let Some(key) = new_key {
            let recipe = resolve(project.library(), kind, &key, Layer::Project)?;
            let entry = project
                .library()
                .entries(kind)
                .into_iter()
                .find(|e| e.layer == Layer::Project && e.key == key)
                .ok_or("Saved recipe could not be reloaded")?;
            let new_id = id_of(&entry);
            let mut new = Draft::new(entry, recipe);
            std::mem::swap(&mut new.undo, &mut item.undo);
            std::mem::swap(&mut new.redo, &mut item.redo);
            if item.detached {
                // The new recipe takes the detached draft's place.
                drafts.remove(active);
                loose.retain(|id| id != active);
            } else {
                item.current = item.saved.clone();
            }
            drafts.insert(new_id.clone(), new);
            *active = new_id;
        } else {
            item.saved = item.current.clone();
            // Re-resolve inherited variants without discarding unsaved drafts.
            for (id, other) in drafts.iter_mut().filter(|(_, d)| !d.builtin) {
                let RecipeId::Recipe { layer, key, .. } = id else {
                    continue;
                };
                let Ok(p) = resolve(project.library(), other.current.kind, key, *layer) else {
                    continue;
                };
                other.rebase(p, biomes, project.library());
            }
        }
        self.note = format!("Saved {}", path.display());

        // A Biome's land and cover come from other recipes, so a save of any
        // of them can change what a World shows.
        if [
            crate::recipes::BIOME,
            crate::recipes::TERRAIN,
            crate::recipes::ECOTOPE,
        ]
        .contains(&kind)
        {
            let mut issues = Vec::new();
            self.biomes = crate::recipes::biomes(self.core(), &mut issues);
            for issue in issues {
                self.note.push_str(&format!("\n{issue}"));
            }
        }
        self.list();
        self.plants.clear();
        self.stale = Stale::All;
        self.open_base();
        Ok(())
    }
}

/// Settles `after`, an edit of `before`, the settings of a recipe of kind
/// `kind`, so that every link in it agrees with its reference: a change
/// made inside a link's settings is moved into its reference, as a change
/// over what the reference names, and then every reference is linked
/// again through `core`. A saved file keeps only references, so a change
/// left in a link's settings alone would be lost.
///
/// # Errors
///
/// Why a reference can't be linked. `after` is unchanged then.
pub fn settle_links(
    core: &CoreLibrary,
    kind: &str,
    before: &Value,
    after: &mut Value,
) -> Result<(), String> {
    let mut settled = after.clone();
    fold_link_edits(Some(before), &mut settled);
    core.relink(kind, &mut settled)
        .map_err(|error| error.to_string())?;
    *after = settled;
    Ok(())
}

/// Moves each change made inside a link's settings in `after`, compared
/// with the same link in `before`, into the link's reference. Links inside
/// a link are settled first, so their changes reach the outer reference as
/// changed references.
fn fold_link_edits(before: Option<&Value>, after: &mut Value) {
    // Anything that isn't a link: its parts, matched by key or position.
    if link_parts(after).is_none() {
        match after {
            Value::Object(map) => {
                for (key, value) in map {
                    fold_link_edits(before.and_then(|b| b.get(key)), value);
                }
            }
            Value::Array(items) => {
                for (index, value) in items.iter_mut().enumerate() {
                    fold_link_edits(before.and_then(|b| b.get(index)), value);
                }
            }
            _ => {}
        }
        return;
    }

    // A link: the links inside it first, then its own settings.
    let old = before.and_then(link_parts);
    fold_link_edits(old.map(|(_, settings)| settings), &mut after["$resolved"]);
    let Some((old_reference, old_settings)) = old else {
        return;
    };
    if after["$reference"] != *old_reference {
        return;
    }
    let restored = |value: &Value| {
        let mut value = value.clone();
        restore_references(&mut value);
        value
    };
    if let Some(changes) = diff(&restored(old_settings), &restored(&after["$resolved"])) {
        let reference = &mut after["$reference"];
        if let Value::String(name) = reference {
            *reference = serde_json::json!({ "base": name.clone() });
        }
        merge(reference, changes);
    }
}

pub fn slug(name: &str) -> String {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("_")
        .to_ascii_lowercase()
}
/// A library over a new project in a scratch folder for test `name`, with
/// the wild cherry open.
#[cfg(test)]
fn seeded_project(name: &str) -> (Library, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("procgena-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut lib = Library::open(Some(&root));
    let cherry = lib.find_any(None, "wild_cherry").unwrap();
    lib.activate(cherry).unwrap();
    (lib, root)
}

#[test]
fn undoing_a_drag_that_cannot_be_saved_leaves_recipes_alone() {
    let (mut lib, root) = seeded_project("unsaved-seed");
    let specimen = lib.current().current.seeded(120);
    lib.selected().edit(specimen, false);

    // The drag can't be saved, which Undo reports and stops at.
    std::fs::remove_file(root.join("procgena.yml")).unwrap();
    lib.set_base_seed(5, true);
    lib.note.clear();
    lib.undo();
    assert_eq!(lib.current().current.seed(), 120);
    assert_eq!(lib.base_seed(), 0);
    assert!(!lib.note.is_empty());

    // With the drag gone, the next Undo takes the recipe edit.
    lib.undo();
    assert_ne!(lib.current().current.seed(), 120);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_edit_ends_redo_for_every_recipe() {
    let (mut lib, root) = seeded_project("redo-seed");
    let cherry = lib.find_any(None, "wild_cherry").unwrap();
    let oak = lib.find_any(None, "tg_english_oak").unwrap();

    // An edit to one recipe ends the base seed's redo in the other too.
    lib.set_base_seed(5, false);
    lib.undo();
    assert!(lib.can_redo());
    let specimen = lib.current().current.seeded(120);
    lib.selected().edit(specimen, false);
    lib.activate(oak.clone()).unwrap();
    assert!(!lib.can_redo());
    lib.redo();
    assert_eq!(lib.base_seed(), 0);

    // A change to the base seed ends the redo of a recipe that isn't open.
    lib.activate(cherry.clone()).unwrap();
    lib.undo();
    assert!(lib.can_redo());
    lib.activate(oak).unwrap();
    lib.set_base_seed(6, false);
    lib.activate(cherry).unwrap();
    assert!(!lib.can_redo());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_new_destination_keeps_edits_and_uses_the_folder_name() {
    let root = std::env::temp_dir().join(format!("procgena-switch-{}", std::process::id()));
    let folder = root.join("Garden Studies");
    let mut lib = Library::open(None);
    let cherry = lib.find_any(None, "wild_cherry").unwrap();
    lib.activate(cherry).unwrap();
    let specimen = lib.current().current.seeded(120);
    lib.selected().edit(specimen, false);
    lib.switch_project(&folder).unwrap();
    let manifest = lib.project.as_ref().unwrap().manifest();
    assert_eq!(manifest.name, "Garden Studies");
    assert_eq!(manifest.id, "garden_studies");
    assert_eq!(lib.current().key, "wild_cherry");
    assert_eq!(lib.current().current.seed(), 120);
    lib.save(Some("Border cherry")).unwrap();
    let edit = lib.current().current.seeded(145);
    lib.selected().edit(edit, false);
    assert!(lib.switch_project(&root.join("Second")).is_err());
    assert!(!root.join("Second").exists());
    assert_eq!(lib.current().current.seed(), 145);
    assert_eq!(lib.current().saved.seed(), 120);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn drag_is_one_edit() {
    let mut lib = Library::open(None);
    assert!(lib.note.is_empty(), "{}", lib.note);
    let draft = lib.selected();
    let original = draft.current.clone();
    for seed in [21, 22, 23] {
        draft.edit(original.seeded(seed), true)
    }
    draft.edit(original.seeded(23), false);
    draft.undo();
    assert_eq!(draft.current, original);
    assert!(!draft.can_undo());
    draft.redo();
    assert_eq!(draft.current.seed(), 23);
}
#[test]
fn save_as_and_update_preserve_drafts_and_inheritance() {
    let folder = std::env::temp_dir().join(format!("procgena-drafts-{}", std::process::id()));
    let mut lib = Library::open(Some(&folder));
    let original = lib.current().current.clone();
    let mut spec = original.seeded(3756);
    lib.selected().edit(spec.clone(), false);
    lib.save(Some("City oak")).unwrap();
    let parent = lib.active().clone();
    assert_eq!(lib.current().name, "City oak");
    assert!(!lib.dirty());
    lib.selected().undo();
    assert_eq!(lib.current().current, original);
    lib.selected().redo();
    std::sync::Arc::make_mut(&mut spec.value)["recipe"]["forks"] = 3.into();
    lib.selected().edit(spec.clone(), false);
    lib.save(Some("City oak")).unwrap();
    let child = lib.active().clone();
    assert_eq!(lib.current().key, "city_oak_2");
    assert_eq!(lib.base().unwrap().key, "city_oak");
    let mut more = spec.clone();
    std::sync::Arc::make_mut(&mut more.value)["recipe"]["branches"] = 12.into();
    lib.selected().edit(more, false);
    lib.activate(parent).unwrap();
    lib.selected().edit(original.seeded(1024), false);
    lib.save(None).unwrap();
    assert_eq!(lib.draft(&child).unwrap().saved.seed(), 1024);
    lib.activate(child).unwrap();
    assert_eq!(lib.current().current.seed(), 1024);
    assert_eq!(lib.current().current.value["recipe"]["branches"], 12);
    lib.selected().undo();
    assert!(!lib.dirty());
    lib.selected().redo();
    lib.save(None).unwrap();
    assert!(
        !std::fs::read_to_string(folder.join("recipes/flora/city_oak_2.flora.yml"))
            .unwrap()
            .contains("default_seed")
    );
    // Leave a branch edit pending across an external replacement of the file.
    let mut edited = spec.seeded(22);
    std::sync::Arc::make_mut(&mut edited.value)["recipe"]["branches"] = 33.into();
    lib.selected().edit(edited, false);
    let path = folder.join("recipes/flora/city_oak_2.flora.yml");
    std::fs::write(&path, "base: city_oak\nflora:\n  default_seed: 91\n").unwrap();
    assert!(lib.save(None).is_err());
    lib.refresh();
    assert_eq!(lib.current().saved.seed(), 91);
    assert_eq!(lib.current().current.seed(), 22);
    std::fs::remove_file(path).unwrap();
    lib.refresh();
    assert!(!lib.current().can_update());
    assert!(lib.save(None).is_err());
    lib.save(Some("Recovered")).unwrap();
    let mut again = Library::open(Some(&folder));
    let restored = again.open_key("flora", "recovered", false);
    assert_eq!(restored.current.seed(), 22);
    // The original fork count came from the parent. Our branch count
    // change survived both the reload and the removal.
    assert_eq!(restored.current.value["recipe"]["forks"], 8);
    assert_eq!(restored.current.value["recipe"]["branches"], 33);
    std::fs::remove_dir_all(folder).unwrap();
}
#[test]
fn studio_copies_reopen_in_an_ordinary_project() {
    let folder = std::env::temp_dir().join(format!("procgena-collection-{}", std::process::id()));
    let mut library = Library::open(Some(&folder));
    assert!(library.note.is_empty(), "{}", library.note);
    let mut saved = Vec::new();
    let collection: Vec<RecipeId> = library
        .entries()
        .iter()
        .filter(|e| e.layer == Layer::BuiltIn && e.group == STUDIO_GROUP)
        .map(id_of)
        .collect();
    for id in collection {
        library.activate(id).unwrap();
        let d = library.current();
        assert!(d.in_studio_collection());
        let spec = d.current.clone();
        let name = d.name.clone();
        library
            .save(Some(&name))
            .unwrap_or_else(|err| panic!("{name}: {err}"));
        saved.push((library.current().key.clone(), spec));
    }
    assert_eq!(saved.len(), 19);
    let project = Project::open(&folder).unwrap();
    for (key, spec) in saved {
        let restored = resolve(project.library(), spec.kind, &key, Layer::Project).unwrap();
        assert_eq!(restored, spec, "{key}");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn import_treegen_edit_undo_and_save() {
    let folder = std::env::temp_dir().join(format!("procgena-treegen-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let source = folder.join("river oak.json");
    let json =
        r#"{"kind":"treegen-plant","version":1,"species":"English Oak","height":12,"seed":0}"#;
    std::fs::write(&source, json).unwrap();
    let mut lib = Library::open(None);
    let id = lib
        .import_treegen(&source, || panic!("plain recipe"))
        .unwrap();
    lib.activate(id).unwrap();
    let imported = lib.current().current.clone();
    assert_eq!(imported.value["recipe"]["heightMode"], "legacy");
    lib.selected().edit(imported.seeded(23), false);
    lib.selected().undo();
    assert_eq!(lib.current().current.seed(), 0);
    lib.selected().redo();
    let project = folder.join("Forest");
    lib.switch_project(&project).unwrap();
    lib.save(Some("River Oak")).unwrap();
    let mut restored = Library::open(Some(&project));
    let oak = restored.open_key("flora", "river_oak", false);
    assert_eq!(oak.current.seed(), 23);
    assert_eq!(oak.current.value["recipe"]["height"].as_f64(), Some(12.));
    assert_eq!(std::fs::read_to_string(&source).unwrap(), json);
    let graph = r#"{"kind":"treegen-plant","version":1,"species":"English Oak","shader":{"version":1,"vertex":[]}}"#;
    std::fs::write(&source, graph).unwrap();
    let count = lib.ids().count();
    assert!(lib.import_treegen(&source, || false).is_err());
    assert_eq!(lib.ids().count(), count);
    let draft = lib.import_treegen(&source, || true).unwrap();
    assert!(lib.draft(&draft).unwrap().detached && lib.note.contains("shader graph"));
    assert_eq!(lib.loose().last(), Some(&draft));
    assert_eq!(std::fs::read_to_string(&source).unwrap(), graph);
    let invalid = folder.join("scene.json");
    std::fs::write(&invalid, r#"{"kind":"treegen-scene"}"#).unwrap();
    let selected = lib.active().clone();
    assert!(
        lib.import_treegen(&invalid, || panic!("invalid recipe"))
            .is_err()
    );
    assert_eq!(*lib.active(), selected);
    std::fs::remove_dir_all(folder).unwrap();
}

/// Copies the files of the folder `from` into the folder `to`.
#[cfg(test)]
fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for file in std::fs::read_dir(from).unwrap() {
        let file = file.unwrap();
        std::fs::copy(file.path(), to.join(file.file_name())).unwrap();
    }
}

#[test]
fn reload_reads_an_edited_built_in_file_and_keeps_edits() {
    // A folder of built-in assets of its own: the textures.
    let assets = std::env::temp_dir().join(format!("procgena-builtin-{}", std::process::id()));
    let source = procgena_core::library::assets_dir();
    std::fs::create_dir_all(&assets).unwrap();
    std::fs::copy(source.join("procgena.yml"), assets.join("procgena.yml")).unwrap();
    let folder = Path::new("recipes").join("texture");
    copy_folder(&source.join(&folder), &assets.join(&folder));
    let mut core = CoreLibrary::new();
    core.register::<procgena_texture::TextureRecipe>();
    core.load_assets(&assets).unwrap();
    let mut lib = Library::of_builtin(core);

    // Amber gritstone, opened and edited, then its file changed on disk.
    let grit = lib.find("texture", "amber_gritstone", true).unwrap();
    lib.activate(grit).unwrap();
    assert_eq!(lib.current().saved.value["grain"], 0.87);
    let edit = lib.current().current.seeded(41);
    lib.selected().edit(edit, false);
    let path = assets.join("recipes/texture/amber_gritstone.texture.yml");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("grain: 0.87", "grain: 0.4")).unwrap();
    lib.take_stale();

    lib.refresh();
    assert_eq!(lib.current().saved.value["grain"], 0.4);
    assert_eq!(lib.current().current.value["grain"], 0.4);
    assert_eq!(lib.current().current.seed(), 41);
    assert_eq!(lib.take_stale(), Stale::All);
    std::fs::remove_dir_all(assets).unwrap();
}

#[test]
fn a_plants_facts_read_without_opening_it_match_its_draft() {
    let mut lib = Library::open(None);
    for key in ["tg_english_oak_full", "alpine_fir", "wild_cherry"] {
        let id = lib.find("flora", key, true).unwrap();
        assert!(lib.draft(&id).is_none() || key == FIRST.1);
        let unopened = Library::open(None).plant(&id);
        lib.open_draft(&id).unwrap();
        let opened = lib.plant(&id);
        assert!(unopened.profile.is_some(), "{key}");
        assert_eq!(unopened.profile, opened.profile, "{key}");
        assert_eq!(unopened.height, opened.height, "{key}");
    }
}

#[test]
fn search_filters_by_group_and_tag() {
    let lib = Library::open(None);
    let studio = lib.search(&Query {
        groups: vec![STUDIO_GROUP.into()],
        ..Query::default()
    });
    assert_eq!(studio.len(), 19);
    assert!(
        studio
            .iter()
            .all(|id| lib.listed(id).unwrap().in_studio_collection())
    );

    let thorny = lib.search(&Query {
        tags: vec!["thorn-scrub".into()],
        ..Query::default()
    });
    assert!(!thorny.is_empty());
    assert!(thorny.iter().all(|id| {
        lib.listed(id)
            .unwrap()
            .tags
            .iter()
            .any(|t| t == "thorn-scrub")
    }));
    // A word of its description finds Basalt.
    let blocky = lib.search(&Query::text("blocky"));
    assert!(
        blocky
            .iter()
            .any(|id| lib.listed(id).unwrap().name == "Basalt")
    );
}
