//! The menu that shows the open plant, stone or piece of dead wood as LODlets
//! draws it, and changes how. For Ecotopes and Biomes, it changes how LODlets
//! draws the assets in them.
use super::*;
use crate::preview::{LodletsView, PRESETS, PlantStatus, distance};
use ::lodlets::{
    ViewQuality,
    budget::{Budget, Timing},
};
use std::ops::RangeInclusive;

/// The width of the menu, without its margins.
const WIDTH: f32 = 284.;

/// The viewing distances to choose from for a single asset, as multiples of its
/// longest side. They include that of the closest view.
const DISTANCES: RangeInclusive<f32> = 0.1..=200.;

/// The farthest viewing distance to choose for a scene, as a multiple of the
/// view's own, which is the closest.
const FARTHEST: f32 = 100.;

/// What the menu is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drawn {
    Plant,
    Stone,
    DeadWood,
    /// An Ecotope or Biome, whose assets LODlets draws even with the menu closed.
    Scene,
}

/// A setting of [`ViewQuality`], in pixels.
struct Setting {
    label: &'static str,
    help: &'static str,
    /// Whether changing it does anything for this.
    works_for: fn(Drawn) -> bool,
    range: RangeInclusive<f32>,
    value: fn(&mut ViewQuality) -> &mut f32,
}

/// Stones have no cubes to turn into.
fn has_cubes(drawn: Drawn) -> bool {
    drawn != Drawn::Stone
}

/// The settings that change how something looks. `far_switch` does nothing in
/// Studio: it is for groups of trees that share one mesh.
const SETTINGS: [Setting; 7] = [
    Setting {
        label: "Cubes from",
        help: "Leaves, twigs and trunks turn into cubes once their finest cubes are this many pixels wide. Raise it to switch closer to the camera.",
        works_for: has_cubes,
        range: 0.25..=6.,
        value: |quality| &mut quality.voxel_switch,
    },
    Setting {
        label: "Cube size",
        help: "How many pixels wide cubes may get. Raise it for fewer, larger cubes.",
        works_for: has_cubes,
        range: 0.5..=8.,
        value: |quality| &mut quality.voxel_size,
    },
    Setting {
        label: "Triangle error",
        help: "How many pixels simplified triangles may be off by. Raise it for fewer triangles.",
        works_for: |_| true,
        range: 0.25..=64.,
        value: |quality| &mut quality.triangle_error,
    },
    Setting {
        label: "Fade out at",
        help: "Stones, logs and other things that never turn into cubes are half gone once they are this many pixels wide. At 0, they never fade.",
        works_for: |drawn| drawn != Drawn::Plant,
        range: 0.0..=64.,
        value: |quality| &mut quality.fade_out,
    },
    Setting {
        label: "Shadow cubes from",
        help: "Shadows turn into cubes before what casts them does, while their finest cubes are at most this many shadow map pixels wide. At 0, both switch together.",
        works_for: has_cubes,
        range: 0.0..=64.,
        value: |quality| &mut quality.shadow_switch,
    },
    Setting {
        label: "Shadow cube size",
        help: "How many shadow map pixels wide the cubes in shadows may get.",
        works_for: has_cubes,
        range: 0.5..=64.,
        value: |quality| &mut quality.shadow_voxel_size,
    },
    Setting {
        label: "Shadow triangle error",
        help: "How many shadow map pixels the triangles in shadows may be off by.",
        works_for: |_| true,
        range: 0.25..=64.,
        value: |quality| &mut quality.shadow_triangle_error,
    },
];

/// Adds a slider for a value in pixels that gives small values more room: the
/// value grows with the cube of the distance from the slider's start. Rounds what
/// the user chooses to hundredths, and leaves `value` alone otherwise.
fn cubic_slider(ui: &mut Ui, value: &mut f32, range: RangeInclusive<f32>) -> Response {
    let (start, end) = (f64::from(*range.start()), f64::from(*range.end()));
    let pixels = move |at: f64| ((start + (end - start) * at.powi(3)) * 100.).round() / 100.;
    let place = move |pixels: f64| ((pixels - start) / (end - start)).clamp(0., 1.).cbrt();

    let mut at = place(f64::from(*value));
    let slider = Slider::new(&mut at, 0.0..=1.)
        .suffix(" px")
        .custom_formatter(move |at, _| {
            let pixels = pixels(at);
            // Whole numbers keep one digit, such as 1.0.
            let digits = if (pixels * 10.).fract().abs() < 1e-6 {
                1
            } else {
                2
            };
            format!("{pixels:.digits$}")
        })
        .custom_parser(move |text| {
            let number = text.trim().trim_end_matches("px").trim_end();
            number.parse().ok().map(place)
        });
    let response = ui.add(slider);
    if response.changed() {
        *value = pixels(at) as f32;
    }
    response
}

/// The name of the preset with these settings, if there is one.
fn preset(quality: ViewQuality) -> Option<&'static str> {
    let preset = PRESETS.iter().find(|(_, own)| *own == quality);
    preset.map(|(name, _)| *name)
}

/// Keep the most recent numbers even when a limit is off. Editing a number
/// turns that limit back on.
struct Limits {
    ms: f32,
    mib: u64,
    dragging: bool,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            ms: 16.,
            mib: 512,
            dragging: false,
        }
    }
}

impl Limits {
    fn show(&mut self, ui: &mut Ui, budget: &mut Budget, preview: &Preview) {
        if let Some(ms) = budget.target_ms {
            self.ms = ms;
        }
        if let Some(bytes) = budget.memory_bytes
            && !self.dragging
        {
            self.mib = bytes >> 20;
        }
        let mut time = budget.target_ms.is_some();
        let mut memory = budget.memory_bytes.is_some();
        Grid::new("lodlets limits").num_columns(2).show(ui, |ui| {
            ui.spacing_mut().slider_width = 100.;
            ui.checkbox(&mut time, "GPU time")
                .on_hover_text("Target for LODlets each frame. Detail recovers up to the selected quality whenever time allows, even while moving.");
            let slider = Slider::new(&mut self.ms, 0.1..=100.).logarithmic(true)
                .max_decimals(2).suffix(" ms");
            time |= ui.add(slider).changed();
            budget.target_ms = time.then_some(self.ms);
            ui.end_row();

            let toggle = ui.checkbox(&mut memory, "Memory")
                .on_hover_text("Soft limit for models, lists, shadows and the lighting grid. Coarse models and fixed storage can exceed it. The rest of Studio uses additional memory.");
            let slider = Slider::new(&mut self.mib, 1..=32768).logarithmic(true).suffix(" MiB");
            let change = ui.add(slider);
            self.dragging = change.dragged();
            // Avoid evicting and reloading models on the way past a small value.
            if change.drag_stopped() || (change.changed() && !change.dragged()) {
                budget.memory_bytes = Some(self.mib << 20);
            } else if toggle.changed() {
                budget.memory_bytes = memory.then_some(self.mib << 20);
            }
            ui.end_row();
        });
        let sharpen = &mut budget.sharpen;
        let check = Checkbox::new(&mut sharpen.enabled, "Sharpen");
        ui.add_enabled(time, check)
            .on_hover_text("Allow extra GPU time at low screen motion. Fast motion restores the ordinary target.")
            .on_disabled_hover_text("Enable GPU time first.");
        if time && sharpen.enabled {
            Grid::new("lodlets sharpen").num_columns(2).show(ui, |ui| {
                ui.spacing_mut().slider_width = 100.;
                ui.label("Extra time");
                ui.add(Slider::new(&mut sharpen.extra_percent, 0..=100).suffix("%"));
                ui.end_row();
                for (label, duration, help) in [
                    ("Delay", &mut sharpen.delay, "How long screen motion must stay low."),
                    ("Ramp", &mut sharpen.ramp, "Target time for extra detail. GPU load can slow or pause the ramp. Zero removes the rate limit."),
                ] {
                    ui.label(label).on_hover_text(help);
                    let mut ms = duration.as_millis() as u64;
                    let slider = Slider::new(&mut ms, 0..=60_000).logarithmic(true).suffix(" ms");
                    if ui.add(slider).on_hover_text(help).changed() {
                        *duration = std::time::Duration::from_millis(ms);
                    }
                    ui.end_row();
                }
            });
        }
        if let Some((timing, used)) = preview.lodlets_report() {
            if time && timing.unsupported {
                ui.weak("GPU timing unavailable").on_hover_text(
                    "This device has no timestamp queries. The selected quality stays in effect.",
                );
            } else if time && let Some(target) = timing.target_ms {
                let measured = timing
                    .measured_ms
                    .map_or_else(|| "…".to_owned(), |ms| format!("{ms:.2}"));
                let step = timing.sharpen_step.unwrap_or(f32::from(timing.step));
                let text = format!(
                    "{measured} / {target:.2} ms  ·  Step {step:.1}/{}",
                    Timing::STEPS
                );
                ui.label(text).on_hover_text("Measured GPU time and current target including Sharpen. Step 0 uses your quality. Step 32 uses the lowest allowed detail.");
            }
            let bytes = used.total();
            let used = format!("LODlets  ·  {:.1} MiB", bytes as f64 / 1048576.);
            if budget.memory_bytes.is_some_and(|limit| bytes > limit) {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    format!("{used}  ·  Over budget"),
                );
            } else {
                ui.weak(used);
            }
        }
    }
}

/// The menu's state. Its settings last until Studio closes, and aren't saved
/// with the recipe.
#[derive(Default)]
pub struct LodletsMenu {
    open: bool,
    /// What is on screen that LODlets can draw. While an edited plant grows, this
    /// is what the one before it was.
    offered: Option<Drawn>,
    /// The recipe that the distances were chosen for.
    recipe: Option<RecipeId>,
    /// How to draw a single asset.
    asset: LodletsView,
    asset_limits: Limits,
    /// How to draw Ecotopes and Biomes.
    scene: LodletsView,
    scene_limits: Limits,
    /// The longest side of the single asset in metres, once measured.
    length: Option<f32>,
}

impl LodletsMenu {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens or closes the menu without a click.
    #[cfg(test)]
    pub fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// What the open menu asks the preview for, as [`View::plant`] takes it.
    /// `None` while it is closed or for a scene.
    ///
    /// [`View::plant`]: crate::preview::View::plant
    pub fn plant(&self) -> Option<LodletsView> {
        let asset = self.offered.is_some_and(|drawn| drawn != Drawn::Scene);
        (self.open && asset).then_some(self.asset)
    }

    /// How to draw Ecotopes and Biomes, whether the menu is open or not.
    pub fn scene(&self) -> LodletsView {
        self.scene
    }

    /// Follows what is on screen: a scene drawn with LODlets if `modelled`, or the
    /// asset `shown`. Closes the menu if LODlets can't draw it, and between a
    /// scene and an asset.
    fn follow(&mut self, recipe: &RecipeId, modelled: bool, shown: &Specimen, preview: &Preview) {
        if self.recipe.as_ref() != Some(recipe) {
            self.recipe = Some(recipe.clone());
            (self.asset.distance, self.scene.distance, self.length) = (None, None, None);
        }
        if let Some((size, _)) = preview.dimensions(shown) {
            self.length = Some(size.into_iter().fold(0., f32::max));
        }

        let was_scene = self.offered == Some(Drawn::Scene);
        let drawn = match shown.kind {
            _ if modelled => Drawn::Scene,
            "stone" => Drawn::Stone,
            "deadwood" => Drawn::DeadWood,
            _ => Drawn::Plant,
        };
        self.offered = match preview.takes_lodlets(shown) {
            _ if modelled => Some(drawn),
            Some(takes) => takes.then_some(drawn),
            // It is still growing.
            None if was_scene => None,
            None => self.offered.map(|_| drawn),
        };
        self.open &= self.offered.is_some() && was_scene == modelled;
    }

    /// Reset only the lighting choices for the current view.
    pub(super) fn reset_lighting(&mut self) {
        let settings = match self.offered {
            Some(Drawn::Scene) => &mut self.scene,
            Some(_) => &mut self.asset,
            None => return,
        };
        settings.sky_occlusion = false;
        settings.voxel_shadows = false;
    }

    /// Keep the Scene menu's lighting choices with the corresponding quality settings.
    pub(super) fn lighting(&mut self, ui: &mut Ui, view: View) {
        let Some(drawn) = self.offered else { return };
        let scene = drawn == Drawn::Scene;
        if scene && view.is_mapped() {
            return;
        }
        ui.separator();
        let settings = if scene {
            &mut self.scene
        } else {
            ui.checkbox(&mut self.open, "Preview with LODlets")
                .on_hover_text("Open the LODlets preview to compare lighting on this specimen.");
            &mut self.asset
        };
        let active = scene || self.open;
        ui.add_enabled_ui(active && view.mode != Mode::Reference, |ui| {
            ui.checkbox(&mut settings.sky_occlusion, "Sky occlusion")
                .on_hover_text("Reduce ambient light where nearby specimens block the sky.");
            ui.checkbox(&mut settings.voxel_shadows, "Voxel shadows")
                .on_hover_text("Trace sunlight through specimens to fill gaps in the shadow map.");
        })
        .response
        .on_disabled_hover_text(if active {
            "Switch to Default lighting to compare these effects."
        } else {
            "Enable Preview with LODlets first."
        });
    }

    /// The menu for `drawn`, which is what [`follow`](Self::follow) found.
    fn contents(&mut self, ui: &mut Ui, view: View, drawn: Drawn, preview: &Preview) {
        ui.set_width(WIDTH);
        ui.spacing_mut().slider_width = 56.;
        ui.spacing_mut().item_spacing.y = 3.;

        // Say how far the models are. All states take up one line.
        let scene = drawn == Drawn::Scene;
        let status = preview.plant_status();
        let baking = preview.baking();
        ui.horizontal(|ui| match status {
            _ if scene && baking > 0 => {
                ui.add(Spinner::new().size(14.));
                ui.label(format!("Building {baking} LODlets…"))
                    .on_hover_text("Simpler shapes stand in until each is ready. They are saved for next time.");
            }
            _ if scene => {
                ui.weak("Drawn with LODlets");
            }
            Some(PlantStatus::Drawn) => {
                ui.weak("Drawn with LODlets");
            }
            Some(PlantStatus::Failed(error)) => {
                let label = RichText::new("LODlet unavailable").color(ui.visuals().error_fg_color);
                ui.label(label).on_hover_text(error);
            }
            Some(PlantStatus::Building) | None => {
                ui.add(Spinner::new().size(14.));
                ui.label("Building LODlet…").on_hover_text(
                    "The usual view stays until it is ready. It is saved for next time.",
                );
            }
        });
        ui.separator();

        // Choose a preset, or change what it sets.
        let (own, limits) = if scene {
            (&mut self.scene, &mut self.scene_limits)
        } else {
            (&mut self.asset, &mut self.asset_limits)
        };
        ui.horizontal(|ui| {
            for (name, quality) in PRESETS {
                ui.selectable_value(&mut own.quality, quality, name);
            }
            if preset(own.quality).is_none() {
                ui.colored_label(LIME, "Custom");
            }
        });
        Grid::new("lodlets settings").num_columns(2).show(ui, |ui| {
            let settings = SETTINGS.into_iter();
            for setting in settings.filter(|setting| (setting.works_for)(drawn)) {
                ui.label(setting.label).on_hover_text(setting.help);
                cubic_slider(ui, (setting.value)(&mut own.quality), setting.range)
                    .on_hover_text(setting.help);
                ui.end_row();
            }
        });
        ui.checkbox(&mut own.paint, "Show detail levels")
            .on_hover_text(if scene {
                "Colour placed assets by how they are drawn: triangles in orange, cubes in blue."
            } else {
                "Colour it by how it is drawn: triangles in orange, cubes in blue."
            });
        ui.separator();

        limits.show(ui, &mut own.budget, preview);
        ui.separator();

        // Imitate another distance, starting from that of the view. The slider
        // rounds what it shows, so small things need more digits.
        let (here, range, decimals) = if scene {
            let Some(here) = preview.scene_distance() else {
                return;
            };
            (here, here..=FARTHEST * here, usize::from(here < 100.))
        } else {
            let Some(length) = self.length else { return };
            let range = DISTANCES.start() * length..=DISTANCES.end() * length;
            let decimals = (2. - length.log10()).clamp(1., 4.) as usize;
            (distance(view, length), range, decimals)
        };
        let mut chosen = own.distance.is_some();
        let help = if scene {
            "Look at a far view up close: the middle of the view is drawn in the detail it has from this far away, and the rest as much coarser. The camera stays where it is."
        } else {
            "Look at a far view up close: it is drawn in the detail it has from this far away, while the camera stays where it is."
        };
        if ui
            .checkbox(&mut chosen, "Override viewing distance")
            .on_hover_text(help)
            .changed()
        {
            own.distance = chosen.then(|| here.clamp(*range.start(), *range.end()));
        }
        match &mut own.distance {
            Some(metres) => {
                ui.spacing_mut().slider_width = WIDTH - 90.;
                // Moving the camera changes a scene's range, but not the choice.
                let slider = Slider::new(metres, range)
                    .logarithmic(true)
                    .clamping(SliderClamping::Edits)
                    .suffix(" m");
                ui.add(slider.max_decimals(decimals));
            }
            None => {
                ui.weak(format!(
                    "This view is like one from {here:.decimals$} m away"
                ));
            }
        }
    }
}

impl Editor {
    /// Brings the menu in line with what is on screen. Call this once per frame,
    /// whatever is open.
    pub(super) fn follow_lodlets(&mut self, preview: &Preview) {
        let (recipe, shown) = (self.library.active().clone(), self.displayed().clone());
        let modelled = self.is_modelled();
        self.lodlets.follow(&recipe, modelled, &shown, preview);
    }

    /// Whether the picture shows a single asset drawn with LODlets, which has no
    /// colours per part, no wires and no part to isolate.
    pub(super) fn shows_lodlet(&self, preview: &Preview) -> bool {
        self.lodlets.plant().is_some() && preview.plant_status() == Some(PlantStatus::Drawn)
    }

    /// Says in the status bar how much LODlets draws of the open scene, while the
    /// menu is open. Maps show no assets to count.
    pub(super) fn scene_counts(&self, ui: &mut Ui, preview: &Preview) {
        if !self.lodlets.open || !self.is_modelled() || self.view.is_mapped() {
            return;
        }
        if let Some([triangles, voxels]) = preview.lodlets_counts() {
            ui.weak(format!("·   {triangles} triangles   ·   {voxels} voxels"))
                .on_hover_text(
                    "Drawn with LODlets in this view, without shadows, the ground and its cover.",
                );
        }
    }

    /// The button in the viewport's bar that opens and closes the menu. Shows
    /// nothing for what LODlets can't draw.
    pub(super) fn lodlets_button(&mut self, ui: &mut Ui) {
        let Some(drawn) = self.lodlets.offered else {
            return;
        };
        // A scene keeps its settings while the menu is closed, so name them.
        let mut name = String::from("LODlets");
        if drawn == Drawn::Scene {
            let LodletsView {
                quality, distance, ..
            } = self.lodlets.scene;
            if quality != ViewQuality::default() {
                name += " · ";
                name += preset(quality).unwrap_or("Custom");
            }
            if let Some(metres) = distance {
                name += &format!(" · {metres:.0} m");
            }
        }
        ui.toggle_value(&mut self.lodlets.open, name)
            .on_hover_text(if drawn == Drawn::Scene {
                "How much detail trees, stones and other placed assets keep. Less detail draws faster. Ground cover doesn't change."
            } else {
                "Show it as it is drawn in an Ecotope or Biome"
            });
    }

    /// The menu itself while open, below the viewport's bar, which ends at
    /// `bar_bottom`.
    pub(super) fn lodlets_menu(&mut self, ui: &Ui, bar_bottom: f32, preview: &Preview) {
        let Some(drawn) = self.lodlets.offered.filter(|_| self.lodlets.open) else {
            return;
        };

        // Egui's own menus close with any click outside them, or when another
        // opens. This one stays, and goes below those. It keeps to the right to
        // leave the middle in view.
        let corner = pos2(ui.max_rect().right(), bar_bottom + 5.);
        Area::new(Id::new("lodlets menu"))
            .order(Order::Middle)
            .pivot(Align2::RIGHT_TOP)
            .fixed_pos(corner)
            .constrain(true)
            .show(ui.ctx(), |ui| {
                Frame::popup(ui.style()).show(ui, |ui| {
                    let height = (ui.ctx().content_rect().bottom() - corner.y - 26.).max(128.);
                    ui.set_max_height(height);
                    ScrollArea::vertical().max_height(height).show(ui, |ui| {
                        self.lodlets.contents(ui, self.view, drawn, preview);
                    });
                });
            });
    }
}

#[cfg(test)]
pub(super) mod tests;
