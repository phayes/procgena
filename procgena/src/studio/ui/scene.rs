//! The **Scene** menu in the viewport's bar: how the preview is lit and where
//! its camera stands. These settings are never saved with a recipe.
use super::*;
use std::f32::consts::PI;
use std::ops::RangeInclusive;

#[cfg(test)]
mod tests;

const LABEL: &str = "Scene";

/// The width for the names of settings, which lines up all sliders. It fits the
/// longest name.
const LABELS: f32 = 64.;

/// How far the camera can tilt, in radians above the horizon. It stays above
/// the ground of a Biome.
pub(super) fn tilts(biome: bool) -> RangeInclusive<f32> {
    if biome { 0.3..=1.54 } else { -1.5..=1.54 }
}

/// How far the camera can zoom, where 1 fits everything in view.
pub(super) fn zooms(biome: bool) -> RangeInclusive<f32> {
    if biome { View::BIOME_ZOOMS } else { 0.2..=12. }
}

/// The same direction as `angle`, from -π up to π.
fn wrapped(angle: f32) -> f32 {
    (angle + PI).rem_euclid(2. * PI) - PI
}

impl Editor {
    /// Adds the menu's button at the right-hand end of the bar, on a new row if
    /// this one is full. Call this last, in a layout that wraps.
    ///
    /// `shown` is the mode the picture is drawn in, which can differ from the
    /// chosen one.
    pub(super) fn scene_menu(&mut self, ui: &mut Ui, preview: &Preview, shown: Mode) {
        // Move the button to the end of its row.
        let text = WidgetText::from(LABEL).into_galley(
            ui,
            Some(TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Button,
        );
        let width = text.size().x + 2. * ui.spacing().button_padding.x;
        if ui.available_size_before_wrap().x < width {
            ui.end_row();
        }
        ui.add_space((ui.available_size_before_wrap().x - width).max(0.));
        let button = ui
            .button(LABEL)
            .on_hover_text("Lighting, backdrop and camera");

        // Keep the view and its LODlets controls visible together when
        // there is room over the inspector. Otherwise open below the bar.
        Popup::from_toggle_button_response(&button)
            .id(Id::new("scene menu"))
            .align(RectAlign::RIGHT_START)
            .align_alternatives(&[RectAlign::BOTTOM_END])
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| self.scene_settings(ui, preview, shown));
    }

    fn scene_settings(&mut self, ui: &mut Ui, preview: &Preview, shown: Mode) {
        ui.spacing_mut().slider_width = 130.;
        caption(ui, "Lighting");
        let view = &mut self.view;
        let grid = Grid::new("scene lighting").num_columns(2);
        grid.min_col_width(LABELS).show(ui, |ui| {
            ui.label("Sun angle");
            ui.add(
                Slider::new(&mut view.sun, -PI..=PI)
                    .custom_formatter(|v, _| format!("{:.0}°", v.to_degrees()))
                    .custom_parser(|s| {
                        let degrees = s.trim().trim_end_matches('°').parse::<f64>();
                        degrees.ok().map(f64::to_radians)
                    }),
            );
            ui.end_row();
            ui.label("Intensity");
            ui.add(Slider::new(&mut view.power, 0.0..=2.0));
            ui.end_row();
        });
        let backdrop = Checkbox::new(&mut view.paper, "Light backdrop");
        ui.add_enabled(shown != Mode::Beautiful, backdrop)
            .on_disabled_hover_text("The Default view shows the sky instead");
        ui.checkbox(&mut view.grid, "Ground grid");
        self.lodlets.lighting(ui, *view);
        ui.separator();

        caption(ui, "Camera");
        self.camera_settings(ui, preview);
        ui.separator();

        if ui
            .button("Reset scene")
            .on_hover_text("Restore the usual lighting, backdrop, grid and camera")
            .clicked()
        {
            self.lodlets.reset_lighting();
            let defaults = View::default();
            self.view = View {
                yaw: defaults.yaw,
                pitch: self.usual_pitch(),
                zoom: defaults.zoom,
                pan: defaults.pan,
                sun: defaults.sun,
                power: defaults.power,
                paper: defaults.paper,
                grid: defaults.grid,
                ..self.view
            };
        }
    }

    /// Sliders that move the camera as dragging and scrolling in the picture do.
    fn camera_settings(&mut self, ui: &mut Ui, preview: &Preview) {
        let biome = self.library.current().current.kind == crate::recipes::BIOME;
        let view = &mut self.view;
        // Orbiting in the picture can take the angle past a full turn.
        let mut yaw = wrapped(view.yaw);
        let mut zoom = view.zoom;
        let grid = Grid::new("scene camera").num_columns(2);
        grid.min_col_width(LABELS).show(ui, |ui| {
            ui.label("Orbit");
            let orbit = ui.add(Slider::new(&mut yaw, -PI..=PI).show_value(false));
            ui.end_row();
            ui.label("Elevation");
            let tilt = Slider::new(&mut view.pitch, tilts(biome)).show_value(false);
            let tilt = ui.add(tilt.clamping(SliderClamping::Edits));
            ui.end_row();
            if orbit.changed() {
                view.yaw = yaw;
                self.rotating = false;
            }
            // Turn a Biome around the ground in the middle of the picture.
            if (orbit.changed() || tilt.changed())
                && biome
                && let Some(pivot) = preview.pivot()
            {
                view.centre_on(pivot);
            }

            ui.label("Zoom");
            let slider = Slider::new(&mut zoom, zooms(biome))
                .clamping(SliderClamping::Edits)
                .logarithmic(true)
                .max_decimals(2);
            if ui.add(slider).changed() {
                if biome {
                    view.zoom_at(zoom / view.zoom, [0., 0.]);
                } else {
                    view.zoom = zoom;
                }
            }
            ui.end_row();
        });
    }
}
