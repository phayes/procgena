//! The inspector is a view of native settings, never another recipe schema.
//! Part selection narrows that view. Edits always address recipe parameters.
#[cfg(test)]
mod attachment;
mod flora;
mod widgets;
use super::super::library::Draft;
use super::*;
use crate::studio::library::Library;
use procgena_core::meta::{
    ChoiceLists, Choices, ControlKind, Scale, SettingLayout, SettingMeta, choice_index, pick_choice,
};
use procgena_gpu::part;
use serde_json::Value;
use std::sync::Arc;
pub(super) use widgets::setting;

#[derive(Default)]
pub(crate) struct Inspector {
    pub(crate) picked_entry: Option<String>,
    // The part highlighted in the preview, if any.
    scope: Option<&'static str>,
    // The part of a woody plant whose settings are listed. It stays chosen
    // when nothing is highlighted. `None` means wood.
    listed: Option<&'static str>,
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
        if kind == "flora" && self.scope.is_some() {
            self.listed = self.scope;
        }
        self.tab = flora::Tab::Shape;
        self.instance = self.scope.map(|_| id & 0xffffff);
        self.picked_class = (kind == "flora" && self.scope.is_some()).then_some(tag);
        self.search.clear();
        self.changed = false;
    }

    /// Clears the highlight and what was picked in the preview, and turns off
    /// the search, **Changed** and **Overrides**. Everything else stays: the
    /// open tab, a woody plant's listed part and JSON text not yet applied.
    pub fn clear(&mut self) {
        *self = Self {
            listed: self.listed,
            tab: self.tab,
            raw: self.raw.take(),
            ..Self::default()
        };
    }

    /// The part whose settings the Inspector lists for `s`, or `None` for a
    /// specimen that isn't split into wood and foliage.
    fn listed_part(&self, s: &Specimen) -> Option<&'static str> {
        (s.kind == "flora" && flora::is_woody(s)).then(|| self.listed.unwrap_or("wood"))
    }

    fn filter(&mut self, ui: &mut Ui, s: &Specimen) -> u32 {
        let meta = &metadata(s.kind).0;
        let mut next = self.scope;
        let listed = self.listed_part(s);
        let selected = listed.or(self.scope);

        // Woody plants choose between their two parts, and other flora has
        // nothing to choose. The other kinds can also show every part.
        let mut options = Vec::new();
        if s.kind != "flora" {
            options.push((None, "All", "Inspect the whole specimen"));
        }
        if s.kind != "flora" || listed.is_some() {
            options.extend(meta.parts.iter().map(|(key, info)| {
                (
                    Some(key.as_str()),
                    info.name.as_str(),
                    info.description.as_str(),
                )
            }));
        }
        let columns = if options.len() > 4 {
            options.len().div_ceil(2)
        } else {
            options.len()
        };
        if s.kind != TERRAIN && !options.is_empty() {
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
                        let active = selected == key;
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
                            if listed.is_some() {
                                self.listed = key;
                            }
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

/// The other names and tags of `draft`'s recipe, on one line under its
/// name, if it has any. They can't be edited here.
pub(super) fn names_and_tags(ui: &mut Ui, draft: &Draft) {
    if draft.aliases.is_empty() && draft.tags.is_empty() {
        return;
    }
    let mut text = draft.aliases.join(", ");
    if !draft.tags.is_empty() {
        if !text.is_empty() {
            text.push_str("  ·  ");
        }
        text.push_str(&draft.tags.join(" · "));
    }
    let mut job = egui::text::LayoutJob::default();
    let aliases = draft.aliases.join(", ");
    job.append(
        &aliases,
        0.,
        TextFormat {
            italics: true,
            color: MUTED,
            ..Default::default()
        },
    );
    if !draft.tags.is_empty() {
        let gap = if aliases.is_empty() { "" } else { "  ·  " };
        job.append(
            &format!("{gap}{}", draft.tags.join(" · ")),
            0.,
            TextFormat {
                color: MUTED,
                ..Default::default()
            },
        );
    }
    ui.add(Label::new(job).truncate()).on_hover_text(text);
}

impl Editor {
    pub(super) fn inspector(&mut self, ui: &mut Ui, preview: &Preview) {
        if self.library.current().current.kind == crate::recipes::BIOME {
            self.biome_inspector(ui, preview);
            return;
        }
        if self.is_patch() {
            self.ecotope_inspector(ui, preview);
            return;
        }
        if self.is_world() {
            self.world_inspector(ui, preview);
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
                    } else if d.in_studio_collection() {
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
        names_and_tags(ui, d);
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
        let mut pickers = Pickers {
            picker: &mut self.picker,
            library: &self.library,
            preview,
        };
        if kind == "flora" {
            flora::show(ui, inspector, &mut pickers, &d.key, &mut next, saved);
        } else {
            let query = inspector.search.trim().to_lowercase();
            let changes = inspector.changed || inspector.inherited;
            let filtered = changes || !query.is_empty();
            let scope = inspector.scope;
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
                                            setting(ui, row, lists, &mut next, saved, &mut pickers);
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
    fn texture_settings_offer_what_their_kind_accepts() {
        let mut core = crate::recipes::builtin_library();
        let text = "name: Mossy Slab\nbase: builtin:silver_furrowed_bark\n";
        core.add("texture", "mossy_slab", text, None).unwrap();
        let library = Library::of_builtin(core);
        let scope = |kind: &str, list: &str| {
            let choices = metadata(kind).1.get(list).unwrap();
            (
                widgets::textures("Texture", kind, choices, &library),
                choices.len(),
            )
        };
        let own = RecipeId::recipe("texture", "mossy_slab", false);

        // Dead wood refuses textures outside its list, and can have none.
        let (bark, count) = scope("deadwood", "bark_textures");
        let Limit::Only(ids) = &bark.limit else {
            panic!("dead wood takes only its own textures");
        };
        assert_eq!(ids.len(), count - 1, "every texture of the list exists");
        assert!(ids.contains(&RecipeId::recipe("texture", "reticulate_willow_bark", true)));
        assert!(!ids.contains(&own));
        assert_eq!(bark.extras, ["None"]);

        // A stone suggests its own and the project's, and takes any.
        let (stone, count) = scope("stone", "texture_sets");
        let Limit::Suggest(ids) = &stone.limit else {
            panic!("a stone takes any texture");
        };
        assert_eq!(ids.len(), count + 1, "every texture of the list exists");
        assert!(ids.contains(&own));
        assert!(stone.extras.is_empty());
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
        let oak = editor
            .library
            .find("flora", "tg_english_oak_full", true)
            .unwrap();
        editor.library.activate(oak).unwrap();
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
        let preview = Preview::new(&mut Default::default(), &mut Default::default());
        let mut seen = std::collections::HashSet::new();
        let entries: Vec<(&'static str, String, bool)> = editor
            .library
            .entries()
            .iter()
            .map(|e| (e.kind, e.key.clone(), e.layer == Layer::BuiltIn))
            .collect();
        for (kind, key, builtin) in entries {
            if kind == "flora" && key != "tg_english_oak_full" {
                continue;
            }
            if !seen.insert(kind) {
                continue;
            }
            let id = editor.library.find(kind, &key, builtin).unwrap();
            editor.library.activate(id).unwrap();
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
                        editor.inspector(ui, &preview);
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

    /// Each text in the panel, with its middle and its colour.
    type Texts = std::collections::HashMap<String, (Pos2, Color32)>;

    /// Which of the part buttons are drawn as selected.
    fn selected(texts: &Texts) -> Vec<&'static str> {
        ["All", "Wood", "Foliage"]
            .into_iter()
            .filter(|&name| texts.get(name).is_some_and(|(_, colour)| *colour == LIME))
            .collect()
    }

    /// Returns a function that shows the panel after some events, and gives
    /// the texts in it.
    fn panel() -> impl FnMut(&mut Editor, Vec<Event>) -> Texts {
        let preview = Preview::new(&mut Default::default(), &mut Default::default());
        let ctx = Context::default();
        theme(&ctx);
        let mut time = 0.;
        move |editor, events| {
            // Enough time passes for sections to finish opening.
            time += 0.5;
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(330., 1600.))),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| editor.inspector(ui, &preview),
            );
            output.textures_delta.clear();
            let texts = output.shapes.into_iter().filter_map(|s| match &s.shape {
                Shape::Text(t) => {
                    let colour = t.galley.job.sections.first()?.format.color;
                    let middle = t.visual_bounding_rect().center();
                    Some((t.galley.text().to_owned(), (middle, colour)))
                }
                _ => None,
            });
            texts.collect()
        }
    }

    #[test]
    fn plants_list_wood_or_foliage_and_a_search_covers_both() {
        let mut editor = Editor::new(Library::open(None));
        let mut frame = panel();
        let mut texts = |editor: &mut Editor| {
            frame(editor, vec![]);
            frame(editor, vec![])
        };
        let open = |editor: &mut Editor, key: &str| {
            let id = editor.library.find("flora", key, true).unwrap();
            editor.select(id);
        };

        // A tree opens on its wood, without dimming its leaves.
        open(&mut editor, "tg_american_beech");
        let wood = texts(&mut editor);
        for text in ["Wood", "Foliage", "Growth & conditions", "Time of year"] {
            assert!(wood.contains_key(text), "{text} is missing: {wood:?}");
        }
        assert!(!wood.contains_key("All") && !wood.contains_key("Leaf density"));
        assert_eq!(selected(&wood), ["Wood"]);
        assert_eq!(editor.view.focus, 0);

        // Clicking a leaf lists the foliage, which stays listed once the
        // highlight is cleared.
        editor.inspector.select("flora", 0x0d00_0055);
        for clear in [false, true] {
            if clear {
                editor.inspector.clear();
            }
            let foliage = texts(&mut editor);
            for text in ["Leaf density", "Time of year"] {
                assert!(foliage.contains_key(text), "{text} is missing: {foliage:?}");
            }
            assert!(!foliage.contains_key("Growth & conditions"));
            assert_eq!(selected(&foliage), ["Foliage"]);
            assert_eq!(editor.view.focus == 0, clear);
        }

        // A search finds settings of the other part and keeps the choice.
        for (query, label) in [("base radius", "Base radius"), ("leaf den", "Leaf density")] {
            editor.inspector.search = query.into();
            let found = texts(&mut editor);
            assert!(found.contains_key(label), "{label} is missing: {found:?}");
            assert_eq!(selected(&found), ["Foliage"]);
        }
        editor.inspector.search.clear();
        assert!(texts(&mut editor).contains_key("Leaf density"));

        // Changed lists the edits to both parts.
        let mut edited = editor.library.current().current.clone();
        flora::apply(&mut edited, "radius", 0.5.into());
        flora::apply(&mut edited, "density", 0.7.into());
        editor.library.selected().edit(edited, false);
        editor.inspector.changed = true;
        let changes = texts(&mut editor);
        for text in ["Base radius", "Leaf density"] {
            assert!(changes.contains_key(text), "{text} is missing: {changes:?}");
        }
        assert!(!changes.contains_key("Droop"), "{changes:?}");
        assert_eq!(selected(&changes), ["Foliage"]);
        editor.inspector.clear();

        // Mesh detail belongs to the whole plant.
        editor.inspector.tab = flora::Tab::Lods;
        for part in ["wood", "foliage"] {
            editor.inspector.listed = Some(part);
            let shown = texts(&mut editor);
            assert!(shown.contains_key("Mesh detail") && shown.contains_key("Texture size"));
        }

        // A plant without wood has no buttons, and lists everything even
        // after a click on its stem.
        open(&mut editor, "tg_common_poppy");
        for id in [0, 0x0100_0001] {
            // No section of the Shape tab is called Foliage, so any such text
            // would be a button.
            editor.inspector.select("flora", id);
            let shape = texts(&mut editor);
            for button in ["All", "Wood", "Foliage"] {
                assert!(!shape.contains_key(button), "{button} shows: {shape:?}");
            }
            assert!(shape.contains_key("Growth & form"), "{shape:?}");
            editor.inspector.tab = flora::Tab::Material;
            let material = texts(&mut editor);
            assert!(material.contains_key("Veins"), "{material:?}");
        }
    }

    #[test]
    fn trees_show_the_stem_settings_that_they_use() {
        let mut editor = Editor::new(Library::open(None));
        let mut frame = panel();
        let mut shown = |editor: &mut Editor, key: &str, edits: &[(&str, Value)]| {
            let id = editor.library.find("flora", key, true).unwrap();
            editor.select(id);
            let mut tree = editor.library.current().saved.clone();
            for (setting, value) in edits {
                flora::apply(&mut tree, setting, value.clone());
            }
            editor.library.selected().edit(tree, false);
            frame(editor, vec![]);
            frame(editor, vec![])
        };
        // Which of the settings for several stems the panel lists.
        let listed = |texts: &std::collections::HashMap<String, (Pos2, Color32)>| {
            ["Stem form", "Stem spacing", "Stem angle"].map(|label| texts.contains_key(label))
        };

        // A tree with one stem needs only the number.
        let beech = shown(&mut editor, "tg_american_beech", &[]);
        assert!(beech.contains_key("Stems"));
        assert_eq!(listed(&beech), [false; 3]);
        let beech = shown(&mut editor, "tg_american_beech", &[("stems", 3.into())]);
        assert_eq!(listed(&beech), [true; 3]);
        assert!(beech.contains_key("Full trunks"));

        // Slender stems have no angle of their own.
        let karo = shown(&mut editor, "tg_karo", &[]);
        assert_eq!(listed(&karo), [true, true, false]);
        assert!(karo.contains_key("Slender"));
        let karo = shown(&mut editor, "tg_karo", &[("stemForm", "trunks".into())]);
        assert_eq!(listed(&karo), [true; 3]);

        // Pollarding leaves one of them, but full trunks can still be chosen.
        let karo = shown(&mut editor, "tg_karo", &[("habit", "pollarded".into())]);
        assert_eq!(listed(&karo), [true, false, false]);
        assert!(karo.contains_key("One, as it is pollarded"));
        // The same goes for one that has only one stem to begin with.
        let edits = [("stems", 1.into()), ("habit", "pollarded".into())];
        let karo = shown(&mut editor, "tg_karo", &edits);
        assert_eq!(listed(&karo), [true, false, false]);
        assert!(karo.contains_key("One, as it is pollarded"));

        // A gum has only full trunks, and a young toothed lancewood is a single pole.
        let gum = shown(&mut editor, "tg_river_red_gum", &[("stems", 2.into())]);
        assert_eq!(listed(&gum), [false, true, true]);
        let pole = shown(&mut editor, "tg_toothed_lancewood", &[]);
        assert!(!pole.contains_key("Stems"));
        assert_eq!(listed(&pole), [false; 3]);

        // Seven trees say what decides on their stems instead, whatever the recipe asks for.
        for (key, note) in [
            ("tg_serviceberry", "Set by Branches"),
            ("tg_staghorn_sumac", "Set by Branches"),
            ("tg_snow_gum", "Set by species and seed"),
            ("tg_red_mallee", "Set by species and seed"),
            ("tg_dwarf_apple", "Set by species and seed"),
            ("tg_narrow_leaved_paperbark", "Set by the species"),
            ("tg_coastal_tea_tree", "Set by the species"),
        ] {
            for stems in [1, 4] {
                let tree = shown(&mut editor, key, &[("stems", stems.into())]);
                assert!(
                    tree.contains_key("Stems") && tree.contains_key(note),
                    "{key}"
                );
                assert_eq!(listed(&tree), [false; 3], "{key}");
            }
        }
    }

    #[test]
    fn changed_settings_that_do_nothing_stay_among_the_changes() {
        let mut editor = Editor::new(Library::open(None));
        let mut frame = panel();
        let id = editor.library.find("flora", "tg_american_beech", true);
        editor.select(id.unwrap());

        // The angle of full trunks does nothing to a tree with only one.
        let mut beech = editor.library.current().saved.clone();
        flora::apply(&mut beech, "stemAngle", 40.into());
        flora::apply(&mut beech, "radius", 0.5.into());
        editor.library.selected().edit(beech, false);
        let mut shows = |editor: &mut Editor, label: &str| {
            frame(editor, vec![]);
            frame(editor, vec![]).contains_key(label)
        };
        assert!(!shows(&mut editor, "Stem angle"));

        // The angle is still listed as a change, but not the settings that are as they were.
        editor.inspector.changed = true;
        assert!(shows(&mut editor, "Stem angle"));
        assert!(!shows(&mut editor, "Stem spacing"));
        editor.inspector.changed = false;
        assert!(!shows(&mut editor, "Stem angle"));
    }

    #[test]
    fn plants_leave_out_the_growth_settings_that_they_ignore() {
        let mut editor = Editor::new(Library::open(None));
        let mut frame = panel();
        // A search opens every section, so the settings of closed ones are found too.
        let mut found = |key: &str, setting: &str, label: &str| {
            let id = editor.library.find("flora", key, true).unwrap();
            editor.select(id);
            editor.inspector.search = setting.into();
            frame(&mut editor, vec![]);
            frame(&mut editor, vec![]).contains_key(label)
        };
        for (setting, label, uses, ignores) in [
            ("shoots", "Shoots", "tg_american_beech", "tg_windmill_palm"),
            ("forks", "Forks per limb", "tg_american_beech", "tg_wheki"),
            ("start", "Crown start", "tg_american_beech", "tg_mamaku"),
            ("irregularity", "Irregularity", "tg_karo", "tg_black_box"),
            ("lift", "Upward growth", "tg_karo", "tg_salal"),
            ("surfaceRoots", "Surface roots", "tg_karo", "tg_joshua_tree"),
        ] {
            assert!(found(uses, setting, label), "{uses} needs {setting}");
            assert!(!found(ignores, setting, label), "{ignores} shows {setting}");
        }
    }

    #[test]
    fn clearing_the_highlight_keeps_the_open_tab() {
        let mut inspector = Inspector::default();
        inspector.select("flora", 0x0d00_0055);
        inspector.tab = flora::Tab::Material;
        inspector.search = "tint".into();
        inspector.inherited = true;
        inspector.clear();
        assert_eq!(inspector.tab, flora::Tab::Material);
        assert_eq!(inspector.listed, Some("foliage"));
        assert!(inspector.scope.is_none() && inspector.instance.is_none());
        assert!(inspector.search.is_empty() && !inspector.inherited);

        // Only a plant has a listed part.
        let mut inspector = Inspector::default();
        inspector.select("stone", 0x0100_0001);
        assert_eq!(inspector.scope, Some("rock"));
        assert!(inspector.listed.is_none());
    }

    #[test]
    fn the_wood_and_foliage_buttons_choose_the_listed_part() {
        let mut editor = Editor::new(Library::open(None));
        let mut frame = panel();
        frame(&mut editor, vec![]);
        for (button, part) in [("Foliage", "foliage"), ("Wood", "wood")] {
            // The search is cleared, so the chosen part's settings show.
            editor.inspector.search = "bark".into();
            let (pos, _) = frame(&mut editor, vec![])[button];
            for pressed in [true, false] {
                let click = Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                frame(&mut editor, vec![Event::PointerMoved(pos), click]);
            }
            assert_eq!(editor.inspector.listed, Some(part));
            assert!(editor.inspector.search.is_empty());
            assert_ne!(editor.view.focus, 0, "the {part} is highlighted");
        }
    }
}
