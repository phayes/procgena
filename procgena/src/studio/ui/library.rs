use super::*;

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
        let mut changed = cleared || search.changed() || self.group != old_group;
        if !self.search.is_empty() || !self.group.is_empty() {
            ui.horizontal(|ui| {
                if ui.small_button("Clear filters").clicked() {
                    self.group.clear();
                    self.search.clear();
                    changed = true;
                    self.reveal = true;
                }
            });
        }
        let query = self.search.to_lowercase();
        let matches: Vec<_> = self
            .library
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| {
                let family = family(item.current.kind);
                let include = match self.group.as_str() {
                    "" => true,
                    "Studio" => item.prototype.is_some(),
                    "Edited" => item.dirty(),
                    "Project" => !item.builtin,
                    group => group == family,
                };
                if !include {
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
        let count = matches.len();
        let mut select = None;
        if search.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            select = matches.first().copied();
            self.reveal = true;
        }
        const ROW: f32 = 62.;
        ui.spacing_mut().item_spacing.y = 4.;
        let height = ui.available_height();
        let resized = (self.library_height - height).abs() > 1.;
        self.library_height = height;
        let mut scroll = ScrollArea::vertical()
            .animated(false)
            .id_salt("library")
            .auto_shrink([false, false]);
        // Compute the offset before show_rows, as the active row may be outside its window.
        if (self.reveal || resized)
            && let Some(index) = matches.iter().position(|i| *i == self.library.active)
        {
            let top = index as f32 * (ROW + ui.spacing().item_spacing.y);
            scroll = scroll.vertical_scroll_offset((top + (ROW - height) * 0.5).max(0.));
            self.reveal = false;
        } else if changed {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        if count == 0 {
            ui.weak("No matching recipes");
        }
        scroll.show_rows(ui, ROW, count, |ui, rows| {
            for &i in &matches[rows] {
                let item = &self.library.items[i];
                let selected = i == self.library.active;
                let (r, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                if response.gained_focus() {
                    response.scroll_to_me(None);
                }
                if !ui.is_rect_visible(r) {
                    continue;
                }
                self.visible.push(i);
                response.widget_info(|| {
                    WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, &item.name)
                });
                let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                if selected || response.hovered() || response.has_focus() {
                    p.rect_filled(r, 5., if selected { ACTIVE } else { EDGE });
                }
                if selected {
                    p.rect_filled(
                        Rect::from_min_size(r.left_top() + vec2(0., 8.), vec2(3., 46.)),
                        2.,
                        LIME,
                    );
                }
                if item.current.kind == crate::recipes::WORLD {
                    self.world
                        .thumbnail(&p, r.left_top() + vec2(9., 6.), &item.saved);
                } else if let Some(pic) = preview.thumbnails.get(i).filter(|p| preview.ready(p)) {
                    let rect = Rect::from_min_size(r.left_top() + vec2(9., 6.), vec2(50., 50.));
                    p.add(
                        egui::epaint::RectShape::filled(rect, 4., Color32::WHITE).with_texture(
                            pic.texture,
                            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        ),
                    );
                }
                let left = r.left_top() + vec2(70., 12.);
                let subtitle = if item.prototype.is_some() {
                    "Studio collection"
                } else if !item.builtin {
                    "Project"
                } else if item.current.kind == "texture" && !item.group.is_empty() {
                    &item.group
                } else {
                    family(item.current.kind)
                };
                let colour = if selected { LIME } else { TEXT };
                for (pos, label, size, ink) in [
                    (left, item.name.as_str(), 15., colour),
                    (left + vec2(0., 21.), subtitle, 12., MUTED),
                ] {
                    let mut job = egui::text::LayoutJob::simple_singleline(
                        label.to_owned(),
                        FontId::proportional(size),
                        ink,
                    );
                    job.wrap =
                        egui::text::TextWrapping::truncate_at_width(r.right() - left.x - 16.);
                    p.galley(pos, p.layout_job(job), ink);
                }
                if item.dirty() {
                    p.circle_filled(r.right_center() - vec2(8., 0.), 3., LIME);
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
                    })
                    .clicked()
                {
                    select = Some(i);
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
