use super::*;

#[cfg(test)]
mod tests;

impl Editor {
    pub(super) fn viewport(&mut self, ui: &mut Ui, preview: &Preview) -> Vec2 {
        let terrain = self.is_terrain();
        if terrain {
            self.terrain_controls(ui, preview);
        } else {
            self.asset_controls(ui, preview);
        }
        let mut size = ui.available_size();
        let tile = ((size.x - 122.) / 5.).clamp(40., 91.);
        if self.variations.is_some() {
            size.y -= tile + 35.;
        }
        size.y = (size.y - 43.).max(1.);
        let error = if terrain {
            preview.terrain_stats().and_then(Result::err)
        } else {
            preview.failure(self.displayed())
        };
        if let Some(error) = error {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            ui.scope_builder(UiBuilder::new().max_rect(rect.shrink(12.)), |ui| {
                ui.heading("Preview unavailable");
                ui.label(error);
                ui.weak("Adjust the settings or undo the last edit to try again.");
            });
        } else {
            let response = ui
                .add(Image::new((preview.main.texture, size)).sense(Sense::click_and_drag()))
                .on_hover_cursor(CursorIcon::Grab);
            if terrain {
                self.terrain_canvas(ui, &response, preview);
            } else {
                self.asset_canvas(ui, preview, &response);
            }
            if self.compare {
                ui.painter().text(
                    response.rect.center_top() + vec2(0., 18.),
                    Align2::CENTER_TOP,
                    if self.inspector.inherited {
                        "BASE RECIPE"
                    } else {
                        "SAVED ORIGINAL"
                    },
                    FontId::monospace(13.),
                    LIME,
                );
            }
        }
        ui.horizontal(|ui| {
            if ui
                .button("Fit")
                .on_hover_text(if terrain {
                    "Frame the terrain and clear the orbit pivot  ·  F or double-click"
                } else {
                    "Frame the specimen  ·  F"
                })
                .clicked()
            {
                self.fit();
            }
            if !terrain || ui.available_width() >= 432. {
                ui.toggle_value(&mut self.rotating, "Turntable")
                    .on_hover_text("Play or pause  ·  Space");
            }
            let mut open = self.variations.is_some();
            if ui
                .toggle_value(&mut open, "Seed browser")
                .on_hover_text("Browse five neighbouring seeds  ·  B")
                .changed()
            {
                self.variations = open.then_some(self.library.current().current.seed());
            }
            if terrain {
                self.terrain_extent(ui);
            } else if ui.available_width() > 402. {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.weak(if self.view.figure {
                        "Click to inspect or move the person    ·    Drag to orbit    ·    Scroll to zoom"
                    } else {
                        "Click to inspect    ·    Drag to orbit    ·    Scroll to zoom"
                    });
                });
            }
        });
        if let Some(start) = self.variations {
            self.seeds(ui, preview, start, tile);
        }
        size
    }

    pub(super) fn fit(&mut self) {
        if self.is_world() {
            self.world.fit();
        } else if self.is_terrain() {
            self.terrain.fit();
        } else {
            self.view.fit();
        }
    }

    fn asset_controls(&mut self, ui: &mut Ui, preview: &Preview) {
        ui.horizontal_wrapped(|ui| {
            // A scene's detailed models have no colours per part and no wires.
            let kind = self.library.current().current.kind;
            let biome = kind == crate::recipes::BIOME;
            let modelled = self.is_modelled();
            if modelled && !self.view.mode.is_lit() {
                self.view.mode = Mode::default();
            }
            // Nor does a plant drawn with LODlets, which looks lifelike instead. Its
            // own mode returns with the usual view.
            let lodlet = self.shows_lodlet(preview);
            let shown = match self.view.mode {
                mode if lodlet && !mode.is_lit() => Mode::default(),
                mode => mode,
            };
            for (mode, label, about) in [
                (Mode::Beautiful, "Default", "As lifelike as possible"),
                (
                    Mode::Reference,
                    "Reference",
                    "Even white light on a plain background, to judge an asset by",
                ),
                (Mode::Parts, "Parts", "A colour for each kind of part"),
                (Mode::Wire, "Wire", "The edges of all triangles"),
            ] {
                if modelled && !mode.is_lit() {
                    continue;
                }
                let button = Button::selectable(shown == mode, label);
                let button = ui.add_enabled(!lodlet || mode.is_lit(), button);
                if button
                    .on_hover_text(about)
                    .on_disabled_hover_text("Close the LODlets menu to use this")
                    .clicked()
                {
                    self.view.mode = mode;
                }
            }
            ui.separator();
            if biome {
                if ui
                    .toggle_value(&mut self.view.coverage, "Coverage")
                    .on_hover_text("Show blended Ecotope weights")
                    .changed()
                {
                    self.view.landforms = false;
                    self.view.biomes = false;
                }
                if ui
                    .toggle_value(&mut self.view.landforms, "Landforms")
                    .on_hover_text("Show terrain tags")
                    .changed()
                {
                    self.view.coverage = false;
                    self.view.biomes = false;
                }
                if ui
                    .toggle_value(&mut self.view.biomes, "Biomes")
                    .on_hover_text("Show whose cover grows where: this Biome's in green")
                    .changed()
                {
                    self.view.landforms = false;
                    self.view.coverage = false;
                }
                ui.weak("Neighbours");
                self.neighbour_picker(ui, preview);
            }
            ui.menu_button("Light", |ui| {
                ui.label("Sun angle");
                ui.add(
                    Slider::new(
                        &mut self.view.sun,
                        -std::f32::consts::PI..=std::f32::consts::PI,
                    )
                    .show_value(false),
                );
                ui.label("Intensity");
                ui.add(Slider::new(&mut self.view.power, 0.0..=2.0));
                let plain = shown != Mode::Beautiful;
                let backdrop = Checkbox::new(&mut self.view.paper, "Light backdrop");
                ui.add_enabled(plain, backdrop)
                    .on_disabled_hover_text("The Default view shows the sky instead");
                ui.checkbox(&mut self.view.grid, "Ground grid");
            });
            ui.toggle_value(&mut self.view.figure, "Person")
                .on_hover_text("Show a 1.75 m person for scale. Click bare ground to move them.");
            self.lodlets_menu(ui, preview);
            if kind == crate::recipes::VINE {
                use crate::preview::SampleHost;
                ui.separator();
                ui.weak("Grows on");
                for (host, label) in [(SampleHost::Wall, "Wall"), (SampleHost::Trunk, "Trunk")] {
                    ui.selectable_value(&mut self.view.host, host, label)
                        .on_hover_text(
                            "What the vine grows on here. The recipe and exports don't include it.",
                        );
                }
            }
            if self.library.current().current.kind == "texture"
                && ui
                    .button("Front view")
                    .on_hover_text("Face the texture directly in even light")
                    .clicked()
            {
                self.rotating = false;
                self.view.fit();
                self.view.yaw = 0.;
                self.view.pitch = 0.;
                self.view.mode = Mode::Reference;
            }
            if self.view.focus != 0 {
                ui.separator();
                if !lodlet {
                    ui.toggle_value(&mut self.view.isolate, "Isolate")
                        .on_hover_text("Show only the selected part · I");
                }
                if ui
                    .button("Show all")
                    .on_hover_text("Leave part inspection · Esc")
                    .clicked()
                {
                    self.inspector = Inspector::default();
                    self.view.focus = 0;
                    self.view.isolate = false;
                }
            }
            // Choose how placed assets transition in scene previews.
            if biome {
                self.asset_lod(ui);
            }
        });
    }

    /// Whether LODlets draws the assets placed in the open scene. False for
    /// anything but Ecotopes and Biomes.
    pub(super) fn is_modelled(&self) -> bool {
        match self.library.current().current.kind {
            crate::recipes::ECOTOPE => true,
            crate::recipes::BIOME => self.view.asset_lod == crate::preview::AssetLod::Models,
            _ => false,
        }
    }

    fn asset_lod(&mut self, ui: &mut Ui) {
        use crate::preview::AssetLod;
        let label = match self.view.asset_lod {
            AssetLod::Models => "LODlets",
            AssetLod::Direct => "Two levels",
            AssetLod::Reduced => "Three levels",
        };
        ui.weak("Asset LOD");
        ComboBox::from_id_salt("asset lod")
            .selected_text(label)
            .width(110.)
            .show_ui(ui, |ui| {
                for (mode, name) in [
                    (AssetLod::Models, "LODlets"),
                    (AssetLod::Reduced, "Full / Reduced / Card"),
                    (AssetLod::Direct, "Full / Card"),
                ] {
                    ui.selectable_value(&mut self.view.asset_lod, mode, name);
                }
            })
            .response
            .on_hover_text("How trees, stones and other placed assets get simpler as they get smaller on screen. LODlets does this bit by bit, and shows the Biome in perspective. The others switch between whole meshes and a card, without perspective. Terrain and ground cover keep their own detail settings.");
    }

    fn asset_canvas(&mut self, ui: &mut Ui, preview: &Preview, response: &Response) {
        let biome = self.library.current().current.kind == crate::recipes::BIOME;
        let size = response.rect.size();
        let delta = response.drag_delta();
        if response.dragged_by(PointerButton::Primary) {
            self.rotating = false;
            self.view.yaw -= delta.x * 0.009;
            self.view.pitch =
                (self.view.pitch + delta.y * 0.009).clamp(if biome { 0.3 } else { -1.5 }, 1.54);
            if biome && let Some(pivot) = preview.pivot() {
                self.view.centre_on(pivot);
            }
        } else if response.dragged_by(PointerButton::Secondary)
            || response.dragged_by(PointerButton::Middle)
        {
            let delta = delta * 2. / size.min_elem().max(1.);
            self.view.pan[0] += delta.x;
            self.view.pan[1] += delta.y;
        }
        if response.hovered() {
            let factor = ui.input(|i| (i.smooth_scroll_delta.y * 0.0035).exp() * i.zoom_delta());
            if biome && let Some(pos) = response.hover_pos() {
                let anchor = (pos - response.rect.center()) * 2. / size.min_elem().max(1.);
                self.view.zoom_at(factor, [anchor.x, anchor.y]);
            } else if !biome {
                self.view.zoom = (self.view.zoom * factor).clamp(0.2, 12.);
            }
        }
        if response.double_clicked() {
            self.view.fit();
        } else if response.clicked()
            && !self.view.is_mapped()
            && !self.compare
            && let Some(at) = response.interact_pointer_pos()
        {
            let delta = (at - response.rect.min) / size;
            preview.pick([delta.x, delta.y]);
        }
    }

    fn seeds(&mut self, ui: &mut Ui, preview: &Preview, start: u32, tile: f32) {
        let draft = self.library.selected();
        ui.horizontal(|ui| {
            for k in 0..5 {
                let seed = seed_offset(draft.current.kind, start, k);
                let (rect, click) = ui.allocate_exact_size(vec2(tile, tile + 21.), Sense::click());
                let p = ui.painter();
                let photo = Rect::from_min_size(rect.min, Vec2::splat(tile));
                let selected = seed == draft.current.seed();
                let ink = if selected {
                    LIME
                } else if click.hovered() {
                    TEXT
                } else {
                    MUTED
                };
                if let Some(pic) = preview.seeds.get(k as usize)
                    && pic.specimen.seed() == seed
                    && preview.ready(pic)
                {
                    p.image(
                        pic.texture,
                        photo,
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        Color32::WHITE,
                    );
                }
                if selected || click.hovered() {
                    p.rect_stroke(photo, 3., Stroke::new(1.5, ink), StrokeKind::Inside);
                }
                let label = if tile < 76. && seed > 99999 {
                    format!("…{:04}", seed % 10000)
                } else {
                    seed.to_string()
                };
                p.text(
                    rect.center_bottom(),
                    Align2::CENTER_BOTTOM,
                    label,
                    FontId::monospace(11.),
                    ink,
                );
                if click
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(format!("Use seed {seed}"))
                    .clicked()
                {
                    draft.edit(draft.current.seeded(seed), false);
                }
            }
            ui.vertical(|ui| {
                if ui.button("Next 5").clicked() {
                    self.variations = Some(seed_offset(draft.current.kind, start, 5));
                }
                if ui.button("Back 5").clicked() {
                    self.variations = Some(seed_offset(draft.current.kind, start, -5));
                }
            });
        });
    }
}
