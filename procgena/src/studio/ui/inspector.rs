//! The inspector is a view of native settings, never another recipe schema.
//! Part selection narrows that view. Edits always address recipe parameters.
#[cfg(test)]
mod attachment;
mod flora;
mod widgets;
use super::super::library::Draft;
use super::*;
use procgena_core::library::{Entry, Layer};
use procgena_core::meta::{
    ChoiceLists, ControlKind, Scale, SettingLayout, SettingMeta, choice_index, pick_choice,
};
use procgena_gpu::part;
use serde_json::Value;
use std::sync::Arc;
pub(super) use widgets::setting;

#[derive(Default)]
pub(crate) struct Inspector {
    pub(crate) picked_entry: Option<String>,
    scope: Option<&'static str>,
    tab: flora::Tab,
    raw: Option<flora::RawRecipe>,
    search: String,
    changed: bool,
    pub(crate) inherited: bool,
    instance: Option<u32>,
    picked_class: Option<u32>,
}
impl Inspector {
    pub fn select(&mut self, kind: &str, id: u32) {
        let tag = id >> 24;
        self.inherited = false;
        self.scope = part(kind, tag);
        self.tab = flora::Tab::Shape;
        self.instance = self.scope.map(|_| id & 0xffffff);
        self.picked_class = (kind == "flora" && self.scope.is_some()).then_some(tag);
        self.search.clear();
        self.changed = false;
    }
    fn filter(&mut self, ui: &mut Ui, s: &Specimen) -> u32 {
        let meta = &metadata(s.kind).0;
        let mut next = self.scope;
        let mut options = vec![(None, "All", "Inspect the whole specimen")];
        options.extend(meta.parts.iter().map(|(key, info)| {
            (
                Some(key.as_str()),
                info.name.as_str(),
                info.description.as_str(),
            )
        }));
        let columns = if options.len() > 4 {
            options.len().div_ceil(2)
        } else {
            options.len()
        };
        if s.kind != TERRAIN {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing = vec2(3., 3.);
                ui.spacing_mut().button_padding = vec2(2., 3.);
                for row in options.chunks(columns) {
                    let (_, strip) = ui.allocate_space(vec2(ui.available_width(), 26.));
                    let gap = ui.spacing().item_spacing.x;
                    let step = (strip.width() + gap) / row.len() as f32;
                    for (i, &(key, name, description)) in row.iter().enumerate() {
                        let origin = strip.left_top() + vec2(i as f32 * step, 0.);
                        let rect = Rect::from_min_size(origin, vec2(step - gap, strip.height()));
                        let active = next == key;
                        let text =
                            RichText::new(name)
                                .size(13.)
                                .color(if active { LIME } else { TEXT });
                        let button =
                            Button::new(text)
                                .truncate()
                                .fill(if active { ACTIVE } else { INK });
                        if ui.place(rect, button).on_hover_text(description).clicked() {
                            next = key;
                            self.changed = false;
                            self.search.clear();
                            self.instance = None;
                        }
                    }
                }
            });
        }
        if next != self.scope {
            self.scope = next;
            self.instance = None;
            self.search.clear();
            self.changed = false;
            self.inherited = false;
        }
        // Allocate the trailing button first. Its natural width varies
        // with font metrics and display scale.
        trailing_row(ui, |ui| {
            if ui
                .toggle_value(&mut self.changed, "Changed")
                .on_hover_text("Only unsaved settings")
                .changed()
            {
                self.inherited = false;
                self.scope = None;
                self.instance = None;
            }
            let search = ui.add(
                TextEdit::singleline(&mut self.search)
                    .desired_width(f32::INFINITY)
                    .hint_text("Find a setting")
                    .margin(Margin::symmetric(6, 5)),
            );
            if search.changed() && !self.search.is_empty() {
                self.scope = None;
                self.instance = None;
            }
            if search.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                self.search.clear();
            }
        });
        if let (Some(id), Some(class)) = (self.instance, self.picked_class)
            && s.kind == "flora"
        {
            ui.weak(format!(
                "{} #{}",
                procgena_gpu::flora_rig::class_name(class),
                id + 1
            ));
        } else if let Some(id) = self.instance {
            ui.weak(format!(
                "Picked #{}  ·  Edits apply to this part type",
                id + 1
            ));
        }
        self.focus_mask(s.kind)
    }

    pub(super) fn focus_mask(&self, kind: &str) -> u32 {
        if kind == "flora"
            && self.instance.is_some()
            && let Some(class) = self.picked_class
        {
            return 1 << class;
        }
        match self.scope {
            None => 0,
            Some(key) => (1..=17)
                .filter(|&tag| part(kind, tag) == Some(key))
                .fold(0, |m, t| m | (1 << t)),
        }
    }
}

/// The choice lists that pick a texture by its key.
const TEXTURE_SLOTS: [&str; 6] = [
    "texture_sets",
    "bark_kinds",
    "bark_textures",
    "end_textures",
    "cap_textures",
    "stem_textures",
];

/// `defaults`, the choice lists of `kind`, with each built-in texture
/// titled as `textures`, the library's texture entries, name it. A stone's
/// texture sets also offer the project's textures, titled "· Project", in
/// place of built-in ones with the same key.
fn texture_choices(kind: &str, textures: &[Entry], defaults: &ChoiceLists) -> ChoiceLists {
    let mut lists = defaults.clone();

    // Built-in textures, by their titles in the library.
    for slot in TEXTURE_SLOTS {
        let Some(choices) = defaults.get(slot) else {
            continue;
        };
        let mut choices = choices.to_vec();
        for choice in &mut choices {
            if let Some(entry) = textures.iter().find(|entry| {
                entry.layer == Layer::BuiltIn && choice.value.as_str() == Some(entry.key.as_str())
            }) {
                choice.label.clone_from(&entry.name);
            }
        }
        lists = lists.with(slot, choices);
    }

    // The project's textures, for a stone's texture sets.
    if kind == "stone" {
        let slot = "texture_sets";
        for entry in textures.iter().filter(|e| e.layer == Layer::Project) {
            let mut choices = lists.get(slot).unwrap_or_default().to_vec();
            choices.retain(|c| {
                !c.value
                    .as_str()
                    .is_some_and(|s| s.eq_ignore_ascii_case(&entry.key))
            });
            choices.push(procgena_core::meta::Choice {
                value: Value::String(entry.key.clone()),
                label: format!("{} · Project", entry.name),
            });
            lists = lists.with(slot, choices);
        }
    }
    lists
}

impl Editor {
    pub(super) fn inspector(&mut self, ui: &mut Ui) {
        if self.library.current().current.kind == crate::recipes::BIOME {
            self.biome_inspector(ui);
            return;
        }
        if self.is_patch() {
            self.ecotope_inspector(ui);
            return;
        }
        if self.is_world() {
            self.world_inspector(ui);
            return;
        }
        let d = self.library.current();
        let initial = &d.current;
        let base = self.library.base();
        let mut next = initial.clone();
        let kind = initial.kind;
        ui.horizontal(|ui| {
            caption(
                ui,
                &format!(
                    "{}  /  {}",
                    family(kind),
                    if d.imported {
                        "TreeGen import"
                    } else if d.prototype.is_some() {
                        "Studio collection"
                    } else if d.builtin {
                        "Built-in"
                    } else {
                        "Project"
                    }
                ),
            );
            if d.dirty() {
                ui.colored_label(LIME, "• Edited");
            }
        });
        ui.add(Label::new(RichText::new(&d.name).strong().size(23.)).truncate())
            .on_hover_text(&d.description);
        if kind == "flora" {
            flora::identity(ui, d, &mut self.inspector);
        }
        if let Some(parent) = base {
            trailing_row(ui, |ui| {
                let i = &mut self.inspector;
                if ui
                    .toggle_value(&mut i.inherited, "Overrides")
                    .on_hover_text(
                        "Compare with the parent recipe and restore individual inherited values",
                    )
                    .changed()
                {
                    i.scope = None;
                    i.search.clear();
                    i.instance = None;
                    i.changed = false;
                }
                ui.add(
                    Label::new(RichText::new(format!("From {}", parent.name)).color(MUTED))
                        .truncate(),
                )
                .on_hover_text(&parent.name);
            });
        } else {
            self.inspector.inherited = false;
        }
        let comparison =
            |inherited: bool| base.filter(|_| inherited).map_or(&d.saved, |p| &p.saved);
        let saved = comparison(self.inspector.inherited);
        if d.imported {
            ui.colored_label(LIME, "Save as a recipe to place this plant in an Ecotope.");
        } else if d.detached {
            ui.colored_label(LIME, "Source unavailable. Save as a new recipe.");
        }
        ui.horizontal(|ui| {
            ui.label("Seed");
            let mut seed = next.seed();
            let edit = if kind == "flora" {
                ui.add(
                    DragValue::new(&mut seed)
                        .range(0..=FLORA_SEEDS - 1)
                        .speed(1.),
                )
            } else {
                ui.add(DragValue::new(&mut seed).speed(1.))
            };
            if edit.changed() {
                next = next.seeded(seed);
            }
            if seed != saved.seed() && restore(ui) {
                next = next.seeded(saved.seed());
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button("Reroll")
                    .on_hover_text("New seed  ·  R")
                    .clicked()
                {
                    next = next.seeded(next_specimen_seed(kind, seed));
                }
            });
        });
        ui.separator();
        let inspector = &mut self.inspector;
        self.view.focus = inspector.filter(ui, initial);
        let saved = comparison(inspector.inherited);
        if self.view.focus == 0 {
            self.view.isolate = false;
        }
        let (meta, lists) = metadata(kind);
        if kind == "flora" {
            flora::show(
                ui,
                inspector,
                &mut self.view,
                &self.library.core().entries("texture"),
                &d.key,
                &mut next,
                saved,
            );
        } else {
            let query = inspector.search.trim().to_lowercase();
            let changes = inspector.changed || inspector.inherited;
            let filtered = changes || !query.is_empty();
            let scope = inspector.scope;
            let textures = self.library.core().entries("texture");
            let lists = &texture_choices(kind, &textures, lists);
            let mut layout = meta.layout(&initial.value);
            for section in &mut layout {
                for group in &mut section.groups {
                    let title = group.group.title.as_deref().unwrap_or("");
                    group.settings.retain(|row| {
                        if scope.is_some() && scope != row.part {
                            return false;
                        }
                        let altered = changed(row, initial, saved);
                        if changes && !altered {
                            return false;
                        }
                        if !row.shown && !(changes && altered) && group.group.custom.is_none() {
                            return false;
                        }
                        query.is_empty()
                            || format!(
                                "{} {title} {} {}",
                                section.section.title, row.meta.label, row.path
                            )
                            .to_lowercase()
                            .contains(&query)
                    });
                }
                section.groups.retain(|g| !g.settings.is_empty());
            }
            layout.retain(|s| !s.groups.is_empty());
            let id = (kind, &d.key, d.builtin, scope, filtered);
            ui.separator();
            ui.spacing_mut().item_spacing.y = 4.;
            ScrollArea::vertical()
                .id_salt(("parameters", id))
                .max_height((ui.available_height() - 46.).max(80.))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if layout.is_empty() {
                        ui.weak(if changes {
                            "No matching changes"
                        } else {
                            "No settings found"
                        });
                        if ui.button("Show all").clicked() {
                            *inspector = Inspector::default();
                        }
                    }
                    for (index, section) in layout.iter().enumerate() {
                        let title = &section.section.title;
                        let count = section
                            .groups
                            .iter()
                            .flat_map(|g| &g.settings)
                            .filter(|r| changed(r, initial, saved))
                            .count();
                        let mut heading = if count == 0 {
                            title.clone()
                        } else {
                            format!("{title}  ·  {count}")
                        };
                        let open = if kind == TERRAIN {
                            terrain::section(title, &mut heading, initial, &d.saved)
                        } else {
                            index == 0 || scope.is_some()
                        };
                        CollapsingHeader::new(
                            RichText::new(heading)
                                .strong()
                                .size(16.)
                                .color(if count > 0 { LIME } else { TEXT }),
                        )
                        .id_salt((id, title))
                        .default_open(open)
                        .open(filtered.then_some(true))
                        .show_unindented(ui, |ui| {
                            if kind == "plant" && title.starts_with("Cover") {
                                ui.weak("Used when growing this plant in a field.");
                            }
                            if kind == TERRAIN
                                && title == "Mountains"
                                && initial.value["base"]["mountains"]["coverage"] == 0.0
                            {
                                ui.weak("Increase coverage to see ridges or trenches.");
                            }
                            for g in &section.groups {
                                let group = g.group.title.as_deref().unwrap_or("");
                                let mut body = |ui: &mut Ui| {
                                    for row in &g.settings {
                                        ui.push_id((kind, &d.key, row.path.to_string()), |ui| {
                                            setting(
                                                ui,
                                                row,
                                                lists,
                                                &self.library.items,
                                                &mut next,
                                                saved,
                                                None,
                                            );
                                        });
                                    }
                                };
                                if group.is_empty() {
                                    body(ui);
                                } else {
                                    CollapsingHeader::new(
                                        RichText::new(group).color(MUTED).strong(),
                                    )
                                    .id_salt((id, title, group))
                                    .default_open(scope.is_some() || index == 0)
                                    .open(filtered.then_some(true))
                                    .show_unindented(ui, body);
                                }
                            }
                        });
                        ui.separator();
                    }
                });
        }
        ui.add_space(5.);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    initial != saved,
                    Button::new(if inspector.inherited {
                        "Use base"
                    } else {
                        "Reset all"
                    }),
                )
                .clicked()
            {
                next = saved.clone();
            }
            self.compare = ui
                .add_enabled(
                    initial != saved,
                    Button::new(if inspector.inherited {
                        "Hold base"
                    } else {
                        "Hold original"
                    }),
                )
                .on_hover_text("Hold to preview the comparison recipe")
                .is_pointer_button_down_on();
        });
        if next != *initial && next != *saved {
            if kind != "flora" {
                meta.revive(&initial.value, Arc::make_mut(&mut next.value));
            }
            if let Err(err) = validate(&next, &self.library.biomes) {
                next = initial.clone();
                self.library.note = err;
            }
        }
        self.library
            .selected()
            .edit(next, ui.input(|i| i.pointer.any_down()));
    }
}

fn trailing_row(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
    let size = vec2(ui.available_width(), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), contents);
}

const RESTORE_SIZE: f32 = 22.;
const RESTORE_ICON: &str = "⟲";

fn restore(ui: &mut Ui) -> bool {
    ui.add_sized(
        Vec2::splat(RESTORE_SIZE),
        Button::new(RichText::new(RESTORE_ICON).size(16.).color(LIME)).frame(false),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
    .on_hover_text("Restore this setting")
    .clicked()
}
fn changed(row: &SettingLayout<'_>, s: &Specimen, base: &Specimen) -> bool {
    row.path.get(&s.value) != row.path.get(&base.value)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texture_titles_come_from_the_library() {
        let mut library = crate::recipes::registry();
        let text = "name: Mossy Slab\nbase: builtin:silver_furrowed_bark\n";
        library.add("texture", "mossy_slab", text, None).unwrap();
        let textures = library.entries("texture");

        // Built-in titles are as before, for every kind and slot.
        for kind in ["stone", "deadwood", "mushroom"] {
            let defaults = &metadata(kind).1;
            let lists = texture_choices(kind, &textures, defaults);
            for slot in TEXTURE_SLOTS {
                let before = defaults.get(slot).unwrap_or_default();
                let after = lists.get(slot).unwrap_or_default();
                let label = |c: &procgena_core::meta::Choice| (c.value.clone(), c.label.clone());
                let before: Vec<_> = before.iter().map(label).collect();
                let after: Vec<_> = after.iter().map(label).collect();
                if kind == "stone" && slot == "texture_sets" {
                    assert_eq!(after[..before.len()], before[..], "{kind} {slot}");
                } else {
                    assert_eq!(after, before, "{kind} {slot}");
                }
            }
        }

        // A stone also offers the project's textures.
        let lists = texture_choices("stone", &textures, &metadata("stone").1);
        let sets = lists.get("texture_sets").unwrap();
        let project = sets.last().unwrap();
        assert_eq!(project.value, "mossy_slab");
        assert_eq!(project.label, "Mossy Slab · Project");
    }

    #[test]
    fn terrain_uses_the_shared_inspector_and_history() {
        let mut editor = Editor::launch(
            Library::open(None),
            ["--terrain", "--neighbours", "mountains"]
                .into_iter()
                .map(Into::into),
        );
        let preview = Preview::new(&mut Default::default(), &mut Default::default());
        let ctx = Context::default();
        theme(&ctx);
        let frame = |editor: &mut Editor, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
                    ..Default::default()
                },
                |_| {
                    editor.visible.clear();
                    editor.show(&ctx, &preview);
                },
            );
            output.textures_delta.clear();
            output
                .shapes
                .into_iter()
                .filter_map(|s| {
                    if let Shape::Text(t) = &s.shape {
                        let bounds = t.visual_bounding_rect();
                        if s.clip_rect.contains_rect(bounds) {
                            return Some((t.galley.text().to_owned(), bounds));
                        }
                    }
                    None
                })
                .collect::<std::collections::HashMap<_, _>>()
        };
        for _ in 0..3 {
            frame(&mut editor, vec![]);
        }
        let controls = frame(&mut editor, vec![]);
        for label in [
            "Search recipes",
            "10 recipes",
            "Base elevation",
            "Erosion",
            "Height",
            "Wavelength",
            "Coverage",
            "Octaves",
            "Stiffness",
            "Margin",
        ] {
            assert!(
                controls.contains_key(label),
                "Missing {label}: {:?}",
                controls.keys()
            );
        }
        assert!(!controls.contains_key("Roads") && !controls.contains_key("Rivers"));
        let pointer = |editor: &mut Editor, pos, pressed| {
            frame(
                editor,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        };
        let click = |editor: &mut Editor, pos| {
            pointer(editor, pos, true);
            pointer(editor, pos, false);
        };
        // Hold and move the actual mountain height slider. A named copy
        // of this same recipe must stay pinned throughout the drag.
        let height = |x| pos2(x, controls["Height"].center().y);
        pointer(&mut editor, height(1240.), true);
        let mut previous = f64::NEG_INFINITY;
        let mut reached_zero = false;
        for x in 1250..=1295 {
            frame(&mut editor, vec![Event::PointerMoved(height(x as f32))]);
            assert!(editor.library.current().adjusting());
            let h = editor.displayed().value["base"]["mountains"]["height"]
                .as_f64()
                .unwrap();
            assert!(h >= previous, "height {h} at {x}");
            if x == 1250 {
                assert!(h < 0., "left of the centre should cut trenches");
            }
            reached_zero |= h == 0.;
            previous = h;
            assert_eq!(
                editor.neighbour().unwrap().saved.value["base"]["mountains"]["height"],
                350.
            );
        }
        assert!(
            reached_zero,
            "the rail should let the user turn a layer off"
        );
        assert!(previous > 0., "right of the centre should raise ridges");
        pointer(&mut editor, height(1295.), false);
        assert!(!editor.library.current().adjusting());
        editor.library.selected().undo();
        assert!(!editor.library.dirty());
        // Click the elevation rail, then compare the unsaved draft.
        let rail = pos2(1295., controls["Base elevation"].center().y);
        pointer(&mut editor, rail, true);
        assert!(editor.library.current().adjusting());
        pointer(&mut editor, rail, false);
        assert!(!editor.library.current().adjusting());
        let raised = editor.displayed().value["base"]["elevation"]
            .as_f64()
            .unwrap();
        assert!(raised > 500., "Elevation was {raised}");
        let controls = frame(&mut editor, vec![]);
        let hold = controls["Hold original"].center();
        pointer(&mut editor, hold, true);
        assert_eq!(editor.displayed().value["base"]["elevation"], 60.0);
        pointer(&mut editor, hold, false);
        assert_eq!(editor.displayed().value["base"]["elevation"], raised);
        click(&mut editor, controls["Undo"].center());
        assert!(!editor.library.dirty());
        assert!(editor.library.current().can_redo());
        // The bar draws Redo before handling Undo. Let egui register
        // the enabled button for hit testing on the next pass.
        let controls = frame(&mut editor, vec![]);
        click(&mut editor, controls["Redo"].center());
        assert_eq!(editor.displayed().value["base"]["elevation"], raised);
        click(&mut editor, controls["Changed"].center());
        let filtered = frame(&mut editor, vec![]);
        assert!(filtered.contains_key("Base elevation") && !filtered.contains_key("Erosion"));
        click(&mut editor, filtered[RESTORE_ICON].center());
        assert!(!editor.library.dirty());
        assert_eq!(editor.displayed().seed(), 0);
    }

    #[test]
    fn inspector_stays_within_its_panel_after_edits() {
        use egui::containers::panel::PanelState;
        let mut editor = Editor::new(Library::open(None));
        editor.library.active = editor
            .library
            .items
            .iter()
            .position(|d| d.key == "tg_english_oak_full")
            .unwrap();
        let preview = Preview::new(&mut Default::default(), &mut Default::default());
        for (window, width, scale) in [(1440., 354., 1.), (1440., 480., 2.), (760., 284., 2.)] {
            let mut tree = editor.library.current().saved.clone();
            let recipe = &mut Arc::make_mut(&mut tree.value)["recipe"];
            recipe["height"] = 7.0.into();
            recipe["radius"] = 0.033.into();
            recipe["stems"] = 5.into();
            editor.library.selected().edit(tree, false);
            editor.inspector = Inspector::default();
            let ctx = Context::default();
            theme(&ctx);
            let id = Id::from("inspector");
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(window, 900.));
            let outer_rect = Rect::from_min_max(pos2(window - width, 54.), pos2(window, 868.));
            ctx.data_mut(|data| data.insert_persisted(id, PanelState { outer_rect }));
            let frame = |editor: &mut Editor, events| {
                let mut input = RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                };
                input
                    .viewports
                    .get_mut(&ViewportId::ROOT)
                    .unwrap()
                    .native_pixels_per_point = Some(scale);
                let mut output = ctx.run_ui(input, |_| {
                    editor.visible.clear();
                    editor.show(&ctx, &preview);
                });
                output.textures_delta.clear();
                assert_eq!(PanelState::load(&ctx, id).unwrap().outer_rect, outer_rect);
                output.shapes
            };
            // egui uses the previous frame's content width to position the next.
            // Check both the whole specimen and the picked trunk controls over time.
            for _ in 0..3 {
                frame(&mut editor, vec![]);
            }
            editor.inspector.select("flora", 2 << 24);
            for _ in 0..3 {
                frame(&mut editor, vec![]);
            }
            // Reset radius on the actual button, leaving the other edits intact.
            let mut resets = Vec::new();
            for shape in frame(&mut editor, vec![]) {
                if let Shape::Text(text) = shape.shape
                    && text.galley.text() == RESTORE_ICON
                {
                    let bounds = text.visual_bounding_rect();
                    assert!(
                        outer_rect.contains_rect(bounds) && shape.clip_rect.contains_rect(bounds)
                    );
                    resets.push(bounds.center());
                }
            }
            assert_eq!(resets.len(), 3);
            let pos = resets[1];
            for pressed in [true, false] {
                frame(
                    &mut editor,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
            let recipe = &editor.library.current().current.value["recipe"];
            assert_eq!(recipe["radius"], 0.39);
            assert_eq!(recipe["height"], 7.0);
            assert_eq!(recipe["stems"], 5);
        }
    }

    #[test]
    fn inspecting_every_family_preserves_its_native_settings() {
        let mut editor = Editor::new(Library::open(None));
        let ctx = Context::default();
        theme(&ctx);
        let mut seen = std::collections::HashSet::new();
        for i in 0..editor.library.items.len() {
            let kind = editor.library.items[i].current.kind;
            if kind == "flora" && editor.library.items[i].key != "tg_english_oak_full" {
                continue;
            }
            if !seen.insert(kind) {
                continue;
            }
            editor.library.active = i;
            for tag in 0..=15 {
                if tag > 0 && part(kind, tag).is_none() {
                    continue;
                }
                editor.inspector.select(kind, (tag << 24) | 13);
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(255., 850.))),
                        ..Default::default()
                    },
                    |ui| {
                        let width = ui.available_width();
                        editor.inspector(ui);
                        assert!(
                            ui.min_rect().width() <= width,
                            "{kind}/{tag} needed {} of {width}",
                            ui.min_rect().width()
                        );
                    },
                );
                output.textures_delta.clear();
                assert!(
                    !editor.library.current().dirty(),
                    "inspection changed {kind}/{tag}"
                );
                assert!(editor.library.note.is_empty(), "{}", editor.library.note);
                if tag != 0 {
                    assert_ne!(editor.view.focus & (1 << tag), 0, "{kind}/{tag}");
                }
            }
        }
    }
    #[test]
    fn picking_foliage_keeps_the_botanical_class_and_source() {
        let mut inspector = Inspector::default();
        inspector.select("flora", 0x0d00_0055);
        assert_eq!(inspector.scope, Some("foliage"));
        assert_eq!(inspector.instance, Some(85));
        assert_eq!(inspector.picked_class, Some(13));
        inspector.select("flora", 0x0f00_0002);
        assert_eq!(inspector.scope, Some("wood"));
        assert_eq!(inspector.picked_class, Some(15));
        inspector.select("plant", 0x0300_0001);
        assert_eq!(inspector.picked_class, None);
    }
    #[test]
    fn picking_a_branch_resets_search_and_selects_its_class() {
        let mut inspector = Inspector {
            search: "tint".into(),
            changed: true,
            ..Default::default()
        };
        inspector.select("flora", 0x0400_0027);
        assert_eq!(inspector.scope, Some("wood"));
        assert_eq!(inspector.picked_class, Some(4));
        assert_eq!(inspector.tab, flora::Tab::Shape);
        assert_eq!(inspector.instance, Some(39));
        assert!(inspector.search.is_empty() && !inspector.changed);
        inspector.select("flora", 0);
        assert!(inspector.scope.is_none());
    }
}
