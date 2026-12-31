//! World authoring uses the production selector and region outlines. No
//! height samples, feature plans or chunks are needed to draw this map.
mod controls;
mod cover;
mod map;

use super::*;
use crate::recipes::{self, WORLD};
use glam::{DVec2, IVec2};
use procgena_biome::BiomeRecipe;
use procgena_core::recipe::to_value;
use procgena_terrain::{RegionId, RegionKey};
use procgena_world::{
    BiomePin, BiomeSelectionOptions, BiomeSuitability, CompatibilityPair, FieldPreference, World,
    WorldOptions,
};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Default, PartialEq, Copy, Clone)]
enum Tab {
    #[default]
    Biomes,
    Affinity,
    Geography,
    Region,
}

#[derive(Default, PartialEq, Copy, Clone)]
enum Layer {
    #[default]
    Biomes,
    Elevation,
    Moisture,
    Ruggedness,
}

#[derive(Default)]
pub(crate) struct WorldView {
    map: map::Map,
    tab: Tab,
    layer: Layer,
    selected: Option<RegionId>,
    pair: Option<(String, String)>,
    disabled: BTreeMap<String, BiomeSuitability>,
    weighted: Option<BiomeSelectionOptions>,
    initial: bool,
    hide_edges: bool,
    /// The settings, whether they show the initial selection, and the base
    /// seed. Invalid edits stay editable. Keep the last valid preview until
    /// fixed.
    current: Option<(Specimen, bool, u32)>,
    model: Option<Arc<World>>,
    error: Option<String>,
    /// The colours of the cards drawn so far, by settings and base seed.
    thumbnails: Vec<((Specimen, u32), Vec<Color32>)>,
}

fn colour(key: &str) -> Color32 {
    let [r, g, b] = match key {
        "plains" => [176, 199, 112],
        "rolling_hills" => [85, 148, 99],
        "mountains" => [124, 119, 134],
        "desert" => [224, 155, 84],
        "dunes" => [245, 211, 136],
        "badlands" => [174, 82, 56],
        "tidal_flats" => [164, 210, 181],
        "islands" => [57, 172, 141],
        "shallow_ocean" => [50, 130, 166],
        "deep_ocean" => [38, 67, 114],
        // The others, such as a project's, each get a hue of their own.
        _ => {
            let mut hash = procgena_core::ContentHasher::new();
            hash.write_str(key);
            let hue = (hash.finish() % 360) as f32 / 360.;
            return ecolor::Hsva::new(hue, 0.45, 0.72, 1.).into();
        }
    };
    Color32::from_rgb(r, g, b)
}

/// The name of the Biome `key` in `biomes`, or the key if it isn't there.
fn name<'a>(biomes: &'a [BiomeRecipe], key: &'a str) -> &'a str {
    biomes
        .iter()
        .find(|b| b.key == key)
        .map_or(key, |b| b.name.as_ref())
}

impl WorldView {
    pub(crate) fn reset_selection(&mut self) {
        self.current = None;
        self.model = None;
        self.error = None;
        self.map.clear();
        self.selected = None;
        self.tab = Tab::Biomes;
        self.initial = false;
        self.disabled.clear();
        self.weighted = None;
        self.pair = None;
        self.fit();
    }
    /// Makes the World and its pictures again when they are next shown.
    /// Call it when the library's Biomes may have changed.
    pub(crate) fn forget_biomes(&mut self) {
        self.current = None;
        self.thumbnails.clear();
    }
    pub(crate) fn fit(&mut self) {
        self.map.fit();
    }
    pub(super) fn status(&self, ui: &mut Ui) {
        if self.error.is_some() {
            ui.colored_label(Color32::LIGHT_RED, "Last valid preview");
        } else if self.map.pending() {
            ui.weak("Updating regions…");
        } else {
            ui.weak(format!("{} regions in view", self.map.count));
        }
    }
    fn sync(&mut self, spec: &Specimen, biomes: &recipes::Biomes, base_seed: u32) {
        let shown = (spec.clone(), self.initial, base_seed);
        if self.current.as_ref() == Some(&shown) {
            return;
        }
        self.current = Some(shown);
        let result = recipes::world(spec).and_then(|mut o| {
            if self.initial
                && let Some(s) = &mut o.biome_selection
            {
                s.iterations = 0;
            }
            recipes::world_of(o, biomes, base_seed)
        });
        match result {
            Ok(w) => {
                self.model = Some(Arc::new(w));
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }
    /// The colours of the regions on the card of the World `spec`, for the
    /// project's `base_seed`: 7 rows of 7, or none if it can't be made.
    fn card(&mut self, spec: &Specimen, biomes: &recipes::Biomes, base_seed: u32) -> &[Color32] {
        let index = self
            .thumbnails
            .iter()
            .position(|((s, base), _)| *base == base_seed && s == spec)
            .unwrap_or_else(|| {
                let ids: Vec<_> = (-3..=3)
                    .flat_map(|z| (-3..=3).map(move |x| RegionKey(IVec2::new(x, z)).id()))
                    .collect();
                let colours = recipes::world(spec)
                    .ok()
                    .and_then(|o| recipes::world_of(o, biomes, base_seed).ok())
                    .map(|w| {
                        w.biomes(&ids)
                            .iter()
                            .map(|b| colour(&b.recipe.key))
                            .collect()
                    })
                    .unwrap_or_default();
                if self.thumbnails.len() >= 64 {
                    self.thumbnails.remove(0);
                }
                self.thumbnails.push(((spec.clone(), base_seed), colours));
                self.thumbnails.len() - 1
            });
        &self.thumbnails[index].1
    }
    /// Draws the card of the World `spec` at `corner`, 50 points square.
    pub(super) fn thumbnail(
        &mut self,
        p: &Painter,
        corner: Pos2,
        spec: &Specimen,
        biomes: &recipes::Biomes,
        base_seed: u32,
    ) {
        let p = p.with_clip_rect(
            p.clip_rect()
                .intersect(Rect::from_min_size(corner, Vec2::splat(50.))),
        );
        let colours = self.card(spec, biomes, base_seed);
        for (i, &c) in colours.iter().enumerate() {
            let centre = corner
                + vec2(
                    (i % 7) as f32 * 8.5 + if i / 7 % 2 == 0 { 4. } else { 0. },
                    (i / 7) as f32 * 7.36 + 3.,
                );
            p.add(Shape::convex_polygon(
                (0..6)
                    .map(|j| {
                        centre + Vec2::angled((j as f32 + 0.5) * std::f32::consts::TAU / 6.) * 5.
                    })
                    .collect(),
                c,
                Stroke::NONE,
            ));
        }
    }
}

impl Editor {
    pub(in crate::studio::ui) fn world_inspector(&mut self, ui: &mut Ui, preview: &Preview) {
        let draft = self.library.current();
        let spec = draft.current.clone();
        let base_seed = self.library.base_seed();
        self.world.sync(&spec, &self.library.biomes, base_seed);
        let Ok(mut options) = recipes::world(&spec) else {
            ui.label("Cannot read World settings");
            return;
        };
        let before = options.clone();
        ui.horizontal(|ui| {
            caption(
                ui,
                if draft.builtin {
                    "World  /  Built-in"
                } else {
                    "World  /  Project"
                },
            );
            if draft.dirty() {
                ui.colored_label(LIME, "• Edited");
            }
        });
        ui.add(Label::new(RichText::new(&draft.name).strong().size(23.)).truncate())
            .on_hover_text(&draft.description);
        super::inspector::names_and_tags(ui, draft);
        let mut reset = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding = vec2(6., 5.);
            ui.label("Seed");
            ui.add(DragValue::new(&mut options.seed).speed(1));
            if ui
                .button("Reroll")
                .on_hover_text("New seed  ·  R")
                .clicked()
            {
                options.seed = next_seed(options.seed);
            }
            reset = ui
                .add_enabled(draft.dirty(), Button::new("Reset all"))
                .clicked();
        });
        if let Some(e) = &self.world.error {
            ui.colored_label(Color32::LIGHT_RED, e);
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            ui.spacing_mut().button_padding = vec2(6., 5.);
            for (tab, title) in [
                (Tab::Biomes, "Biomes"),
                (Tab::Affinity, "Affinity"),
                (Tab::Geography, "Geography"),
                (Tab::Region, "Region"),
            ] {
                ui.selectable_value(&mut self.world.tab, tab, title);
            }
        });
        let mut next = spec.clone();
        let mut visit = None;
        ScrollArea::vertical()
            .id_salt(("world", &draft.key, self.world.tab as u8))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().slider_width = (ui.available_width() - 183.).max(65.);
                let mut pickers = Pickers {
                    picker: &mut self.picker,
                    library: &self.library,
                    preview,
                };
                match self.world.tab {
                    Tab::Biomes => self.world.biomes(ui, &mut options, &mut pickers),
                    Tab::Affinity => {
                        self.world
                            .affinity(ui, &mut options, self.library.biome_list())
                    }
                    Tab::Region => visit = self.world.region(ui, &mut options, &mut pickers),
                    Tab::Geography => {
                        controls::geography(ui, &mut next, &draft.saved, &mut pickers);
                        let centre = self.world.selected.and_then(|id| {
                            self.world
                                .model
                                .as_ref()
                                .map(|w| w.terrain().graph().site(RegionKey::from_id(id)))
                        });
                        controls::bumps(ui, &mut options, centre);
                    }
                }
            });
        if reset {
            next = draft.saved.clone();
            self.world.reset_selection();
        } else if options != before {
            next.value = Arc::new(to_value(&options));
        }
        self.library
            .selected()
            .edit(next, ui.input(|i| i.pointer.primary_down()));
        if let Some(reference) = visit
            && let Some(id) = named(&self.library, TERRAIN, &reference)
        {
            self.select(id);
            self.group = family(TERRAIN).into();
            self.search.clear();
            self.reveal = true;
        }
    }

    pub(super) fn world_canvas(&mut self, ui: &mut Ui) -> Vec2 {
        let spec = self.displayed().clone();
        let view = &mut self.world;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding = vec2(7., 5.);
            for (layer, label) in [
                (Layer::Biomes, "Biomes"),
                (Layer::Elevation, "Elevation"),
                (Layer::Ruggedness, "Ruggedness"),
                (Layer::Moisture, "Moisture"),
            ] {
                let response = ui.selectable_value(&mut view.layer, layer, label);
                if layer == Layer::Elevation {
                    response.on_hover_text("World elevation used to choose each region's Biome, before local terrain relief");
                }
            }
            ui.separator();
            let mut edges = !view.hide_edges;
            if ui.toggle_value(&mut edges, "Borders").changed() {
                view.hide_edges = !edges;
            }
            if spec.value.get("biome_selection").is_some() {
                ui.toggle_value(&mut view.initial, "Initial draw")
                    .on_hover_text("Show the first draw without neighbour influence. Saved settings stay unchanged.");
            } else {
                view.initial = false;
            }
        });
        view.sync(&spec, &self.library.biomes, self.library.base_seed());
        if let Some(world) = view.model.clone() {
            if let Some(id) = view.map.show(
                ui,
                world,
                view.layer,
                view.selected,
                view.hide_edges,
                view.error.is_none(),
            ) {
                view.selected = Some(id);
                view.tab = Tab::Region;
            }
        } else if let Err(error) = &self.library.biomes {
            ui.colored_label(
                Color32::LIGHT_RED,
                format!("The World can't be drawn: {error}"),
            );
        } else {
            ui.weak("Correct the World settings to draw the map.");
        }
        // The map is drawn in egui and needs no offscreen mesh target.
        Vec2::splat(1.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use procgena_world::WorldRecipe;

    #[test]
    fn a_card_shows_the_world_of_the_projects_base_seed() {
        let editor = Editor::launch(Library::open(None), ["--world"].into_iter().map(Into::into));
        let spec = editor.library.current().current.clone();
        let biomes = &editor.library.biomes;
        let mut view = WorldView::default();
        let near = |i: i32| i32::rem_euclid(i, 7) - 3;
        for base_seed in [0, 7, 0] {
            let options = recipes::world(&spec).unwrap();
            let world = recipes::world_of(options, biomes, base_seed).unwrap();
            let expected: Vec<Color32> = (0..49)
                .map(|i| RegionKey(IVec2::new(near(i), i / 7 - 3)).id())
                .map(|region| colour(&world.biome(region).recipe.key))
                .collect();
            let shown = view.card(&spec, biomes, base_seed);
            assert_eq!(shown, expected, "base seed {base_seed}");
        }
    }

    #[test]
    fn disabling_candidates_and_pinning_survive_project_reload() {
        let folder = std::env::temp_dir().join(format!("procgena-world-{}", std::process::id()));
        let mut editor = Editor::launch(
            Library::open(Some(&folder)),
            ["--world"].into_iter().map(Into::into),
        );
        assert_eq!(editor.library.current().key, "archipelago");
        editor.reroll();
        assert_ne!(editor.displayed().value["seed"], 27);
        editor.library.selected().undo();
        assert_eq!(editor.displayed().value["seed"], 27);
        let mut recipe = (*crate::recipes::builtin_library()
            .resolve::<WorldRecipe>("archipelago")
            .unwrap())
        .clone();
        let options = &mut recipe.world;
        options.seed = 813;
        options
            .pins
            .push(BiomePin::at(DVec2::new(10., -30.), "dunes"));
        options.elevation.bumps.push(procgena_terrain::HeightBump {
            centre: DVec2::new(100., -250.),
            height: -4.,
            radius: 5000.,
        });
        options.pins.push(BiomePin::region(
            RegionKey(IVec2::new(-7, 2)).id(),
            "desert",
        ));
        let selection = options.biome_selection.as_mut().unwrap();
        selection.temperature = 0.42;
        selection.compatibility.default = 0.7;
        selection.compatibility.pairs[1].weight = 2.1;
        editor.library.selected().edit(Specimen::of(&recipe), false);
        editor.library.save(Some("Atoll")).unwrap();
        let selection = recipe.world.biome_selection.as_mut().unwrap();
        selection.suitability.remove("rolling_hills");
        selection.suitability.get_mut("islands").unwrap().elevation = None;
        editor.library.selected().edit(Specimen::of(&recipe), false);
        editor.library.save(None).unwrap();
        let mut reopened = Library::open(Some(&folder));
        let item = reopened.open_key(WORLD, "atoll", false);
        let loaded = recipes::world(&item.current).unwrap();
        assert_eq!(loaded, recipe.world);
        let w = recipes::world_of(loaded, &reopened.biomes, 0).unwrap();
        assert_eq!(w.biome(RegionId(0)).recipe.key, "dunes");
        assert_eq!(
            w.biome(RegionKey(IVec2::new(-7, 2)).id()).recipe.key,
            "desert"
        );
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_world_names_project_biomes_beside_built_in_ones() {
        use procgena_core::library::recipe_path;
        let folder =
            std::env::temp_dir().join(format!("procgena-world-biomes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let library = Library::open(Some(&folder));
        let project = library.project.as_ref().unwrap();
        let write = |key: &str, text: &str| {
            let path = recipe_path(project.recipes(), recipes::BIOME, key);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("plains", "name: My plains\nbiome:\n  terrain: mountains\n");
        write("broken", "biome:\n  terrain: no_such_land\n");
        let mut library = Library::open(Some(&folder));
        assert!(library.note.contains("broken"), "{}", library.note);
        let own = library
            .biome_list()
            .iter()
            .find(|b| b.name == "My plains")
            .expect("the project's Biome is listed")
            .key
            .to_string();
        assert!(own.ends_with(":plains"), "{own}");

        // A Biome that a World doesn't name leaves it as it was.
        let spec = library.open_key(WORLD, "archipelago", true).current.clone();
        let options = recipes::world(&spec).unwrap();
        let ids: Vec<RegionId> = (-4..4).map(|x| RegionKey(IVec2::new(x, 1)).id()).collect();
        let builtin = BiomeRecipe::built_in(library.core()).unwrap();
        let before = World::with_biomes(options.clone(), builtin, 0).unwrap();
        let after = recipes::world_of(options.clone(), &library.biomes, 0).unwrap();
        for (a, b) in before.biomes(&ids).iter().zip(after.biomes(&ids)) {
            assert_eq!(a.recipe.key, b.recipe.key);
        }

        // Each pin finds its own `plains`, also after saving.
        let mut pinned = options;
        pinned.pins.push(BiomePin::region(ids[0], own.clone()));
        pinned.pins.push(BiomePin::region(ids[1], "plains"));
        let id = library.find(WORLD, "archipelago", true).unwrap();
        library.activate(id).unwrap();
        let mut spec = spec;
        spec.value = Arc::new(to_value(&pinned));
        library.selected().edit(spec, false);
        library.save(Some("Mixed")).unwrap();
        let mut reopened = Library::open(Some(&folder));
        let saved = reopened.open_key(WORLD, "mixed", false).saved.clone();
        let options = recipes::world(&saved).unwrap();
        let world = recipes::world_of(options, &reopened.biomes, 0).unwrap();
        assert_eq!(world.biome(ids[0]).recipe.name, "My plains");
        assert_eq!(world.biome(ids[0]).recipe.key, own);
        assert_eq!(world.biome(ids[1]).recipe.key, "plains");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn map_click_inspects_region_and_invalid_edits_keep_the_last_preview() {
        let mut editor = Editor::launch(
            Library::open(None),
            ["--world", "--recipe", "rain_shadow"]
                .into_iter()
                .map(Into::into),
        );
        let ctx = Context::default();
        theme(&ctx);
        let preview = Preview::new(&mut Default::default(), &mut Default::default());
        let frame = |e: &mut Editor, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
                    ..Default::default()
                },
                |_| {
                    e.visible.clear();
                    e.show(&ctx, &preview);
                },
            );
            output.textures_delta.clear();
        };
        let start = std::time::Instant::now();
        for _ in 0..3 {
            frame(&mut editor, vec![]);
        }
        while editor.world.map.pending() {
            assert!(start.elapsed().as_secs() < 15);
            std::thread::sleep(std::time::Duration::from_millis(5));
            frame(&mut editor, vec![]);
        }
        let point = pos2(666., 455.);
        for pressed in [true, false] {
            frame(
                &mut editor,
                vec![
                    Event::PointerMoved(point),
                    Event::PointerButton {
                        pos: point,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        assert_eq!(editor.world.selected, Some(RegionId(0)));
        assert!(editor.world.tab == Tab::Region);
        for tab in [Tab::Region, Tab::Affinity, Tab::Geography, Tab::Biomes] {
            editor.world.tab = tab;
            frame(&mut editor, vec![]);
            assert!(!editor.library.dirty());
        }
        let mut bad = editor.displayed().clone();
        Arc::make_mut(&mut bad.value)["regions"]["size"] = 800.into();
        editor.library.selected().edit(bad, false);
        frame(&mut editor, vec![]);
        assert!(editor.world.error.is_some());
        assert_eq!(
            editor.world.model.as_ref().unwrap().options().regions.size,
            2000.
        );
        editor.library.selected().undo();
        frame(&mut editor, vec![]);
        assert!(editor.world.error.is_none());
    }

    #[test]
    fn unreadable_built_in_biomes_stop_only_the_world() {
        use procgena_biome::BuiltInBiomesError;
        use procgena_core::recipe::RecipeFileError;
        let mut editor =
            Editor::launch(Library::open(None), ["--world"].into_iter().map(Into::into));
        editor.library.biomes = Err(BuiltInBiomesError::Biome {
            key: "marsh".to_owned(),
            error: RecipeFileError::Invalid {
                message: "no reeds".to_owned(),
            },
        });
        let ctx = Context::default();
        theme(&ctx);
        let preview = Preview::new(&mut Default::default(), &mut Default::default());
        for _ in 0..3 {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
                    ..Default::default()
                },
                |_| {
                    editor.visible.clear();
                    editor.show(&ctx, &preview);
                },
            );
            output.textures_delta.clear();
        }

        // The World can't be drawn, and says why.
        let error = editor.world.error.clone().expect("the World has an error");
        assert!(
            error.contains("marsh") && error.contains("no reeds"),
            "{error}"
        );
        assert!(editor.world.model.is_none());
        let world = editor.displayed().clone();
        let invalid = recipes::validate(&world, &editor.library.biomes).unwrap_err();
        assert!(invalid.contains("marsh"), "{invalid}");

        // Other recipes still check out.
        for kind in [recipes::BIOME, recipes::ECOTOPE, recipes::TERRAIN, "flora"] {
            let first = editor
                .library
                .entries()
                .iter()
                .find(|e| e.kind == kind)
                .map(|e| {
                    (
                        e.key.clone(),
                        e.layer == procgena_core::library::Layer::BuiltIn,
                    )
                })
                .unwrap();
            let draft = editor
                .library
                .open_key(kind, &first.0, first.1)
                .current
                .clone();
            assert_eq!(
                recipes::validate(&draft, &editor.library.biomes),
                Ok(()),
                "{kind}"
            );
        }
    }
}
