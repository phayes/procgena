use super::super::Neighbour;
use super::*;
use crate::preview::{TerrainMode, TerrainView};

// Keep the initially strongest layer open. A change in height during a
// drag must never move the control under the pointer.
pub(super) fn section(
    title: &str,
    heading: &mut String,
    current: &Specimen,
    saved: &Specimen,
) -> bool {
    let layers = ["Swells", "Hills", "Mountains"];
    if !layers.contains(&title) {
        return true;
    }
    let height = |spec: &Specimen, name: &str| {
        let layer = &spec.value["base"][name.to_ascii_lowercase()];
        if layer["coverage"].as_f64() == Some(0.) {
            0.
        } else {
            layer["height"].as_f64().unwrap_or_default()
        }
    };
    let metres = height(current, title);
    if metres == 0. {
        heading.push_str("   ·   Off");
    } else {
        heading.push_str(&format!("   ·   {} m", metres as f32));
    }
    layers
        .into_iter()
        .max_by(|a, b| height(saved, a).abs().total_cmp(&height(saved, b).abs()))
        == Some(title)
}

fn extent_label(extent: u8) -> String {
    match extent {
        TerrainView::REGION => "Whole region".into(),
        TerrainView::WIDE => "All neighbours".into(),
        _ => format!("{} m", 128 << extent),
    }
}

pub(super) fn status(ui: &mut Ui, preview: &Preview, compact: bool, show_detail: &mut bool) {
    match preview.terrain_stats() {
        Some(Ok(stats)) if stats.mesh.status == 2 => {
            let region = stats.region;
            let grid = region.grid;
            let mesh = stats.mesh;
            let tile = grid.first.size() as u32;
            if let Some(detail) = preview.terrain_detail() {
                let finest = detail.labels.iter().map(|l| l.step).min();
                let coarsest = detail.labels.iter().map(|l| l.step).max();
                let cached = detail.labels.iter().map(|l| l.cached).min();
                let label = match (finest, coarsest, cached) {
                    (Some(lo), Some(hi), Some(cached)) => {
                        let spacing = if lo == hi {
                            lo.to_string()
                        } else {
                            format!("{lo}–{hi}")
                        };
                        format!("{spacing} m drawn   ·   {cached} m cached")
                    }
                    _ => "Out of view · Fit to return".into(),
                };
                ui.toggle_value(show_detail, label).on_hover_text(
                    "Show tile boundaries and sample spacing. An arrow points to the finest cached spacing in each tile.",
                );
                let cap = crate::preview::TRIANGLE_CAP;
                let note = if detail.faces > cap {
                    "\nThe coarsest level keeps full coverage above the limit."
                } else {
                    ""
                };
                let count = |n: u32| {
                    if n < 1000 {
                        n.to_string()
                    } else {
                        format!("{},{:03}", n / 1000, n % 1000)
                    }
                };
                ui.weak(format!("{} / {}k triangles", count(detail.faces), cap / 1000))
                    .on_hover_text(format!(
                        "Drawn terrain and joins{note}\nExport   {} × {} m   ·   {} m samples   ·   {} triangles\n{:.3} m max error at export samples   ·   {:.1} m relief",
                        grid.width * tile, grid.depth * tile, grid.first.step(), count(mesh.faces),
                        mesh.max_error, mesh.relief
                    ));
                if detail.failed > 0 {
                    ui.colored_label(ui.visuals().warn_fg_color, "Detail limited")
                        .on_hover_text(format!(
                            "{} areas kept their last validated mesh",
                            detail.failed
                        ));
                } else if let Some(ahead) = detail.preparing
                    && ui.available_width() > 105.
                {
                    ui.weak(if ahead { "Caching…" } else { "Refining…" });
                }
            }
            if !compact && ui.available_width() > 270. {
                ui.separator();
                ui.colored_label(LIME, format!("Region  {:.2} km²", region.area_km2))
                    .on_hover_text("Area inside the entire green border, independent of zoom");
                ui.weak(format!("·   {} neighbours", region.neighbours));
            }
            if !compact && ui.available_width() > 170. {
                ui.separator();
                ui.weak(format!("{} × {} m", grid.width * tile, grid.depth * tile))
                    .on_hover_text("Full export extent");
            }
        }
        Some(Ok(stats)) => {
            let message = match stats.mesh.status {
                0 | 1 | 3 => "Mesh budget reached. Try a different extent.",
                _ => "Mesh failed validation. Try another seed.",
            };
            ui.colored_label(ui.visuals().error_fg_color, message)
                .on_hover_text(format!("Terrain build status {}", stats.mesh.status));
        }
        Some(Err(message)) => {
            ui.colored_label(ui.visuals().error_fg_color, message);
        }
        None if preview.terrain.provisional => {
            ui.weak("Live height preview  ·  Release to refine mesh");
        }
        None => {
            if let Some((done, total)) = preview.terrain_progress() {
                ui.weak(format!(
                    "Live height preview  ·  Refining mesh   {done} / {total} chunks"
                ));
            } else {
                ui.weak("Building terrain…");
            }
        }
    }
    if !compact && ui.available_width() > 525. {
        ui.with_layout(Layout::right_to_left(Align::Center),|ui| {
            ui.weak(if preview.terrain.figure {
                "Click to place the person and pivot    ·    Drag to orbit    ·    Right-drag to pan    ·    Scroll to zoom"
            } else {
                "Click to set pivot    ·    Drag to orbit    ·    Right-drag to pan    ·    Scroll to zoom"
            });
        });
    }
}

impl Editor {
    /// Picks the recipe of the regions around the one being edited, from
    /// those of the same kind.
    pub(super) fn neighbour_picker(&mut self, ui: &mut Ui) {
        let kind = self.neighbour_kind();
        let selected = self.neighbour().map_or("Self", |d| d.name.as_str());
        let width = (ui.available_width() - 82.).clamp(100., 163.);
        ComboBox::from_id_salt(("neighbour", kind))
            .width(width)
            .selected_text(selected)
            .truncate()
            .show_ui(ui, |ui| {
                let choice = self.neighbours.of_mut(kind);
                ui.selectable_value(choice, None, "Self").on_hover_text(
                    "Apply your edits to the centre and all surrounding regions as you drag",
                );
                ui.separator();
                for (d, _) in self.library.pickable(kind) {
                    let label = if d.layer == Layer::BuiltIn {
                        d.name.clone()
                    } else {
                        format!("{} · Project", d.name)
                    };
                    ui.selectable_value(choice, Some(Neighbour::from_entry(d)), label)
                        .on_hover_text(format!("{}\n{}", d.description, d.key));
                }
            })
            .response
            .on_hover_text("Choose Self to edit all regions together, or keep the surrounding land on a saved recipe");
        self.open_neighbour();
    }

    fn neighbours(&mut self, ui: &mut Ui) {
        let label = if self.terrain.swap {
            "Centre"
        } else {
            "Neighbours"
        };
        ui.weak(label);
        self.neighbour_picker(ui);
        let chosen = self.neighbours.terrain.is_some();
        if !chosen {
            self.terrain.swap = false;
        }
        ui.add_enabled_ui(chosen, |ui| {
            ui.toggle_value(&mut self.terrain.swap, "Swap")
                .on_hover_text("Exchange the centre and surrounding land in the preview. Keep editing the same recipe.");
        });
    }

    pub(super) fn terrain_controls(&mut self, ui: &mut Ui) {
        let compact = ui.available_width() < 705.;
        ui.horizontal_wrapped(|ui| {
            let view = &mut self.terrain;
            ui.spacing_mut().item_spacing.x = 5.;
            for (mode, label) in [
                (TerrainMode::Beautiful, "Default"),
                (TerrainMode::Reference, "Reference"),
                (TerrainMode::Contours, "Contours"),
                (TerrainMode::Wire, "Wire"),
            ] {
                ui.selectable_value(&mut view.mode, mode, label);
            }
            ui.separator();
            ui.toggle_value(&mut view.show_tags, "Tags")
                .on_hover_text("Overlay terrain classification. Hover over the ground to inspect a face.");
            ui.menu_button("Overlays", |ui| {
                ui.checkbox(&mut view.show_tags, "Terrain tags");
                ui.separator();
                ui.checkbox(&mut view.borders, "Region borders")
                    .on_hover_text("Green follows the centre. Pale lines separate the neighbours.");
                ui.checkbox(&mut view.sea_level, "Sea level · 0 m")
                    .on_hover_text("Show a translucent water surface at 0 m over all lower ground, including isolated hollows.");
                ui.checkbox(&mut view.metre_grid, "1 m grid")
                    .on_hover_text("Fade in a one-metre grid on the terrain as you zoom in");
                ui.checkbox(&mut view.edges, "Chunk edges")
                    .on_hover_text("Show the square mesh tiles in amber");
                ui.checkbox(&mut view.detail, "Tile detail")
                    .on_hover_text("Show drawn and cached sample spacing in metres");
            });
            ui.toggle_value(&mut view.figure, "Person").on_hover_text(
                "Show a 1.75 m person for scale. Click the ground to place them and set the pivot.",
            );
            if !compact {
                ui.separator();
                self.neighbours(ui);
            }
        });
        if compact {
            ui.horizontal_wrapped(|ui| self.neighbours(ui));
        }
        if self.terrain.show_tags {
            tag_controls(ui, &mut self.terrain);
        }
    }

    pub(super) fn terrain_extent(&mut self, ui: &mut Ui) {
        let view = &mut self.terrain;
        let width = ui.available_width();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let old = view.extent;
            ComboBox::from_id_salt("terrain extent")
                .width(if width < 236. { 141. } else { 165. })
                .selected_text(extent_label(view.extent))
                .show_ui(ui, |ui| {
                    for i in (0..=TerrainView::WIDE).rev() {
                        ui.selectable_value(&mut view.extent, i, extent_label(i));
                    }
                });
            if view.extent != old {
                view.fit();
            }
            if width >= 303. {
                ui.weak("Extent");
                ui.separator();
            }
            let map = view.is_map();
            if ui
                .selectable_label(map, "Map")
                .on_hover_text("Toggle the top-down view")
                .clicked()
            {
                self.rotating = false;
                view.set_map(!map);
            }
        });
    }

    pub(super) fn terrain_canvas(&mut self, ui: &Ui, response: &Response, preview: &Preview) {
        let view = &mut self.terrain;
        let size = response.rect.size();
        view.accept_pivot(preview);
        if response.dragged_by(PointerButton::Secondary)
            || response.dragged_by(PointerButton::Middle)
            || (response.dragged() && ui.input(|i| i.modifiers.shift))
        {
            let delta = response.drag_delta() / size;
            view.pan([delta.x, delta.y]);
        } else if response.dragged_by(PointerButton::Primary) {
            self.rotating = false;
            let d = response.drag_delta();
            view.yaw -= d.x * 0.009;
            view.pitch = (view.pitch + d.y * 0.009).clamp(0.04, std::f32::consts::FRAC_PI_2);
        }
        if let Some(pointer) = response.hover_pos() {
            let factor = ui.input(|i| (i.smooth_scroll_delta.y * 0.0035).exp() * i.zoom_delta());
            if factor != 1. {
                let relative = (pointer - response.rect.center()) / size;
                view.zoom_at(factor, [relative.x, relative.y]);
            }
        }
        if response.double_clicked() {
            view.fit();
        } else if response.clicked_by(PointerButton::Primary)
            && let Some(at) = response.interact_pointer_pos()
        {
            let delta = (at - response.rect.center()) / size;
            view.pick_pivot(preview, [delta.x, delta.y]);
        }
        // A resting cursor requests one pixel. Do not keep rendering
        // picks during a drag, a camera animation or a recipe edit.
        let cursor = response
            .hover_pos()
            .filter(|_| {
                view.show_tags
                    && !self.rotating
                    && !response.dragged()
                    && preview.terrain == *view
                    && ui.input(|i| i.pointer.time_since_last_movement() >= 0.09)
            })
            .map(|p| {
                let d = (p - response.rect.center()) / size;
                [d.x, d.y]
            });
        if let Some(reading) = preview.terrain_hover(cursor) {
            response.clone().on_hover_ui_at_pointer(|ui| {
                use procgena_terrain_gpu::TerrainTags;
                ui.strong(format!(
                    "{:.1} m elevation  ·  {} m samples",
                    reading.height, reading.step
                ));
                if reading.tags.local() & TerrainTags::PENDING == 0 {
                    let value = reading.value;
                    ui.label(match view.tag_filter {
                        13 => format!("Convex bend   {value:.4} /m"),
                        14 => format!("Concave bend   {value:.4} /m"),
                        15 => format!("Relief   {value:.2} m"),
                        _ => format!("Slope   {value:.1}°"),
                    });
                }
                ui.separator();
                face_tags(ui, "Local", reading.tags.local());
                if reading.root {
                    ui.weak("Root level · no ancestors");
                } else {
                    face_tags(ui, "Inherited", reading.tags.inherited());
                }
            });
        }
        let marker = view
            .pivot_position()
            .map(|[x, y]| response.rect.center() + size * vec2(x, y));
        if view.detail
            && let Some(detail) = preview.terrain_detail()
        {
            let painter = ui.painter_at(response.rect);
            let mut placed = Vec::<Rect>::new();
            if let Some(at) = marker {
                placed.push(Rect::from_center_size(at, vec2(20., 20.)));
            }
            for label in &detail.labels {
                let at = response.rect.min + size * vec2(label.at[0], label.at[1]);
                let text = if label.cached == label.step {
                    format!("{} m", label.step)
                } else {
                    format!("{} m → {} m", label.step, label.cached)
                };
                let colour = if label.cached == label.step {
                    TEXT
                } else {
                    LIME
                };
                let galley = painter.layout_no_wrap(text, FontId::proportional(12.), colour);
                let rect = Rect::from_center_size(at, galley.size() + vec2(12., 6.));
                if response.rect.contains_rect(rect) && !placed.iter().any(|r| r.intersects(rect)) {
                    painter.rect_filled(rect, 3., INK.gamma_multiply(0.9));
                    painter.galley(rect.min + vec2(6., 3.), galley, colour);
                    placed.push(rect.expand(4.));
                }
            }
        }
        if let Some(at) = marker {
            let painter = ui.painter_at(response.rect);
            painter.circle_filled(at, 6., INK.gamma_multiply(0.65));
            painter.circle_stroke(at, 5.5, Stroke::new(1., TEXT));
            painter.circle_filled(at, 3., LIME);
        }
    }
}

// Swatches use the linear palette in preview/shaders/terrain.wesl.
const FORMS: [(&str, [f32; 3]); 12] = [
    ("All tags", [0.; 3]),
    ("Valley", [0.04, 0.50, 0.65]),
    ("Basin", [0.08, 0.18, 0.86]),
    ("Ridge", [0.95, 0.57, 0.05]),
    ("Peak", [1., 0.91, 0.38]),
    ("Cliff", [0.75, 0.22, 0.14]),
    ("Steep cliff", [0.98, 0.09, 0.03]),
    ("Sheer cliff", [0.83, 0.06, 0.43]),
    ("Bluff", [0.55, 0.20, 0.88]),
    ("Gully", [0.05, 0.95, 0.82]),
    ("Ledge", [0.63, 0.89, 0.16]),
    ("Hillside", [0.24, 0.44, 0.18]),
];
const INPUTS: [&str; 4] = ["Slope", "Convex bend", "Concave bend", "Relief"];
const SCOPE: [&str; 3] = ["Combined", "Local", "Inherited"];
fn swatch(ui: &mut Ui, [r, g, b]: [f32; 3]) {
    let (rect, _) = ui.allocate_exact_size(vec2(10., 10.), Sense::hover());
    ui.painter()
        .circle_filled(rect.center(), 5., Color32::from(Rgba::from_rgb(r, g, b)));
}

fn face_tags(ui: &mut Ui, scope: &str, bits: u32) {
    use procgena_terrain_gpu::TerrainTags;
    ui.weak(scope);
    let mut any = false;
    for (bit, &(name, colour)) in FORMS[1..].iter().enumerate() {
        if bits & (1 << bit) != 0 {
            ui.horizontal(|ui| {
                swatch(ui, colour);
                ui.label(name);
            });
            any = true;
        }
    }
    if bits & TerrainTags::PENDING != 0 {
        ui.weak("Awaiting support…");
    } else if !any {
        ui.label("No tags");
    }
}

fn tag_controls(ui: &mut Ui, view: &mut TerrainView) {
    let filter = view.tag_filter;
    let measure = filter >= FORMS.len();
    let label = if measure {
        INPUTS[filter - FORMS.len()]
    } else {
        FORMS[filter].0
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.;
        if !measure && filter > 0 {
            swatch(ui, FORMS[filter].1);
        }
        ComboBox::from_id_salt("terrain tags")
            .width(134.)
            .selected_text(label)
            .height(465.)
            .show_ui(ui, |ui| {
                for (i, (name, colour)) in FORMS.into_iter().enumerate() {
                    ui.horizontal(|ui| {
                        if i > 0 {
                            swatch(ui, colour);
                        }
                        if ui.selectable_value(&mut view.tag_filter, i, name).clicked()
                            && i > 5
                            && view.tag_scope == 2
                        {
                            view.tag_scope = 1;
                        }
                    });
                }
                ui.separator();
                ui.weak("Local measures · blue to gold");
                for (i, name) in INPUTS.iter().enumerate() {
                    ui.selectable_value(&mut view.tag_filter, FORMS.len() + i, *name);
                }
            });
        if measure {
            ui.weak("Local   ·   Low");
            swatch(ui, [0.03, 0.09, 0.19]);
            swatch(ui, [1., 0.76, 0.18]);
            ui.weak("High");
        } else {
            for (i, name) in SCOPE.iter().enumerate() {
                ui.add_enabled_ui(i != 2 || filter <= 5, |ui| {
                    ui.selectable_value(&mut view.tag_scope, i, *name);
                })
                .response
                .on_disabled_hover_text("Only broad forms and cliff context are inherited.");
            }
        }
        ui.separator();
        ui.weak("Opacity");
        ui.spacing_mut().slider_width = 82.;
        ui.add(Slider::new(&mut view.tag_opacity, 0..=100).suffix("%"));
        if ui.available_width() > 180. {
            ui.weak(if view.tag_scope == 2 && !measure {
                "Dots · no ancestor"
            } else {
                "Hover to inspect"
            });
        }
    })
    .response
    .on_hover_text(
        "Hatching marks missing support. Hover over a face for all its local and inherited tags.",
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn a_warp_can_be_chosen_at_launch() {
        let launch = |value: &str| {
            let args = ["--terrain", "--warp", value].map(Into::into);
            Editor::launch(Library::open(None), args.into_iter())
        };
        let editor = launch("1600, 2400, 4");
        let warp = editor.terrain.warp;
        assert_eq!(
            (warp.amplitude, warp.wavelength, warp.octaves),
            (1600., 2400., 4)
        );
        assert_eq!(editor.library.note, launch("50,400,2").library.note);

        // Invalid launch settings preserve the existing borders.
        for (value, problem) in [
            ("1600,2400", "Expected --warp"),
            ("far,2400,4", "Expected --warp"),
            ("2500,2400,4", "--warp: "),
            ("6000,9000,4", "--warp: "),
        ] {
            let editor = launch(value);
            assert_eq!(editor.terrain.warp, Default::default());
            let note = &editor.library.note;
            assert!(note.starts_with(problem), "{value}: {note}");
        }
    }

    #[test]
    fn self_and_a_saved_copy_of_the_active_recipe_are_different_choices() {
        for choice in ["self", "mountains"] {
            let mut editor = Editor::launch(
                Library::open(None),
                ["--terrain", "--neighbours", choice]
                    .into_iter()
                    .map(Into::into),
            );
            let mut edit = editor.displayed().clone();
            Arc::make_mut(&mut edit.value)["base"]["mountains"]["height"] = 525.0.into();
            editor.library.selected().edit(edit, true);
            assert_eq!(
                editor.displayed().value["base"]["mountains"]["height"],
                525.0
            );
            if choice == "self" {
                assert!(editor.neighbour().is_none());
            } else {
                let fixed = &editor.neighbour().unwrap().saved;
                assert_eq!(fixed.value["base"]["mountains"]["height"], 350.0);
            }
        }
    }

    #[test]
    fn project_terrain_round_trips_and_can_fill_the_neighbours() {
        let root = std::env::temp_dir().join(format!("procgena-land-{}", std::process::id()));
        let mut editor = Editor::launch(
            Library::open(Some(&root)),
            [
                "--kind",
                "terrain",
                "--recipe",
                "rolling_hills",
                "--wide",
                "--map",
                "--neighbours",
                "mountains",
            ]
            .into_iter()
            .map(Into::into),
        );
        assert_eq!(editor.group, "Terrain");
        assert_eq!(editor.library.current().key, "rolling_hills");
        assert_eq!(editor.neighbour().unwrap().key, "mountains");
        assert!(!editor.library.dirty());
        let mut land = editor.displayed().seeded(712);
        let settings = Arc::make_mut(&mut land.value);
        settings["base"]["swells"]["height"] = (-7.0).into();
        settings["base"]["hills"]["height"] = (-19.5).into();
        settings["edges"]["margin"] = 265.0.into();
        editor.library.selected().edit(land, false);
        editor.library.save(Some("Chalk Downs")).unwrap();
        let file = root.join("recipes/terrain/chalk_downs.terrain.yml");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("base: rolling_hills") && text.contains("height: -19.5"));
        for excluded in [
            "neighbours",
            "extent",
            "map:",
            "sea_level",
            "features:",
            "mountains",
        ] {
            assert!(!text.contains(excluded), "{text}");
        }
        assert!(!editor.library.dirty());
        editor.library.selected().undo();
        assert_eq!(editor.displayed().value["base"]["hills"]["height"], 12.5);
        editor.library.selected().redo();
        assert_eq!(editor.library.base().unwrap().key, "rolling_hills");
        let mut land = editor.displayed().clone();
        Arc::make_mut(&mut land.value)["edges"]["stiffness"] = 1.75.into();
        editor.library.selected().edit(land, false);
        editor.library.save(None).unwrap();
        let mut reopened = Editor::launch(
            Library::open(Some(&root)),
            ["--terrain", "--neighbours", "chalk_downs"]
                .into_iter()
                .map(Into::into),
        );
        assert_eq!(reopened.library.current().key, "mountains");
        let other = &reopened.neighbour().unwrap().saved;
        let options = crate::recipes::terrain(other).unwrap();
        assert_eq!(options.default_seed, 712);
        assert_eq!(options.base.swells.height, -7.);
        assert_eq!(options.base.hills.height, -19.5);
        let mut heading = String::from("Hills");
        assert!(section("Hills", &mut heading, other, other));
        assert!(heading.ends_with("-19.5 m"));
        assert_eq!(options.edges.margin, 265.);
        assert_eq!(options.edges.stiffness, 1.75);
        assert!(!options.features.roads.enabled);
        assert_eq!(options.features.rivers.density, 0.);

        // A saved neighbour is pinned by identity, even across a reload.
        std::fs::write(
            &file,
            "base: plains\nterrain:\n  base:\n    elevation: 72\n",
        )
        .unwrap();
        assert!(reopened.library.project.as_ref().unwrap().changed_on_disk());
        reopened.library.refresh();
        assert_eq!(
            reopened.neighbour().unwrap().saved.value["base"]["elevation"],
            72.0
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn choosing_neighbours_keeps_the_centre_seed_and_camera() {
        let preview = Preview::new(&mut Default::default(), &mut Default::default());
        for width in [760., 960., 1440.] {
            let mut editor = Editor::launch(Library::open(None), ["--terrain".into()].into_iter());
            let seeded = editor.library.current().current.seeded(u32::MAX);
            editor.library.selected().edit(seeded, false);
            editor.terrain.zoom = 1.4;
            let ctx = Context::default();
            theme(&ctx);
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(width, 540.));
            let frame = |editor: &mut Editor, events| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(screen),
                        events,
                        ..Default::default()
                    },
                    |_| {
                        editor.show(&ctx, &preview);
                    },
                );
                output.textures_delta.clear();
                output.shapes
            };
            let click = |editor: &mut Editor, label: &str| {
                let shapes = frame(editor, vec![]);
                let pos = shapes
                    .iter()
                    .rev()
                    .find_map(|s| {
                        if let Shape::Text(t) = &s.shape
                            && t.galley.text() == label
                        {
                            let rect = t.visual_bounding_rect();
                            assert!(
                                screen.contains_rect(rect) && s.clip_rect.contains_rect(rect),
                                "{label} at {width}"
                            );
                            return Some(rect.center());
                        }
                        None
                    })
                    .unwrap_or_else(|| panic!("Missing {label} at width {width}"));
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
            };
            // Where `label` is drawn, if it is wholly in view.
            let shown = |shapes: &[epaint::ClippedShape], label: &str| {
                shapes.iter().rev().find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == label => {
                        let rect = t.visual_bounding_rect();
                        (screen.contains_rect(rect) && s.clip_rect.contains_rect(rect))
                            .then_some(rect)
                    }
                    _ => None,
                })
            };
            // Scrolls the open menu with the pointer over its item `over`,
            // down when `down` and up otherwise, until `label` is in view.
            let reveal = |editor: &mut Editor, over: &str, label: &str, down: bool| {
                let shapes = frame(editor, vec![]);
                let over = shown(&shapes, over)
                    .unwrap_or_else(|| panic!("Missing {over} at width {width}"))
                    .center();
                for _ in 0..100 {
                    if shown(&frame(editor, vec![]), label).is_some() {
                        return;
                    }
                    let wheel = Event::MouseWheel {
                        unit: MouseWheelUnit::Point,
                        delta: vec2(0., if down { -20. } else { 20. }),
                        phase: TouchPhase::Move,
                        modifiers: Modifiers::NONE,
                    };
                    frame(editor, vec![Event::PointerMoved(over), wheel]);
                }
                panic!("{label} can't be scrolled into view at width {width}");
            };
            for _ in 0..3 {
                frame(&mut editor, vec![]);
            }
            click(&mut editor, "Plains");
            frame(&mut editor, vec![]);
            reveal(&mut editor, "Self", "Rolling hills", true);
            click(&mut editor, "Rolling hills");
            assert_eq!(editor.neighbour().unwrap().key, "rolling_hills");
            assert_eq!(editor.library.current().key, "mountains");
            assert_eq!(editor.displayed().seed(), u32::MAX);
            assert_eq!(editor.terrain.zoom, 1.4);
            click(&mut editor, "Swap");
            assert!(editor.terrain.swap);
            assert_eq!(editor.library.current().key, "mountains");
            assert_eq!(editor.displayed().seed(), u32::MAX);
            frame(&mut editor, vec![]);
            click(&mut editor, "Rolling hills");
            frame(&mut editor, vec![]);
            reveal(&mut editor, "Rolling hills", "Self", false);
            click(&mut editor, "Self");
            assert!(editor.neighbour().is_none() && !editor.terrain.swap);
            click(&mut editor, "Map");
            assert!(editor.terrain.is_map());
            click(&mut editor, "Whole region");
            frame(&mut editor, vec![]);
            click(&mut editor, "All neighbours");
            assert_eq!(editor.terrain.extent, TerrainView::WIDE);
            click(&mut editor, "Tags");
            frame(&mut editor, vec![]);
            assert!(editor.terrain.show_tags);
            click(&mut editor, "Wire");
            assert!(editor.terrain.show_tags);
            assert_eq!(editor.terrain.mode, TerrainMode::Wire);
            click(&mut editor, "Inherited");
            click(&mut editor, "All tags");
            frame(&mut editor, vec![]);
            click(&mut editor, "Valley");
            assert_eq!(
                (editor.terrain.tag_filter, editor.terrain.tag_scope),
                (1, 2)
            );
            frame(&mut editor, vec![]);
            click(&mut editor, "Tags");
            assert!(!editor.terrain.show_tags);
            assert_eq!(editor.terrain.mode, TerrainMode::Wire);
        }
    }
}
