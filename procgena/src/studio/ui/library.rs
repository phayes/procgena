use super::super::library::{Draft, Listed, Plant, STUDIO_GROUP};
use super::*;
use procgena_core::library::Query;

/// Where the favourite mark of the recipe `key` of kind `kind` is kept.
fn favourite_id(kind: &str, builtin: bool, key: &str) -> Id {
    Id::new(("library-favourite", kind, builtin, key))
}

/// Whether the recipe `item` lists is marked as a favourite.
fn is_favourite(ui: &Ui, item: &Listed) -> bool {
    let id = favourite_id(item.kind, item.builtin, item.key);
    ui.data_mut(|d| d.get_temp::<bool>(id)).unwrap_or_default()
}

pub(super) fn favourite(ui: &mut Ui, item: &Draft) {
    let id = favourite_id(item.current.kind, item.builtin, &item.key);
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
    /// Only recipes listed under this group; any group when empty.
    group: String,
    /// Only recipes with every one of these tags.
    labels: Vec<String>,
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
    /// Whether a flora recipe with `plant`'s facts passes the plant
    /// filters. Pass `None` for a recipe of another kind.
    fn includes(&self, plant: Option<Plant>) -> bool {
        if !self.plant_filter() {
            return true;
        }
        let Some(info) = plant.and_then(|p| p.profile) else {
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

/// A choice list of tags with a filter box, showing how many recipes each
/// would show. Picking one adds it to `tags`. Calls `counts` only while the
/// list is open.
fn tag_picker(
    ui: &mut Ui,
    tags: &mut Vec<String>,
    counts: impl FnOnce() -> BTreeMap<String, usize>,
    width: f32,
) {
    ComboBox::from_id_salt("library-tag")
        .width(width)
        .selected_text("Add tag…")
        .truncate()
        .show_ui(ui, |ui| {
            let query = search_picker(ui, "Filter tags");
            let counts = counts();
            let mut by_count: Vec<(&String, &usize)> = counts
                .iter()
                .filter(|(tag, _)| !tags.contains(tag))
                .filter(|(tag, _)| query.is_empty() || tag.to_lowercase().contains(&query))
                .collect();
            by_count.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
            for (tag, count) in by_count.into_iter().take(200) {
                if ui
                    .selectable_label(false, format!("{tag}  ({count})"))
                    .clicked()
                {
                    tags.push(tag.clone());
                }
            }
        });
}

/// A choice list of the groups, with how many recipes each would show. Calls
/// `counts` only while the list is open.
fn group_picker(
    ui: &mut Ui,
    group: &mut String,
    counts: impl FnOnce() -> BTreeMap<String, usize>,
    width: f32,
) {
    let title = match group.as_str() {
        "" => "All groups",
        STUDIO_GROUP => "Studio collection",
        group => group,
    };
    ComboBox::from_id_salt("library-group")
        .width(width)
        .selected_text(title)
        .truncate()
        .show_ui(ui, |ui| {
            let counts = counts();
            let query = if counts.len() > 12 {
                search_picker(ui, "Filter groups")
            } else {
                String::new()
            };
            ui.selectable_value(group, String::new(), "All groups");
            for (name, count) in &counts {
                if !query.is_empty() && !name.to_lowercase().contains(&query) {
                    continue;
                }
                let label = if name == STUDIO_GROUP {
                    format!("Studio collection  ({count})")
                } else {
                    format!("{name}  ({count})")
                };
                ui.selectable_value(group, name.clone(), label);
            }
        });
}

impl Editor {
    /// The library query the panel's search box, family and filters make.
    fn query(&self, filters: &Filters) -> Query {
        let kinds = match self.group.as_str() {
            "" | "Project" | "Edited" => Vec::new(),
            family_name => kinds()
                .filter(|kind| family(kind) == family_name)
                .map(str::to_owned)
                .collect(),
        };
        Query {
            text: self.search.clone(),
            kinds,
            groups: if filters.group.is_empty() {
                Vec::new()
            } else {
                vec![filters.group.clone()]
            },
            tags: filters.labels.clone(),
            layers: if self.group == "Project" {
                vec![Layer::Project]
            } else {
                Vec::new()
            },
        }
    }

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
            .on_hover_text("Match all words across name, other names, tags, key, group, family and description. Press Enter to open the first match.");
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
                group: filters.group,
                labels: filters.labels,
                layout: filters.layout,
                sort: filters.sort,
                ..Default::default()
            };
        }

        // The library's group and tag filters, with how many recipes each
        // choice would show.
        let query = self.query(&filters);
        let counts = || self.library.core().counts(&query);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            ui.spacing_mut().combo_width = 62.;
            let w = (ui.available_width() - 5.) * 0.5;
            group_picker(ui, &mut filters.group, || counts().groups, w);
            tag_picker(ui, &mut filters.labels, || counts().tags, w);
        });
        if !filters.labels.is_empty() {
            ui.horizontal_wrapped(|ui| {
                filters
                    .labels
                    .retain(|tag| !ui.small_button(format!("{tag} ×")).clicked());
            });
        }
        filters.controls(ui, self.library.current().current.kind == "flora");
        if filters.plant_filter()
            && !before.plant_filter()
            && !matches!(self.group.as_str(), "" | "Project" | "Edited")
        {
            self.group = family("flora").into();
        }
        let mut changed =
            cleared || search.changed() || self.group != old_group || filters != before;
        if !self.search.is_empty()
            || !self.group.is_empty()
            || !filters.group.is_empty()
            || !filters.labels.is_empty()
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

        // The matches: the library's search, best first while there are
        // words, then the filters it doesn't know about.
        let query = self.query(&filters);
        let mut matches = Vec::new();
        for id in self.library.search(&query) {
            let Some(item) = self.library.listed(&id) else {
                continue;
            };
            if self.group == "Edited" && !item.dirty()
                || filters.favourites && !is_favourite(ui, &item)
            {
                continue;
            }
            let flora = item.kind == "flora";
            if filters.plant_filter() {
                let plant = flora.then(|| self.library.plant(&id));
                if !filters.includes(plant) {
                    continue;
                }
            }
            matches.push(id);
        }
        if filters.sort > 0 {
            let height = |library: &mut super::super::library::Library, id: &RecipeId| {
                let flora = library.listed(id).is_some_and(|l| l.kind == "flora");
                if flora { library.plant(id).height } else { 0. }
            };
            match filters.sort {
                1 | 2 => {
                    let name = |id: &RecipeId| {
                        self.library
                            .listed(id)
                            .map(|l| l.name.to_owned())
                            .unwrap_or_default()
                    };
                    let mut named: Vec<(String, RecipeId)> =
                        matches.drain(..).map(|id| (name(&id), id)).collect();
                    named.sort_by(|a, b| a.0.cmp(&b.0));
                    if filters.sort == 2 {
                        named.reverse();
                    }
                    matches = named.into_iter().map(|(_, id)| id).collect();
                }
                _ => {
                    let mut tall: Vec<(f64, RecipeId)> = matches
                        .drain(..)
                        .map(|id| (height(&mut self.library, &id), id))
                        .collect();
                    tall.sort_by(|a, b| a.0.total_cmp(&b.0));
                    if filters.sort == 3 {
                        tall.reverse();
                    }
                    matches = tall.into_iter().map(|(_, id)| id).collect();
                }
            }
        }
        let count = matches.len();
        let mut select = None;
        if search.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            select = matches.first().cloned();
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
        let active = self.library.active().clone();
        if (self.reveal || resized)
            && let Some(index) = matches.iter().position(|i| *i == active)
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
                for (col, id) in matches[start..count.min(start + columns)]
                    .iter()
                    .enumerate()
                {
                    let r = Rect::from_min_size(
                        bounds.left_top() + vec2(col as f32 * step, 0.),
                        vec2(step - 5., row_height),
                    );
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let plant = self
                        .library
                        .listed(id)
                        .is_some_and(|l| l.kind == "flora")
                        .then(|| self.library.plant(id));
                    let Some(item) = self.library.listed(id) else {
                        continue;
                    };
                    let selected = *id == active;
                    let response = ui.interact(r, ui.id().with(("recipe", id)), Sense::click());
                    if response.gained_focus() {
                        response.scroll_to_me(None);
                    }
                    self.visible.push(id.clone());
                    response.widget_info(|| {
                        WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, item.name)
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
                    if let Some(pic) = preview.thumbnail(id) {
                        if item.kind == crate::recipes::WORLD {
                            self.world.thumbnail(
                                &p,
                                photo + vec2((side - 50.) * 0.5, (side - 50.) * 0.5),
                                &pic.specimen,
                                &self.library.biomes,
                            );
                        } else if preview.ready(pic) {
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
                        item.name,
                        if grid { 13. } else { 15. },
                        if selected { LIME } else { TEXT },
                    );
                    if !grid {
                        let subtitle = if item.in_studio_collection() {
                            "Studio collection"
                        } else if !item.builtin {
                            "Project"
                        } else if matches!(item.kind, "flora" | "texture") && !item.group.is_empty()
                        {
                            item.group
                        } else {
                            family(item.kind)
                        };
                        let subtitle = match plant {
                            Some(plant) => {
                                let size = plant.height;
                                if size < 1. {
                                    format!("{subtitle} · {:.1} cm", size * 100.)
                                } else {
                                    format!("{subtitle} · {size:.1} m")
                                }
                            }
                            None => subtitle.to_owned(),
                        };
                        if details {
                            let other = item.aliases.first().map_or(item.key, String::as_str);
                            line(20., other, 12., MUTED);
                            let tags: Vec<&str> =
                                item.tags.iter().take(4).map(String::as_str).collect();
                            let third = if tags.is_empty() {
                                subtitle
                            } else {
                                format!("{subtitle} · {}", tags.join(", "))
                            };
                            line(39., &third, 12., MUTED);
                        } else {
                            line(21., &subtitle, 12., MUTED);
                        }
                    }
                    if item.dirty() {
                        p.circle_filled(r.right_top() + vec2(-8., 8.), 3., LIME);
                    }
                    if is_favourite(ui, &item) {
                        p.text(
                            r.left_top() + vec2(7., 4.),
                            Align2::LEFT_TOP,
                            "★",
                            FontId::proportional(15.),
                            LIME,
                        );
                    }
                    if response.secondary_clicked() {
                        let id = favourite_id(item.kind, item.builtin, item.key);
                        ui.data_mut(|d| {
                            let fav = d.get_temp::<bool>(id).unwrap_or_default();
                            d.insert_temp(id, !fav);
                        });
                    }
                    if response
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_ui(|ui| {
                            ui.strong(item.name);
                            ui.weak(format!("{} / {}", item.group, item.key));
                            if !item.aliases.is_empty() {
                                ui.label(RichText::new(item.aliases.join(", ")).italics());
                            }
                            if item.dirty() {
                                ui.colored_label(LIME, "Unsaved changes");
                            }
                            if !item.description.is_empty() {
                                ui.label(item.description);
                            }
                            if !item.tags.is_empty() {
                                ui.weak(item.tags.join(" · "));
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
                        select = Some(id.clone());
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
        if let Some(id) = select {
            self.select(id);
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
    // The last texture, and a search only it matches: its key, in capitals,
    // and its kind.
    let index = editor
        .library
        .entries()
        .iter()
        .rev()
        .find(|e| e.kind == "texture")
        .map(|e| RecipeId::recipe(e.kind, &e.key, e.layer == Layer::BuiltIn))
        .unwrap();
    let RecipeId::Recipe { key, .. } = &index else {
        unreachable!()
    };
    let only = format!("{}  texture", key.to_uppercase());
    assert_eq!(
        editor.library.search(&Query::text(&only)),
        std::slice::from_ref(&index)
    );
    editor.select(index.clone());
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
    editor.search = only;
    frame(&mut editor, vec![]);
    let (normal, labels) = frame(&mut editor, vec![]);
    assert_eq!(editor.visible, std::slice::from_ref(&index));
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
    assert_eq!(editor.visible, std::slice::from_ref(&index));
    let (_, labels) = click(&mut editor, labels["Clear filters"]);
    assert!(editor.visible.contains(&index) && editor.visible.len() > 1);
    assert_eq!(*editor.library.active(), index);

    // A word of a description finds its recipes, Basalt's "blocky edges"
    // among them, and Enter opens the first.
    let blocky = editor.library.search(&Query::text("blocky"));
    assert!(
        blocky
            .iter()
            .any(|id| editor.library.listed(id).unwrap().name == "Basalt")
    );
    click(&mut editor, labels["Search recipes"]);
    frame(&mut editor, vec![Event::Text("blocky".into())]);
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
    assert_eq!(*editor.library.active(), blocky[0]);
}
