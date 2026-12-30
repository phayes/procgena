//! Author keyed terrain filters. Placement and specimen settings stay in the Ecotope.
use super::ecotope::{add, change_key, key_controls, number};
use super::*;
#[cfg(test)]
use crate::recipes::BIOME;
use crate::recipes::ECOTOPE;
use procgena_terrain::{Flags, Landform};
use serde_json::{Value, json};
use std::sync::Arc;

fn tags(
    ui: &mut Ui,
    title: &str,
    values: &mut Value,
    choices: impl Iterator<Item = (&'static str, Option<[u8; 3]>)>,
) {
    let names = values.as_array_mut().expect("serialized tag list");
    ui.weak(title);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(3., 3.);
        for (tag, colour) in choices {
            let selected = names.iter().position(|v| v == tag);
            let mut label = egui::text::LayoutJob::default();
            if let Some([r, g, b]) = colour {
                label.append(
                    "● ",
                    0.,
                    egui::TextFormat::simple(FontId::proportional(13.), Color32::from_rgb(r, g, b)),
                );
            }
            label.append(
                tag,
                0.,
                egui::TextFormat::simple(FontId::proportional(14.), TEXT),
            );
            if ui.selectable_label(selected.is_some(), label).clicked() {
                if let Some(i) = selected {
                    names.remove(i);
                } else {
                    names.push(tag.into());
                }
            }
        }
    });
}

/// The reference a Biome's terrain or rule source holds, as written, or
/// `None` for inline settings.
fn source_reference(source: &Value) -> Option<&str> {
    source.as_str().or_else(|| {
        let (reference, _) = procgena_core::library::link_parts(source)?;
        procgena_core::library::slot_reference(reference)
    })
}

/// The name a Biome's terrain or rule source is shown by: the key its
/// reference names, or "Inline settings".
fn source_name(source: &Value) -> &str {
    source_reference(source).map_or("Inline settings", reference_key)
}

/// Shows the recipe of kind `kind` that `value`, a Biome's terrain or a
/// rule's Ecotope, names, and lets the user choose another. `target` names
/// the setting.
fn source_card(
    ui: &mut Ui,
    target: Id,
    kind: &'static str,
    value: &mut Value,
    picker: &mut Picker,
    (library, preview): (&Library, &Preview),
) {
    let current = source_reference(value)
        .and_then(|reference| named(library, kind, reference))
        .map_or(Current::Other(source_name(value)), Current::Recipe);
    let choice = picker.card(
        ui,
        target,
        CardSize::Large,
        current,
        (library, preview),
        || Scope::new(family(kind), &[kind]),
    );
    if let Some(Choice::Recipe(id)) = choice
        && let Some(entry) = library.entry(&id)
    {
        // The reference; the inspector links it.
        *value = library.reference(entry).into();
    }
}

impl Editor {
    pub(super) fn biome_inspector(&mut self, ui: &mut Ui, preview: &Preview) {
        let draft = self.library.current();
        let mut spec = draft.current.clone();
        let mut value = (*spec.value).clone();
        caption(
            ui,
            if draft.builtin {
                "Biome  /  Built-in"
            } else {
                "Biome  /  Project"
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

        caption(ui, "Terrain");
        source_card(
            ui,
            Id::new(("biome terrain", &draft.key)),
            TERRAIN,
            &mut value["terrain"],
            &mut self.picker,
            (&self.library, preview),
        );
        ui.separator();

        caption(ui, "Borders");
        ui.weak("Patches of this Biome reach into its neighbours, and theirs into it.");
        let borders = &mut value["borders"];
        number(ui, borders, "blend_metres", "Reach (m)", 1.0..=1000., 1.);
        number(
            ui,
            borders,
            "patch_metres",
            "Patch size (m)",
            1.0..=1000.,
            0.5,
        );
        ui.separator();
        let rules = value["ecotopes"]
            .as_object_mut()
            .expect("serialized rule map");
        ui.horizontal_wrapped(|ui| {
            caption(ui, "Ecotopes");
            let choice = self.picker.button(
                ui,
                Id::new(("biome rule", &draft.key)),
                "+ Ecotope",
                &self.library,
                || Scope::new(family(ECOTOPE), &[ECOTOPE]),
            );
            if let Some(Choice::Recipe(id)) = choice
                && let Some(entry) = self.library.entry(&id)
            {
                let rule = json!({
                    "ecotope": self.library.reference(entry),
                    "landforms": [],
                    "required": [],
                    "excluded": [],
                    "weight": 1.0,
                    "blend_metres": 0.0
                });
                add(rules, "rule", rule);
            }
        });
        ui.weak("Scroll to zoom. Click a specimen to inspect its rule. Coverage shows how rules overlap.");
        let mut error = String::new();
        ScrollArea::vertical()
            .id_salt((&draft.key, draft.builtin))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                for (index, key) in rules
                    .keys()
                    .cloned()
                    .collect::<Vec<_>>()
                    .into_iter()
                    .enumerate()
                {
                    let rule = &mut rules[&key];
                    let mut edit = None;
                    let picked = self
                        .inspector
                        .picked_entry
                        .as_ref()
                        .is_some_and(|s| s.starts_with(&format!("{key} / ")));
                    let title = format!("{key}   ·   {}", source_name(&rule["ecotope"]));
                    let [r, g, b] = crate::preview::rule_colour(index);
                    CollapsingHeader::new(RichText::new(title).strong().color(if picked {
                        LIME
                    } else {
                        Color32::from_rgb(r, g, b)
                    }))
                    .id_salt((&draft.key, &key))
                    .default_open(index == 0)
                    .show(ui, |ui| {
                        edit = key_controls(ui, &key);
                        source_card(
                            ui,
                            Id::new(("biome ecotope", &draft.key, &key)),
                            ECOTOPE,
                            &mut rule["ecotope"],
                            &mut self.picker,
                            (&self.library, preview),
                        );
                        number(ui, rule, "weight", "Weight", 0.0..=1., 0.01);
                        number(ui, rule, "blend_metres", "Blend (m)", 0.0..=128., 0.1);
                        tags(
                            ui,
                            "Landforms · any selected or all if empty",
                            &mut rule["landforms"],
                            Landform::ALL
                                .into_iter()
                                .map(|f| (f.name(), Some(f.colour()))),
                        );
                        for (field, title) in
                            [("required", "Require all"), ("excluded", "Exclude any")]
                        {
                            tags(
                                ui,
                                title,
                                &mut rule[field],
                                Flags::NAMED.into_iter().map(|(_, name)| (name, None)),
                            );
                        }
                    });
                    change_key(rules, &key, edit, &mut error);
                    ui.separator();
                }
            });
        if !error.is_empty() {
            self.library.note = error;
        }
        // A picked source, or a change inside a linked one, is linked again.
        if !reset && value != *spec.value {
            let core = self.library.core();
            match settle_links(core, crate::recipes::BIOME, &spec.value, &mut value) {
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
fn edit_and_reopen_biome() {
    let folder = std::env::temp_dir().join(format!("procgena-bio-{}", std::process::id()));
    let mut editor = Editor::launch(
        Library::open(Some(&folder)),
        ["--biome"].into_iter().map(Into::into),
    );
    assert_eq!(editor.library.current().key, "pine_glade");
    let mut next = editor.displayed().clone();

    let mut value = (*next.value).clone();
    value["terrain"] = json!("dunes");
    value["ecotopes"].as_object_mut().unwrap().remove("pines");
    value["ecotopes"]["glade"]["landforms"] = json!(["basin"]);
    value["ecotopes"]["glade"]["weight"] = json!(0.25);

    // The inspector links the picked Terrain.
    settle_links(
        editor.library.core(),
        crate::recipes::BIOME,
        &next.value,
        &mut value,
    )
    .unwrap();
    next.value = Arc::new(value);
    editor.library.selected().edit(next, false);
    editor.library.selected().undo();
    assert_eq!(
        source_reference(&editor.displayed().value["ecotopes"]["pines"]["ecotope"]),
        Some("builtin:pine_stand")
    );
    editor.library.selected().redo();
    editor.library.save(Some("Hollow")).unwrap();
    let mut restored = Library::open(Some(&folder));
    let item = restored.open_key(BIOME, "hollow", false);
    let spec = &item.current;
    assert_eq!(source_reference(&spec.value["terrain"]), Some("dunes"));
    let biome = crate::recipes::biome(spec).unwrap();
    assert_eq!(biome.ecotope_rules.len(), 1);
    assert_eq!(biome.ecotope_rules[0].landforms, [Landform::Basin]);
    assert_eq!(biome.ecotope_rules[0].weight, 0.25);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn editing_tags_preserves_project_links() {
    use procgena_core::library::recipe_path;
    let folder = std::env::temp_dir().join(format!("procgena-bio-links-{}", std::process::id()));
    let lib = Library::open(Some(&folder));
    let recipes = lib.project.as_ref().unwrap().recipes();
    for (kind, key, text) in [
        ("terrain", "my_hills", "base: rolling_hills"),
        ("ecotope", "my_grass", "base: meadow"),
        (
            "biome",
            "my_valley",
            "biome:\n  terrain: my_hills\n  ecotopes:\n    lawn: { ecotope: my_grass }",
        ),
    ] {
        let path = recipe_path(recipes, kind, key);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let mut lib = Library::open(Some(&folder));
    let valley = lib.find(BIOME, "my_valley", false).unwrap();
    lib.activate(valley).unwrap();
    let mut spec = lib.current().current.clone();
    assert_eq!(source_name(&spec.value["terrain"]), "my_hills");
    let rule = &mut Arc::make_mut(&mut spec.value)["ecotopes"]["lawn"];
    assert_eq!(source_name(&rule["ecotope"]), "my_grass");
    rule["landforms"] = json!(["plain"]);
    lib.selected().edit(spec, false);
    lib.save(None).unwrap();
    let text = std::fs::read_to_string(recipe_path(recipes, "biome", "my_valley")).unwrap();
    assert!(
        text.contains("my_grass") && text.contains("my_hills") && !text.contains("$resolved"),
        "{text}"
    );
    let mut restored = Library::open(Some(&folder));
    let item = restored.open_key(BIOME, "my_valley", false);
    let biome = crate::recipes::biome(&item.current).unwrap();
    assert_eq!(biome.ecotope_rules[0].landforms, [Landform::Plain]);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_built_in_biome_shows_its_sources_by_key() {
    let mut lib = Library::open(None);
    let draft = lib.open_key(BIOME, "pine_glade", true);
    let terrain = &draft.current.value["terrain"];
    assert_eq!(source_reference(terrain), Some("builtin:rolling_hills"));
    assert_eq!(source_name(terrain), "rolling_hills");
    let rules = draft.current.value["ecotopes"].as_object().unwrap();
    for rule in rules.values() {
        let name = source_name(&rule["ecotope"]);
        assert!(!name.contains(':'), "{name}");
    }
}
