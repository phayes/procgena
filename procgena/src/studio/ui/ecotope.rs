//! Edit frozen map keys directly. The normal Studio draft owns history and saving.
use super::*;
use procgena_core::ChildKey;
use serde_json::{Map, Value, json};
use std::sync::Arc;

const POINTS: [&str; 4] = ["flora", "stone", "deadwood", "mushroom"];
pub(super) fn add(map: &mut Map<String, Value>, prefix: &str, value: Value) {
    for n in 1.. {
        let key = format!("{prefix}_{n}");
        if !map.contains_key(&key) {
            map.insert(key, value);
            return;
        }
    }
}
/// What an Ecotope entry's asset is drawn from, as written: its recipe
/// reference, its base's, a TreeGen species, or "Custom settings". For a
/// link, what its reference names.
fn entry_source(asset: &Value) -> &str {
    let asset = procgena_core::library::link_parts(asset).map_or(asset, |(reference, _)| reference);
    asset
        .as_str()
        .or_else(|| asset["base"].as_str())
        .or_else(|| asset["recipe"]["species"].as_str())
        .unwrap_or("Custom settings")
}

fn defaults(cover: bool) -> Value {
    if cover {
        json!({"plant":"fern","density":1.0})
    } else {
        json!({"flora":{"base":"tg_scots_pine","game_level":"game"},"density":0.02,"spacing":3.0,"radius":0.2})
    }
}
fn add_layer(map: &mut Map<String, Value>, cover: bool) {
    let priority = (1u32..)
        .map(|n| if cover { n } else { n + 799 })
        .find(|p| !map.values().any(|v| v["priority"] == *p))
        .unwrap();
    add(
        map,
        if cover { "cover" } else { "points" },
        json!({
            "priority":priority,"algorithm":if cover{"cover"}else{"points"},
            "placement_level":0,"clearance":0.0,"cell":if cover{0.25}else{0.5},
            "entries":{"first":defaults(cover)}
        }),
    );
}
pub(super) fn number(
    ui: &mut Ui,
    v: &mut Value,
    key: &str,
    label: &str,
    range: std::ops::RangeInclusive<f32>,
    speed: f32,
) {
    ui.horizontal(|ui| {
        let mut x = v[key].as_f64().unwrap_or(if key == "max_slope" {
            90.
        } else if key == "patch_size" {
            5.
        } else {
            0.
        }) as f32;
        if ui
            .add(
                DragValue::new(&mut x)
                    .speed(speed)
                    .range(range)
                    .max_decimals(5),
            )
            .changed()
        {
            v[key] = x.into();
        }
        ui.label(label);
    });
}
pub(super) fn key_controls(ui: &mut Ui, key: &str) -> Option<String> {
    let mut action = None;
    ui.horizontal(|ui| {
        ui.menu_button("Rename", |ui| {
            let id = ui.id().with(key);
            let mut text = ui
                .data_mut(|d| d.get_temp::<String>(id))
                .unwrap_or_else(|| key.into());
            ui.add(TextEdit::singleline(&mut text).desired_width(142.));
            ui.weak("A new key changes the seed.");
            if let Err(e) = ChildKey::new(&text) {
                ui.colored_label(Color32::LIGHT_RED, e.to_string());
            } else if ui.button("Apply key").clicked() {
                action = Some(text.clone());
                ui.close();
            }
            ui.data_mut(|d| d.insert_temp(id, text));
        });
        if ui.small_button("Remove").clicked() {
            action = Some(String::new());
        }
    });
    action
}
pub(super) fn change_key(
    map: &mut Map<String, Value>,
    key: &str,
    action: Option<String>,
    error: &mut String,
) {
    if let Some(new) = action {
        if new == key {
            return;
        }
        if map.contains_key(&new) {
            *error = format!("Key {new} is already used");
            return;
        }
        let value = map.remove(key).unwrap();
        if !new.is_empty() {
            map.insert(new, value);
        }
    }
}
impl Editor {
    pub(super) fn ecotope_inspector(&mut self, ui: &mut Ui) {
        let draft = self.library.current();
        let mut spec = draft.current.clone();
        let mut value = (*spec.value).clone();
        caption(
            ui,
            if draft.builtin {
                "Ecotope  /  Built-in"
            } else {
                "Ecotope  /  Project"
            },
        );
        ui.add(Label::new(RichText::new(&draft.name).strong().size(21.)).truncate())
            .on_hover_text(&draft.description);
        super::inspector::names_and_tags(ui, draft);
        let mut seed = spec.seed();
        let mut reset = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding = vec2(6., 5.);
            ui.label("Seed");
            ui.add(DragValue::new(&mut seed));
            if ui.button("Reroll").clicked() {
                seed = next_seed(seed);
            }
            reset = ui
                .add_enabled(draft.dirty(), Button::new("Reset all"))
                .clicked();
        });
        value["default_seed"] = seed.into();
        ui.separator();
        let Some(layers) = value["layers"].as_object_mut() else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            caption(ui, "Layers");
            if ui.button("+ Points").clicked() {
                add_layer(layers, false)
            }
            if ui.button("+ Cover").clicked() {
                add_layer(layers, true)
            }
        });
        if let Some(label) = &self.inspector.picked_entry {
            ui.colored_label(LIME, format!("Selected   {label}"));
        }
        let mut error = String::new();
        let mut keys: Vec<_> = layers.keys().cloned().collect();
        keys.sort_by_key(|k| std::cmp::Reverse(layers[k]["priority"].as_u64()));
        ScrollArea::vertical()
            .id_salt((&draft.key, draft.builtin))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                for (index, key) in keys.iter().enumerate() {
                    let layer = &mut layers[key];
                    let mut action = None;
                    let cover = layer["algorithm"] == "cover";
                    let mut priority = layer["priority"].as_u64().unwrap_or_default() as u32;
                    let mut level = layer["placement_level"].as_u64().unwrap_or_default() as u8;
                    let selected = self
                        .inspector
                        .picked_entry
                        .as_ref()
                        .is_some_and(|s| s.starts_with(&format!("{key} / ")));
                    let title = format!(
                        "{priority}   {key}   ·   {}",
                        if cover { "cover" } else { "points" }
                    );
                    CollapsingHeader::new(
                        RichText::new(title)
                            .color(if selected { LIME } else { TEXT })
                            .strong(),
                    )
                    .id_salt((&draft.key, key))
                    .default_open(index == 0)
                    .show(ui, |ui| {
                        action = key_controls(ui, key);
                        ui.horizontal_wrapped(|ui| {
                            ui.add(DragValue::new(&mut priority));
                            ui.label("Priority");
                            ui.add(DragValue::new(&mut level).range(0..=15));
                            ui.label("Level");
                        });
                        layer["priority"] = priority.into();
                        layer["placement_level"] = level.into();
                        if !cover {
                            number(ui, layer, "clearance", "Clearance (m)", 0.0..=32., 0.01);
                        }
                        number(ui, layer, "cell", "Cell width (m)", 0.03125..=32., 0.005);
                        let Some(entries) = layer["entries"].as_object_mut() else {
                            return;
                        };
                        for (entry_index, entry_key) in entries
                            .keys()
                            .cloned()
                            .collect::<Vec<_>>()
                            .into_iter()
                            .enumerate()
                        {
                            let entry = &mut entries[&entry_key];
                            let mut edit = None;
                            let picked = self.inspector.picked_entry.as_deref()
                                == Some(&format!("{key} / {entry_key}"));
                            CollapsingHeader::new(RichText::new(&entry_key).color(if picked {
                                LIME
                            } else {
                                MUTED
                            }))
                            .id_salt((&draft.key, key, &entry_key))
                            .default_open(entry_index == 0)
                            .show(ui, |ui| {
                                edit = key_controls(ui, &entry_key);
                                let old = POINTS
                                    .into_iter()
                                    .find(|k| entry.get(*k).is_some())
                                    .unwrap_or("plant");
                                let source = entry_source(&entry[old]);
                                let label = reference_key(source);
                                let mut replacement = None;
                                ComboBox::from_id_salt("asset")
                                    .width(ui.available_width().min(214.))
                                    .selected_text(label)
                                    .show_ui(ui, |ui| {
                                        let query=super::search_picker(ui,"Filter recipes");
                                        for family in
                                            if cover { &["plant"][..] } else { &POINTS[..] }
                                        {
                                            caption(ui, family);
                                            for (d, _) in self.library.pickable(family).filter(|(d, _)| {
                                                    query.is_empty() || d.name.to_lowercase().contains(&query) || d.key.contains(&query)
                                            }) {
                                                let builtin = d.layer == Layer::BuiltIn;
                                                let name = if builtin {
                                                    d.name.clone()
                                                } else {
                                                    format!("{} · project", d.name)
                                                };
                                                if ui
                                                    .selectable_label(
                                                        names_recipe(source, &d.key, builtin),
                                                        name,
                                                    )
                                                    .clicked()
                                                {
                                                    // The reference, so later edits to the
                                                    // recipe reach the Ecotope; the inspector
                                                    // links it.
                                                    let reference = self.library.reference(d);
                                                    let source = if *family == "flora" {
                                                        json!({"base": reference, "game_level": "game"})
                                                    } else {
                                                        Value::String(reference)
                                                    };
                                                    replacement = Some((*family, source));
                                                }
                                            }
                                        }
                                    });
                                if let Some((k, source)) = replacement {
                                    entry.as_object_mut().unwrap().remove(old);
                                    entry[k] = source;
                                }
                                number(
                                    ui,
                                    entry,
                                    "density",
                                    if cover {
                                        "Crowns / m²"
                                    } else {
                                        "Instances / m²"
                                    },
                                    0.0..=1024.,
                                    if cover { 0.02 } else { 0.0001 },
                                );
                                {
                                    let mut variants = entry["variants"]
                                        .as_u64()
                                        .unwrap_or(if cover { 4 } else { 1 })
                                        as u32;
                                    ui.horizontal(|ui| {
                                        if ui
                                            .add(DragValue::new(&mut variants).range(1..=32))
                                            .changed()
                                        {
                                            entry["variants"] = variants.into();
                                        }
                                        ui.label("Specimens");
                                    });
                                }
                                if !cover {
                                    number(ui, entry, "conform", "Follow slope", 0.0..=1., 0.01);
                                    number(ui, entry, "lean", "Lean (°)", 0.0..=90., 0.1);
                                    number(ui, entry, "sink", "Sink (m)", 0.0..=32., 0.01);
                                    number(ui, entry, "spacing", "Spacing (m)", 0.0..=64., 0.05);
                                    number(ui, entry, "radius", "Footprint (m)", 0.0..=32., 0.01);
                                }
                                number(ui, entry, "max_slope", "Slope limit (°)", 0.0..=90., 0.5);
                                number(ui, entry, "clustering", "Clustering", 0.0..=1., 0.01);
                                number(
                                    ui,
                                    entry,
                                    "patch_size",
                                    "Patch size (m)",
                                    0.05..=1024.,
                                    0.1,
                                );
                                let [mut lo, mut hi]: [f32; 2] =
                                    serde_json::from_value(entry["size"].clone())
                                        .unwrap_or([1., 1.]);
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .add(DragValue::new(&mut lo).speed(0.01).range(0.01..=hi))
                                        .changed()
                                    {
                                        entry["size"] = json!([lo, hi]);
                                    }
                                    if ui
                                        .add(DragValue::new(&mut hi).speed(0.01).range(lo..=20.))
                                        .changed()
                                    {
                                        entry["size"] = json!([lo, hi]);
                                    }
                                    ui.label("Scale");
                                });
                            });
                            change_key(entries, &entry_key, edit, &mut error);
                        }
                        if ui.button("+ Entry").clicked() {
                            add(entries, "entry", defaults(cover))
                        }
                    });
                    change_key(layers, key, action, &mut error);
                    ui.separator();
                }
            });
        if !error.is_empty() {
            self.library.note = error;
        }
        // A picked asset, or a change inside a linked one, is linked again.
        if !reset && value != *spec.value {
            let core = self.library.core();
            match settle_links(core, crate::recipes::ECOTOPE, &spec.value, &mut value) {
                Ok(()) => spec.value = Arc::new(value),
                Err(error) => self.library.note = error,
            }
        }
        let draft = self.library.selected();
        if reset {
            spec = draft.saved.clone()
        }
        if draft.current != spec || draft.adjusting() {
            draft.edit(spec, ui.input(|i| i.pointer.primary_down()));
        }
    }
}

#[test]
fn edit_and_reopen_ecotope() {
    let folder = std::env::temp_dir().join(format!("procgena-eco-{}", std::process::id()));
    let mut editor = Editor::launch(
        Library::open(Some(&folder)),
        ["--ecotope"].into_iter().map(Into::into),
    );
    assert_eq!(editor.library.current().key, "pine_forest_floor");
    let mut next = editor.displayed().clone();
    let mut value = (*next.value).clone();
    let layers = value["layers"].as_object_mut().unwrap();
    layers.remove("logs");
    layers["pines"]["entries"]
        .as_object_mut()
        .unwrap()
        .remove("pine_small");
    add_layer(layers, true);

    // The inspector links the new layer's references.
    settle_links(
        editor.library.core(),
        crate::recipes::ECOTOPE,
        &next.value,
        &mut value,
    )
    .unwrap();
    next.value = Arc::new(value);
    editor.library.selected().edit(next, false);
    editor.library.selected().undo();
    assert!(editor.displayed().value["layers"]["logs"].is_object());
    editor.library.selected().redo();
    editor.library.save(Some("Pine clearing")).unwrap();
    let name = editor.library.current().key.clone();
    let mut restored = Library::open(Some(&folder));
    let item = restored.open_key(crate::recipes::ECOTOPE, &name, false);
    let layers = &item.current.value["layers"];
    assert!(layers["logs"].is_null());
    assert!(layers["pines"]["entries"]["pine_small"].is_null());
    assert_eq!(layers["cover_1"]["algorithm"], "cover");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_built_in_ecotope_shows_its_assets_by_key() {
    let mut lib = Library::open(None);
    let draft = lib.open_key(crate::recipes::ECOTOPE, "pine_forest_floor", true);
    let boulders = &draft.current.value["layers"]["boulders"]["entries"];
    let (_, entry) = boulders.as_object().unwrap().iter().next().unwrap();
    let source = entry_source(&entry["stone"]);
    assert_eq!(source, "builtin:lichen_boulder");
    assert_eq!(reference_key(source), "lichen_boulder");
    assert!(names_recipe(source, "lichen_boulder", true));
}

/// A project with a fern and a boulder of its own, an Ecotope `my_floor`
/// that names both, and a Biome `my_biome` that names the Ecotope. Each
/// test passes its own `name`, so tests don't share a folder.
#[cfg(test)]
fn project_with_references(name: &str) -> std::path::PathBuf {
    use procgena_core::library::recipe_path;
    let folder = std::env::temp_dir().join(format!("procgena-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let lib = Library::open(Some(&folder));
    let recipes = lib.project.as_ref().unwrap().recipes();
    for (kind, key, text) in [
        (
            "stone",
            "my_boulder",
            "base: boulder\nstone:\n  scale: 1.5\n",
        ),
        ("plant", "my_fern", "base: fern\nplant:\n  width: 0.04\n"),
        (
            "ecotope",
            "my_floor",
            "ecotope:
  default_seed: 5
  layers:
    stones:
      priority: 900
      algorithm: points
      entries:
        own_stone: { stone: my_boulder, density: 0.05, spacing: 2.0, variants: 3 }
    ground:
      priority: 100
      algorithm: cover
      entries:
        own_fern: { plant: {base: my_fern, width: 0.05}, density: 1.0 }
",
        ),
        (
            "biome",
            "my_biome",
            "biome:\n  terrain: rolling_hills\n  ecotopes:\n    floor: { ecotope: my_floor }\n",
        ),
    ] {
        let path = recipe_path(recipes, kind, key);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    folder
}

/// Every copy `ecotope` places on a small flat patch, written out.
#[cfg(test)]
fn placed(ecotope: &procgena_biome::Ecotope) -> Vec<String> {
    use procgena_biome::{PlacementArea, PlacementInput};
    let area = PlacementArea::new(glam::DVec2::new(10., -6.), glam::Vec2::splat(16.));
    let input = PlacementInput::new(&procgena_core::FlatGround, area, ecotope.default_seed);
    let placement = ecotope.place(&input).unwrap();
    placement
        .layers()
        .iter()
        .flat_map(|layer| layer.copies().iter().map(|copy| format!("{copy:?}")))
        .collect()
}

/// The project draft of `kind` named `key` in `lib`, opened if need be.
#[cfg(test)]
fn project_draft<'a>(
    lib: &'a mut Library,
    kind: &str,
    key: &str,
) -> &'a crate::studio::library::Draft {
    lib.open_key(kind, key, false)
}

/// Makes the project draft of `kind` named `key` the active one, edits its
/// settings with `change` as its inspector does (see [`inspect`]) and
/// saves it.
#[cfg(test)]
fn edit_and_save(lib: &mut Library, kind: &str, key: &str, change: impl FnOnce(&mut Value)) {
    inspect(lib, kind, key, change);
    lib.save(None).unwrap();
}

#[test]
fn a_project_ecotope_and_biome_save_their_references_and_read_back() {
    use crate::recipes::{BIOME, ECOTOPE, biome, ecotope};
    use procgena_core::library::recipe_path;
    let folder = project_with_references("references-saved");
    let mut lib = Library::open(Some(&folder));
    let floor = project_draft(&mut lib, ECOTOPE, "my_floor").current.clone();

    // Saving each, with a change elsewhere, writes the references. The
    // Biome is taken once the Ecotope it names has changed.
    edit_and_save(&mut lib, ECOTOPE, "my_floor", |value| {
        value["layers"]["stones"]["priority"] = json!(901);
    });
    let valley = project_draft(&mut lib, BIOME, "my_biome").current.clone();
    let floor_in_valley = &valley.value["ecotopes"]["floor"]["ecotope"]["$resolved"];
    assert_eq!(floor_in_valley["layers"]["stones"]["priority"], 901);
    edit_and_save(&mut lib, BIOME, "my_biome", |value| {
        value["ecotopes"]["floor"]["weight"] = json!(0.5);
    });
    let recipes = lib.project.as_ref().unwrap().recipes().to_path_buf();
    let text = std::fs::read_to_string(recipe_path(&recipes, ECOTOPE, "my_floor")).unwrap();
    assert!(!text.contains('$'), "{text}");
    assert!(text.contains("stone: my_boulder"), "{text}");
    assert!(text.contains("base: my_fern"), "{text}");
    let text = std::fs::read_to_string(recipe_path(&recipes, BIOME, "my_biome")).unwrap();
    assert!(!text.contains('$') && !text.contains("layers"), "{text}");
    assert!(text.contains("ecotope: my_floor"), "{text}");

    // Read back, they hold the same settings and place the same copies.
    let mut restored = Library::open(Some(&folder));
    let mut expected = (*floor.value).clone();
    expected["layers"]["stones"]["priority"] = json!(901);
    let read = &project_draft(&mut restored, ECOTOPE, "my_floor").current;
    assert_eq!(*read.value, expected);
    let before = ecotope(&floor).unwrap();
    let after = ecotope(read).unwrap();
    assert_eq!(placed(&after), placed(&before));
    assert!(!placed(&after).is_empty());

    let mut expected = (*valley.value).clone();
    expected["ecotopes"]["floor"]["weight"] = json!(0.5);
    let read = &project_draft(&mut restored, BIOME, "my_biome").current;
    assert_eq!(*read.value, expected);
    let before = biome(&valley).unwrap();
    let after = biome(read).unwrap();
    assert_eq!(
        placed(&after.ecotope_rules[0].ecotope),
        placed(&before.ecotope_rules[0].ecotope)
    );
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn editing_a_project_plant_changes_the_ecotope_that_names_it() {
    use crate::recipes::{ECOTOPE, ecotope};
    use procgena_biome::AssetOptions;
    use procgena_core::library::recipe_path;
    let folder = project_with_references("references-followed");
    let mut lib = Library::open(Some(&folder));
    edit_and_save(&mut lib, ECOTOPE, "my_floor", |value| {
        value["layers"]["stones"]["priority"] = json!(901);
    });
    let recipes = lib.project.as_ref().unwrap().recipes().to_path_buf();
    let saved = std::fs::read_to_string(recipe_path(&recipes, ECOTOPE, "my_floor")).unwrap();

    // The fern's lean, which the Ecotope doesn't change.
    let lean = |spec: &crate::studio::library::Draft| {
        let floor = ecotope(&spec.current).unwrap();
        let ground = &floor.layers[&ChildKey::from_static("ground")];
        let entry = &ground.entries[&ChildKey::from_static("own_fern")];
        let AssetOptions::Plant(fern) = entry.asset.options() else {
            panic!("expected a plant");
        };
        (fern.lean, fern.width)
    };
    let (old_lean, width) = lean(project_draft(&mut lib, ECOTOPE, "my_floor"));
    assert_eq!(width, 0.05);
    assert_ne!(old_lean, 0.9);
    edit_and_save(&mut lib, "plant", "my_fern", |value| {
        value["lean"] = json!(0.9);
    });

    // The open Ecotope follows at once, its file is untouched, and it
    // reads the new fern when opened again.
    assert_eq!(
        lean(project_draft(&mut lib, ECOTOPE, "my_floor")),
        (0.9, 0.05)
    );
    let text = std::fs::read_to_string(recipe_path(&recipes, ECOTOPE, "my_floor")).unwrap();
    assert_eq!(text, saved);
    let mut restored = Library::open(Some(&folder));
    assert_eq!(
        lean(project_draft(&mut restored, ECOTOPE, "my_floor")),
        (0.9, 0.05)
    );
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn an_entry_changed_in_the_inspector_saves_its_change() {
    use crate::recipes::ECOTOPE;
    use procgena_core::library::recipe_path;
    let folder = project_with_references("references-replaced");
    let mut lib = Library::open(Some(&folder));

    // As the picker does: the fern's link is replaced whole, by a built-in's
    // key, and the entry's density changes too.
    edit_and_save(&mut lib, ECOTOPE, "my_floor", |value| {
        let entry = &mut value["layers"]["ground"]["entries"]["own_fern"];
        entry["plant"] = json!("moss");
        entry["density"] = json!(3.0);
    });
    let recipes = lib.project.as_ref().unwrap().recipes().to_path_buf();
    let text = std::fs::read_to_string(recipe_path(&recipes, ECOTOPE, "my_floor")).unwrap();
    assert!(
        text.contains("plant: moss") && !text.contains("my_fern"),
        "{text}"
    );

    // Read back, the entry is the moss, linked again, with its density.
    let mut restored = Library::open(Some(&folder));
    let floor = &project_draft(&mut restored, ECOTOPE, "my_floor").current;
    let entry = &floor.value["layers"]["ground"]["entries"]["own_fern"];
    assert_eq!(entry_source(&entry["plant"]), "moss");
    assert_eq!(entry["density"], 3.0);
    std::fs::remove_dir_all(folder).unwrap();
}

/// Edits the project draft of `kind` named `key` as its inspector does:
/// applies `change` to its settings, then settles its links.
#[cfg(test)]
fn inspect(lib: &mut Library, kind: &str, key: &str, change: impl FnOnce(&mut Value)) {
    let id = lib.find(kind, key, false).unwrap();
    lib.activate(id).unwrap();
    let mut spec = lib.current().current.clone();
    let mut value = (*spec.value).clone();
    change(&mut value);
    settle_links(lib.core(), kind, &spec.value, &mut value).unwrap();
    spec.value = Arc::new(value);
    lib.selected().edit(spec, false);
}

/// The two halves of the link at `path` in `value`.
#[cfg(test)]
fn link_at<'a>(value: &'a Value, path: &str) -> (&'a Value, &'a Value) {
    let found = path.split('.').fold(value, |value, key| &value[key]);
    procgena_core::library::link_parts(found)
        .unwrap_or_else(|| panic!("no link at {path}: {found}"))
}

#[test]
fn a_picked_reference_is_linked_by_the_library() {
    use crate::recipes::{BIOME, ECOTOPE};
    let folder = project_with_references("references-picked");
    let mut lib = Library::open(Some(&folder));

    // As the pickers write them: a built-in's key, and a project's.
    inspect(&mut lib, ECOTOPE, "my_floor", |value| {
        value["layers"]["ground"]["entries"]["own_fern"]["plant"] = json!("moss");
    });
    inspect(&mut lib, BIOME, "my_biome", |value| {
        value["terrain"] = json!("dunes");
        value["ecotopes"]["floor"]["ecotope"] = json!("my_floor");
    });

    // Each is a link to the settings the library gives for it.
    let floor = project_draft(&mut lib, ECOTOPE, "my_floor")
        .current
        .value
        .clone();
    let valley = project_draft(&mut lib, BIOME, "my_biome")
        .current
        .value
        .clone();
    let core = lib.core();
    let typed = |kind: &str, key: &str| {
        let mut value = core.settings(kind, key).unwrap();
        core.relink(kind, &mut value).unwrap();
        value
    };
    let (reference, settings) = link_at(&floor, "layers.ground.entries.own_fern.plant");
    assert_eq!(reference, "moss");
    assert_eq!(*settings, typed("plant", "moss"));
    let (reference, settings) = link_at(&valley, "terrain");
    assert_eq!(reference, "dunes");
    assert_eq!(*settings, typed("terrain", "dunes"));
    let (reference, settings) = link_at(&valley, "ecotopes.floor.ecotope");
    assert_eq!(reference, "my_floor");
    assert_eq!(*settings, typed(ECOTOPE, "my_floor"));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn an_edit_inside_a_link_goes_into_its_reference() {
    use crate::recipes::{BIOME, ECOTOPE, ecotope};
    use procgena_biome::AssetOptions;
    use procgena_core::library::recipe_path;
    let folder = project_with_references("references-edited");
    let mut lib = Library::open(Some(&folder));
    let fern = "layers.ground.entries.own_fern.plant";

    // A change made in the fern's settings alone becomes a change over
    // the fern it names, and is saved.
    inspect(&mut lib, ECOTOPE, "my_floor", |value| {
        let link = fern
            .split('.')
            .fold(&mut *value, |value, key| &mut value[key]);
        link["$resolved"]["lean"] = json!(0.9);
    });
    let floor = &project_draft(&mut lib, ECOTOPE, "my_floor").current.value;
    let (reference, settings) = link_at(floor, fern);
    assert_eq!(
        *reference,
        json!({ "base": "my_fern", "width": 0.05, "lean": 0.9 })
    );
    assert_eq!(settings["lean"], 0.9);
    lib.save(None).unwrap();
    let recipes = lib.project.as_ref().unwrap().recipes().to_path_buf();
    let text = std::fs::read_to_string(recipe_path(&recipes, ECOTOPE, "my_floor")).unwrap();
    assert!(text.contains("lean: 0.9") && !text.contains('$'), "{text}");
    let mut restored = Library::open(Some(&folder));
    let floor = ecotope(&project_draft(&mut restored, ECOTOPE, "my_floor").current).unwrap();
    let ground = &floor.layers[&ChildKey::from_static("ground")];
    let AssetOptions::Plant(plant) = ground.entries[&ChildKey::from_static("own_fern")]
        .asset
        .options()
    else {
        panic!("expected a plant");
    };
    assert_eq!((plant.lean, plant.width), (0.9, 0.05));

    // Inside a link inside a link: the fern of the Biome's Ecotope.
    let mut lib = restored;
    let nested = format!("ecotopes.floor.ecotope.$resolved.{fern}");
    inspect(&mut lib, BIOME, "my_biome", |value| {
        let link = nested
            .split('.')
            .fold(&mut *value, |value, key| &mut value[key]);
        link["$resolved"]["lean"] = json!(0.3);
    });
    let valley = &project_draft(&mut lib, BIOME, "my_biome").current.value;
    let (reference, settings) = link_at(valley, "ecotopes.floor.ecotope");
    let changed = &reference["layers"]["ground"]["entries"]["own_fern"]["plant"];
    assert_eq!(reference["base"], "my_floor");
    assert_eq!(changed["lean"], 0.3);
    assert_eq!(link_at(settings, fern).1["lean"], 0.3);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn rebasing_after_a_save_never_mixes_two_settings_in_a_link() {
    use crate::recipes::ECOTOPE;
    use procgena_core::library::recipe_path;
    let folder = std::env::temp_dir().join(format!("procgena-rebased-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let lib = Library::open(Some(&folder));
    let recipes = lib.project.as_ref().unwrap().recipes().to_path_buf();
    for (kind, key, text) in [
        (
            "stone",
            "my_boulder",
            "base: river_stone\nstone:\n  scale: 1.5\n",
        ),
        (
            "ecotope",
            "my_floor",
            "ecotope:\n  layers:\n    stones:\n      priority: 900\n      algorithm: points\n      entries:\n        own: { stone: my_boulder, density: 0.05 }\n",
        ),
    ] {
        let path = recipe_path(&recipes, kind, key);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let mut lib = Library::open(Some(&folder));
    let river = lib.core().settings("stone", "river_stone").unwrap();
    assert_ne!(river["default_seed"], 777);

    // The Ecotope's stone is changed to the river stone, unsaved; then the
    // boulder it named is saved with a seed the river stone doesn't have.
    let stone = "layers.stones.entries.own.stone";
    inspect(&mut lib, ECOTOPE, "my_floor", |value| {
        value["layers"]["stones"]["entries"]["own"]["stone"] = json!("river_stone");
    });
    edit_and_save(&mut lib, "stone", "my_boulder", |value| {
        value["default_seed"] = json!(777);
    });

    // The unsaved Ecotope keeps its river stone, whole.
    let floor = project_draft(&mut lib, ECOTOPE, "my_floor");
    assert!(floor.dirty());
    let current = floor.current.value.clone();
    let (reference, settings) = link_at(&current, stone);
    assert_eq!(reference, "river_stone");
    assert_eq!(settings["default_seed"], river["default_seed"]);
    let mut relinked = (*current).clone();
    lib.core().relink(ECOTOPE, &mut relinked).unwrap();
    assert_eq!(relinked, *current);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_recipe_picked_with_unsaved_changes_is_referenced_and_followed() {
    use crate::recipes::{BIOME, ECOTOPE};
    use procgena_core::library::recipe_path;
    let folder = project_with_references("references-unsaved");
    let mut lib = Library::open(Some(&folder));
    let recipes = lib.project.as_ref().unwrap().recipes().to_path_buf();
    let typed = |lib: &Library, kind: &str, key: &str| {
        let mut value = lib.core().settings(kind, key).unwrap();
        lib.core().relink(kind, &mut value).unwrap();
        value
    };
    // What a picker writes for the project recipe of `kind` named `key`.
    let picked = |lib: &Library, kind: &str, key: &str| {
        let (entry, _) = lib
            .pickable(kind)
            .find(|(e, _)| e.key == key && e.layer == Layer::Project)
            .unwrap();
        lib.reference(entry)
    };

    // The project fern and floor, each changed and not saved.
    inspect(&mut lib, "plant", "my_fern", |value| {
        value["lean"] = json!(0.7)
    });
    inspect(&mut lib, ECOTOPE, "my_floor", |value| {
        value["layers"]["stones"]["priority"] = json!(901);
    });

    // Picked as the pickers do, each is a reference to the saved recipe.
    let fern = picked(&lib, "plant", "my_fern");
    let floor = picked(&lib, ECOTOPE, "my_floor");
    assert_eq!((fern.as_str(), floor.as_str()), ("my_fern", "my_floor"));
    inspect(&mut lib, ECOTOPE, "my_floor", |value| {
        value["layers"]["ground"]["entries"]["own_fern"]["plant"] = json!(fern);
    });
    inspect(&mut lib, BIOME, "my_biome", |value| {
        value["ecotopes"]["floor"]["ecotope"] = json!(floor);
    });
    let value = project_draft(&mut lib, ECOTOPE, "my_floor")
        .current
        .value
        .clone();
    let (reference, settings) = link_at(&value, "layers.ground.entries.own_fern.plant");
    assert_eq!(reference, "my_fern");
    assert_eq!(*settings, typed(&lib, "plant", "my_fern"));
    assert_ne!(settings["lean"], json!(0.7));
    let value = project_draft(&mut lib, BIOME, "my_biome")
        .current
        .value
        .clone();
    let (reference, settings) = link_at(&value, "ecotopes.floor.ecotope");
    assert_eq!(reference, "my_floor");
    assert_ne!(settings["layers"]["stones"]["priority"], json!(901));

    // Saved, the fern's and the floor's edits reach what references them,
    // and the saved files name the keys.
    for (kind, key) in [
        ("plant", "my_fern"),
        (ECOTOPE, "my_floor"),
        (BIOME, "my_biome"),
    ] {
        let id = lib.find(kind, key, false).unwrap();
        lib.activate(id).unwrap();
        lib.save(None).unwrap();
    }
    let value = project_draft(&mut lib, ECOTOPE, "my_floor")
        .current
        .value
        .clone();
    let (_, settings) = link_at(&value, "layers.ground.entries.own_fern.plant");
    assert_eq!(settings["lean"], json!(0.7));
    let value = project_draft(&mut lib, BIOME, "my_biome")
        .current
        .value
        .clone();
    let (_, settings) = link_at(&value, "ecotopes.floor.ecotope");
    assert_eq!(settings["layers"]["stones"]["priority"], json!(901));
    let text = std::fs::read_to_string(recipe_path(&recipes, ECOTOPE, "my_floor")).unwrap();
    assert!(!text.contains('$') && !text.contains("lean"), "{text}");
    assert!(text.contains("plant: my_fern"), "{text}");
    let text = std::fs::read_to_string(recipe_path(&recipes, BIOME, "my_biome")).unwrap();
    assert!(!text.contains('$') && !text.contains("layers"), "{text}");
    assert!(text.contains("ecotope: my_floor"), "{text}");
    std::fs::remove_dir_all(folder).unwrap();
}
