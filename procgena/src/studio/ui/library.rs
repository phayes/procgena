use super::super::library::Draft;
use super::*;

fn favourite_id(item: &Draft) -> Id {
    Id::new((
        "library-favourite",
        item.current.kind,
        item.builtin,
        &item.key,
    ))
}

pub(super) fn favourite(ui: &mut Ui, item: &Draft) {
    let id = favourite_id(item);
    let selected = ui.data_mut(|d| d.get_temp::<bool>(id)).unwrap_or_default();
    if ui
        .selectable_label(selected, if selected { "★" } else { "☆" })
        .on_hover_text("Favourite")
        .clicked()
    {
        ui.data_mut(|d| d.insert_temp(id, !selected));
    }
}

use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum LayoutMode {
    Grid,
    #[default]
    List,
    Details,
}

#[derive(Clone, Default, PartialEq, Eq)]
struct Filters {
    kind: &'static str,
    category: &'static str,
    variant: &'static str,
    tags: Vec<&'static str>,
    favourites: bool,
    sort: usize,
    layout: LayoutMode,
}

#[derive(Default)]
struct Catalogue {
    kinds: BTreeSet<&'static str>,
    variants: BTreeMap<&'static str, BTreeSet<&'static str>>,
    categories: BTreeMap<&'static str, BTreeSet<&'static str>>,
    tags: BTreeSet<&'static str>,
}

static CATALOGUE: LazyLock<Catalogue> = LazyLock::new(|| {
    let mut c = Catalogue::default();
    for info in procgena_flora::species().filter_map(procgena_flora::profile) {
        let meta = &info["catalogue"];
        c.kinds.extend(info["plantKind"].as_str());
        for kind in ["", info["plantKind"].as_str().unwrap_or_default()] {
            c.variants
                .entry(kind)
                .or_default()
                .extend(strings(&meta["variants"]));
            c.categories
                .entry(kind)
                .or_default()
                .extend(meta["type"].as_str());
        }
        c.tags.extend(strings(&meta["tags"]));
    }
    c
});

fn strings(array: &Value) -> impl Iterator<Item = &str> {
    array
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

fn species(item: &Draft) -> Option<&'static Value> {
    if item.current.kind != "flora" {
        return None;
    }
    item.current.value["recipe"]["species"]
        .as_str()
        .and_then(procgena_flora::profile)
}

fn plant_height(item: &Draft) -> f64 {
    item.current.value["recipe"]["height"]
        .as_f64()
        .unwrap_or_default()
}

fn picker(
    ui: &mut Ui,
    label: &str,
    current: &mut &'static str,
    values: &BTreeSet<&'static str>,
    width: f32,
) {
    let caption = |word: &str| match word {
        "tree" => "Trees".into(),
        "shrub" => "Bushes & shrubs".into(),
        "grass" => "Grasses".into(),
        "flower" => "Wildflowers".into(),
        "fern" => "Ferns".into(),
        "crop" => "Crops".into(),
        _ => {
            let mut c = word.chars();
            c.next()
                .map(|ch| ch.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        }
    };
    let title = if current.is_empty() {
        label.to_owned()
    } else {
        caption(current)
    };
    ComboBox::from_id_salt(label)
        .width(width)
        .selected_text(title)
        .truncate()
        .show_ui(ui, |ui| {
            let query = if values.len() > 12 {
                search_picker(ui, label)
            } else {
                String::new()
            };
            ui.selectable_value(current, "", label);
            for &word in values {
                if !query.is_empty() && !word.to_lowercase().contains(&query) {
                    continue;
                }
                ui.selectable_value(current, word, caption(word));
            }
        });
}

impl Filters {
    fn plant_filter(&self) -> bool {
        !self.kind.is_empty()
            || !self.category.is_empty()
            || !self.variant.is_empty()
            || !self.tags.is_empty()
    }
    fn includes(&self, item: &Draft) -> bool {
        if !self.plant_filter() {
            return true;
        }
        let Some(info) = species(item) else {
            return false;
        };
        let c = &info["catalogue"];
        (self.kind.is_empty() || info["plantKind"] == self.kind)
            && (self.category.is_empty() || c["type"] == self.category)
            && (self.variant.is_empty() || strings(&c["variants"]).any(|v| v == self.variant))
            && self
                .tags
                .iter()
                .all(|tag| strings(&c["tags"]).any(|t| t == *tag))
    }
    fn controls(&mut self, ui: &mut Ui, active: bool) {
        ui.spacing_mut().item_spacing = vec2(5., 4.);
        ui.spacing_mut().button_padding = vec2(5., 4.);
        ui.spacing_mut().combo_width = 62.;
        CollapsingHeader::new("Plant filters")
            .default_open(active && ui.available_height() > 430.)
            .show_unindented(ui, |ui| {
                let w = (ui.available_width() - 5.) * 0.5;
                let previous_kind = self.kind;
                ui.horizontal(|ui| {
                    picker(ui, "Asset type", &mut self.kind, &CATALOGUE.kinds, w);
                    let variants = &CATALOGUE.variants[self.kind];
                    if self.kind != previous_kind {
                        if !variants.contains(self.variant) {
                            self.variant = "";
                        }
                        if !CATALOGUE.categories[self.kind].contains(self.category) {
                            self.category = "";
                        }
                    }
                    picker(ui, "Variant", &mut self.variant, variants, w);
                });
                ui.horizontal(|ui| {
                    picker(
                        ui,
                        "Category",
                        &mut self.category,
                        &CATALOGUE.categories[self.kind],
                        w,
                    );
                    let mut tag = "";
                    picker(ui, "Add tag…", &mut tag, &CATALOGUE.tags, w);
                    if !tag.is_empty() && !self.tags.contains(&tag) {
                        self.tags.push(tag);
                    }
                });
                if !self.tags.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        self.tags
                            .retain(|tag| !ui.small_button(format!("{tag} ×")).clicked());
                    });
                }
            });
        let sort = [
            "Library order",
            "Name A–Z",
            "Name Z–A",
            "Tallest",
            "Shortest",
        ];
        ui.horizontal(|ui| {
            ComboBox::from_id_salt("sort")
                .width(ui.available_width() - 40.)
                .selected_text(sort[self.sort])
                .truncate()
                .show_ui(ui, |ui| {
                    for (i, s) in sort.into_iter().enumerate() {
                        ui.selectable_value(&mut self.sort, i, s);
                    }
                });
            ui.toggle_value(&mut self.favourites, "★")
                .on_hover_text("Show favourites");
        });
        ui.horizontal(|ui| {
            for (mode, name) in [
                (LayoutMode::Grid, "Grid"),
                (LayoutMode::List, "List"),
                (LayoutMode::Details, "Details"),
            ] {
                ui.selectable_value(&mut self.layout, mode, name);
            }
        });
    }
}

impl Editor {
    pub(super) fn browser(&mut self, ui: &mut Ui, preview: &Preview) {
        let header = ui
            .horizontal(|ui| {
                caption(ui, "Library");
            })
            .response
            .rect;
        let search = ui
            .add(
                TextEdit::singleline(&mut self.search)
                    .hint_text("Search recipes")
                    .desired_width(f32::INFINITY)
                    .margin(Margin::symmetric(9, 7)),
            )
            .on_hover_text("Match all words across name, family, key, group and description. Press Enter to open the first match.");
        let cleared = search.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape));
        if cleared {
            self.search.clear();
            self.reveal = true;
        }
        let old_group = self.group.clone();
        ComboBox::from_id_salt("family")
            .width(ui.available_width())
            .selected_text(if self.group.is_empty() {
                "All families"
            } else {
                &self.group
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.group, String::new(), "All families");
                ui.selectable_value(&mut self.group, "Project".into(), "Project");
                ui.selectable_value(&mut self.group, "Edited".into(), "Unsaved edits");
                ui.selectable_value(&mut self.group, "Studio".into(), "Studio collection");
                for kind in kinds() {
                    let name = family(kind);
                    ui.selectable_value(&mut self.group, name.into(), name);
                }
            });
        let id = Id::new("library-controls");
        let mut filters = ui
            .data_mut(|d| d.get_temp::<Filters>(id))
            .unwrap_or_default();
        let before = filters.clone();
        if old_group != self.group && self.group != family("flora") {
            filters = Filters {
                layout: filters.layout,
                sort: filters.sort,
                ..Default::default()
            };
        }
        filters.controls(ui, self.library.current().current.kind == "flora");
        if filters.plant_filter()
            && !before.plant_filter()
            && !matches!(self.group.as_str(), "" | "Project" | "Edited" | "Studio")
        {
            self.group = family("flora").into();
        }
        let mut changed =
            cleared || search.changed() || self.group != old_group || filters != before;
        if !self.search.is_empty()
            || !self.group.is_empty()
            || filters.plant_filter()
            || filters.favourites
        {
            ui.horizontal(|ui| {
                if ui.small_button("Clear filters").clicked() {
                    self.group.clear();
                    filters = Filters {
                        layout: filters.layout,
                        ..Default::default()
                    };
                    self.search.clear();
                    changed = true;
                    self.reveal = true;
                }
            });
        }
        ui.data_mut(|d| d.insert_temp(id, filters.clone()));
        let query = self.search.to_lowercase();
        let mut matches: Vec<_> = self
            .library
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| {
                let family = family(item.current.kind);
                let include = match self.group.as_str() {
                    "" => true,
                    "Studio" => item.in_studio_collection(),
                    "Edited" => item.dirty(),
                    "Project" => !item.builtin,
                    group => group == family,
                };
                if !include
                    || !filters.includes(item)
                    || filters.favourites
                        && !ui
                            .data_mut(|d| d.get_temp::<bool>(favourite_id(item)))
                            .unwrap_or_default()
                {
                    return None;
                }
                if !query.is_empty() {
                    let text = format!(
                        "{} {} {} {} {family} {}",
                        item.key, item.name, item.group, item.current.kind, item.description
                    )
                    .to_lowercase();
                    if !query.split_whitespace().all(|word| text.contains(word)) {
                        return None;
                    }
                }
                Some(i)
            })
            .collect();
        if filters.sort > 0 {
            let items = &self.library.items;
            matches.sort_by(|&a, &b| match filters.sort {
                1 => items[a].name.cmp(&items[b].name),
                2 => items[b].name.cmp(&items[a].name),
                3 => plant_height(&items[b]).total_cmp(&plant_height(&items[a])),
                _ => plant_height(&items[a]).total_cmp(&plant_height(&items[b])),
            });
        }
        let count = matches.len();
        let mut select = None;
        if search.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            select = matches.first().copied();
            self.reveal = true;
        }
        let grid = filters.layout == LayoutMode::Grid;
        let details = filters.layout == LayoutMode::Details;
        let columns = if grid {
            (ui.available_width() / 112.).floor().max(2.) as usize
        } else {
            1
        };
        let row_height = if grid {
            (ui.available_width() / columns as f32).min(146.) + 22.
        } else if details {
            80.
        } else {
            62.
        };
        let height = ui.available_height();
        let resized = (self.library_height - height).abs() > 1.;
        self.library_height = height;
        let mut scroll = ScrollArea::vertical()
            .animated(false)
            .id_salt(("library", columns, details))
            .auto_shrink([false, false]);
        if (self.reveal || resized)
            && let Some(index) = matches.iter().position(|i| *i == self.library.active)
        {
            let top = (index / columns) as f32 * (row_height + ui.spacing().item_spacing.y);
            scroll = scroll.vertical_scroll_offset((top + (row_height - height) * 0.5).max(0.));
            self.reveal = false;
        } else if changed {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        if count == 0 {
            ui.weak("No matching recipes");
        }
        scroll.show_rows(ui, row_height, count.div_ceil(columns), |ui, rows| {
            for row in rows {
                let (_, bounds) = ui.allocate_space(vec2(ui.available_width(), row_height));
                let step = (bounds.width() + 5.) / columns as f32;
                let start = row * columns;
                for (col, &i) in matches[start..count.min(start + columns)]
                    .iter()
                    .enumerate()
                {
                    let item = &self.library.items[i];
                    let selected = i == self.library.active;
                    let r = Rect::from_min_size(
                        bounds.left_top() + vec2(col as f32 * step, 0.),
                        vec2(step - 5., row_height),
                    );
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let response = ui.interact(r, ui.id().with(("recipe", i)), Sense::click());
                    if response.gained_focus() {
                        response.scroll_to_me(None);
                    }
                    self.visible.push(i);
                    response.widget_info(|| {
                        WidgetInfo::selected(
                            WidgetType::SelectableLabel,
                            true,
                            selected,
                            &item.name,
                        )
                    });
                    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                    if grid || selected || response.hovered() || response.has_focus() {
                        let fill = if selected {
                            ACTIVE
                        } else if response.hovered() || response.has_focus() {
                            EDGE
                        } else {
                            INK
                        };
                        p.rect_filled(r, 5., fill);
                    }
                    if selected {
                        p.rect_filled(
                            Rect::from_min_size(
                                r.left_top() + vec2(0., 8.),
                                vec2(3., row_height - 16.),
                            ),
                            2.,
                            LIME,
                        );
                    }
                    let side = if grid {
                        (r.width() - 8.).min(row_height - 28.)
                    } else {
                        50.
                    };
                    let photo = if grid {
                        pos2(r.center().x - side * 0.5, r.top() + 4.)
                    } else {
                        pos2(r.left() + 9., r.center().y - side * 0.5)
                    };
                    if item.current.kind == crate::recipes::WORLD {
                        self.world.thumbnail(
                            &p,
                            photo + vec2((side - 50.) * 0.5, (side - 50.) * 0.5),
                            &item.saved,
                            &self.library.biomes,
                        );
                    } else if let Some(pic) = preview.thumbnails.get(i).filter(|p| preview.ready(p))
                    {
                        p.add(
                            egui::epaint::RectShape::filled(
                                Rect::from_min_size(photo, vec2(side, side)),
                                4.,
                                Color32::WHITE,
                            )
                            .with_texture(
                                pic.texture,
                                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                            ),
                        );
                    }
                    let left = if grid {
                        r.left_bottom() + vec2(6., -21.)
                    } else {
                        r.left_top() + vec2(70., 12.)
                    };
                    let line = |dy: f32, text: &str, size: f32, ink: Color32| {
                        let mut job = egui::text::LayoutJob::simple_singleline(
                            text.to_owned(),
                            FontId::proportional(size),
                            ink,
                        );
                        job.wrap = egui::text::TextWrapping::truncate_at_width(
                            r.right() - left.x - if grid { 5. } else { 12. },
                        );
                        p.galley(left + vec2(0., dy), p.layout_job(job), ink);
                    };
                    line(
                        0.,
                        &item.name,
                        if grid { 13. } else { 15. },
                        if selected { LIME } else { TEXT },
                    );
                    if !grid {
                        let subtitle = if item.in_studio_collection() {
                            "Studio collection"
                        } else if !item.builtin {
                            "Project"
                        } else if matches!(item.current.kind, "flora" | "texture")
                            && !item.group.is_empty()
                        {
                            &item.group
                        } else {
                            family(item.current.kind)
                        };
                        if let Some(profile) = species(item) {
                            let latin = profile["catalogue"]["botanicalName"]
                                .as_str()
                                .unwrap_or_default();
                            let size = plant_height(item);
                            let dimension = if size < 1. {
                                format!("{:.1} cm", size * 100.)
                            } else {
                                format!("{size:.1} m")
                            };
                            if details {
                                line(20., latin, 12., MUTED);
                            }
                            line(
                                if details { 39. } else { 21. },
                                &format!("{subtitle} · {dimension}"),
                                12.,
                                MUTED,
                            );
                        } else {
                            line(21., subtitle, 12., MUTED);
                            if details {
                                line(39., &item.key, 12., MUTED);
                            }
                        }
                    }
                    if item.dirty() {
                        p.circle_filled(r.right_top() + vec2(-8., 8.), 3., LIME);
                    }
                    if ui
                        .data_mut(|d| d.get_temp::<bool>(favourite_id(item)))
                        .unwrap_or(false)
                    {
                        p.text(
                            r.left_top() + vec2(7., 4.),
                            Align2::LEFT_TOP,
                            "★",
                            FontId::proportional(15.),
                            LIME,
                        );
                    }
                    if response.secondary_clicked() {
                        let id = favourite_id(item);
                        ui.data_mut(|d| {
                            let fav = d.get_temp::<bool>(id).unwrap_or_default();
                            d.insert_temp(id, !fav);
                        });
                    }
                    if response
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_ui(|ui| {
                            ui.strong(&item.name);
                            ui.weak(format!("{} / {}", item.group, item.key));
                            if item.dirty() {
                                ui.colored_label(LIME, "Unsaved changes");
                            }
                            if !item.description.is_empty() {
                                ui.label(&item.description);
                            }
                            if !filters.variant.is_empty() {
                                ui.colored_label(
                                    LIME,
                                    format!("Open with {} growth", filters.variant),
                                );
                            }
                            ui.weak("Right-click to toggle favourite");
                        })
                        .clicked()
                    {
                        select = Some(i);
                    }
                }
            }
        });
        ui.painter().text(
            pos2(ui.max_rect().right(), header.center().y),
            Align2::RIGHT_CENTER,
            if count == 1 {
                "1 recipe".into()
            } else {
                format!("{count} recipes")
            },
            FontId::proportional(14.),
            MUTED,
        );
        if let Some(i) = select {
            self.select(i);
            // As in the TreeGen library, opening a filtered item applies
            // the active growth variant. Keep it as a single undoable edit.
            if !filters.variant.is_empty() {
                let draft = self.library.selected();
                if let Some(info) = species(draft)
                    && strings(&info["catalogue"]["variants"]).any(|v| v == filters.variant)
                {
                    let field = if info["plantKind"] == "tree" {
                        "habit"
                    } else {
                        "variant"
                    };
                    let mut next = draft.current.clone();
                    std::sync::Arc::make_mut(&mut next.value)["recipe"][field] =
                        filters.variant.into();
                    match next.validate() {
                        Ok(()) => draft.edit(next, false),
                        Err(message) => self.library.note = message,
                    }
                }
            }
            self.dialog = Dialog::None;
        }
    }
}

#[test]
fn texture_search_and_panel_toggle_keep_the_active_recipe() {
    let mut editor = Editor::new(Library::open(None));
    let index = editor
        .library
        .items
        .iter()
        .rposition(|d| d.current.kind == "texture")
        .unwrap();
    editor.select(index);
    let ctx = Context::default();
    theme(&ctx);
    let preview = Preview::new(&mut Default::default(), &mut Default::default());
    let frame = |editor: &mut Editor, events| {
        let mut viewport = Vec2::ZERO;
        let mut output = ctx.run_ui(
            RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1040., 540.))),
                ..Default::default()
            },
            |_| {
                editor.visible.clear();
                viewport = editor.show(&ctx, &preview);
            },
        );
        output.textures_delta.clear();
        let labels = output
            .shapes
            .into_iter()
            .filter_map(|shape| {
                if let Shape::Text(t) = shape.shape
                    && shape.clip_rect.contains_rect(t.visual_bounding_rect())
                {
                    Some((
                        t.galley.text().to_owned(),
                        t.visual_bounding_rect().center(),
                    ))
                } else {
                    None
                }
            })
            .collect::<std::collections::HashMap<_, _>>();
        (viewport, labels)
    };
    for _ in 0..3 {
        frame(&mut editor, vec![]);
    }
    assert!(editor.visible.contains(&index));
    assert!(editor.visible.len() <= 7);
    editor.library.items[index].description = "Striped testcard".into();
    editor.search = "TESTCARD  textures".into();
    frame(&mut editor, vec![]);
    let (normal, labels) = frame(&mut editor, vec![]);
    assert_eq!(editor.visible, [index]);
    assert!(labels.contains_key("1 recipe"));
    let click = |editor: &mut Editor, pos| {
        for pressed in [true, false] {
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
        }
        frame(editor, vec![])
    };
    editor.view.yaw = 1.;
    editor.rotating = true;
    click(&mut editor, labels["Front view"]);
    assert_eq!(editor.view.yaw, 0.);
    assert!(!editor.rotating);
    let (wide, labels) = click(&mut editor, labels["Hide panels"]);
    assert!(wide.x > normal.x + 400.);
    assert!(editor.visible.is_empty());
    let (_, labels) = click(&mut editor, labels["Show panels"]);
    assert_eq!(editor.visible, [index]);
    let (_, labels) = click(&mut editor, labels["Clear filters"]);
    assert!(editor.visible.contains(&index) && editor.visible.len() > 1);
    assert_eq!(editor.library.active, index);

    editor.library.items[0].description = "Unique keyboard match".into();
    click(&mut editor, labels["Search recipes"]);
    frame(&mut editor, vec![Event::Text("unique keyboard".into())]);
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
    assert_eq!(editor.library.active, 0);
}
