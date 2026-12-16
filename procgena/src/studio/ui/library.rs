use super::*;

impl Editor {
    pub(super) fn browser(&mut self, ui: &mut Ui, preview: &Preview) {
        let header = ui
            .horizontal(|ui| {
                caption(ui, "Library");
            })
            .response
            .rect;
        ui.add(
            TextEdit::singleline(&mut self.search)
                .hint_text("Search presets")
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(9, 7)),
        );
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
        ui.add_space(3.);
        let query = self.search.to_lowercase();
        let mut select = None;
        let mut count = 0;
        // The first egui pass can be larger than the window. Reveal the
        // selection again when the actual panel height becomes known.
        let height = ui.available_height();
        let resized = (self.library_height - height).abs() > 1.;
        self.library_height = height;
        ScrollArea::vertical()
            .animated(false)
            .id_salt("library")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.;
                for (i, item) in self.library.items.iter().enumerate() {
                    if !self.group.is_empty()
                        && (self.group != "Studio" || item.prototype.is_none())
                        && (self.group != "Edited" || !item.dirty())
                        && family(item.current.kind) != self.group
                        && (self.group != "Project" || item.builtin)
                    {
                        continue;
                    }
                    if !format!(
                        "{} {} {} {}",
                        item.key, item.name, item.group, item.current.kind
                    )
                    .to_lowercase()
                    .contains(query.trim())
                    {
                        continue;
                    }
                    count += 1;
                    let selected = i == self.library.active;
                    let (r, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 62.), Sense::click());
                    if selected && (self.reveal || resized) {
                        if ui.clip_rect().top() <= r.top() && ui.clip_rect().bottom() >= r.bottom()
                        {
                            self.reveal = false;
                        } else {
                            ui.scroll_to_rect(r, Some(Align::Center));
                        }
                    }
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    self.visible.push(i);
                    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                    if selected || response.hovered() {
                        p.rect_filled(r, 5., if selected { ACTIVE } else { EDGE });
                    }
                    if selected {
                        p.rect_filled(
                            Rect::from_min_size(r.left_top() + vec2(0., 8.), vec2(3., 46.)),
                            2.,
                            LIME,
                        );
                    }
                    if item.current.kind == crate::presets::WORLD {
                        self.world
                            .thumbnail(&p, r.left_top() + vec2(9., 6.), &item.saved);
                    } else if let Some(pic) = preview.thumbnails.get(i).filter(|p| preview.ready(p))
                    {
                        let rect = Rect::from_min_size(r.left_top() + vec2(9., 6.), vec2(50., 50.));
                        p.add(
                            egui::epaint::RectShape::filled(rect, 4., Color32::WHITE).with_texture(
                                pic.texture,
                                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                            ),
                        );
                    }
                    let left = r.left_top() + vec2(70., 12.);
                    p.text(
                        left,
                        Align2::LEFT_TOP,
                        &item.name,
                        FontId::proportional(15.),
                        if selected { LIME } else { TEXT },
                    );
                    p.text(
                        left + vec2(0., 21.),
                        Align2::LEFT_TOP,
                        if item.prototype.is_some() {
                            "Studio collection"
                        } else if item.builtin {
                            family(item.current.kind)
                        } else {
                            "Project"
                        },
                        FontId::proportional(12.),
                        MUTED,
                    );
                    if item.dirty() {
                        p.circle_filled(r.right_center() - vec2(8., 0.), 3., LIME);
                    }
                    if response
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(&item.description)
                        .clicked()
                    {
                        select = Some(i);
                    }
                }
                if count == 0 {
                    ui.weak("No matching presets");
                    if ui.button("Clear filters").clicked() {
                        self.search.clear();
                        self.group.clear();
                    }
                }
            });
        ui.painter().text(
            pos2(ui.max_rect().right(), header.center().y),
            Align2::RIGHT_CENTER,
            if count == 1 {
                "1 preset".into()
            } else {
                format!("{count} presets")
            },
            FontId::proportional(14.),
            MUTED,
        );
        if let Some(i) = select {
            self.select(i);
            self.dialog = Dialog::None;
        }
    }
}
