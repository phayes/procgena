//! Choosing a recipe for a setting of another recipe. Each such setting
//! shows a card of its recipe. Clicking the card opens an overlay to search,
//! filter and look through the recipes that are valid there.
use super::library::{Filters, LayoutMode, Look, height_text, item, picture, source};
use super::*;
use crate::studio::library::Library;
use procgena_core::library::{Counts, Entry, Query, SearchIndex, Searchable};
use std::collections::BTreeSet;

/// Which recipes a setting accepts.
#[derive(Clone, Default)]
pub(in crate::studio) struct Scope {
    /// The overlay's title, such as "Ground cover".
    pub title: String,
    /// The kinds accepted.
    pub kinds: Vec<&'static str>,
    /// Which recipes of those kinds.
    pub limit: Limit,
    /// The choices that aren't recipes, such as "None".
    pub extras: Vec<String>,
}

/// Which recipes of a [`Scope`]'s kinds it offers.
#[derive(Clone, Default)]
pub(in crate::studio) enum Limit {
    /// All of them.
    #[default]
    Any,
    /// These, and the others only after the user asks to see them all.
    Suggest(Vec<RecipeId>),
    /// These alone.
    Only(Vec<RecipeId>),
}

impl Scope {
    /// Every recipe of `kinds`.
    pub fn new(title: &str, kinds: &[&'static str]) -> Self {
        Self {
            title: title.to_owned(),
            kinds: kinds.to_vec(),
            ..Self::default()
        }
    }
    /// This scope, offering only what `limit` allows.
    pub fn limit(mut self, limit: Limit) -> Self {
        self.limit = limit;
        self
    }
    /// This scope, also offering the choice `label`, which is no recipe.
    pub fn extra(mut self, label: &str) -> Self {
        self.extras.push(label.to_owned());
        self
    }

    /// The recipes of `library` this offers, in the library's order. With
    /// `all`, those it only suggests don't narrow it.
    fn recipes(&self, library: &Library, all: bool) -> Vec<RecipeId> {
        let accepts = |id: &RecipeId| match &self.limit {
            Limit::Any => true,
            Limit::Suggest(ids) => all || ids.contains(id),
            Limit::Only(ids) => ids.contains(id),
        };
        self.kinds
            .iter()
            .flat_map(|kind| library.pickable(kind))
            .map(|(entry, _)| recipe_id(entry))
            .filter(accepts)
            .collect()
    }
}

/// The name Studio gives the recipe `entry` lists.
pub(in crate::studio) fn recipe_id(entry: &Entry) -> RecipeId {
    RecipeId::recipe(entry.kind, &entry.key, entry.layer == Layer::BuiltIn)
}

/// The recipe of kind `kind` that `reference` names in `library`. `None` if
/// there is no such recipe.
pub(in crate::studio) fn named(
    library: &Library,
    kind: &'static str,
    reference: &str,
) -> Option<RecipeId> {
    let (layer, key) = library.core().find(kind, reference).ok()?;
    Some(RecipeId::Recipe { kind, layer, key })
}

/// What was chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::studio) enum Choice {
    /// This recipe.
    Recipe(RecipeId),
    /// The [`Scope`]'s extra choice at this position.
    Extra(usize),
}

/// What a setting holds now, for its card to show.
pub(in crate::studio) enum Current<'a> {
    /// This recipe.
    Recipe(RecipeId),
    /// The [`Scope`]'s extra choice at this position.
    Extra(usize),
    /// Something else, shown by this text.
    Other(&'a str),
}

/// How much room a card takes.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::studio) enum CardSize {
    /// A picture with the name and source beside it.
    Large,
    /// One line, for a row of settings.
    Row,
    /// One line of this width, for a toolbar.
    Wide(f32),
}

/// The overlay, and what was chosen in it.
#[derive(Default)]
pub(in crate::studio) struct Picker {
    open: Option<Open>,
    /// The choice made, and the setting it is for.
    chosen: Option<(Id, Choice)>,
    /// The recipes whose cards were on screen this frame.
    shown: Vec<RecipeId>,
}

/// What a row of settings needs to offer recipes.
pub(in crate::studio) struct Pickers<'a> {
    pub picker: &'a mut Picker,
    pub library: &'a Library,
    pub preview: &'a Preview,
}

impl Pickers<'_> {
    /// Shows the texture that `reference` names, or `other` when it names
    /// none, as a row's card: see [`Picker::card`].
    pub fn texture(
        &mut self,
        ui: &mut Ui,
        target: Id,
        reference: Option<&str>,
        other: Current,
        scope: impl FnOnce() -> Scope,
    ) -> Option<Choice> {
        let current = match reference {
            Some(text) => {
                named(self.library, "texture", text).map_or(Current::Other(text), Current::Recipe)
            }
            None => other,
        };
        let shown = (self.library, self.preview);
        self.picker
            .card(ui, target, CardSize::Row, current, shown, scope)
    }
}

/// The overlay while it is open.
struct Open {
    /// The setting it chooses for.
    target: Id,
    scope: Scope,
    /// Whether to offer more than the suggested recipes.
    all: bool,
    /// The recipes offered, and the index that searches them by position.
    recipes: Vec<RecipeId>,
    index: SearchIndex,
    search: String,
    /// The kind to show, or every kind.
    kind: Option<&'static str>,
    filters: Filters,
    current: Option<Choice>,
    /// The recipe whose details show, which Choose takes.
    cursor: Option<RecipeId>,
    /// Whether to scroll to the cursor in the next frame.
    reveal: bool,
    /// How far down the list is scrolled.
    offset: f32,
    /// Whether the search box has been given the keyboard.
    started: bool,
}

impl Open {
    fn new(target: Id, scope: Scope, current: Option<Choice>, library: &Library) -> Self {
        // Start on the current recipe, also when it isn't a suggested one.
        let cursor = match &current {
            Some(Choice::Recipe(id)) => Some(id.clone()),
            _ => None,
        };
        let all = matches!(&scope.limit, Limit::Suggest(ids)
            if cursor.as_ref().is_some_and(|id| !ids.contains(id)));
        let mut open = Self {
            target,
            scope,
            all,
            recipes: Vec::new(),
            index: SearchIndex::default(),
            search: String::new(),
            kind: None,
            filters: Filters::default(),
            current,
            cursor,
            reveal: true,
            offset: 0.,
            started: false,
        };
        open.list(library);
        open
    }

    /// Lists the recipes on offer again.
    fn list(&mut self, library: &Library) {
        self.recipes = self.scope.recipes(library, self.all);
        let entries = self.recipes.iter().filter_map(|id| library.entry(id));
        self.index = SearchIndex::new(
            entries.map(|entry| Searchable {
                layer: entry.layer,
                kind: entry.kind,
                key: &entry.key,
                name: &entry.name,
                group: &entry.group,
                description: &entry.description,
                tags: &entry.tags,
                aliases: &entry.aliases,
            }),
            library.core().namespace(Layer::Project),
        );
    }

    /// The query the search box and filters make.
    fn query(&self) -> Query {
        Query {
            text: self.search.clone(),
            kinds: self.kind.iter().map(|&kind| kind.to_owned()).collect(),
            groups: Some(self.filters.group.clone())
                .filter(|group| !group.is_empty())
                .into_iter()
                .collect(),
            tags: self.filters.labels.clone(),
            layers: Vec::new(),
        }
    }

    fn counts(&self) -> Counts {
        self.index.counts(&self.query())
    }

    /// The recipes that match the search and filters, best first.
    fn matches(&self, ui: &Ui, library: &mut Library) -> Vec<RecipeId> {
        let mut matches: Vec<RecipeId> = self
            .index
            .search(&self.query())
            .into_iter()
            .map(|i| self.recipes[i].clone())
            .collect();
        self.filters.arrange(ui, library, &mut matches);
        matches
    }
}

impl Picker {
    /// Whether the overlay is open.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The recipes whose cards were on screen since the last call.
    pub fn take_shown(&mut self) -> Vec<RecipeId> {
        std::mem::take(&mut self.shown)
    }

    /// Forgets a choice its setting didn't take, such as one whose setting
    /// has gone. Call it after the settings are drawn.
    pub fn forget_choice(&mut self) {
        self.chosen = None;
    }

    /// Closes the overlay without choosing.
    pub fn close(&mut self) {
        self.open = None;
    }

    /// The choice made for the setting `target`, once.
    fn take(&mut self, target: Id) -> Option<Choice> {
        self.chosen
            .take_if(|(id, _)| *id == target)
            .map(|(_, choice)| choice)
    }

    /// A button that opens the overlay to choose something new. Returns the
    /// choice in the frame after it is made. `target` names the button and
    /// must stay the same from frame to frame.
    pub fn button(
        &mut self,
        ui: &mut Ui,
        target: Id,
        label: &str,
        library: &Library,
        scope: impl FnOnce() -> Scope,
    ) -> Option<Choice> {
        if ui.button(label).clicked() {
            self.open = Some(Open::new(target, scope(), None, library));
        }
        self.take(target)
    }

    /// Shows what a setting holds, as a card that opens the overlay when
    /// clicked. Returns the choice in the frame after it is made. `target`
    /// names the setting and must stay the same from frame to frame.
    pub fn card(
        &mut self,
        ui: &mut Ui,
        target: Id,
        size: CardSize,
        current: Current,
        (library, preview): (&Library, &Preview),
        scope: impl FnOnce() -> Scope,
    ) -> Option<Choice> {
        // A card shows an extra choice by its label, which the scope holds.
        let mut scope = Some(scope);
        let mut made = None;
        let (id, name, detail) = match &current {
            Current::Recipe(id) => match library.listed(id) {
                Some(item) => (Some(id), item.name.to_owned(), source(&item)),
                None => (None, "Missing recipe".to_owned(), String::new()),
            },
            Current::Extra(i) => {
                let scope = made.insert(scope.take().unwrap()());
                let label = scope.extras.get(*i).cloned().unwrap_or_default();
                (None, label, String::new())
            }
            Current::Other(text) => (None, (*text).to_owned(), String::new()),
        };

        // The frame.
        let (height, side) = match size {
            CardSize::Large => (56., 48.),
            CardSize::Row | CardSize::Wide(_) => (24., 20.),
        };
        let width = match size {
            CardSize::Wide(width) => width,
            _ => ui.available_width(),
        };
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let response = ui.interact(rect, target, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), &name));
        let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        let lit = response.hovered() || response.has_focus();
        p.rect_filled(rect, 5., if lit { ACTIVE } else { EDGE });
        if lit {
            p.rect_stroke(rect, 5., Stroke::new(1., LIME), StrokeKind::Inside);
        }

        // The picture, name and source.
        let mut left = rect.left() + 6.;
        if let Some(id) = id {
            let gap = (height - side) * 0.5;
            let corner = rect.left_top() + Vec2::splat(gap);
            let photo = Rect::from_min_size(corner, Vec2::splat(side));
            p.rect_filled(photo, 4., INK);
            picture(&p, photo, id, preview);
            self.shown.push(id.clone());
            left = photo.right() + if size == CardSize::Large { 9. } else { 5. };
        }
        let line = |y: f32, text: &str, size: f32, ink: Color32| {
            let font = FontId::proportional(size);
            let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, ink);
            job.wrap = egui::text::TextWrapping::truncate_at_width(rect.right() - left - 20.);
            let galley = p.layout_job(job);
            let top = y - galley.size().y * 0.5;
            p.galley(pos2(left, top), galley, ink);
        };
        let middle = rect.center().y;
        if size == CardSize::Large && !detail.is_empty() {
            line(middle - 9., &name, 15., TEXT);
            line(middle + 10., &detail, 12., MUTED);
        } else {
            line(middle, &name, 14., TEXT);
        }
        let arrow = pos2(rect.right() - 11., middle);
        p.text(
            arrow,
            Align2::CENTER_CENTER,
            "⏷",
            FontId::proportional(11.),
            MUTED,
        );

        // Open on the current choice.
        let clicked = response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!("{name}\nClick to choose another"))
            .clicked();
        if clicked {
            let scope = made.unwrap_or_else(|| scope.take().unwrap()());
            let current = match current {
                Current::Recipe(id) => Some(Choice::Recipe(id)),
                Current::Extra(i) => Some(Choice::Extra(i)),
                Current::Other(_) => None,
            };
            self.open = Some(Open::new(target, scope, current, library));
        }
        self.take(target)
    }

    /// Draws the overlay, if it is open. Adds the recipes whose pictures it
    /// shows to `visible`.
    pub fn show(
        &mut self,
        ctx: &Context,
        library: &mut Library,
        preview: &Preview,
        visible: &mut Vec<RecipeId>,
    ) {
        let Some(open) = &mut self.open else {
            return;
        };
        let screen = ctx.content_rect().size();
        let size = vec2((screen.x - 96.).min(1060.), (screen.y - 96.).min(720.));
        let mut choice = None;
        let mut cancel = false;
        let closed = Modal::new("recipe picker".into())
            .frame(Frame::popup(&ctx.global_style()).inner_margin(16))
            .show(ctx, |ui| {
                ui.set_width(size.x);
                ui.set_height(size.y);
                (choice, cancel) = open.show(ui, library, preview, visible);
            })
            .should_close();
        if let Some(choice) = choice {
            self.chosen = Some((open.target, choice));
            self.open = None;
            ctx.request_repaint();
        } else if cancel || closed {
            self.open = None;
        }
    }
}

impl Open {
    /// Draws the overlay's contents. Returns the choice, if one was made,
    /// and whether the user cancelled.
    fn show(
        &mut self,
        ui: &mut Ui,
        library: &mut Library,
        preview: &Preview,
        visible: &mut Vec<RecipeId>,
    ) -> (Option<Choice>, bool) {
        // An open filter list takes the keys first.
        let listing = Popup::is_any_open(ui.ctx());
        let mut choice = None;
        let before = (self.query(), self.filters.clone());

        // The title, and the choices that aren't recipes.
        ui.horizontal(|ui| {
            ui.label(RichText::new(&self.scope.title).strong().size(19.));
            for (i, label) in self.scope.extras.iter().enumerate() {
                let selected = self.current == Some(Choice::Extra(i));
                if ui.selectable_label(selected, label).clicked() {
                    choice = Some(Choice::Extra(i));
                }
            }
        });

        // Up and down move through the recipes while the words are typed.
        let mut step = ui.input_mut(|input| {
            let mut pressed = |key| !listing && input.consume_key(Modifiers::NONE, key);
            let rows = i32::from(pressed(Key::ArrowDown)) - i32::from(pressed(Key::ArrowUp));
            let columns = if self.search.is_empty() {
                i32::from(pressed(Key::ArrowRight)) - i32::from(pressed(Key::ArrowLeft))
            } else {
                0
            };
            (columns, rows)
        });
        let search = ui.add(
            TextEdit::singleline(&mut self.search)
                .hint_text("Search by name, tag or description")
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(9, 7)),
        );
        if !self.started {
            search.request_focus();
            self.started = true;
        }
        let mut enter = search.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        self.kinds(ui);
        ui.separator();

        // The filters, the recipes, and the details of the chosen one, above
        // the buttons.
        let height = (ui.available_height() - 42.).max(120.);
        let details = ui.available_width() > 720.;
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), height),
            Layout::left_to_right(Align::Min),
            |ui| {
                column(ui, 224., height, |ui| self.sidebar(ui, library));
                let matches = self.matches(ui, library);
                if before != (self.query(), self.filters.clone()) {
                    self.reveal = true;
                    if !self.search.is_empty() {
                        self.cursor = None;
                    }
                }
                if !self.cursor.as_ref().is_some_and(|id| matches.contains(id)) {
                    self.cursor = matches.first().cloned();
                }

                let width = ui.available_width() - if details { 262. } else { 0. };
                column(ui, width, height, |ui| {
                    let picked = self.grid(ui, &matches, &mut step, library, preview, visible);
                    enter |= picked;
                });
                if details {
                    column(ui, 250., height, |ui| {
                        self.details(ui, library, preview, visible);
                    });
                }
            },
        );

        // The buttons.
        let mut cancel = false;
        ui.separator();
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let choose = ui.add_enabled(self.cursor.is_some(), action("Choose"));
                enter |= choose.clicked();
                cancel = ui.button("Cancel").clicked();
                ui.weak("Double-click or press Enter to choose");
            });
        });
        if enter && !listing && choice.is_none() {
            choice = self.cursor.clone().map(Choice::Recipe);
        }
        (choice, cancel)
    }

    /// The kinds to choose among, with how many recipes of each match.
    fn kinds(&mut self, ui: &mut Ui) {
        if self.scope.kinds.len() < 2 {
            return;
        }
        let counts = self.counts().kinds;
        ui.horizontal_wrapped(|ui| {
            let total: usize = counts.values().sum();
            ui.selectable_value(&mut self.kind, None, format!("All  {total}"));
            for &kind in &self.scope.kinds {
                let count = counts.get(kind).copied().unwrap_or_default();
                let label = format!("{}  {count}", family(kind));
                ui.selectable_value(&mut self.kind, Some(kind), label);
            }
        });
    }

    fn sidebar(&mut self, ui: &mut Ui, library: &Library) {
        let query = self.query();
        self.filters
            .groups_and_tags(ui, || self.index.counts(&query));
        let flora = self.scope.kinds.contains(&"flora");
        if flora && self.kind.is_none_or(|kind| kind == "flora") {
            ui.scope(|ui| self.filters.plants(ui, true, false));
        } else {
            self.filters.clear_plants();
        }
        ui.scope(|ui| self.filters.order(ui));
        if matches!(self.scope.limit, Limit::Suggest(_)) {
            let label = format!("Show all {}", family(self.scope.kinds[0]).to_lowercase());
            if ui
                .checkbox(&mut self.all, label)
                .on_hover_text("Also offer the ones that weren't made for this part")
                .changed()
            {
                self.list(library);
                self.reveal = true;
            }
        }
        if (self.filters.active() || !self.search.is_empty())
            && ui.small_button("Clear filters").clicked()
        {
            self.search.clear();
            self.filters = Filters::default();
            self.reveal = true;
        }
    }

    /// The recipes, as pictures. `step` moves the cursor by columns and
    /// rows. Returns whether one was double-clicked, or chosen by keyboard.
    fn grid(
        &mut self,
        ui: &mut Ui,
        matches: &[RecipeId],
        step: &mut (i32, i32),
        library: &mut Library,
        preview: &Preview,
        visible: &mut Vec<RecipeId>,
    ) -> bool {
        let count = matches.len();
        let noun = if count == 1 { "recipe" } else { "recipes" };
        ui.weak(format!("{count} {noun}"));
        if count == 0 {
            ui.label("Nothing here matches. Try fewer words, or clear the filters.");
            return false;
        }

        // Move the cursor.
        let (columns, row_height) = LayoutMode::Grid.rows(ui.available_width() - 12.);
        let at = self
            .cursor
            .as_ref()
            .and_then(|id| matches.iter().position(|m| m == id))
            .unwrap_or_default();
        let moved = at as i64 + i64::from(step.0) + i64::from(step.1) * columns as i64;
        let moved = moved.clamp(0, count as i64 - 1) as usize;
        if moved != at {
            self.cursor = Some(matches[moved].clone());
        }

        // Scroll to it only if it is out of sight.
        let height = ui.available_height();
        let pitch = row_height + ui.spacing().item_spacing.y;
        let top = (moved / columns) as f32 * pitch;
        let mut scroll = ScrollArea::vertical()
            .animated(false)
            .id_salt("picker recipes")
            .auto_shrink([false, false]);
        if self.reveal {
            scroll = scroll.vertical_scroll_offset((top + (row_height - height) * 0.5).max(0.));
            self.reveal = false;
        } else if moved != at {
            let low = (top + row_height - height).max(0.);
            scroll = scroll.vertical_scroll_offset(self.offset.clamp(low, top.max(low)));
        }

        let mut chosen = false;
        let output = scroll.show_rows(ui, row_height, count.div_ceil(columns), |ui, rows| {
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
                    let look = Look {
                        layout: LayoutMode::Grid,
                        selected: self.cursor.as_ref() == Some(id),
                        variant: "",
                    };
                    let Some(response) = item(ui, r, id, look, library, preview, None) else {
                        continue;
                    };
                    visible.push(id.clone());
                    if response.clicked() {
                        // Enter on a recipe reached with Tab is a click too.
                        chosen |=
                            response.double_clicked() || ui.input(|i| i.key_pressed(Key::Enter));
                        self.cursor = Some(id.clone());
                    }
                }
            }
        });
        self.offset = output.state.offset.y;
        chosen
    }

    /// The picture and facts of the recipe under the cursor.
    fn details(
        &self,
        ui: &mut Ui,
        library: &mut Library,
        preview: &Preview,
        visible: &mut Vec<RecipeId>,
    ) {
        let Some(id) = &self.cursor else {
            return;
        };
        let flora = library.listed(id).is_some_and(|item| item.kind == "flora");
        let height = flora.then(|| library.plant(id).height);
        let Some(item) = library.listed(id) else {
            return;
        };
        ScrollArea::vertical()
            .id_salt(("picker details", id))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let side = ui.available_width().min(240.);
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
                ui.painter().rect_filled(rect, 4., INK);
                picture(ui.painter(), rect, id, preview);
                visible.push(id.clone());

                ui.label(RichText::new(item.name).strong().size(17.));
                if !item.aliases.is_empty() {
                    ui.label(
                        RichText::new(item.aliases.join(", "))
                            .italics()
                            .color(MUTED),
                    );
                }
                let mut facts = vec![family(item.kind).to_owned()];
                let mut seen = BTreeSet::from([facts[0].clone()]);
                let from = if item.builtin { "Built-in" } else { "Project" };
                for fact in [item.group, from] {
                    if !fact.is_empty() && seen.insert(fact.to_owned()) {
                        facts.push(fact.to_owned());
                    }
                }
                facts.extend(height.map(height_text));
                ui.weak(facts.join(" · "));
                if self.current == Some(Choice::Recipe(id.clone())) {
                    ui.colored_label(LIME, "Current choice");
                }
                if item.dirty() {
                    ui.colored_label(LIME, "Has unsaved edits, which aren't used until saved");
                }
                if !item.description.is_empty() {
                    ui.label(item.description);
                }
                if !item.tags.is_empty() {
                    ui.weak(item.tags.join(" · "));
                }
            });
    }
}

/// A part of the overlay `width` by `height`, laid out from the top.
fn column(ui: &mut Ui, width: f32, height: f32, contents: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(width, height), Layout::top_down(Align::Min), |ui| {
        ui.set_min_size(vec2(width, height));
        ui.set_max_width(width);
        contents(ui);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipes::{BIOME, ECOTOPE};

    /// Studio's window, drawn without a screen.
    struct Window {
        ctx: Context,
        preview: Preview,
        editor: Editor,
    }

    impl Window {
        fn new(editor: Editor) -> Self {
            let ctx = Context::default();
            theme(&ctx);
            let preview = Preview::new(&mut Default::default(), &mut Default::default());
            let mut window = Self {
                ctx,
                preview,
                editor,
            };
            for _ in 0..3 {
                window.frame(vec![]);
            }
            window
        }

        /// Draws a frame, and returns the text on screen with its place.
        fn frame(&mut self, events: Vec<Event>) -> Vec<(String, Rect)> {
            let Self {
                ctx,
                preview,
                editor,
            } = self;
            let mut output = ctx.run_ui(
                RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
                    ..Default::default()
                },
                |_| {
                    editor.visible.clear();
                    editor.show(ctx, preview);
                },
            );
            output.textures_delta.clear();
            let text = |shape: egui::epaint::ClippedShape| match &shape.shape {
                Shape::Text(text) => {
                    Some((text.galley.text().to_owned(), text.visual_bounding_rect()))
                }
                _ => None,
            };
            output.shapes.into_iter().filter_map(text).collect()
        }

        /// Clicks the last text drawn that reads `label`.
        fn click(&mut self, label: &str) {
            let shown = self.frame(vec![]);
            let found = shown.iter().rev().find(|(text, _)| text == label);
            let Some((_, rect)) = found else {
                panic!("no {label:?} in {shown:?}");
            };
            let pos = rect.center();
            for pressed in [true, false] {
                self.frame(vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]);
            }
        }

        fn press(&mut self, key: Key) {
            for pressed in [true, false] {
                self.frame(vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }]);
            }
        }

        fn open(&self) -> &Open {
            self.editor
                .picker
                .open
                .as_ref()
                .expect("the overlay is open")
        }
    }

    fn editor(kind: &'static str, key: &str) -> Editor {
        let mut editor = Editor::new(Library::open(None));
        let id = editor.library.find(kind, key, true).unwrap();
        editor.library.activate(id).unwrap();
        editor
    }

    #[test]
    fn a_cover_entry_offers_plants_alone_and_takes_the_one_chosen() {
        // A meadow of one cover layer with one entry.
        let mut editor = editor(ECOTOPE, "sunbreak_meadow");
        let mut spec = editor.displayed().clone();
        let layers = &mut std::sync::Arc::make_mut(&mut spec.value)["layers"];
        let layer = serde_json::json!({"cover": {
            "priority": 1, "algorithm": "cover", "placement_level": 0,
            "clearance": 0.0, "cell": 0.25,
            "entries": {"first": {"plant": "fern", "density": 1.5}}
        }});
        let old = std::mem::replace(layers, layer);
        assert!(old.is_object());
        editor.library.selected().edit(spec, false);
        let plants: Vec<RecipeId> = editor
            .library
            .pickable("plant")
            .map(|(entry, _)| recipe_id(entry))
            .collect();
        let fern = editor.library.find("plant", "fern", true).unwrap();
        let fern_name = editor.library.entry(&fern).unwrap().name.clone();
        let agave = editor.library.find("plant", "agave", true).unwrap();

        // The card opens the overlay on the current plant, and asks for the
        // pictures it shows.
        let mut window = Window::new(editor);
        assert!(window.editor.visible.contains(&fern));
        window.click(&fern_name);
        window.frame(vec![]);
        let open = window.open();
        assert_eq!(open.recipes, plants);
        assert_eq!(open.cursor, Some(fern.clone()));
        assert!(window.editor.visible.contains(&agave));

        // Escape leaves the entry alone.
        window.press(Key::Escape);
        assert!(!window.editor.picker.is_open());
        let entry = |window: &Window| {
            window.editor.displayed().value["layers"]["cover"]["entries"]["first"].clone()
        };
        assert_eq!(entry(&window)["plant"], "fern");

        // Typing narrows the plants, and Enter chooses the first. The
        // entry's other settings stay, and it is one step to undo.
        window.click(&fern_name);
        window.frame(vec![Event::Text("agave".into())]);
        window.frame(vec![]);
        assert_eq!(window.open().cursor, Some(agave));
        window.press(Key::Enter);
        window.frame(vec![]);
        assert!(!window.editor.picker.is_open());
        let after = entry(&window);
        assert_eq!(
            super::super::ecotope::entry_source(&after["plant"]),
            "agave"
        );
        assert_eq!(after["density"], 1.5);
        window.editor.library.selected().undo();
        assert_eq!(entry(&window)["plant"], "fern");
    }

    #[test]
    fn arrows_and_a_button_choose_a_biomes_terrain() {
        let editor = editor(BIOME, "pine_glade");
        let terrain = named(&editor.library, TERRAIN, "builtin:rolling_hills").unwrap();
        let name = editor.library.entry(&terrain).unwrap().name.clone();
        let mut window = Window::new(editor);
        window.click(&name);
        window.frame(vec![]);
        let recipes = window.open().recipes.clone();
        assert!(
            recipes
                .iter()
                .all(|id| matches!(id, RecipeId::Recipe { kind, .. } if *kind == TERRAIN))
        );
        let at = recipes.iter().position(|id| *id == terrain).unwrap();
        let (key, next) = if at + 1 < recipes.len() {
            (Key::ArrowRight, at + 1)
        } else {
            (Key::ArrowLeft, at - 1)
        };
        window.press(key);
        assert_eq!(window.open().cursor.as_ref(), Some(&recipes[next]));
        window.click("Choose");
        window.frame(vec![]);
        let value = window.editor.displayed().value["terrain"].clone();
        let (reference, _) = procgena_core::library::link_parts(&value).unwrap();
        let chosen = named(&window.editor.library, TERRAIN, reference.as_str().unwrap());
        assert_eq!(chosen.as_ref(), Some(&recipes[next]));
    }

    #[test]
    fn suggestions_give_way_when_asked_and_for_a_current_recipe_outside_them() {
        let library = Library::open(None);
        let all: Vec<RecipeId> = library
            .pickable("texture")
            .map(|(entry, _)| recipe_id(entry))
            .collect();
        let scope = || Scope::new("Texture", &["texture"]).limit(Limit::Suggest(all[..2].to_vec()));
        let mut open = Open::new(Id::NULL, scope(), None, &library);
        assert_eq!(open.recipes, all[..2]);
        open.all = true;
        open.list(&library);
        assert_eq!(open.recipes, all);

        let outside = Choice::Recipe(all[5].clone());
        let open = Open::new(Id::NULL, scope(), Some(outside), &library);
        assert!(open.all);
        assert_eq!(open.cursor.as_ref(), Some(&all[5]));
        let only = Scope::new("Texture", &["texture"]).limit(Limit::Only(all[..2].to_vec()));
        assert_eq!(only.recipes(&library, true), all[..2]);
    }

    #[test]
    fn every_kind_an_ecotope_places_is_searched_at_once() {
        let library = Library::open(None);
        let scope = Scope::new("Points", &["flora", "stone"]);
        let mut open = Open::new(Id::NULL, scope, None, &library);
        let counts = open.counts().kinds;
        assert!(counts["flora"] > 1000 && counts["stone"] > 5);
        open.search = "basalt".into();
        let hits = open.index.search(&open.query());
        assert_eq!(
            open.recipes[hits[0]],
            RecipeId::recipe("stone", "basalt", true)
        );
        open.kind = Some("flora");
        assert!(open.index.search(&open.query()).len() < hits.len());
    }
}
