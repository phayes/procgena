//! Per-recipe drafts. View and lighting state never enter the history.
use super::project::Project;
use crate::recipes::{Biomes, builtin_library, resolve, validate};
use procgena_biome::BiomeRecipe;
use procgena_core::library::{
    Entry, Layer, Library as CoreLibrary, link_parts, restore_references,
};
use procgena_core::recipe::Document;
use procgena_core::recipe::{diff, merge};
use procgena_gpu::Specimen;
use serde_json::Value;
use std::path::Path;

pub struct Draft {
    pub name: String,
    pub key: String,
    pub group: String,
    pub description: String,
    pub builtin: bool,
    pub detached: bool,
    pub imported: bool,
    pub prototype: Option<String>,
    pub saved: Specimen,
    pub current: Specimen,
    undo: Vec<Specimen>,
    redo: Vec<Specimen>,
    start: Option<Specimen>,
}

impl Draft {
    pub(super) fn new(p: Entry, value: Specimen) -> Self {
        Self {
            name: p.name.to_string(),
            key: p.key.to_string(),
            group: p.group.to_string(),
            description: p.description.to_string(),
            builtin: p.layer == Layer::BuiltIn,
            detached: false,
            imported: false,
            prototype: None,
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
            .chain(&mut self.start)
            .for_each(apply);
        self.saved = saved;
    }
    pub fn can_update(&self) -> bool {
        !self.builtin && !self.detached
    }
    pub fn dirty(&self) -> bool {
        self.current != self.saved
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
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
            self.undo.push(old);
            self.redo.clear();
        }
    }
    pub fn undo(&mut self) {
        self.edit(self.current.clone(), false);
        if let Some(v) = self.undo.pop() {
            self.redo.push(self.current.clone());
            self.current = v;
        }
    }
    pub fn redo(&mut self) {
        if let Some(v) = self.redo.pop() {
            self.undo.push(self.current.clone());
            self.current = v;
        }
    }
}

pub struct Library {
    pub items: Vec<Draft>,
    pub active: usize,
    pub project: Option<Project>,
    pub note: String,
    /// The built-in Biomes a World chooses among, or why they couldn't be
    /// read, once when the library opens.
    pub biomes: Biomes,
    /// The built-in recipes, when no project is open.
    builtin: Option<CoreLibrary>,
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

    /// The built-in Biomes, or none if they couldn't be read: see
    /// [`biomes`](Self::biomes) for why.
    pub fn biome_list(&self) -> &[BiomeRecipe] {
        self.biomes.as_deref().unwrap_or(&[])
    }

    pub fn open(root: Option<&Path>) -> Self {
        let mut lib = Self {
            items: Vec::new(),
            active: 0,
            project: None,
            note: String::new(),
            biomes: Ok(Vec::new()),
            builtin: None,
        };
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
        let r = lib.core();
        let biomes = BiomeRecipe::built_in(r);
        let mut items = Vec::new();
        for kind in r.kinds() {
            for e in r.entries(kind) {
                match resolve(r, kind, &e.key, e.layer) {
                    Ok(spec) => items.push(Draft::new(e, spec)),
                    Err(err) => issues.push(format!("{} / {}  {err}", kind, e.key)),
                }
            }
        }
        lib.biomes = biomes;
        lib.items = items;
        match super::collection::variations() {
            Ok(variants) => lib.items.extend(variants),
            Err(e) => issues.push(e),
        }
        lib.note = issues.join("\n");
        lib.active = lib
            .items
            .iter()
            .position(|d| d.key == "tg_english_oak_full" && d.builtin && d.current.kind == "flora")
            .unwrap_or(0);
        lib
    }

    pub fn current(&self) -> &Draft {
        &self.items[self.active]
    }

    /// A TreeGen file is a source for a new draft. Save always writes a
    /// project recipe, so loading the same JSON twice is harmless.
    pub fn import_treegen(
        &mut self,
        path: &Path,
        accept_base: impl FnOnce() -> bool,
    ) -> Result<usize, String> {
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
            key: format!("@treegen/{}", self.items.len()),
            name: name.to_owned(),
            description: format!("{species} from a TreeGen plant file."),
            group: "TreeGen imports".into(),
            base: None,
            tags: Vec::new(),
            aliases: Vec::new(),
        };
        let specimen = Specimen {
            kind: "flora",
            value: std::sync::Arc::new(procgena_core::recipe::to_value(&imported.options)),
        };
        validate(&specimen, &self.biomes)?;
        let mut draft = Draft::new(entry, specimen);
        draft.detached = true;
        draft.imported = true;
        self.note = imported.diagnostics.join("\n");
        self.items.push(draft);
        Ok(self.items.len() - 1)
    }
    /// Return the saved parent. An unsaved edit to a different draft
    /// must never change the controls on this one.
    pub fn base(&self) -> Option<&Draft> {
        let item = self.current();
        let kind = item.current.kind;
        let (layer, key) = if let Some(key) = &item.prototype {
            (Layer::BuiltIn, key.clone())
        } else if item.can_update() {
            let r = self.project.as_ref()?.library();
            let base = r
                .project_recipe(kind, &item.key)?
                .document
                .base
                .as_deref()?;
            if base == item.key {
                (Layer::BuiltIn, item.key.clone())
            } else {
                r.find_from(kind, base, Layer::Project).ok()?
            }
        } else {
            return None;
        };
        self.items.iter().find(|d| {
            d.current.kind == kind
                && d.key == key
                && d.builtin == (layer == Layer::BuiltIn)
                && d.prototype.is_none()
        })
    }
    pub fn selected(&mut self) -> &mut Draft {
        &mut self.items[self.active]
    }
    pub fn dirty(&self) -> bool {
        self.items.iter().any(Draft::dirty)
    }

    /// Built-in and Studio drafts have no project dependencies. Let the
    /// user try an idea first and choose a destination afterwards.
    pub fn switch_project(&mut self, root: &Path) -> Result<(), String> {
        if self
            .items
            .iter()
            .any(|d| !d.builtin && !d.imported && d.dirty())
        {
            return Err("Save or reset edits to project recipes before switching folders".into());
        }
        let mut fresh = Self::open(Some(root));
        if fresh.project.is_none() {
            return Err(fresh.note);
        }
        for (i, draft) in self
            .items
            .drain(..)
            .enumerate()
            .filter(|(_, d)| d.builtin || d.imported)
        {
            if draft.imported {
                if i == self.active {
                    fresh.active = fresh.items.len();
                }
                fresh.items.push(draft);
                continue;
            }
            if let Some(j) = fresh.items.iter().position(|other| {
                other.builtin
                    && other.current.kind == draft.current.kind
                    && other.key == draft.key
                    && other.prototype == draft.prototype
            }) {
                fresh.items[j] = draft;
                if i == self.active {
                    fresh.active = j;
                }
            }
        }
        *self = fresh;
        Ok(())
    }

    /// Explicit refresh preserves edits and history. The disk value becomes
    /// the new comparison and reset target. A deleted draft can be saved as new.
    pub fn refresh(&mut self) {
        let Some(project) = &self.project else { return };
        let mut fresh = Self::open(Some(project.root()));
        if fresh.project.is_none() {
            self.note = fresh.note;
            return;
        }
        for (i, mut item) in self.items.drain(..).enumerate() {
            let index = fresh.items.iter().position(|other| {
                other.current.kind == item.current.kind
                    && other.key == item.key
                    && other.builtin == item.builtin
            });
            let selected = if let Some(index) = index {
                let saved = fresh.items[index].saved.clone();
                item.rebase(saved, &self.biomes, fresh.core());
                let new = &mut fresh.items[index];
                new.current = item.current;
                new.start = item.start;
                new.undo = item.undo;
                new.redo = item.redo;
                index
            } else if item.dirty() || item.imported {
                item.detached = true;
                fresh.items.push(item);
                fresh.items.len() - 1
            } else {
                continue;
            };
            if i == self.active {
                fresh.active = selected;
            }
        }
        if fresh.note.is_empty() {
            fresh.note =
                "Reloaded project. Unsaved edits kept. Reset restores the disk version.".into();
        }
        *self = fresh;
    }

    pub fn save(&mut self, name: Option<&str>) -> Result<(), String> {
        let project = self.project.as_mut().ok_or("Open a project to save")?;
        let item = &mut self.items[self.active];
        let kind = item.current.kind;
        validate(&item.current, &self.biomes)?;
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
                base: (!item.detached).then(|| {
                    library.base_for(
                        kind,
                        key,
                        layer,
                        item.prototype.as_deref().unwrap_or(&item.key),
                    )
                }),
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
            let mut new = Draft::new(entry, recipe);
            std::mem::swap(&mut new.undo, &mut item.undo);
            std::mem::swap(&mut new.redo, &mut item.redo);
            if item.detached {
                *item = new;
            } else {
                item.current = item.saved.clone();
                self.active = self.items.len();
                self.items.push(new);
            }
        } else {
            item.saved = item.current.clone();
            // Re-resolve inherited variants without discarding unsaved drafts.
            for other in self.items.iter_mut().filter(|d| !d.builtin) {
                let Ok(p) = resolve(
                    project.library(),
                    other.current.kind,
                    &other.key,
                    Layer::Project,
                ) else {
                    continue;
                };
                other.rebase(p, &self.biomes, project.library());
            }
        }
        self.note = format!("Saved {}", path.display());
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
#[test]
fn a_new_destination_keeps_edits_and_uses_the_folder_name() {
    let root = std::env::temp_dir().join(format!("procgena-switch-{}", std::process::id()));
    let folder = root.join("Garden Studies");
    let mut lib = Library::open(None);
    lib.active = lib
        .items
        .iter()
        .position(|d| d.key == "wild_cherry")
        .unwrap();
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
    let parent = lib.active;
    assert_eq!(lib.current().name, "City oak");
    assert!(!lib.dirty());
    lib.selected().undo();
    assert_eq!(lib.current().current, original);
    lib.selected().redo();
    std::sync::Arc::make_mut(&mut spec.value)["recipe"]["forks"] = 3.into();
    lib.selected().edit(spec.clone(), false);
    lib.save(Some("City oak")).unwrap();
    let child = lib.active;
    assert_eq!(lib.current().key, "city_oak_2");
    assert_eq!(lib.base().unwrap().key, "city_oak");
    let mut more = spec.clone();
    std::sync::Arc::make_mut(&mut more.value)["recipe"]["branches"] = 12.into();
    lib.selected().edit(more, false);
    lib.active = parent;
    lib.selected().edit(original.seeded(1024), false);
    lib.save(None).unwrap();
    assert_eq!(lib.items[child].saved.seed(), 1024);
    lib.active = child;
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
    let again = Library::open(Some(&folder));
    let restored = again.items.iter().find(|d| d.key == "recovered").unwrap();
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
    for i in 0..library.items.len() {
        let d = &library.items[i];
        if d.prototype.is_none() {
            continue;
        }
        let spec = d.current.clone();
        let name = d.name.clone();
        library.active = i;
        library
            .save(Some(&name))
            .unwrap_or_else(|err| panic!("{name}: {err}"));
        saved.push((library.current().key.clone(), spec));
    }
    assert_eq!(saved.len(), 18);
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
    lib.active = lib
        .import_treegen(&source, || panic!("plain recipe"))
        .unwrap();
    let imported = lib.current().current.clone();
    assert_eq!(imported.value["recipe"]["heightMode"], "legacy");
    lib.selected().edit(imported.seeded(23), false);
    lib.selected().undo();
    assert_eq!(lib.current().current.seed(), 0);
    lib.selected().redo();
    let project = folder.join("Forest");
    lib.switch_project(&project).unwrap();
    lib.save(Some("River Oak")).unwrap();
    let restored = Library::open(Some(&project));
    let oak = restored
        .items
        .iter()
        .find(|d| d.key == "river_oak" && d.current.kind == "flora")
        .unwrap();
    assert_eq!(oak.current.seed(), 23);
    assert_eq!(oak.current.value["recipe"]["height"].as_f64(), Some(12.));
    assert_eq!(std::fs::read_to_string(&source).unwrap(), json);
    let graph = r#"{"kind":"treegen-plant","version":1,"species":"English Oak","shader":{"version":1,"vertex":[]}}"#;
    std::fs::write(&source, graph).unwrap();
    let count = lib.items.len();
    assert!(lib.import_treegen(&source, || false).is_err());
    assert_eq!(lib.items.len(), count);
    let draft = lib.import_treegen(&source, || true).unwrap();
    assert!(lib.items[draft].detached && lib.note.contains("shader graph"));
    assert_eq!(std::fs::read_to_string(&source).unwrap(), graph);
    let invalid = folder.join("scene.json");
    std::fs::write(&invalid, r#"{"kind":"treegen-scene"}"#).unwrap();
    let selected = lib.active;
    assert!(
        lib.import_treegen(&invalid, || panic!("invalid recipe"))
            .is_err()
    );
    assert_eq!(lib.active, selected);
    std::fs::remove_dir_all(folder).unwrap();
}
