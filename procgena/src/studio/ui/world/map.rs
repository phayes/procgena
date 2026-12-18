use super::*;
use procgena_world::FieldValues;
use std::{collections::HashMap, thread::JoinHandle};

#[derive(Clone, Copy)]
struct Bounds {
    lo: IVec2,
    hi: IVec2,
}

impl Bounds {
    fn around(centre: DVec2, span: DVec2, size: f64) -> Self {
        let step = DVec2::new(size, size * 3_f64.sqrt() / 2.);
        Self {
            lo: ((centre - span * 0.5) / step).floor().as_ivec2() - IVec2::splat(2),
            hi: ((centre + span * 0.5) / step).ceil().as_ivec2() + IVec2::splat(2),
        }
    }
    fn padded(self, n: i32) -> Self {
        Self {
            lo: self.lo - IVec2::splat(n),
            hi: self.hi + IVec2::splat(n),
        }
    }
    fn covers(self, other: Self) -> bool {
        self.lo.cmple(other.lo).all() && self.hi.cmpge(other.hi).all()
    }
    fn keys(self) -> impl Iterator<Item = RegionKey> {
        (self.lo.y..=self.hi.y)
            .flat_map(move |z| (self.lo.x..=self.hi.x).map(move |x| RegionKey(IVec2::new(x, z))))
    }
}

struct Cell {
    id: RegionId,
    site: DVec2,
    key: String,
    name: String,
    pinned: bool,
    fields: FieldValues,
    outline: Vec<DVec2>,
}

struct Patch {
    world: Arc<World>,
    bounds: Bounds,
    cells: Vec<Cell>,
}

impl Patch {
    fn build(world: Arc<World>, bounds: Bounds) -> Self {
        // One extra ring supplies both ends of every edge. Reuse the batch
        // when the graph asks whether to warp it, including at the rim.
        let ids: Vec<_> = bounds.padded(1).keys().map(RegionKey::id).collect();
        let choices = world.biomes(&ids);
        let by_id: HashMap<_, _> = choices.iter().map(|b| (b.region, b)).collect();
        let mut graph = world.terrain().graph().clone();
        if world.options().biome_selection.is_some() {
            let keys: HashMap<_, _> = choices
                .iter()
                .map(|b| (b.region, b.recipe.key.clone()))
                .collect();
            graph = graph.with_edge_policy(Arc::new(move |a: RegionId, b: RegionId| {
                keys[&a] != keys[&b]
            }));
        }
        let cells = graph
            .regions(bounds.keys())
            .map(|region| {
                let id = region.id;
                let b = by_id[&id];
                let Boundary::Polygon(outline) = region.boundary else {
                    unreachable!("finite World region")
                };
                Cell {
                    id,
                    site: graph.site(RegionKey::from_id(id)),
                    key: b.recipe.key.to_string(),
                    name: b.recipe.name.to_string(),
                    pinned: b.pinned,
                    fields: b.fields,
                    outline,
                }
            })
            .collect();
        Self {
            world,
            bounds,
            cells,
        }
    }

    fn matches(&self, world: &Arc<World>, bounds: Bounds) -> bool {
        Arc::ptr_eq(world, &self.world) && self.bounds.covers(bounds)
    }
}

pub(super) struct Map {
    centre: DVec2,
    across: f64,
    patch: Option<Patch>,
    worker: Option<JoinHandle<Patch>>,
    pub(super) count: usize,
}
impl Default for Map {
    fn default() -> Self {
        Self {
            centre: DVec2::ZERO,
            across: 19.,
            patch: None,
            worker: None,
            count: 0,
        }
    }
}

fn ramp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0., 1.);
    let f = |x: u8, y: u8| (x as f32 * (1. - t) + y as f32 * t) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

fn shade(layer: Layer, cell: &Cell) -> Color32 {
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
        self.patch = None;
        self.count = 0;
    }
    pub(super) fn fit(&mut self) {
        self.centre = DVec2::ZERO;
        self.across = 19.;
    }
    pub(super) fn pending(&self) -> bool {
        self.worker.is_some()
    }
    fn update(&mut self, ctx: &Context, world: &Arc<World>, bounds: Bounds) -> bool {
        if self.worker.as_ref().is_some_and(|w| w.is_finished()) {
            let result = self
                .worker
                .take()
                .unwrap()
                .join()
                .expect("World preview worker");
            if result.matches(world, bounds) {
                self.patch = Some(result);
            }
        }
        let ready = self
            .patch
            .as_ref()
            .is_some_and(|p| p.matches(world, bounds));
        if !ready && self.worker.is_none() {
            let world = world.clone();
            self.worker = Some(std::thread::spawn(move || {
                Patch::build(world, bounds.padded(2))
            }));
        }
        if self.worker.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
        ready
    }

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
        let bounds = Bounds::around(self.centre, delta(rect.size()) * metres, size);
        let ready = self.update(ui.ctx(), &world, bounds);
        let pos = |a: DVec2| {
            let v = (a - self.centre) / metres;
            rect.center() + vec2(v.x as f32, v.y as f32)
        };
        let mut clicked = None;
        let mut counts = BTreeMap::new();
        self.count = 0;
        if let Some(patch) = &self.patch {
            let mut mesh = egui::Mesh::default();
            let mut strokes = Vec::new();
            let mut marks = Vec::new();
            let mut highlight = None;
            for cell in &patch.cells {
                let centre = pos(cell.site);
                if !rect
                    .expand((patch.world.options().regions.size * 1.8 / metres) as f32)
                    .contains(centre)
                {
                    continue;
                }
                if rect.contains(centre) {
                    counts
                        .entry(cell.key.as_str())
                        .or_insert((cell.name.as_str(), 0usize))
                        .1 += 1;
                    self.count += 1;
                }
                let fill = shade(layer, cell);
                let mut points = Vec::with_capacity(cell.outline.len());
                for &v in &cell.outline {
                    let pt = pos(v);
                    if points.last().is_none_or(|q: &Pos2| q.distance_sq(pt) > 0.8) {
                        points.push(pt);
                    }
                }
                let start = mesh.vertices.len() as u32;
                mesh.colored_vertex(centre, fill);
                let n = points.len() as u32;
                for (j, &q) in points.iter().enumerate() {
                    mesh.colored_vertex(q, fill);
                    let j = j as u32;
                    mesh.add_triangle(start, start + 1 + j, start + 1 + (j + 1) % n);
                }
                if cell.pinned {
                    marks.push(centre);
                }
                if Some(cell.id) == selected {
                    highlight = Some(points);
                } else if !hide_edges {
                    strokes.push(Shape::closed_line(
                        points,
                        Stroke::new(0.8, Color32::from_black_alpha(62)),
                    ));
                }
            }
            p.add(Shape::mesh(mesh));
            p.extend(strokes);
            if let Some(points) = highlight {
                p.add(Shape::closed_line(points.clone(), Stroke::new(5., INK)));
                p.add(Shape::closed_line(points, Stroke::new(2.5, Color32::WHITE)));
            }
            for point in marks {
                p.circle_filled(point, 6., INK);
                p.circle_filled(point, 3.5, LIME);
            }
            if ready
                && valid
                && response.clicked()
                && let Some(pt) = response.interact_pointer_pos()
            {
                clicked = Some(world.region_at(self.centre + delta(pt - rect.center()) * metres));
            }
        }
        if !ready {
            p.rect_filled(rect, 0., Color32::from_black_alpha(80));
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Updating regions…",
                FontId::proportional(17.),
                TEXT,
            );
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

#[cfg(test)]
mod tests {
    use super::*;
    use procgena_world::WorldRecipe;

    #[test]
    fn preview_matches_real_world_borders_and_rejects_obsolete_results() {
        let bounds = Bounds {
            lo: IVec2::splat(-2),
            hi: IVec2::splat(2),
        };
        let library = crate::recipes::builtin_library();
        let biomes = BiomeRecipe::built_in(&library).unwrap();
        let world = |recipe: &WorldRecipe| {
            Arc::new(World::with_biomes(recipe.world.clone(), biomes.clone()).unwrap())
        };
        let old = world(&library.resolve::<WorldRecipe>("medium_small").unwrap());
        let new = world(&library.resolve::<WorldRecipe>("headlands").unwrap());
        for world in [old.clone(), new.clone()] {
            let patch = Patch::build(world.clone(), bounds);
            assert_eq!(patch.cells.len(), 25);
            assert!(!patch.matches(&world, bounds.padded(1)));
            for c in &patch.cells {
                assert_eq!(world.biome_at(c.site).recipe.key, c.key);
                assert_eq!(
                    world.terrain().region(c.id).boundary,
                    Boundary::Polygon(c.outline.clone())
                );
            }
        }
        let stale = Patch::build(old, bounds);
        assert!(!stale.matches(&new, bounds));
    }
}
