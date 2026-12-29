//! The menu that shows the open plant as LODlets draws it, and changes how.
use super::*;
use crate::preview::{PlantLod, PlantStatus, distance};
use ::lodlets::ViewQuality;
use std::ops::RangeInclusive;

const PRESETS: [(&str, ViewQuality); 4] = [
    ("Max", ViewQuality::MAX),
    ("High", ViewQuality::HIGH),
    ("Medium", ViewQuality::MEDIUM),
    ("Low", ViewQuality::LOW),
];

/// The width of the menu, without its margins.
const WIDTH: f32 = 284.;

/// The viewing distances to choose from, as multiples of the plant's longest
/// side. They include that of the closest view.
const DISTANCES: RangeInclusive<f32> = 0.1..=200.;

/// A setting of [`ViewQuality`], in pixels.
struct Setting {
    label: &'static str,
    help: &'static str,
    range: RangeInclusive<f32>,
    value: fn(&mut ViewQuality) -> &mut f32,
}

/// The settings that change how a single plant looks. The other two don't:
/// `far_switch` is for groups of trees that share one mesh, and `fade_out` for
/// things that have no cubes to turn into.
const SETTINGS: [Setting; 6] = [
    Setting {
        label: "Cubes from",
        help: "Leaves, twigs and trunks turn into cubes once their finest cubes are this many pixels wide. Raise it to switch closer to the camera.",
        range: 0.25..=6.,
        value: |quality| &mut quality.voxel_switch,
    },
    Setting {
        label: "Cube size",
        help: "How many pixels wide cubes may get. Raise it for fewer, larger cubes.",
        range: 0.5..=8.,
        value: |quality| &mut quality.voxel_size,
    },
    Setting {
        label: "Triangle error",
        help: "How many pixels simplified triangles may be off by. Raise it for fewer triangles.",
        range: 0.25..=64.,
        value: |quality| &mut quality.triangle_error,
    },
    Setting {
        label: "Shadow cubes from",
        help: "Shadows turn into cubes before the plant does, while their finest cubes are at most this many shadow map pixels wide. At 0, both switch together.",
        range: 0.0..=64.,
        value: |quality| &mut quality.shadow_switch,
    },
    Setting {
        label: "Shadow cube size",
        help: "How many shadow map pixels wide the cubes in shadows may get.",
        range: 0.5..=64.,
        value: |quality| &mut quality.shadow_voxel_size,
    },
    Setting {
        label: "Shadow triangle error",
        help: "How many shadow map pixels the triangles in shadows may be off by.",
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

/// The menu's state. Its settings last until Studio closes, and aren't saved
/// with the recipe.
pub struct LodletsMenu {
    open: bool,
    /// Whether the plant on screen can be drawn with LODlets. While an edited
    /// plant grows, this is what the one before it could do.
    offered: bool,
    /// The recipe that `distance` was chosen for.
    recipe: Option<RecipeId>,
    quality: ViewQuality,
    /// The viewing distance to imitate, in metres.
    distance: Option<f32>,
    /// Whether to colour the plant by how it is drawn.
    paint: bool,
    /// The longest side of the plant in metres, once measured.
    length: Option<f32>,
}

impl Default for LodletsMenu {
    fn default() -> Self {
        Self {
            open: false,
            offered: false,
            recipe: None,
            quality: ViewQuality::MAX,
            distance: None,
            paint: false,
            length: None,
        }
    }
}

impl LodletsMenu {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// What the open menu asks the preview for, as [`View::plant`] takes it.
    /// `None` while it is closed.
    ///
    /// [`View::plant`]: crate::preview::View::plant
    pub fn plant(&self) -> Option<PlantLod> {
        self.open.then_some(PlantLod {
            quality: self.quality,
            distance: self.distance,
            paint: self.paint,
        })
    }

    /// The name of the preset that these settings are, or `Custom`.
    fn preset(&self) -> &'static str {
        let preset = PRESETS.iter().find(|(_, own)| *own == self.quality);
        preset.map_or("Custom", |(name, _)| name)
    }

    /// Follows the plant on screen, and closes the menu if LODlets can't draw it.
    fn follow(&mut self, recipe: &RecipeId, shown: &Specimen, preview: &Preview) {
        if self.recipe.as_ref() != Some(recipe) {
            self.recipe = Some(recipe.clone());
            (self.distance, self.length) = (None, None);
        }
        if let Some((size, _)) = preview.dimensions(shown) {
            self.length = Some(size.into_iter().fold(0., f32::max));
        }
        if let Some(offered) = preview.takes_lodlets(shown) {
            self.offered = offered;
            self.open &= offered;
        }
    }

    fn contents(&mut self, ui: &mut Ui, view: View, status: Option<PlantStatus>) {
        ui.set_width(WIDTH);
        ui.spacing_mut().slider_width = 56.;

        // Say how far the model is. All states take up one line.
        ui.horizontal(|ui| match status {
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
        ui.horizontal(|ui| {
            for (name, quality) in PRESETS {
                ui.selectable_value(&mut self.quality, quality, name);
            }
            if self.preset() == "Custom" {
                ui.colored_label(LIME, "Custom");
            }
        });
        Grid::new("lodlets settings").num_columns(2).show(ui, |ui| {
            for Setting {
                label,
                help,
                range,
                value,
            } in SETTINGS
            {
                ui.label(label).on_hover_text(help);
                cubic_slider(ui, value(&mut self.quality), range).on_hover_text(help);
                ui.end_row();
            }
        });
        ui.checkbox(&mut self.paint, "Show detail levels")
            .on_hover_text(
                "Colour the plant by how it is drawn: triangles in orange, cubes in blue.",
            );
        ui.separator();

        // Imitate another distance, starting from that of the view.
        let Some(length) = self.length else { return };
        let own = distance(view, length);
        // The slider rounds what it shows, so small plants need more digits.
        let decimals = (2. - length.log10()).clamp(1., 4.) as usize;
        let range = DISTANCES.start() * length..=DISTANCES.end() * length;
        let mut chosen = self.distance.is_some();
        let label = "Override viewing distance";
        let help = "Look at a far view up close: the plant is drawn in the detail it has from this far away, while the camera stays where it is.";
        if ui
            .checkbox(&mut chosen, label)
            .on_hover_text(help)
            .changed()
        {
            self.distance = chosen.then(|| own.clamp(*range.start(), *range.end()));
        }
        match &mut self.distance {
            Some(metres) => {
                ui.spacing_mut().slider_width = WIDTH - 90.;
                let slider = Slider::new(metres, range).logarithmic(true).suffix(" m");
                ui.add(slider.max_decimals(decimals));
            }
            None => {
                ui.weak(format!(
                    "This view is like one from {own:.decimals$} m away"
                ));
            }
        }
    }
}

impl Editor {
    /// Brings the menu in line with the plant on screen. Call this once per
    /// frame, whatever is open.
    pub(super) fn follow_plant(&mut self, preview: &Preview) {
        let (recipe, shown) = (self.library.active().clone(), self.displayed().clone());
        self.lodlets.follow(&recipe, &shown, preview);
    }

    /// Whether the picture shows a plant drawn with LODlets, which has no
    /// colours per part, no wires and no part to isolate.
    pub(super) fn shows_lodlet(&self, preview: &Preview) -> bool {
        self.lodlets.open && preview.plant_status() == Some(PlantStatus::Drawn)
    }

    /// The button in the viewport's bar, and the menu below it while open. Shows
    /// nothing for a plant that LODlets can't draw.
    pub(super) fn lodlets_menu(&mut self, ui: &mut Ui, preview: &Preview) {
        if !self.lodlets.offered {
            return;
        }
        let button = ui
            .toggle_value(&mut self.lodlets.open, "LODlets")
            .on_hover_text("Show the plant as it is drawn in an Ecotope or Biome");
        if !self.lodlets.open {
            return;
        }

        // Egui's own menus close with any click outside them, or when another
        // opens. This one stays, and goes below those. It keeps to the right to
        // leave the plant in view.
        let corner = pos2(ui.max_rect().right(), button.rect.bottom() + 5.);
        Area::new(Id::new("lodlets menu"))
            .order(Order::Middle)
            .pivot(Align2::RIGHT_TOP)
            .fixed_pos(corner)
            .constrain(true)
            .show(ui.ctx(), |ui| {
                Frame::popup(ui.style()).show(ui, |ui| {
                    let status = preview.plant_status();
                    self.lodlets.contents(ui, self.view, status);
                });
            });
    }
}

#[cfg(test)]
mod tests;
