use super::*;
use crate::recipes::BIOME;
use crate::studio::library::Library;
use procgena_world::{BiomeRule, FieldRange};

pub(super) fn geography(ui: &mut Ui, next: &mut Specimen, saved: &Specimen, pickers: &mut Pickers) {
    let (meta, lists) = metadata(WORLD);
    for section in meta.layout(&next.value) {
        let title = &section.section.title;
        if title == "Biomes" {
            continue;
        }
        CollapsingHeader::new(RichText::new(title).strong())
            .default_open(matches!(
                title.as_str(),
                "World" | "Regions" | "Selector Fields"
            ))
            .show_unindented(ui, |ui| {
                for g in section.groups {
                    if let Some(t) = &g.group.title {
                        caption(ui, t);
                    }
                    for row in g.settings {
                        if row.shown {
                            ui.push_id(row.path.to_string(), |ui| {
                                inspector::setting(ui, &row, lists, next, saved, pickers)
                            });
                        }
                    }
                }
            });
    }
    ui.weak("Field maps show the values at each region’s site. Terrain relief and mesh settings do not affect them.");
}

pub(super) fn bumps(ui: &mut Ui, o: &mut WorldOptions, site: Option<DVec2>) {
    let bumps = &mut o.elevation.bumps;
    CollapsingHeader::new(format!("World elevation bumps  ·  {}", bumps.len()))
        .id_salt("bumps")
        .show_unindented(ui, |ui| {
            ui.weak("These change the World field and can affect nearby Biomes. Use negative heights for hollows.");
            let mut remove = None;
            for (i, bump) in bumps.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Centre");
                        ui.add(DragValue::new(&mut bump.centre.x).prefix("X ").speed(10.));
                        ui.add(DragValue::new(&mut bump.centre.y).prefix("Z ").speed(10.));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Height");
                        ui.add(DragValue::new(&mut bump.height).suffix(" m"));
                        ui.label("Radius");
                        ui.add(DragValue::new(&mut bump.radius).range(1.0..=f64::MAX).speed(10.).suffix(" m"));
                    });
                    if ui.small_button("Remove bump").clicked() {
                        remove = Some(i);
                    }
                    ui.separator();
                });
            }
            if let Some(i) = remove {
                bumps.remove(i);
            }
            let label = if site.is_some() { "Add at selected site" } else { "Add at origin" };
            if ui.button(label).clicked() {
                bumps.push(procgena_terrain::HeightBump {
                    centre: site.unwrap_or_default(),
                    height: 10.,
                    radius: o.regions.size * 2.,
                });
            }
        });
}

fn dot(ui: &mut Ui, key: &str) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(13.), Sense::hover());
    ui.painter().circle_filled(r.center(), 6., colour(key));
}

/// The Biomes a World can name.
fn candidates(library: &Library) -> Scope {
    let ids = library
        .biome_list()
        .iter()
        .filter_map(|biome| biome_id(library, &biome.key))
        .collect();
    Scope::new(family(BIOME), &[BIOME]).limit(Limit::Only(ids))
}

/// The recipe of the Biome a World names `key`: a built-in one, unless the
/// key begins with the project's namespace.
fn biome_id(library: &Library, key: &str) -> Option<RecipeId> {
    let parsed = Reference::parse(key).ok()?;
    match parsed.namespace {
        Some(_) => named(library, BIOME, key),
        None => library.find(BIOME, key, true),
    }
}

/// The key a World names the Biome `id` by.
fn biome_key(library: &Library, id: &RecipeId) -> Option<String> {
    let entry = library.entry(id)?;
    let core = library.core();
    Some(BiomeRecipe::world_key(core, entry.layer, &entry.key))
}

/// Shows the Biome `key` names, and lets the user choose another. `target`
/// names the setting.
fn choose(ui: &mut Ui, target: impl AsId, key: &mut String, pickers: &mut Pickers) {
    let library = pickers.library;
    let current = biome_id(library, key).map_or(Current::Other(key), Current::Recipe);
    let choice = pickers.picker.card(
        ui,
        Id::new("world biome").with(target),
        CardSize::Row,
        current,
        (library, pickers.preview),
        || candidates(library),
    );
    if let Some(Choice::Recipe(id)) = choice
        && let Some(chosen) = biome_key(library, &id)
    {
        *key = chosen;
    }
}

fn preference(ui: &mut Ui, title: &str, pref: &mut Option<FieldPreference>, spread: f64) {
    let mut enabled = pref.is_some();
    if ui.checkbox(&mut enabled, title).changed() {
        *pref = enabled.then_some(FieldPreference { centre: 0., spread });
    }
    if let Some(p) = pref {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            ui.weak("Centre");
            ui.add(DragValue::new(&mut p.centre).speed(spread * 0.02));
            ui.weak("Spread");
            ui.add(
                DragValue::new(&mut p.spread)
                    .speed(spread * 0.02)
                    .range(0.001..=100_000.),
            );
        });
    }
}

impl WorldView {
    pub(super) fn biomes(&mut self, ui: &mut Ui, o: &mut WorldOptions, pickers: &mut Pickers) {
        let list = pickers.library.biome_list();
        let mut weighted = o.biome_selection.is_some();
        ui.horizontal(|ui| {
            ui.selectable_value(&mut weighted, true, "Weighted");
            ui.selectable_value(&mut weighted, false, "First match");
        });
        if weighted != o.biome_selection.is_some() {
            if weighted {
                o.biome_selection = Some(self.weighted.take().unwrap_or_default());
            } else {
                self.weighted = o.biome_selection.take();
                self.initial = false;
            }
        }
        let Some(s) = &mut o.biome_selection else {
            rules(ui, o, pickers);
            return;
        };
        ui.add(Slider::new(&mut s.iterations, 0..=procgena_world::MAX_ITERATIONS).text("Passes"))
            .on_hover_text("Each pass reads the preceding choices of all six neighbours.");
        ui.add(
            Slider::new(&mut s.neighbour_strength, 0.0..=8.0)
                .clamping(SliderClamping::Edits)
                .text("Influence"),
        )
        .on_hover_text("How strongly neighbouring Biomes affect each new draw.");
        ui.add(
            Slider::new(&mut s.temperature, 0.05..=3.0)
                .clamping(SliderClamping::Edits)
                .text("Temperature"),
        )
        .on_hover_text("Lower values favour the best fit. Higher values allow more variation.");
        ui.separator();
        caption(ui, "Biome candidates");
        ui.weak("Expand an active Biome to tune its relative weight and preferred conditions.");
        for b in list {
            let k = b.key.as_ref();
            ui.push_id(k, |ui| {
                let mut enabled = s.suitability.contains_key(k);
                let id = ui.make_persistent_id("candidate");
                let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
                    ui.ctx(),
                    id,
                    false,
                );
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.;
                    if ui
                        .add_enabled(
                            !enabled || s.suitability.len() > 1,
                            Checkbox::without_text(&mut enabled),
                        )
                        .changed()
                    {
                        if enabled {
                            s.suitability
                                .insert(k.into(), self.disabled.remove(k).unwrap_or_default());
                        } else if let Some(old) = s.suitability.remove(k) {
                            self.disabled.insert(k.into(), old);
                        }
                    }
                    dot(ui, k);
                    if let Some(suits) = s.suitability.get(k) {
                        let arrow = if state.is_open() { "−" } else { "+" };
                        let title = format!("{}   ·   {:.2} ×   {arrow}", b.name, suits.prevalence);
                        if ui
                            .add(Button::new(title).frame(false))
                            .on_hover_text(b.description.as_ref())
                            .clicked()
                        {
                            state.toggle(ui);
                        }
                    } else {
                        ui.weak(b.name.as_ref());
                        if o.pins.iter().any(|p| p.biome == k) {
                            ui.colored_label(LIME, "Pinned only");
                        }
                    }
                });
                if let Some(suits) = s.suitability.get_mut(k) {
                    state.show_body_unindented(ui, |ui| {
                        ui.add(
                            Slider::new(&mut suits.prevalence, 0.01..=20.)
                                .logarithmic(true)
                                .clamping(SliderClamping::Edits)
                                .text("Weight"),
                        );
                        preference(ui, "Elevation (m)", &mut suits.elevation, 60.);
                        preference(ui, "Ruggedness", &mut suits.ruggedness, 0.5);
                        preference(ui, "Moisture", &mut suits.moisture, 0.5);
                        ui.separator();
                    });
                }
            });
        }
    }

    pub(super) fn affinity(&mut self, ui: &mut Ui, o: &mut WorldOptions, list: &[BiomeRecipe]) {
        let Some(s) = &mut o.biome_selection else {
            ui.weak("Choose Weighted in Biomes to edit neighbour preferences.");
            return;
        };
        let c = &mut s.compatibility;
        ui.label("Neighbour preferences");
        ui.weak("Choose a pair below. A larger weight favours contact. The diagonal controls clustering.");
        ui.horizontal(|ui| {
            ui.label("Default weight");
            ui.add(
                DragValue::new(&mut c.default)
                    .speed(0.02)
                    .range(0.001..=100.),
            );
        });
        let keys: Vec<_> = list
            .iter()
            .map(|b| b.key.as_ref())
            .filter(|&k| s.suitability.contains_key(k) || o.pins.iter().any(|p| p.biome == k))
            .collect();
        let step = ((ui.available_width() - 4.) / (keys.len() + 1) as f32).clamp(19., 39.);
        let (r, _) =
            ui.allocate_exact_size(Vec2::splat(step * (keys.len() + 1) as f32), Sense::hover());
        for (i, &a) in keys.iter().enumerate() {
            let d = step * (1.5 + i as f32);
            for off in [vec2(step * 0.5, d), vec2(d, step * 0.5)] {
                ui.painter().circle_filled(r.min + off, 6., colour(a));
            }
            for (j, &b) in keys.iter().enumerate() {
                let pair = pair_key(a, b);
                let explicit = c.pairs.iter().find(|p| matches_pair(p, &pair));
                let weight = explicit.map_or(c.default, |p| p.weight);
                let rect = Rect::from_center_size(
                    r.min + vec2(step * (1.5 + j as f32), d),
                    Vec2::splat(step - 2.),
                );
                let fill = Color32::from_rgb(47, (65. + (weight / (weight + 1.)) * 103.) as u8, 87);
                let label = if step > 30. {
                    format!("{weight:.1}")
                } else if explicit.is_some() {
                    "•".into()
                } else {
                    String::new()
                };
                if ui
                    .place(
                        rect,
                        Button::new(RichText::new(label).size(11.))
                            .fill(fill)
                            .stroke(Stroke::new(
                                1.,
                                if self.pair.as_ref() == Some(&pair) {
                                    TEXT
                                } else {
                                    INK
                                },
                            )),
                    )
                    .on_hover_text(format!(
                        "{} / {}  ·  {weight}",
                        name(list, a),
                        name(list, b)
                    ))
                    .clicked()
                {
                    self.pair = Some(pair);
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            for k in &keys {
                dot(ui, k);
                ui.label(name(list, k));
            }
        });
        if let Some(pair) = &self.pair
            && keys.contains(&pair.0.as_str())
            && keys.contains(&pair.1.as_str())
        {
            ui.separator();
            ui.strong(format!(
                "{}  /  {}",
                name(list, &pair.0),
                name(list, &pair.1)
            ));
            let index = c.pairs.iter().position(|p| matches_pair(p, pair));
            let mut weight = index.map_or(c.default, |i| c.pairs[i].weight);
            if ui
                .add(
                    Slider::new(&mut weight, 0.01..=20.)
                        .clamping(SliderClamping::Edits)
                        .logarithmic(true)
                        .text("Weight"),
                )
                .changed()
            {
                if let Some(i) = index {
                    c.pairs[i].weight = weight;
                } else {
                    c.pairs.push(CompatibilityPair {
                        a: pair.0.clone(),
                        b: pair.1.clone(),
                        weight,
                    });
                }
            }
            if let Some(i) = index {
                if ui.button("Use default").clicked() {
                    c.pairs.remove(i);
                }
            } else {
                ui.weak("Using default weight");
            }
        }
    }

    pub(super) fn region(
        &self,
        ui: &mut Ui,
        o: &mut WorldOptions,
        pickers: &mut Pickers,
    ) -> Option<String> {
        let list = pickers.library.biome_list();
        let mut visit = None;
        if let Some(world) = &self.model
            && let Some(id) = self.selected
            && self.error.is_none()
        {
            let b = world.biome(id);
            let key = RegionKey::from_id(id).0;
            ui.horizontal(|ui| {
                dot(ui, &b.recipe.key);
                ui.heading(b.recipe.name.as_ref());
            });
            ui.label(format!("Region ({}, {})", key.x, key.y));
            ui.weak(format!("ID {}  ·  Seed {}", id.0, b.seed));
            ui.separator();
            caption(ui, "World fields");
            ui.label(format!("Elevation   {:.1} m", b.fields.elevation));
            ui.label(format!(
                "Ruggedness   {:.2}    Moisture   {:.2}",
                b.fields.ruggedness, b.fields.moisture
            ));
            let terrain = b.recipe.biome.terrain_options(o.seed);
            ui.label(format!(
                "Local base elevation   {:+.1} m",
                terrain.base.elevation
            ));
            let reference = b.recipe.biome.terrain.reference.as_ref();
            if let Some(key) = reference.and_then(serde_json::Value::as_str)
                && ui
                    .button("Open terrain recipe →")
                    .on_hover_text(
                        "Open the standalone Terrain editor with its own seed and neighbours",
                    )
                    .clicked()
            {
                visit = Some(key.to_owned());
            }
            ui.separator();
            caption(
                ui,
                if self.initial {
                    "Initial draw"
                } else {
                    "Selection probabilities"
                },
            );
            for (recipe, p) in world.biome_probabilities(id) {
                ui.horizontal(|ui| {
                    dot(ui, &recipe.key);
                    ui.label(recipe.name.as_ref());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(format!("{:.1}%", p * 100.));
                    });
                });
            }
            ui.separator();
            let pin = o.pins.iter().position(|p| {
                p.region == Some(id.0)
                    || p.at
                        .is_some_and(|at| world.terrain().find_region(at.into()) == Some(id))
            });
            if let Some(i) = pin {
                let mut by_position = o.pins[i].at.is_some();
                if ui.checkbox(&mut by_position, "Anchor pin to world position")
                    .on_hover_text("Keep this point fixed when region spacing or the seed changes. Otherwise keep the same region ID.")
                    .changed()
                {
                    let key = o.pins[i].biome.clone();
                    o.pins[i] = if by_position {
                        BiomePin::at(world.terrain().middle(id), key)
                    } else {
                        BiomePin::region(id, key)
                    };
                }
                if let Some([x, z]) = o.pins[i].at {
                    ui.weak(format!("X {x:.0} m   Z {z:.0} m"));
                }
                choose(ui, ("pin", id.0), &mut o.pins[i].biome, pickers);
                if ui.button("Remove pin").clicked() {
                    o.pins.remove(i);
                }
            } else {
                let library = pickers.library;
                let choice = pickers.picker.button(
                    ui,
                    Id::new(("world pin", id.0)),
                    "Pin this region…",
                    library,
                    || candidates(library),
                );
                if let Some(Choice::Recipe(biome)) = choice
                    && let Some(key) = biome_key(library, &biome)
                {
                    o.pins.push(BiomePin::region(id, key));
                }
            }
        } else {
            ui.weak("Click a region on the map to inspect or pin it.");
        }
        if !o.pins.is_empty() {
            ui.separator();
            caption(ui, "World pins");
            let mut remove = None;
            for (i, pin) in o.pins.iter().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    let location = if let Some(at) = pin.at {
                        format!("{:.0}, {:.0} m", at[0], at[1])
                    } else {
                        let k = RegionKey::from_id(RegionId(pin.region.unwrap_or_default())).0;
                        format!("({}, {})", k.x, k.y)
                    };
                    if ui.small_button("×").clicked() {
                        remove = Some(i);
                    }
                    ui.label(format!("{}   {}", name(list, &pin.biome), location));
                });
            }
            if let Some(i) = remove {
                o.pins.remove(i);
            }
        }
        visit
    }
}

fn pair_key(a: &str, b: &str) -> (String, String) {
    (a.min(b).into(), a.max(b).into())
}
fn matches_pair(p: &CompatibilityPair, k: &(String, String)) -> bool {
    (p.a == k.0 && p.b == k.1) || (p.b == k.0 && p.a == k.1)
}

fn rules(ui: &mut Ui, o: &mut WorldOptions, pickers: &mut Pickers) {
    ui.weak("The first matching rule wins. Bounds include the minimum and exclude the maximum.");
    let rules = &mut o.biomes.rules;
    let mut remove = None;
    let mut swap = None;
    for (i, r) in rules.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("{}.", i + 1));
                // The buttons first, so that the card takes what is left.
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("×").clicked() {
                        remove = Some(i);
                    }
                    if i > 0 && ui.small_button("↑").clicked() {
                        swap = Some(i);
                    }
                    choose(ui, ("rule", i), &mut r.biome, pickers);
                });
            });
            for (label, field, step) in [
                ("Elevation", &mut r.elevation, 1.),
                ("Ruggedness", &mut r.ruggedness, 0.02),
                ("Moisture", &mut r.moisture, 0.02),
            ] {
                ui.horizontal_wrapped(|ui| {
                    ui.label(label);
                    for (side, value) in [("Min", &mut field.min), ("Max", &mut field.max)] {
                        let mut active = value.is_some();
                        if ui.checkbox(&mut active, side).changed() {
                            *value = active.then_some(0.);
                        }
                        if let Some(v) = value {
                            ui.add(DragValue::new(v).speed(step));
                        }
                    }
                });
            }
            ui.separator();
        });
    }
    if let Some(i) = remove {
        rules.remove(i);
    } else if let Some(i) = swap {
        rules.swap(i, i - 1);
    }
    if ui.button("Add rule").clicked() {
        rules.push(BiomeRule {
            biome: o.biomes.fallback.clone(),
            elevation: FieldRange::ANY,
            ruggedness: FieldRange::ANY,
            moisture: FieldRange::ANY,
        });
    }
    ui.label("Fallback Biome");
    choose(ui, "fallback", &mut o.biomes.fallback, pickers);
}
