mod biome;
mod ecotope;
mod inspector;
pub(super) use inspector::Inspector;
mod library;
mod lodlets;
pub(super) use lodlets::LodletsMenu;
mod picker;
pub(super) use picker::Picker;
use picker::{CardSize, Choice, Current, Limit, Pickers, Scope, named, recipe_id};
mod scene;
mod terrain;
mod viewport;
mod world;
pub(super) use world::WorldView;

use super::Library;
use super::library::settle_links;
use super::{Dialog, Editor, FLORA_SEEDS, seed_offset};
use crate::preview::{Mode, Preview, View};
use crate::recipes::{RecipeId, TERRAIN, family, kinds, metadata, validate};
use bevy_egui::egui::containers::menu::{MenuButton, MenuConfig};
use bevy_egui::egui::{self, *};
use procgena_core::library::{Layer, Reference};
use procgena_gpu::Specimen;

const INK: Color32 = Color32::from_rgb(20, 25, 27);
const PANEL: Color32 = Color32::from_rgb(29, 35, 37);
const EDGE: Color32 = Color32::from_rgb(53, 64, 65);
const TEXT: Color32 = Color32::from_rgb(237, 240, 233);
const MUTED: Color32 = Color32::from_rgb(158, 175, 171);
const LIME: Color32 = Color32::from_rgb(188, 225, 144);
const ACTIVE: Color32 = Color32::from_rgb(52, 72, 59);

/// The key a recipe reference names, without its namespace, for showing
/// it: `rolling_hills` for `builtin:rolling_hills`. Text that isn't a
/// reference comes back as it is.
fn reference_key(reference: &str) -> &str {
    Reference::parse(reference).map_or(reference, |parsed| parsed.key)
}

/// Keep a long picker searchable without storing queries in recipe drafts.
fn search_picker(ui: &mut Ui, hint: &str) -> String {
    let id = ui.id().with("picker-query");
    let mut query = ui
        .data_mut(|d| d.get_temp::<String>(id))
        .unwrap_or_default();
    ui.add(
        TextEdit::singleline(&mut query)
            .desired_width(190.)
            .hint_text(hint),
    );
    let lower = query.trim().to_lowercase();
    ui.data_mut(|d| d.insert_temp(id, query));
    lower
}

pub fn theme(ctx: &Context) {
    ctx.set_theme(Theme::Dark);
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = vec2(8., 7.);
        style.spacing.button_padding = vec2(11., 6.);
        style.spacing.interact_size.y = 26.;
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
        let v = &mut style.visuals;
        v.handle_shape = egui::style::HandleShape::Circle;
        v.slider_trailing_fill = true;
        v.panel_fill = PANEL;
        v.window_fill = PANEL;
        v.extreme_bg_color = INK;
        v.override_text_color = Some(TEXT);
        v.weak_text_color = Some(MUTED);
        v.selection.bg_fill = ACTIVE;
        v.selection.stroke = Stroke::new(1.5, LIME);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1., EDGE);
        v.widgets.inactive.weak_bg_fill = EDGE;
        v.widgets.inactive.bg_fill = EDGE;
        v.widgets.inactive.fg_stroke = Stroke::new(1.5, LIME);
        v.widgets.hovered.weak_bg_fill = ACTIVE;
        v.widgets.hovered.bg_stroke = Stroke::new(1., LIME);
        v.widgets.active.bg_fill = ACTIVE;
        v.widgets.active.bg_stroke = Stroke::new(1., LIME);
        v.widgets.active.fg_stroke = Stroke::new(1.5, LIME);
    });
}

fn caption(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text.to_uppercase())
            .size(11.)
            .color(MUTED)
            .strong(),
    );
}

fn action(label: &str) -> Button<'_> {
    Button::new(RichText::new(label).color(INK).strong())
        .fill(LIME)
        .min_size(vec2(76., 29.))
}

fn brand(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(24., 26.), Sense::hover());
    let painter = ui.painter();
    let p = |x, y| rect.left_top() + vec2(x, y);
    painter.line_segment([p(5., 24.), p(17., 5.)], Stroke::new(2., LIME));
    for (x, y, sign) in [(9., 18., -1.), (12., 13., 1.), (15., 9., -1.)] {
        painter.add(Shape::convex_polygon(
            vec![
                p(x, y),
                p(x + 6. * sign, y - 3.),
                p(x + 7. * sign, y - 10.),
                p(x + sign, y - 6.),
            ],
            LIME,
            Stroke::NONE,
        ));
    }
    ui.label(RichText::new("Procgena").strong().size(20.));
}

impl Editor {
    fn save(&mut self, copy: bool) {
        let item = self.library.current();
        if copy || !item.can_update() {
            if self.library.project.is_some() {
                self.dialog = Dialog::Save {
                    name: if item.imported {
                        item.name.clone()
                    } else {
                        format!("{} variation", item.name)
                    },
                    error: None,
                };
            } else {
                self.open_project();
                if self.library.project.is_some() {
                    self.save(true);
                }
            }
        } else if let Err(message) = self.library.save(None) {
            self.library.note = message;
        }
    }

    fn open_project(&mut self) {
        if let Some(root) = rfd::FileDialog::new()
            .set_title("Open a project or choose an empty folder")
            .pick_folder()
        {
            if let Err(message) = self.library.switch_project(&root) {
                self.library.note = message;
            } else {
                self.inspector = Inspector::default();
                self.world.reset_selection();
                for choice in [&mut self.neighbours.terrain, &mut self.neighbours.biome] {
                    *choice = choice.take().filter(|choice| choice.builtin);
                }
                self.terrain.swap = false;
                self.reveal = true;
                self.variations = None;
                self.search.clear();
                self.group.clear();
                self.view.fit();
            }
        }
    }

    /// Edits the open project's base seed. Each change is saved at once, and
    /// a drag when it ends.
    fn base_seed_setting(&mut self, ui: &mut Ui) {
        let mut seed = self.library.base_seed();
        let mut dragging = false;
        ui.horizontal(|ui| {
            ui.label("Base seed").on_hover_text(
                "The shapes of all plants and stones in this project come from this number, \
                 and so do its Worlds. Saved in procgena.yml",
            );
            let value = DragValue::new(&mut seed).speed(1.);
            dragging = ui.add(value.update_while_editing(false)).dragged();
            if ui.button("Reroll").clicked() {
                seed = next_seed(seed);
            }
        });
        self.library.set_base_seed(seed, dragging);
    }

    fn bar(&mut self, ui: &mut Ui, preview: &Preview, narrow: bool) {
        ui.horizontal_centered(|ui| {
            if ui.available_width() > 820. {
                brand(ui);
            } else {
                ui.spacing_mut().button_padding.x = 7.;
            }
            ui.separator();
            if narrow && ui.button("Library").clicked() {
                self.dialog = Dialog::Library;
            }
            let project = self.library.project.as_ref();
            let name = project.map_or("Open project", |p| p.manifest().name.as_str());
            let path = project.map_or_else(String::new, |p| p.root().display().to_string());
            let title = name
                .chars()
                .take(if narrow { 9 } else { 18 })
                .collect::<String>();
            // Clicks on the base seed leave the menu open.
            let stay = MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside);
            let mut seeding = false;
            let menu = MenuButton::new(title).config(stay);
            menu.ui(ui, |ui| {
                if !path.is_empty() {
                    ui.weak(&path);
                    seeding = true;
                    self.base_seed_setting(ui);
                    ui.separator();
                }
                if ui.button("Open project…").clicked() {
                    ui.close();
                    self.open_project();
                }
                if ui.button("Import TreeGen plant…").clicked() {
                    ui.close();
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("TreeGen plant", &["json"])
                        .pick_file()
                    {
                        let confirm_base = || {
                            rfd::MessageDialog::new()
                                .set_title("Import the base plant?")
                                .set_description("This file uses a TreeGen shader graph. Procgena can open the base recipe, but its geometry and colours may differ. The graph stays in the original JSON and will be omitted from the new recipe.")
                                .set_buttons(rfd::MessageButtons::OkCancel)
                                .show() == rfd::MessageDialogResult::Ok
                        };
                        match self.library.import_treegen(&path, confirm_base) {
                            Ok(index) => {
                                self.select(index);
                                self.search.clear();
                                self.group.clear();
                                self.reveal = true;
                            }
                            Err(message) => self.library.note = message,
                        }
                    }
                }
                if ui
                    .button("Reload")
                    .on_hover_text(
                        "Read the recipe files again, built-in and project, keeping unsaved drafts",
                    )
                    .clicked()
                {
                    ui.close();
                    let previous = self.library.current().current.kind;
                    self.library.refresh();
                    self.open_neighbour();
                    if self.neighbour().is_none() {
                        let kind = self.neighbour_kind();
                        *self.neighbours.of_mut(kind) = None;
                        self.terrain.swap = false;
                    }
                    if self.library.current().current.kind != previous {
                        self.inspector = Inspector::default();
                        self.variations = None;
                        self.view.fit();
                    }
                }
            });
            // Closing the menu ends a drag of the base seed.
            if !seeding {
                let seed = self.library.base_seed();
                self.library.set_base_seed(seed, false);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let item = self.library.current();
                let update = item.can_update();
                let key = item.key.clone();
                let specimen = item.current.clone();
                if ui
                    .add(action(if update { "Update" } else { "Save recipe…" }))
                    .clicked()
                {
                    self.save(false);
                }
                if update && ui.button("Save as…").clicked() {
                    self.save(true);
                }
                if !self.is_world() && !self.is_patch() {
                    ui.menu_button("Export", |ui| {
                        if specimen.kind == TERRAIN {
                            ui.weak("Full terrain extent, including neighbours");
                            ui.separator();
                        }
                        for (ext, label) in
                            [("glb", "glTF binary (.glb)"), ("obj", "Wavefront (.obj)")]
                        {
                            if ui.button(label).clicked() {
                                ui.close();
                                if let Some(mut path) = rfd::FileDialog::new()
                                    .add_filter(label, &[ext])
                                    .set_file_name(format!("{key}.{ext}"))
                                    .save_file()
                                {
                                    if path.extension().is_none() {
                                        path.set_extension(ext);
                                    }
                                    if !path
                                        .extension()
                                        .is_some_and(|s| s.eq_ignore_ascii_case(ext))
                                    {
                                        self.library.note =
                                            format!("Choose a .{ext} file for this export");
                                        return;
                                    }
                                    self.library.note = match preview.export(specimen.clone(), path)
                                    {
                                        Ok(()) => "Exporting geometry…".into(),
                                        Err(error) => error,
                                    };
                                }
                            }
                        }
                    });
                }
                ui.separator();
                let library = &mut self.library;
                if ui
                    .add_enabled(library.can_redo(), Button::new("Redo").frame(false))
                    .clicked()
                {
                    library.redo();
                }
                if ui
                    .add_enabled(library.can_undo(), Button::new("Undo").frame(false))
                    .clicked()
                {
                    library.undo();
                }
            });
        });
    }

    /// Handles the keys pressed in this frame. Pass whether the picture shows a
    /// plant drawn with LODlets, which has no parts to isolate.
    fn shortcuts(&mut self, ctx: &Context, lodlet: bool) {
        if ctx.egui_wants_keyboard_input()
            || !matches!(self.dialog, Dialog::None)
            || self.picker.is_open()
        {
            return;
        }
        // Escape closes one thing at a time, and an open list or menu closes
        // itself.
        let listing = Popup::is_any_open(ctx);
        ctx.input(|input| {
            if input.modifiers.command {
                if input.key_pressed(Key::Z) {
                    if input.modifiers.shift {
                        self.library.redo();
                    } else {
                        self.library.undo();
                    }
                }
                if input.key_pressed(Key::S) {
                    self.save(input.modifiers.shift);
                }
            } else if input.modifiers.is_none() {
                if input.key_pressed(Key::Escape) && !listing {
                    if self.lodlets.is_open() {
                        self.lodlets.close();
                    } else {
                        self.inspector.clear();
                    }
                }
                if self.view.focus != 0 && !lodlet && input.key_pressed(Key::I) {
                    self.view.isolate = !self.view.isolate;
                }
                if input.key_pressed(Key::F) {
                    self.fit();
                }
                if !self.is_world() && input.key_pressed(Key::Space) {
                    self.rotating = !self.rotating;
                }
                if !self.is_world() && input.key_pressed(Key::B) {
                    self.variations = if self.variations.is_some() {
                        None
                    } else {
                        Some(self.library.current().current.seed())
                    };
                }
                if input.key_pressed(Key::R) {
                    self.reroll();
                }
            }
        });
    }

    fn reroll(&mut self) {
        let item = self.library.selected();
        let v = if item.current.kind == crate::recipes::WORLD {
            let mut next = item.current.clone();
            let seed = next.value["seed"].as_u64().unwrap_or_default() as u32;
            std::sync::Arc::make_mut(&mut next.value)["seed"] = next_seed(seed).into();
            next
        } else {
            item.current
                .seeded(next_specimen_seed(item.current.kind, item.current.seed()))
        };
        item.edit(v, false);
    }

    fn modal(&mut self, ctx: &Context, preview: &Preview) {
        let dialog = std::mem::take(&mut self.dialog);
        match dialog {
            Dialog::None => {}
            Dialog::Library => {
                self.dialog = Dialog::Library;
                if Modal::new("chooser".into())
                    .show(ctx, |ui| {
                        ui.set_width(280.);
                        ui.set_max_height(ctx.content_rect().height() * 0.75);
                        self.browser(ui, preview);
                    })
                    .should_close()
                {
                    self.dialog = Dialog::None;
                }
            }
            Dialog::Quit => {
                let mut cancel = false;
                let response = Modal::new("quit".into()).show(ctx, |ui| {
                    ui.heading("Discard unsaved edits?");
                    for item in self.library.dirty_drafts() {
                        ui.label(&item.name);
                    }
                    ui.horizontal(|ui| {
                        cancel = ui.button("Keep editing").clicked();
                        if ui.button("Discard and quit").clicked() {
                            self.exit = true;
                        }
                    });
                });
                if !cancel && !response.should_close() {
                    self.dialog = Dialog::Quit;
                }
            }
            Dialog::Save {
                mut name,
                mut error,
            } => {
                let mut cancel = false;
                let response = Modal::new("save".into()).show(ctx, |ui| {
                    ui.set_width(332.);
                    let kind = self.library.current().current.kind;
                    ui.heading("Save recipe to project");
                    ui.add_space(5.);
                    let enter = ui.input(|i| i.key_pressed(Key::Enter));
                    let edit = ui.add(
                        TextEdit::singleline(&mut name)
                            .hint_text("Name your recipe")
                            .desired_width(f32::INFINITY)
                            .margin(Margin::symmetric(8, 7)),
                    );
                    if !edit.has_focus() && !edit.lost_focus() {
                        edit.request_focus();
                        if let Some(mut state) = TextEdit::load_state(ui.ctx(), edit.id) {
                            state
                                .cursor
                                .set_char_range(Some(egui::text::CCursorRange::two(
                                    egui::text::CCursor::new(0),
                                    egui::text::CCursor::new(name.chars().count()),
                                )));
                            state.store(ui.ctx(), edit.id);
                        }
                    }
                    if edit.changed() {
                        error = None;
                    }
                    if let Some(message) = &error {
                        ui.colored_label(ui.visuals().error_fg_color, message);
                    }
                    let valid = !name.trim().is_empty();
                    if let Some(project) = &self.library.project {
                        let key = project.free_key(kind, &super::library::slug(&name));
                        ui.weak(format!(
                            "{}  /  {}  /  {key}",
                            project.manifest().name,
                            family(kind)
                        ));
                    }
                    ui.horizontal(|ui| {
                        cancel = ui.button("Cancel").clicked();
                        let save = ui.add_enabled(valid, action("Save")).clicked();
                        if !cancel && valid && (save || enter) {
                            match self.library.save(Some(&name)) {
                                Ok(()) => {
                                    self.search.clear();
                                    self.group = "Project".into();
                                    self.reveal = true;
                                    cancel = true;
                                }
                                Err(e) => error = Some(e),
                            }
                        }
                    });
                });
                if !cancel && !response.should_close() {
                    self.dialog = Dialog::Save { name, error };
                }
            }
        }
    }

    pub fn show(&mut self, ctx: &Context, preview: &Preview) -> Vec2 {
        self.shortcuts(ctx, self.shows_lodlet(preview));
        self.follow_lodlets(preview);
        let dock_id = Id::new("hide studio panels");
        let mut focus = ctx
            .data(|data| data.get_temp::<bool>(dock_id))
            .unwrap_or(false);
        let narrow = ctx.content_rect().width() < 1040.;
        let mut root = Ui::new(
            ctx.clone(),
            "studio".into(),
            UiBuilder::new()
                .layer_id(LayerId::background())
                .max_rect(ctx.content_rect()),
        );
        Panel::top("commands")
            .exact_size(54.)
            .resizable(false)
            .frame(Frame::NONE.fill(INK).inner_margin(Margin::symmetric(16, 0)))
            .show(&mut root, |ui| self.bar(ui, preview, narrow || focus));
        Panel::bottom("status")
            .exact_size(32.)
            .resizable(false)
            .frame(Frame::NONE.fill(INK).inner_margin(Margin::symmetric(16, 0)))
            .show(&mut root, |ui| {
                ui.horizontal_centered(|ui| {
                    if ui
                        .small_button(if focus { "Show panels" } else { "Hide panels" })
                        .on_hover_text("Toggle the inspector and library for a larger preview")
                        .clicked()
                    {
                        focus = !focus;
                        ctx.data_mut(|data| data.insert_temp(dock_id, focus));
                        self.compare = false;
                        self.reveal = true;
                    }
                    ui.separator();
                    ui.colored_label(LIME, if self.is_world() { "World" } else { "GPU" });
                    let item = self.library.current();
                    let displayed = self.displayed();
                    let terrain = self.is_terrain();
                    if self.is_world() {
                        self.world.status(ui);
                    } else if displayed.kind == crate::recipes::BIOME {
                        if let Some(km) = preview.region_area() {
                            let layer = if preview.refining() {
                                "Refining…".into()
                            } else if self.view.landforms {
                                "Landforms".into()
                            } else if self.view.coverage {
                                "Ecotope coverage".into()
                            } else if self.view.biomes {
                                "Biomes".into()
                            } else {
                                preview
                                    .ecotope_status(displayed)
                                    .map_or_else(String::new, |(n, _)| format!("{n} instances"))
                            };
                            ui.weak(format!(
                                "{km:.2} km²   ·   {:.1}×   ·   {layer}",
                                self.view.zoom
                            ));
                            self.scene_counts(ui, preview);
                            baking(ui, preview);
                        }
                    } else if self.is_patch() {
                        if let Some((instances, names)) = preview.ecotope_status(displayed) {
                            ui.weak(format!(
                                "24 × 24 m   ·   {instances} instances   ·   {} specimens",
                                names.len()
                            ));
                            self.scene_counts(ui, preview);
                            baking(ui, preview);
                        }
                    } else if terrain {
                        terrain::status(
                            ui,
                            preview,
                            narrow || !self.library.note.is_empty(),
                            &mut self.terrain.detail,
                        );
                    } else if displayed.kind == "texture" {
                        if let Some(px) = displayed.value["resolution"].as_u64() {
                            ui.weak(format!("{px} × {px} px"));
                        }
                    } else if let Some(([width, height, depth], triangles)) =
                        preview.dimensions(displayed)
                    {
                        // With LODlets, count what this view draws.
                        let drawn = preview.lodlets_counts();
                        if let Some([own, voxels]) = drawn.filter(|_| self.shows_lodlet(preview)) {
                            ui.weak(format!("{own} triangles   ·   {voxels} voxels"))
                                .on_hover_text(format!(
                                    "Drawn with LODlets in this view, without shadows. The usual mesh has {triangles} triangles."
                                ));
                        } else {
                            ui.weak(format!("{triangles} triangles"));
                        }
                        ui.separator();
                        let label = if width.max(height).max(depth) < 1.0 {
                            format!(
                                "{:.1} × {:.1} × {:.1} cm",
                                width * 100.,
                                height * 100.,
                                depth * 100.
                            )
                        } else {
                            format!("{width:.2} × {height:.2} × {depth:.2} m")
                        };
                        ui.weak(label)
                            .on_hover_text("Width × height × depth of the generated mesh");
                    }
                    if terrain && self.library.note.is_empty() {
                        return;
                    }
                    ui.separator();
                    if !self.library.note.is_empty() {
                        if ui
                            .small_button("Dismiss")
                            .on_hover_text("Dismiss this message")
                            .clicked()
                        {
                            self.library.note.clear();
                        }
                        ui.add(Label::new(&self.library.note).truncate())
                            .on_hover_text(&self.library.note);
                    } else if item.dirty() {
                        ui.colored_label(LIME, "Unsaved changes");
                    } else {
                        let identity = format!("{}   /   {}", item.group, item.key);
                        ui.add(Label::new(RichText::new(&identity).weak()).truncate())
                            .on_hover_text(identity);
                    }
                });
            });
        if !focus {
            if !narrow {
                Panel::left("library")
                    .default_size(270.)
                    .min_size(224.)
                    .max_size(392.)
                    .frame(
                        Frame::NONE
                            .fill(PANEL)
                            .inner_margin(Margin::symmetric(12, 16)),
                    )
                    .show(&mut root, |ui| self.browser(ui, preview));
            }
            // Even with the Library fully expanded, leave the centre room
            // for the compact viewport controls when the window shrinks.
            let max_inspector = if narrow {
                320.
            } else {
                (root.available_width() - 420.).clamp(284., 480.)
            };
            Panel::right("inspector")
                .default_size(if narrow { 298. } else { 354. })
                .min_size(284.)
                .max_size(max_inspector)
                .frame(Frame::NONE.fill(PANEL).inner_margin(14))
                .show(&mut root, |ui| self.inspector(ui, preview));
        } else {
            // Picking and Escape still change the selection while the dock is hidden.
            self.view.focus = self
                .inspector
                .focus_mask(self.library.current().current.kind);
            if self.view.focus == 0 {
                self.view.isolate = false;
            }
        }
        let size = CentralPanel::default()
            .frame(Frame::NONE.fill(INK).inner_margin(Margin::symmetric(10, 8)))
            .show(&mut root, |ui| {
                if self.is_world() {
                    self.world_canvas(ui)
                } else {
                    self.viewport(ui, preview)
                }
            })
            .inner;
        self.modal(ctx, preview);

        // Every setting has had its turn to take the choice made for it.
        self.picker.forget_choice();
        self.visible.extend(self.picker.take_shown());
        if matches!(self.dialog, Dialog::None) {
            self.picker
                .show(ctx, &mut self.library, preview, &mut self.visible);
        } else {
            self.picker.close();
        }
        self.view.plant = self.lodlets.plant();
        self.view.scene = self.lodlets.scene();
        size
    }
}

/// Says in the status bar how many detailed models the open scene waits for.
fn baking(ui: &mut Ui, preview: &Preview) {
    let baking = preview.baking();
    if baking > 0 {
        ui.weak(format!("·   Preparing {baking} detailed models…"))
            .on_hover_text("Simpler shapes stand in until each is ready.");
    }
}

fn next_specimen_seed(kind: &str, seed: u32) -> u32 {
    let draw = next_seed(seed);
    if kind == "flora" {
        procgena_flora::slot_seed(draw)
    } else {
        draw
    }
}

fn next_seed(seed: u32) -> u32 {
    seed.wrapping_mul(1664525).wrapping_add(1013904223)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_show_their_key() {
        assert_eq!(reference_key("builtin:rolling_hills"), "rolling_hills");
        assert_eq!(reference_key("my_forest:hills"), "hills");
        assert_eq!(reference_key("rolling_hills"), "rolling_hills");
        assert_eq!(reference_key("Custom settings"), "Custom settings");
    }

    #[test]
    fn naming_a_recipe_with_enter_saves_and_selects_it_in_the_project() {
        let folder = std::env::temp_dir().join(format!("procgena-dialog-{}", std::process::id()));
        let mut editor = Editor::new(Library::open(Some(&folder)));
        let ctx = Context::default();
        let preview = Preview::new(&mut Default::default(), &mut Default::default());
        let frame = |editor: &mut Editor, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
                    events,
                    ..Default::default()
                },
                |_| {
                    editor.visible.clear();
                    editor.show(&ctx, &preview);
                },
            );
            output.textures_delta.clear();
        };
        for _ in 0..3 {
            frame(&mut editor, vec![]);
        }
        // Leave room below the highlighted item even on a cold launch.
        let at = editor
            .visible
            .iter()
            .position(|id| id == editor.library.active())
            .unwrap();
        assert!(editor.visible.len() > at + 1);
        let draft = editor.library.current().current.seeded(704);
        editor.library.selected().edit(draft, false);
        editor.save(false);
        frame(&mut editor, vec![]);
        frame(&mut editor, vec![Event::Text("Alley oak".into())]);
        frame(
            &mut editor,
            vec![Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert!(matches!(editor.dialog, Dialog::None));
        assert_eq!(editor.group, "Project");
        assert_eq!(editor.library.current().name, "Alley oak");
        assert!(!editor.library.dirty());
        editor.inspector.inherited = true;
        editor.compare = true;
        assert_eq!(editor.displayed().seed(), 334);
        editor.compare = false;
        assert_eq!(editor.displayed().seed(), 704);
        let mut opened = Library::open(Some(&folder));
        assert_eq!(
            opened.open_key("flora", "alley_oak", false).saved.seed(),
            704
        );
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// Studio's window over a new project with nothing in it, with the
    /// project's menu open.
    struct ProjectMenu {
        editor: Editor,
        folder: std::path::PathBuf,
        ctx: Context,
        preview: Preview,
        /// The middle of the base seed's value and of its Reroll button.
        value: Pos2,
        reroll: Pos2,
    }

    impl ProjectMenu {
        fn open(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("studio-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            drop(super::super::project::Project::create(&folder, "seeded", "Seeded").unwrap());
            let ctx = Context::default();
            theme(&ctx);
            let mut menu = Self {
                editor: Editor::new(Library::open(Some(&folder))),
                folder,
                ctx,
                preview: Preview::new(&mut Default::default(), &mut Default::default()),
                value: Pos2::ZERO,
                reroll: Pos2::ZERO,
            };

            // Open the menu, and find the base seed in it.
            menu.frame(vec![]);
            let texts = menu.frame(vec![]);
            let button = texts.iter().find(|(text, _)| text == "Seeded").unwrap().1;
            let texts = menu.click(button);
            let label = texts.iter().find(|(text, _)| text == "Base seed");
            let label = label.unwrap().1;
            let beside = |wanted: &str| {
                let mut found = texts.iter();
                let found = found.find(|(text, at)| text == wanted && (at.y - label.y).abs() < 5.);
                found.unwrap().1
            };
            (menu.value, menu.reroll) = (beside("0"), beside("Reroll"));
            menu
        }

        /// Draws one frame, and returns every text with its middle.
        fn frame(&mut self, events: Vec<Event>) -> Vec<(String, Pos2)> {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
                events,
                ..Default::default()
            };
            let mut output = self.ctx.run_ui(input, |_| {
                self.editor.visible.clear();
                self.editor.show(&self.ctx, &self.preview);
            });
            output.textures_delta.clear();
            let texts = output.shapes.into_iter().filter_map(|s| match &s.shape {
                Shape::Text(t) => {
                    let at = t.visual_bounding_rect().center();
                    Some((t.galley.text().to_owned(), at))
                }
                _ => None,
            });
            texts.collect()
        }

        /// Moves the pointer to `pos` and presses or releases its button.
        fn button(&mut self, pos: Pos2, pressed: bool) {
            let button = Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![Event::PointerMoved(pos), button]);
        }

        fn click(&mut self, pos: Pos2) -> Vec<(String, Pos2)> {
            self.button(pos, true);
            self.button(pos, false);
            self.frame(vec![]);
            self.frame(vec![])
        }

        /// Presses Cmd-Z, or Cmd-Shift-Z to redo.
        fn press_undo(&mut self, redo: bool) {
            let modifiers = Modifiers {
                shift: redo,
                ..Modifiers::COMMAND
            };
            let press = Event::Key {
                key: Key::Z,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            };
            self.frame(vec![Event::ModifiersChanged(modifiers), press]);
            self.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        }

        /// The base seed shown, and the one in `procgena.yml`.
        fn seeds(&self) -> [u32; 2] {
            let saved = Library::open(Some(&self.folder)).base_seed();
            [self.editor.library.base_seed(), saved]
        }

        /// The seed of the recipe being edited.
        fn own_seed(&self) -> u32 {
            self.editor.library.current().current.seed()
        }
    }

    impl Drop for ProjectMenu {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    #[test]
    fn the_project_menu_sets_the_base_seed() {
        let mut menu = ProjectMenu::open("base-seed");
        assert_eq!(menu.seeds(), [0, 0]);
        menu.click(menu.reroll);

        // It is saved with the project, and no recipe has changed.
        assert_eq!(menu.seeds(), [next_seed(0); 2]);
        assert!(!menu.editor.library.dirty());
    }

    #[test]
    fn undo_takes_back_the_base_seed_and_recipe_edits_in_order() {
        let mut menu = ProjectMenu::open("undo-base-seed");
        let own = menu.own_seed();
        let edit = |menu: &mut ProjectMenu, seed| {
            let draft = menu.editor.library.selected();
            draft.edit(draft.current.seeded(seed), false);
        };

        // Edit the recipe, then the base seed, then the recipe again.
        edit(&mut menu, 11);
        menu.click(menu.reroll);
        let rerolled = next_seed(0);
        edit(&mut menu, 12);
        let steps = [(own, 0), (11, 0), (11, rerolled), (12, rerolled)];
        let state = |menu: &ProjectMenu| {
            let [shown, saved] = menu.seeds();
            assert_eq!(shown, saved);
            (menu.own_seed(), shown)
        };
        assert_eq!(state(&menu), steps[3]);

        // Each step is taken back and made again in turn.
        for expected in [steps[2], steps[1], steps[0], steps[0]] {
            menu.press_undo(false);
            assert_eq!(state(&menu), expected);
        }
        for expected in [steps[1], steps[2], steps[3], steps[3]] {
            menu.press_undo(true);
            assert_eq!(state(&menu), expected);
        }

        // A new edit of either kind ends what can be made again.
        for _ in 0..2 {
            menu.press_undo(false);
        }
        edit(&mut menu, 13);
        menu.press_undo(true);
        assert_eq!(state(&menu), (13, 0));
        menu.press_undo(false);
        menu.click(menu.reroll);
        menu.press_undo(true);
        assert_eq!(state(&menu), (11, rerolled));
    }

    #[test]
    fn dragging_the_base_seed_is_one_step_saved_at_the_end() {
        let mut menu = ProjectMenu::open("drag-base-seed");
        let value = menu.value;
        menu.button(value, true);
        let mut seen = std::collections::BTreeSet::new();
        for step in 1..=5 {
            let at = value + vec2(20. * step as f32, 0.);
            menu.frame(vec![Event::PointerMoved(at)]);
            let [shown, saved] = menu.seeds();
            seen.insert(shown);
            assert_eq!(saved, 0, "saved during the drag");
        }
        assert!(seen.len() > 2, "the drag is shown: {seen:?}");

        // Letting go saves the last value.
        menu.button(value + vec2(100., 0.), false);
        menu.frame(vec![]);
        let last = *seen.last().unwrap();
        assert_eq!(menu.seeds(), [last; 2]);
        menu.press_undo(false);
        assert_eq!(menu.seeds(), [0; 2]);
    }

    #[test]
    fn the_toolbar_chooses_what_a_vine_grows_on() {
        use crate::preview::SampleHost;
        let mut editor = Editor::new(Library::open(None));
        let ctx = Context::default();
        theme(&ctx);
        let preview = Preview::new(&mut Default::default(), &mut Default::default());
        let frame = |editor: &mut Editor, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
                    events,
                    ..Default::default()
                },
                |_| {
                    editor.visible.clear();
                    editor.show(&ctx, &preview);
                },
            );
            output.textures_delta.clear();
            // Where each text is.
            let texts = output.shapes.into_iter().filter_map(|s| match &s.shape {
                Shape::Text(t) => Some((
                    t.galley.text().to_owned(),
                    t.visual_bounding_rect().center(),
                )),
                _ => None,
            });
            texts.collect::<std::collections::HashMap<_, _>>()
        };

        // Trees grow by themselves.
        for _ in 0..3 {
            frame(&mut editor, vec![]);
        }
        assert!(!frame(&mut editor, vec![]).contains_key("Grows on"));

        // A vine shows the choice, and a click changes the view but not the recipe.
        let ivy = editor.library.find("vine", "english_ivy", true).unwrap();
        editor.library.activate(ivy).unwrap();
        for _ in 0..3 {
            frame(&mut editor, vec![]);
        }
        let texts = frame(&mut editor, vec![]);
        for text in ["Grows on", "Wall", "Growth", "Climb Height"] {
            assert!(texts.contains_key(text), "{text} is missing: {texts:?}");
        }
        assert_eq!(editor.view.host, SampleHost::Wall);
        let pos = texts["Trunk"];
        for pressed in [true, false] {
            let click = Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(&mut editor, vec![Event::PointerMoved(pos), click]);
        }
        assert_eq!(editor.view.host, SampleHost::Trunk);
        assert!(!editor.library.dirty());
    }

    #[test]
    fn shortcuts_respect_text_focus_and_view_settings_are_transient() {
        let mut editor = Editor::new(Library::open(None));
        let ctx = Context::default();
        let mut press = |key, editing| {
            let event = Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            let mut output = ctx.run_ui(
                RawInput {
                    events: vec![event],
                    ..Default::default()
                },
                |ui| {
                    if editing {
                        ui.text_edit_singleline(&mut editor.search).request_focus();
                    }
                    editor.shortcuts(&ctx, false);
                },
            );
            output.textures_delta.clear();
            (
                editor.rotating,
                editor.library.current().current.seed(),
                editor.library.dirty(),
            )
        };
        assert_eq!(press(Key::Space, false), (true, 334, false));
        assert_eq!(press(Key::R, true), (true, 334, false));
        ctx.memory_mut(|m| m.stop_text_input());
        assert!(press(Key::R, false).2);
    }
}
