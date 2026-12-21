//! Region and all its refinements use one fixed world-to-camera transform.
//! Only the density of samples and the visible working set change.
use super::render::View;
use glam::{DVec2, Vec2, Vec3};
use procgena_biome::{
    Biome, EcotopePlacement, PlacementArea, PlacementInput, SurveyCoverage, SurveyGrid,
};
use procgena_core::{Ground, GroundSample};
use procgena_gpu::Specimen;
#[cfg(test)]
use procgena_terrain::SampleDetail;
use procgena_terrain::{Boundary, Labels, RegionGraph, Terrain};
use std::sync::Arc;

pub(crate) fn rule_colour(index: usize) -> [u8; 3] {
    const COLOURS: [[u8; 3]; 8] = [
        [224, 185, 92],
        [60, 148, 100],
        [179, 146, 212],
        [224, 119, 91],
        [89, 172, 195],
        [158, 190, 91],
        [194, 127, 150],
        [103, 138, 214],
    ];
    COLOURS[index % COLOURS.len()]
}

fn linear(rgb: [u8; 3]) -> Vec3 {
    Vec3::from_array(rgb.map(|v| (f32::from(v) / 255.).powf(2.2)))
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(super) struct Window {
    level: u8,
    offset: glam::IVec2,
}

impl Window {
    /// Creates a window centred `offset` steps from the region centre along x and z.
    /// Level 0 spans the region. Each level halves the width, and each step is one eighth
    /// of the resulting window width.
    #[cfg(test)]
    pub fn at(level: u8, offset: glam::IVec2) -> Self {
        Self { level, offset }
    }

    pub fn covers(self, other: Self) -> bool {
        if self.level > other.level {
            return false;
        }
        // Offsets are in eighths of the window width.
        let ratio = 1_i32 << (other.level - self.level);
        (other.offset - self.offset * ratio).abs().max_element() <= 4 * ratio - 3
    }
}

pub(super) struct Region {
    pub placement: Arc<procgena_biome::PlacementRegion>,
    pub recipe: Specimen,
    overview: Samples,
    pub km2: f64,
    pub span: f64,
    pub centre: DVec2,
    pub origin: f32,
}

impl Region {
    pub fn anchor(&self) -> Vec3 {
        Vec3::new(self.centre.x as f32, self.origin, self.centre.y as f32)
    }

    pub fn terrain(&self) -> &Terrain {
        self.placement.terrain()
    }

    /// Intersection of an orthographic view ray and the terrain. Coordinates
    /// are fractions of the region span, the frame `shaders/camera.wesl` uses.
    pub fn hit(&self, view: View, screen: Vec2) -> Vec3 {
        self.hit_on(view, screen, |p| self.sample_overview(p).height)
    }

    // Ray probes can leave the window, and even the region. Extend the
    // last row of the published overview until the ray is back inside.
    fn sample_overview(&self, p: DVec2) -> GroundSample {
        let uv = ((p - self.centre) / self.span + 0.5).clamp(DVec2::ZERO, DVec2::ONE);
        interpolate(&self.overview.points, triangle(uv, self.overview.n))
    }

    fn hit_on(&self, view: View, screen: Vec2, height: impl Fn(DVec2) -> f32) -> Vec3 {
        let [right, up, eye] = view.axes();
        let d = (screen - Vec2::from_array(view.pan)) * (0.72 / view.zoom);
        let start = right * d.x - up * d.y;
        let mut lo = -1.5;
        let mut hi = 1.5;
        for _ in 0..23 {
            let mid = (lo + hi) * 0.5;
            let p = start + eye * mid;
            let world = self.centre + DVec2::new(p.x.into(), p.z.into()) * self.span;
            if p.y * self.span as f32 + self.origin > height(world) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        start + eye * ((lo + hi) * 0.5)
    }

    /// Round outward to a cached power-of-two window. Overscan accounts
    /// for the canopy and leaves room for panning between refinements.
    pub fn window(&self, view: View, size: [u32; 2]) -> Window {
        if view.zoom < 3. {
            return Window::default();
        }
        let extent = Vec2::new(size[0] as f32, size[1] as f32) / size[0].min(size[1]).max(1) as f32;
        let mut lo = Vec2::splat(f32::INFINITY);
        let mut hi = -lo;
        for x in [-1., 0., 1.] {
            for y in [-1., 0., 1.] {
                let pos = self.hit(view, extent * Vec2::new(x, y));
                let xz = Vec2::new(pos.x, pos.z);
                lo = lo.min(xz);
                hi = hi.max(xz);
            }
        }
        let margin = (10. / view.pitch.tan().max(0.2) + 4.) / self.span as f32;
        let required = (hi - lo).max_element() * 1.35 + 2. * margin;
        let level = (-required.log2()).floor().clamp(0., 10.) as u8;
        if level == 0 {
            return Window::default();
        }
        let scale = (1 << level) as f32;
        let centre = ((lo + hi) * 0.5).clamp(Vec2::splat(-0.5), Vec2::splat(0.5));
        Window {
            level,
            offset: (centre * scale * 8.).round().as_ivec2(),
        }
    }
}

/// The terrain portion of a survey is independent of all Ecotope edits.
#[derive(Clone)]
struct Samples {
    n: usize,
    grid: SurveyGrid,
    labels: Arc<[Labels]>,
    points: Arc<[GroundSample]>,
    #[cfg(test)]
    inside: Arc<[bool]>,
}

/// Placement samples and material weights only. The Terrain cache owns
/// the geometry independently of this window and of all Ecotope edits.
pub(super) struct Survey {
    pub region: Arc<Region>,
    pub window: Window,
    n: usize,
    pub span: f64,
    pub centre: DVec2,
    labels: Arc<[Labels]>,
    coverage: SurveyCoverage,
    ground: Vec<Vec3>,
    points: Arc<[GroundSample]>,
    #[cfg(test)]
    inside: Arc<[bool]>,
}

impl Region {
    pub fn new(biome: &Biome, seed: u32) -> Result<Arc<Region>, String> {
        Self::with_detail(biome, seed, false)
    }

    pub fn with_detail(biome: &Biome, seed: u32, thumbnail: bool) -> Result<Arc<Region>, String> {
        let graph = RegionGraph::new(Default::default(), seed).map_err(|e| e.to_string())?;
        let mut region = graph.region(graph.region_at(DVec2::ZERO));
        // The standalone region has the real outline but no neighbours to
        // negotiate a terrain profile with.
        for edge in &mut region.edges {
            edge.neighbor = None;
        }
        for corner in &mut region.corners {
            corner.incident.retain(|id| *id == region.id);
        }
        let Boundary::Polygon(outline) = &region.boundary else {
            return Err("Expected bounded region".into());
        };
        let km2 = super::terrain::area_km2(outline);
        let lo = outline.iter().copied().reduce(DVec2::min).unwrap();
        let hi = outline.iter().copied().reduce(DVec2::max).unwrap();
        let centre = (lo + hi) * 0.5;
        let span = (hi - lo).max_element() * 1.015;
        let options = biome.terrain_options(seed);
        let recipe = Specimen {
            kind: crate::recipes::TERRAIN,
            value: Arc::new(procgena_core::recipe::to_value(&options)),
        };
        let terrain = biome.build(seed, region, &[]).map_err(|e| e.to_string())?;
        // Derive the camera anchor from the same GPU samples that will
        // be used for placement, picking and the first terrain upload.
        let n = intervals(span, thumbnail);
        let overview = Samples::read(&terrain, centre, span, n, None)?;
        let origin = overview.points[overview.points.len() / 2].height;
        let extent = PlacementArea::new(centre, Vec2::splat(span as f32));
        Ok(Arc::new(Region {
            placement: Arc::new(procgena_biome::PlacementRegion::new(terrain, extent)),
            recipe,
            overview,
            km2,
            span,
            centre,
            origin,
        }))
    }
}
fn intervals(span: f64, thumbnail: bool) -> usize {
    if thumbnail {
        40
    } else if span < 90. {
        128
    } else {
        192
    }
}

impl Samples {
    fn read(
        terrain: &Terrain,
        centre: DVec2,
        span: f64,
        n: usize,
        overlap: Option<(&Survey, glam::IVec2)>,
    ) -> Result<Self, String> {
        let stride = n + 1;
        let grid = if let Some((old, delta)) = overlap {
            old.coverage.grid().pan(terrain, centre, delta)?
        } else {
            SurveyGrid::sample(terrain, centre, span, stride as u32)?
        };
        let samples = grid.read()?;
        let mut points = Vec::with_capacity(stride * stride);
        let mut labels = Vec::with_capacity(stride * stride);
        #[cfg(test)]
        let mut inside = Vec::with_capacity(stride * stride);
        for z in 0..stride {
            let mut x = 0;
            while x < stride {
                if let Some((old, delta)) = overlap {
                    let col = x as i32 + delta.x;
                    let row = z as i32 + delta.y;
                    if (0..stride as i32).contains(&col) && (0..stride as i32).contains(&row) {
                        let start = row as usize * stride + col as usize;
                        let len = stride - x.max(col as usize);
                        let run = start..start + len;
                        points.extend_from_slice(&old.points[run.clone()]);
                        labels.extend_from_slice(&old.labels[run.clone()]);
                        #[cfg(test)]
                        inside.extend_from_slice(&old.inside[run]);
                        x += len;
                        continue;
                    }
                }
                let sample = samples[z * stride + x];
                labels.push(sample.labels());
                #[cfg(test)]
                {
                    let pos = centre + (DVec2::new(x as f64, z as f64) / n as f64 - 0.5) * span;
                    inside.push(terrain.region().boundary.contains(pos));
                }
                points.push(GroundSample {
                    height: sample.height,
                    gradient: Vec2::from_array(sample.gradient),
                });
                x += 1;
            }
        }
        Ok(Samples {
            n,
            grid,
            points: points.into(),
            labels: labels.into(),
            #[cfg(test)]
            inside: inside.into(),
        })
    }
}

impl Survey {
    pub fn sample(
        region: Arc<Region>,
        biome: &Biome,
        window: Window,
        thumbnail: bool,
    ) -> Result<Self, String> {
        Self::sample_from(region, biome, window, thumbnail, None)
    }

    // Only a job for the same recipe receives the displayed survey. The
    // full-density pass for the identical window can keep the whole thing.
    pub fn refine(self: Arc<Self>, biome: &Biome, window: Window) -> Result<Arc<Self>, String> {
        if self.window == window {
            return Ok(self);
        }
        Self::sample_from(self.region.clone(), biome, window, false, Some(&self)).map(Arc::new)
    }

    fn sample_from(
        region: Arc<Region>,
        biome: &Biome,
        window: Window,
        thumbnail: bool,
        previous: Option<&Self>,
    ) -> Result<Self, String> {
        let span = region.span / f64::from(1u32 << window.level);
        let centre = region.centre + window.offset.as_dvec2() * (span / 8.);
        let terrain = region.terrain();
        let n = intervals(span, thumbnail);
        // A window moves by an integer number of grid steps. Compute
        // coordinates from that shared grid, so a point has the same f64
        // position on a cold load and after any sequence of pans.
        let origin = window.offset * (n as i32 / 8);
        let overlap = previous
            .filter(|old| {
                !thumbnail
                    && old.n == n
                    && old.window.level == window.level
                    && Arc::ptr_eq(&old.region, &region)
            })
            .map(|old| (old, origin - old.window.offset * (n as i32 / 8)));
        // The initial preview and the full-density upload share the survey.
        // Only the weights and colours depend on the current Ecotope rules.
        let Samples {
            grid,
            points,
            labels,
            #[cfg(test)]
            inside,
            ..
        } = if window == Window::default() && region.overview.n == n {
            region.overview.clone()
        } else {
            Samples::read(terrain, centre, span, n, overlap)?
        };
        // Give subpixel cover a ground colour even when individual stems
        // are smaller than a pixel. Keep the categorical palette for Coverage.
        let ground = biome
            .ecotope_rules
            .iter()
            .map(|rule| {
                let mut soil = Vec3::new(0.17, 0.13, 0.08);
                for layer in rule.ecotope.layers.values() {
                    if let Some(appearance) = layer.appearance {
                        let tint = appearance.ground_tint;
                        soil = Vec3::new(0.057, 0.108, 0.032)
                            .lerp(Vec3::from(tint.color.0).powf(2.2), tint.amount);
                    }
                }
                if rule
                    .ecotope
                    .layers
                    .values()
                    .flat_map(|l| l.entries.values())
                    .any(|e| e.asset.is_tree())
                {
                    soil = soil.lerp(Vec3::new(0.012, 0.038, 0.017), 0.92);
                }
                soil
            })
            .collect();
        // The transition stencil clamps at the current window's edges.
        // Re-evaluate it even when the underlying points were reusable.
        let coverage = grid.coverage(biome)?;
        Ok(Self {
            region,
            window,
            coverage,
            ground,
            span,
            centre,
            n,
            labels,
            points,
            #[cfg(test)]
            inside,
        })
    }

    pub fn midpoint(&self) -> Vec3 {
        let delta = (self.centre - self.region.centre).as_vec2();
        Vec3::new(
            delta.x,
            self.points[self.points.len() / 2].height - self.region.origin,
            delta.y,
        )
    }

    pub fn placement(&self, biome: &Biome, seed: u32) -> Result<EcotopePlacement, String> {
        self.placement_cached(biome, seed, None)
    }
    pub fn placement_cached(
        &self,
        biome: &Biome,
        seed: u32,
        cached: Option<&procgena_biome::CachedFootprints>,
    ) -> Result<EcotopePlacement, String> {
        let area = PlacementArea::new(self.centre, Vec2::splat(self.span as f32));
        let terrain = self.region.terrain();
        if self.span < 64. {
            return self
                .region
                .placement
                .placer(biome)?
                .place_cached(PlacementInput::new(terrain, area, seed), cached);
        }
        self.coverage.preview(biome, seed, 1_600_000, cached)
    }

    pub fn hit(&self, view: View, screen: Vec2) -> Vec3 {
        self.region.hit_on(view, screen, |p| self.height(p))
    }

    /// Returns the ground point at `xz`, in the metres a Biome's specimens
    /// are placed in: x and z from the region's centre, and the height
    /// above the region's origin. Heights come from this survey's samples,
    /// so they can differ a little from the finest drawn terrain.
    pub fn ground_at(&self, xz: Vec2) -> Vec3 {
        let height = self.height(self.region.centre + xz.as_dvec2());
        Vec3::new(xz.x, height - self.region.origin, xz.y)
    }

    fn triangle(&self, p: DVec2) -> Option<([usize; 3], Vec3)> {
        let uv = (p - self.centre) / self.span + 0.5;
        (uv.min_element() >= 0. && uv.max_element() <= 1.).then(|| triangle(uv, self.n))
    }

    // Paint is a small sampled texture, independent of tile topology.
    pub fn paint(&self, coverage: bool, tags: bool) -> Vec<[u8; 4]> {
        let palette: Vec<_> = (0..self.coverage.densities.len())
            .map(|i| linear(rule_colour(i)))
            .collect();
        let colours = if coverage { &palette } else { &self.ground };
        self.labels
            .iter()
            .enumerate()
            .map(|(i, label)| {
                if tags {
                    let [r, g, b] = label.landform.colour();
                    return [r, g, b, 255];
                }
                let mut colour = Vec3::ZERO;
                let mut sum = 0f32;
                for (row, &tint) in self.coverage.densities.iter().zip(colours) {
                    colour += tint * row[i];
                    sum += row[i];
                }
                let bare = Vec3::new(0.20, 0.17, 0.13);
                let linear = bare * (1. - sum).max(0.) + colour / sum.max(1.);
                let [r, g, b] = (linear.powf(1. / 2.2) * 255.).round().to_array();
                [r as u8, g as u8, b as u8, 255]
            })
            .collect()
    }

    pub fn side(&self) -> u32 {
        self.n as u32 + 1
    }
}

// Both windows and the overview use the same diagonal, including the
// last row and column where the point belongs to the preceding cell.
fn triangle(uv: DVec2, n: usize) -> ([usize; 3], Vec3) {
    let pos = uv * n as f64;
    let cell = pos.floor().min(DVec2::splat((n - 1) as f64));
    let a = cell.x as usize + cell.y as usize * (n + 1);
    let b = a + n + 1;
    let Vec2 { x, y } = (pos - cell).as_vec2();
    if x + y <= 1. {
        ([a, a + 1, b], Vec3::new(1. - x - y, x, y))
    } else {
        ([b + 1, b, a + 1], Vec3::new(x + y - 1., 1. - x, 1. - y))
    }
}

fn interpolate(points: &[GroundSample], (indices, w): ([usize; 3], Vec3)) -> GroundSample {
    let [a, b, c] = indices.map(|i| points[i]);
    GroundSample {
        height: Vec3::new(a.height, b.height, c.height).dot(w),
        gradient: a.gradient * w.x + b.gradient * w.y + c.gradient * w.z,
    }
}

impl Ground for Survey {
    fn sample(&self, p: DVec2) -> GroundSample {
        self.triangle(p).map_or_else(
            || self.region.sample_overview(p),
            |t| interpolate(&self.points, t),
        )
    }
    fn height(&self, p: DVec2) -> f32 {
        self.sample(p).height
    }
}

#[test]
fn survey_covers_the_seeded_region() {
    let recipe =
        procgena_biome::BiomeRecipe::find(&crate::recipes::builtin_library(), "pine_glade")
            .unwrap();
    let region = Region::new(&recipe.biome, recipe.default_seed).unwrap();
    let survey = Survey::sample(region, &recipe.biome, Window::default(), true).unwrap();
    assert!(survey.region.km2 > 1. && survey.span > 1000.);
    assert!(survey.inside.iter().any(|inside| !*inside));
    let count = survey.inside.iter().filter(|&&b| b).count() as f64;
    let area = count * (survey.span / survey.n as f64).powi(2);
    assert!((area * 1e-6 / survey.region.km2 - 1.).abs() < 0.02);
    let tags = survey.paint(false, true);
    let coverage = survey.paint(true, false);
    assert_ne!(coverage, survey.paint(false, false));
    let centre = survey
        .region
        .terrain()
        .query(survey.centre, SampleDetail::Labels);
    assert_eq!(
        tags[tags.len() / 2][..3],
        centre.labels.unwrap().landform.colour()
    );
}

#[test]
fn orbit_and_refinement_keep_an_off_centre_terrain_point_under_the_camera() {
    let recipe =
        procgena_biome::BiomeRecipe::find(&crate::recipes::builtin_library(), "pine_glade")
            .unwrap();
    let region = Region::new(&recipe.biome, recipe.default_seed).unwrap();
    let mut view = View {
        pitch: 1.15,
        ..Default::default()
    };
    let pixel = Vec2::new(-0.18, 0.14);
    let point = region.hit(view, pixel);
    let size = [900, 640];
    assert_eq!(region.window(view, size), Window::default());
    view.zoom_at(80., pixel.to_array());
    assert!((region.hit(view, pixel) - point).length() * (region.span as f32) < 0.01);
    view.yaw += 1.4;
    view.pitch = 1.3;
    view.centre_on(point);
    let window = region.window(view, size);
    assert_ne!(window, Window::default());
    assert!((region.hit(view, Vec2::ZERO) - point).length() * (region.span as f32) < 0.01);
    let survey = Survey::sample(region.clone(), &recipe.biome, window, false).unwrap();
    let position = region.centre + DVec2::new(point.x.into(), point.z.into()) * region.span;
    assert!(survey.triangle(position).is_some());
    let centre = survey.midpoint();
    let world = region.centre + DVec2::new(centre.x.into(), centre.z.into());
    assert!(world.distance(survey.centre) < 0.001);
    assert!((centre.y + region.origin - region.terrain().height(world)).abs() < 0.005);
    view.fit();
    assert_eq!(region.window(view, size), Window::default());
}
#[test]
#[ignore = "benchmarks Biome window sampling"]
fn measure_biome_panning() {
    use procgena_gpu::Specimen;
    use std::time::Instant;
    let library = crate::recipes::builtin_library();
    for name in ["pine_glade", "rock_garden"] {
        let file = library.resolve::<procgena_biome::BiomeFile>(name).unwrap();
        let spec = Specimen::of(&*file);
        let b = crate::recipes::biome(&spec).unwrap();
        let region = Region::new(&b, spec.seed()).unwrap();
        for zoom in [24., 192.] {
            let view = View {
                zoom,
                pitch: 60f32.to_radians(),
                ..Default::default()
            };
            let window = region.window(view, [1024; 2]);
            let old = Survey::sample(region.clone(), &b, window, false).unwrap();
            for delta in [glam::IVec2::X, glam::IVec2::new(-1, 1)] {
                let next = Window {
                    offset: window.offset + delta,
                    ..window
                };
                let reference = Survey::sample(region.clone(), &b, next, false).unwrap();
                let mut times = Vec::new();
                for i in 0..9 {
                    let start = Instant::now();
                    let sample =
                        Survey::sample_from(region.clone(), &b, next, false, Some(&old)).unwrap();
                    let elapsed = start.elapsed();
                    if i > 1 {
                        times.push(elapsed);
                    }
                    assert!(sample.points == reference.points);
                    assert!(sample.labels == reference.labels);
                    assert!(sample.inside == reference.inside);
                    assert!(sample.coverage.densities == reference.coverage.densities);
                }
                times.sort();
                eprintln!(
                    "{name} {zoom}× {} cells offset {delta:?}, median {:?}",
                    old.n, times[3]
                );
            }
        }
    }
}

#[test]
fn refinement_reuses_only_the_matching_terrain_grid() {
    let recipe =
        procgena_biome::BiomeRecipe::find(&crate::recipes::builtin_library(), "pine_glade")
            .unwrap();
    let region = Region::new(&recipe.biome, recipe.default_seed).unwrap();
    let window = Window {
        level: 4,
        offset: glam::IVec2::new(1, -2),
    };
    let mut old = Survey::sample(region.clone(), &recipe.biome, window, false).unwrap();
    // Tag one interior sample to check that the diagonal overlap actually
    // came from the previous grid, even when a fresh query would look identical.
    let side = old.n + 1;
    let half = old.n / 2;
    let mark = 12345.5;
    let original = old.points[half * side + half].height;
    Arc::make_mut(&mut old.points)[half * side + half].height = mark;
    let old = Arc::new(old);
    let same = old.clone().refine(&recipe.biome, window).unwrap();
    assert!(Arc::ptr_eq(&same, &old));
    let next = Window {
        offset: window.offset + glam::IVec2::new(-1, 2),
        ..window
    };
    let mut moved = old.clone().refine(&recipe.biome, next).unwrap();
    let new_index = (half - old.n / 4) * side + half + old.n / 8;
    assert_eq!(moved.points[new_index].height, mark);
    Arc::make_mut(&mut Arc::get_mut(&mut moved).unwrap().points)[new_index].height = original;
    let fresh = Survey::sample(region.clone(), &recipe.biome, next, false).unwrap();
    assert!(moved.points == fresh.points && moved.coverage.densities == fresh.coverage.densities);
    let other = Region::new(&recipe.biome, recipe.default_seed + 1).unwrap();
    let deeper = Window {
        level: window.level + 1,
        ..window
    };
    for (region, window) in [(region, deeper), (other, next)] {
        let sample =
            Survey::sample_from(region.clone(), &recipe.biome, window, false, Some(&old)).unwrap();
        let fresh = Survey::sample(region, &recipe.biome, window, false).unwrap();
        assert!(
            sample.points == fresh.points
                && sample.labels == fresh.labels
                && sample.inside == fresh.inside
        );
    }
}
