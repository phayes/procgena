use super::*;
use procgena_world::{FieldValues, RegionBiome};

/// Map data for one cover region.
pub(super) struct Cell {
    /// Key of the region's Biome recipe.
    key: String,
    name: String,
    fields: FieldValues,
    /// Region centre in world coordinates, in metres.
    middle: DVec2,
}

impl Cell {
    /// Pairs the region centre `middle` with the selected Biome `choice`.
    pub(super) fn new(choice: &RegionBiome<'_>, middle: DVec2) -> Self {
        Self {
            middle,
            key: choice.recipe.key.to_string(),
            name: choice.recipe.name.to_string(),
            fields: choice.fields,
        }
    }
}

pub(super) struct Map {
    centre: DVec2,
    across: f64,
    cover: super::cover::Cover,
    /// Number of region centres in view.
    pub(super) count: usize,
}
impl Default for Map {
    fn default() -> Self {
        Self {
            centre: DVec2::ZERO,
            across: 19.,
            cover: Default::default(),
            count: 0,
        }
    }
}

fn ramp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0., 1.);
    let f = |x: u8, y: u8| (x as f32 * (1. - t) + y as f32 * t) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

pub(super) fn shade(layer: Layer, cell: &Cell) -> Color32 {
    let fields = cell.fields;
    let sea = colour("deep_ocean");
    let sand = colour("dunes");
    match layer {
        Layer::Biomes => colour(&cell.key),
        Layer::Elevation if fields.elevation < 0. => {
            ramp(colour("shallow_ocean"), sea, -fields.elevation / 150.)
        }
        Layer::Elevation => ramp(
            colour("rolling_hills"),
            Color32::WHITE,
            fields.elevation / 180.,
        ),
        Layer::Ruggedness => ramp(sea, sand, 0.5 + fields.ruggedness * 0.43),
        Layer::Moisture => ramp(sand, colour("shallow_ocean"), 0.5 + fields.moisture * 0.43),
    }
}

impl Map {
    pub(super) fn clear(&mut self) {
        self.cover.clear();
        self.count = 0;
    }
    pub(super) fn fit(&mut self) {
        self.centre = DVec2::ZERO;
        self.across = 19.;
    }
    pub(super) fn pending(&self) -> bool {
        self.cover.pending()
    }

    /// Draws the cover map and returns the clicked region, if any.
    /// Cover borders can differ from ground borders.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        world: Arc<World>,
        layer: Layer,
        selected: Option<RegionId>,
        hide_edges: bool,
        valid: bool,
    ) -> Option<RegionId> {
        let (rect, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), (ui.available_height() - 45.).max(80.)),
            Sense::click_and_drag(),
        );
        let p = ui.painter_at(rect);
        let size = world.options().regions.size;
        let mut metres = size * self.across / f64::from(rect.width().max(rect.height()).max(1.));
        let delta = |v: Vec2| DVec2::new(v.x.into(), v.y.into());
        if response.dragged() {
            self.centre -= delta(response.drag_delta()) * metres;
        }
        if let Some(at) = response.hover_pos() {
            let zoom = ui.input(|i| (i.smooth_scroll_delta.y * 0.0035).exp() * i.zoom_delta());
            let old = self.across;
            self.across = (self.across / f64::from(zoom)).clamp(2., 46.);
            let new = metres * self.across / old;
            self.centre += delta(at - rect.center()) * (metres - new);
            metres = new;
        }
        // Mark pinned regions on the map.
        let span = delta(rect.size()) * metres;
        let look = super::cover::Look {
            layer,
            plain: hide_edges,
            selected: selected.map(RegionKey::from_id),
        };
        self.cover.poll(ui.ctx());
        let lo = self.centre - span * 0.5;
        let ready = self.cover.show(&p, rect, &world, [lo, span], look);
        for &pin in self.cover.pins().iter().filter(|_| ready) {
            let v = (pin - self.centre) / metres;
            let point = rect.center() + vec2(v.x as f32, v.y as f32);
            p.circle_filled(point, 6., INK);
            p.circle_filled(point, 3.5, LIME);
        }

        // Look up clicks on the displayed cover map.
        let mut clicked = None;
        if ready
            && valid
            && response.clicked()
            && let Some(at) = response.interact_pointer_pos()
        {
            let at = self.centre + delta(at - rect.center()) * metres;
            clicked = self.cover.region_at(at);
        }

        // Count visible region centres by Biome.
        let mut counts = BTreeMap::new();
        self.count = 0;
        let in_view = |cell: &&Cell| {
            let at = cell.middle - lo;
            ready && at.cmpge(DVec2::ZERO).all() && at.cmplt(span).all()
        };
        for cell in self.cover.cells().filter(in_view) {
            counts
                .entry(cell.key.as_str())
                .or_insert((cell.name.as_str(), 0usize))
                .1 += 1;
            self.count += 1;
        }
        let legend = match layer {
            Layer::Biomes => counts
                .iter()
                .map(|(&key, &(name, n))| {
                    (
                        colour(key),
                        format!("{}   {:.1}%", name, 100. * n as f32 / self.count as f32),
                    )
                })
                .collect::<Vec<_>>(),
            Layer::Elevation => vec![
                (colour("shallow_ocean"), "Below 0 m".into()),
                (colour("rolling_hills"), "0 m".into()),
                (Color32::WHITE, "180 m+".into()),
            ],
            Layer::Ruggedness => vec![
                (colour("deep_ocean"), "Smooth".into()),
                (colour("dunes"), "Rugged".into()),
            ],
            Layer::Moisture => vec![
                (colour("dunes"), "Dry".into()),
                (colour("shallow_ocean"), "Wet".into()),
            ],
        };
        let corner = rect.left_top() + vec2(12., 12.);
        if !legend.is_empty() {
            p.rect_filled(
                Rect::from_min_size(corner, vec2(183., 14. + legend.len() as f32 * 21.)),
                6.,
                Color32::from_rgba_unmultiplied(17, 25, 30, 224),
            );
            for (i, (c, title)) in legend.iter().enumerate() {
                let at = corner + vec2(16., 18. + 21. * i as f32);
                p.circle_filled(at, 5., *c);
                p.text(
                    at + vec2(12., 0.),
                    Align2::LEFT_CENTER,
                    title,
                    FontId::proportional(13.),
                    TEXT,
                );
            }
        }
        let distance = [
            100., 200., 500., 1000., 2000., 5000., 10000., 20000., 50000., 100000., 200000.,
            500000.,
        ]
        .into_iter()
        .rfind(|&d| d <= metres * 130.)
        .unwrap_or(100.);
        let width = (distance / metres) as f32;
        let a = rect.right_bottom() - vec2(width + 18., 18.);
        p.rect_filled(
            Rect::from_min_size(a - vec2(9., 27.), vec2(width + 18., 35.)),
            4.,
            INK,
        );
        p.line_segment([a, a + vec2(width, 0.)], Stroke::new(2., TEXT));
        p.text(
            a + vec2(width / 2., -14.),
            Align2::CENTER_CENTER,
            format!("{} km", distance / 1000.),
            FontId::proportional(12.),
            TEXT,
        );
        if response.double_clicked() {
            self.fit();
        }
        response.on_hover_cursor(CursorIcon::Grab);
        ui.horizontal(|ui| {
            if ui.button("Fit").clicked() {
                self.fit();
            }
            if ui.button("−").clicked() {
                self.across = (self.across * 1.3).min(46.);
            }
            if ui.button("+").clicked() {
                self.across = (self.across / 1.3).max(2.);
            }
            ui.weak(format!(
                "{:.1} km wide",
                metres * rect.width() as f64 / 1000.
            ));
            if ui.available_width() > 275. {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.weak("Click to inspect   ·   Drag to pan   ·   Scroll to zoom");
                });
            }
        });
        clicked
    }
}
