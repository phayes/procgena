use super::*;
use procgena_world::FieldValues;
use std::thread::JoinHandle;

#[derive(Clone, Copy)]
struct Bounds {
    lo: IVec2,
    hi: IVec2,
}

impl Bounds {
    /// Holds every region seen in a view of `world` that is `span` metres
    /// across, around `centre`.
    fn around(world: &World, centre: DVec2, span: DVec2) -> Self {
        // Follow the warp, which moves where each region lies on the ground,
        // over a grid of points, with room for what it does between them.
        let warp = world.terrain().warp();
        let (mut lo, mut hi) = (DVec2::INFINITY, DVec2::NEG_INFINITY);
        for k in 0..9 * 9 {
            let across = DVec2::new(f64::from(k % 9), f64::from(k / 9)) / 8. - 0.5;
            let p = centre + span * across;
            let q = p + warp.displacement(p);
            (lo, hi) = (lo.min(q), hi.max(q));
        }
        let room = warp.amplitude().min(span.max_element() * 0.5);
        let size = world.options().regions.size;
        let step = DVec2::new(size, size * 3_f64.sqrt() / 2.);
        Self {
            lo: ((lo - room) / step).floor().as_ivec2() - IVec2::splat(2),
            hi: ((hi + room) / step).ceil().as_ivec2() + IVec2::splat(2),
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
    /// The middle of the region on the ground.
    middle: DVec2,
    key: String,
    name: String,
    pinned: bool,
    fields: FieldValues,
    outline: Vec<DVec2>,
    /// The triangles that fill the outline, for a region too bent to fill
    /// with a fan of triangles from its middle.
    fill: Option<Vec<[u32; 3]>>,
}

/// Whether a fan of triangles from `middle` fills `outline` without folding
/// over itself.
fn fans(outline: &[DVec2], middle: DVec2) -> bool {
    let next = outline.iter().cycle().skip(1);
    outline
        .iter()
        .zip(next)
        .all(|(&a, &b)| (a - middle).perp_dot(b - middle) > 0.)
}

/// Triangles that fill the closed loop `outline`, as indices of its points,
/// by cutting off one convex corner at a time. A loop that crosses itself
/// may be left partly unfilled.
fn triangles(outline: &[DVec2]) -> Vec<[u32; 3]> {
    let at = |i: u32| outline[i as usize];
    let mut left: Vec<u32> = (0..outline.len() as u32).collect();
    let mut found = Vec::with_capacity(outline.len());
    while left.len() > 2 {
        // A corner can go if no other point lies in its triangle.
        let n = left.len();
        let corner = (0..n).find(|&i| {
            let ears = [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
            let [a, b, c] = ears.map(at);
            (b - a).perp_dot(c - b) >= 0.
                && !left.iter().filter(|j| !ears.contains(j)).any(|&j| {
                    let p = at(j);
                    let sides = [(a, b), (b, c), (c, a)];
                    sides.iter().all(|&(s, t)| (t - s).perp_dot(p - s) > 0.)
                })
        });
        let Some(i) = corner else { break };
        found.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
        left.remove(i);
    }
    found
}

/// How far apart to place border points on a map where a pixel covers
/// `metres`: close enough to show each bend, no closer than can be seen.
fn detail(world: &World, metres: f64) -> f64 {
    let regions = &world.options().regions;
    (metres * 3.)
        .max(regions.warp.wavelength / 16.)
        .min(regions.size / 8.)
}

struct Patch {
    world: Arc<World>,
    bounds: Bounds,
    /// How far apart the outlines' points are, in metres.
    spacing: f64,
    cells: Vec<Cell>,
}

impl Patch {
    fn build(world: Arc<World>, bounds: Bounds, spacing: f64) -> Self {
        // Every region's Biome in one batch.
        let ids: Vec<_> = bounds.keys().map(RegionKey::id).collect();
        let choices = world.biomes(&ids);
        let cells = choices
            .iter()
            .filter_map(|b| {
                let sides = world.terrain().outline(b.region, spacing)?;

                // Each side starts where the one before it ends.
                let outline: Vec<DVec2> = sides
                    .iter()
                    .flat_map(|side| &side.line[..side.line.len() - 1])
                    .copied()
                    .collect();
                let middle = world.terrain().middle(b.region);
                Some(Cell {
                    id: b.region,
                    middle,
                    fill: (!fans(&outline, middle)).then(|| triangles(&outline)),
                    key: b.recipe.key.to_string(),
                    name: b.recipe.name.to_string(),
                    pinned: b.pinned,
                    fields: b.fields,
                    outline,
                })
            })
            .collect();
        Self {
            world,
            bounds,
            spacing,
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
    /// Keeps a patch of `world` over `bounds`, with border points about
    /// `spacing` metres apart. Returns whether there is one to show, which
    /// can be coarser than asked while a finer one is built.
    fn update(&mut self, ctx: &Context, world: &Arc<World>, bounds: Bounds, spacing: f64) -> bool {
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
        let sharp = self
            .patch
            .as_ref()
            .is_some_and(|p| p.spacing <= 2. * spacing);
        if !(ready && sharp) && self.worker.is_none() {
            let world = world.clone();
            self.worker = Some(std::thread::spawn(move || {
                Patch::build(world, bounds.padded(2), spacing)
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
        let bounds = Bounds::around(&world, self.centre, delta(rect.size()) * metres);
        let ready = self.update(ui.ctx(), &world, bounds, detail(&world, metres));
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
                let centre = pos(cell.middle);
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
                let start = mesh.vertices.len() as u32;
                if let Some(triangles) = &cell.fill {
                    // These triangles name every point of the outline.
                    points.extend(cell.outline.iter().map(|&v| pos(v)));
                    for &q in &points {
                        mesh.colored_vertex(q, fill);
                    }
                    for t in triangles {
                        let [a, b, c] = t.map(|j| start + j);
                        mesh.add_triangle(a, b, c);
                    }
                } else {
                    // A fan from the middle, skipping points too close to
                    // tell apart.
                    for &v in &cell.outline {
                        let pt = pos(v);
                        if points.last().is_none_or(|q: &Pos2| q.distance_sq(pt) > 0.8) {
                            points.push(pt);
                        }
                    }
                    mesh.colored_vertex(centre, fill);
                    let n = points.len() as u32;
                    for (j, &q) in points.iter().enumerate() {
                        mesh.colored_vertex(q, fill);
                        let j = j as u32;
                        mesh.add_triangle(start, start + 1 + j, start + 1 + (j + 1) % n);
                    }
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
        let large = world(&library.resolve::<WorldRecipe>("real_life").unwrap());

        // Regions so uneven and bent that some can't be filled by a fan.
        let mut uneven = library.resolve::<WorldRecipe>("medium_small").unwrap();
        let options = &mut Arc::make_mut(&mut uneven).world;
        options.seed = 1;
        let regions = &mut options.regions;
        regions.jitter = 0.8;
        regions.warp.amplitude = 60.;
        regions.warp.wavelength = 400.;
        let uneven = world(&uneven);
        let mut bent = 0;
        for world in [old.clone(), new.clone(), large, uneven] {
            // As drawn zoomed right in, where a pixel is this many metres.
            let pixel = world.options().regions.size * 2. / 1000.;
            let patch = Patch::build(world.clone(), bounds, detail(&world, pixel));
            assert_eq!(patch.cells.len(), 25);
            assert!(!patch.matches(&world, bounds.padded(1)));
            for c in &patch.cells {
                assert_eq!(world.region_at(c.middle), c.id);
                assert_eq!(world.biome_at(c.middle).recipe.key, c.key);

                // Clicks change region where the outline is drawn: two
                // pixels either side of the middle of each drawn line.
                let next = |i: usize| c.outline[(i + 1) % c.outline.len()];
                for (i, &p) in c.outline.iter().enumerate() {
                    let across = (next(i) - p).normalize().perp() * 2. * pixel;
                    let middle = p.midpoint(next(i));
                    let beside =
                        [middle + across, middle - across].map(|q| world.region_at(q) == c.id);
                    assert_ne!(beside[0], beside[1], "{:?} at {middle}", c.id);
                }

                // The triangles cover the outline once: none is turned
                // over, and their areas add up to its own.
                let Some(fill) = &c.fill else { continue };
                bent += 1;
                let area: f64 = (0..c.outline.len())
                    .map(|i| c.outline[i].perp_dot(next(i)))
                    .sum();
                let filled: f64 = fill
                    .iter()
                    .map(|t| {
                        let [a, b, c] = t.map(|j| c.outline[j as usize]);
                        let twice = (b - a).perp_dot(c - a);
                        assert!(twice >= 0.);
                        twice
                    })
                    .sum();
                assert!((filled - area).abs() < 1e-6 * area, "{filled} of {area}");
            }
        }
        assert!(bent > 0);
        let stale = Patch::build(old, bounds, 100.);
        assert!(!stale.matches(&new, bounds));
    }

    #[test]
    fn every_region_in_view_is_in_the_patch_however_far_the_warp_moves_it() {
        let library = crate::recipes::builtin_library();
        let biomes = BiomeRecipe::built_in(&library).unwrap();
        for (amplitude, wavelength) in [(50., 400.), (200., 1600.), (100_000., 600_000.)] {
            let mut recipe = library.resolve::<WorldRecipe>("headlands").unwrap();
            let warp = &mut Arc::make_mut(&mut recipe).world.regions.warp;
            (warp.amplitude, warp.wavelength) = (amplitude, wavelength);
            let world = World::with_biomes(recipe.world.clone(), biomes.clone()).unwrap();
            for centre in [DVec2::ZERO, DVec2::new(100_000., 0.)] {
                for across in [4000., 80_000.] {
                    let span = DVec2::new(across, across * 0.6);
                    let bounds = Bounds::around(&world, centre, span);
                    for k in 0..50 * 50 {
                        let at = DVec2::new(f64::from(k % 50), f64::from(k / 50)) / 49. - 0.5;
                        let RegionKey(key) =
                            RegionKey::from_id(world.region_at(centre + span * at));
                        assert!(
                            key.cmpge(bounds.lo).all() && key.cmple(bounds.hi).all(),
                            "{key} is outside the patch at amplitude {amplitude}"
                        );
                    }
                }
            }
        }
    }
}
