//! Region and all its refinements use one fixed world-to-camera transform.
//! Only the density of samples and the visible working set change.
use super::render::View;
use glam::{DVec2, Vec2, Vec3};
use procgena_biome::{Biome, EcotopePlacement, PlacementArea, PlacementInput};
use procgena_core::{Ground, GroundSample};
use procgena_gpu::Specimen;
use procgena_terrain::{Boundary, Labels, RegionGraph, SampleDetail, Terrain};
use std::sync::{Arc, OnceLock};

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
    pub placement: procgena_biome::PlacementRegion,
    pub preset: Specimen,
    overview: OnceLock<Samples>,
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
    /// are fractions of the region span in the same frame as stage.wgsl.
    pub fn hit(&self, view: View, screen: Vec2) -> Vec3 {
        let [right, up, eye] = view.axes();
        let d = (screen - Vec2::from_array(view.pan)) * (0.72 / view.zoom);
        let start = right * d.x - up * d.y;
        let mut lo = -1.5;
        let mut hi = 1.5;
        for _ in 0..23 {
            let mid = (lo + hi) * 0.5;
            let p = start + eye * mid;
            let world = self.centre + DVec2::new(p.x.into(), p.z.into()) * self.span;
            if p.y * self.span as f32 + self.origin > self.terrain().height(world) {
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
    labels: Arc<[Labels]>,
    points: Arc<[GroundSample]>,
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
    weights: Vec<Vec<f32>>,
    ground: Vec<Vec3>,
    points: Arc<[GroundSample]>,
    inside: Arc<[bool]>,
}

impl Region {
    pub fn new(biome: &Biome, seed: u32) -> Result<Arc<Region>, String> {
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
        let options = biome.terrain_options(seed).map_err(|e| e.to_string())?;
        let preset = Specimen {
            kind: crate::presets::TERRAIN,
            value: Arc::new(procgena_core::preset::to_value(&options)),
        };
        let terrain = biome.build(seed, region, &[]).map_err(|e| e.to_string())?;
        let origin = terrain.height(centre);
        let extent = PlacementArea::new(centre, Vec2::splat(span as f32));
        Ok(Arc::new(Region {
            placement: procgena_biome::PlacementRegion::new(terrain, extent),
            preset,
            overview: OnceLock::new(),
            km2,
            span,
            centre,
            origin,
        }))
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
        let n = if thumbnail {
            40
        } else if span < 90. {
            128
        } else {
            192
        };
        // A window moves by an integer number of grid steps. Compute
        // coordinates from that shared grid, so a point has the same f64
        // position on a cold load and after any sequence of pans.
        let stride = n + 1;
        let origin = window.offset * (n as i32 / 8);
        let overlap = previous
            .filter(|old| {
                !thumbnail
                    && old.n == n
                    && old.window.level == window.level
                    && Arc::ptr_eq(&old.region, &region)
            })
            .map(|old| (old, origin - old.window.offset * (n as i32 / 8)));
        let sample_placement = || {
            let mut points = Vec::with_capacity(stride * stride);
            let mut labels = Vec::with_capacity(stride * stride);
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
                            inside.extend_from_slice(&old.inside[run]);
                            x += len;
                            continue;
                        }
                    }
                    let grid = origin.as_dvec2() + DVec2::new(x as f64, z as f64);
                    let pos = region.centre + (grid / n as f64 - 0.5) * span;
                    x += 1;
                    let sample = terrain.query(pos, SampleDetail::Labels);
                    let gradient = sample.gradient.unwrap();
                    labels.push(sample.labels.unwrap());
                    inside.push(terrain.region().boundary.contains(pos));
                    points.push(GroundSample {
                        height: sample.height,
                        gradient,
                    });
                }
            }
            Samples {
                points: points.into(),
                labels: labels.into(),
                inside: inside.into(),
            }
        };
        // The initial preview and the full-density upload share the survey.
        // Only the weights and colours depend on the current Ecotope rules.
        let Samples {
            points,
            labels,
            inside,
        } = if window == Window::default() && !thumbnail {
            region.overview.get_or_init(sample_placement).clone()
        } else {
            sample_placement()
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
                    .any(|e| e.asset.kind() == "tree")
                {
                    soil = soil.lerp(Vec3::new(0.012, 0.038, 0.017), 0.92);
                }
                soil
            })
            .collect();
        // The transition stencil clamps at the current window's edges.
        // Re-evaluate it even when the underlying points were reusable.
        let weights = biome.coverage_grid(&labels, n + 1, span / n as f64)?;
        Ok(Self {
            region,
            window,
            weights,
            ground,
            span,
            centre,
            n,
            labels,
            points,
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
        let area = PlacementArea::new(self.centre, Vec2::splat(self.span as f32));
        let terrain = self.region.terrain();
        if self.span < 64. {
            return biome.place(terrain, PlacementInput::new(terrain, area, seed));
        }
        let budget = 1_600_000;
        biome.preview_coverage(
            terrain.region().id,
            PlacementInput::new(self, area, seed),
            budget,
            |i, p| {
                let Some((a, w)) = self.triangle(p) else {
                    return 0.;
                };
                if a.iter().any(|&j| !self.inside[j]) && !terrain.region().boundary.contains(p) {
                    return 0.;
                }
                let mask = &self.weights[i];
                let mut density = 0.;
                for (index, weight) in a.into_iter().zip(w.to_array()) {
                    if self.inside[index] {
                        density += weight * mask[index];
                    }
                }
                density
            },
        )
    }

    fn triangle(&self, p: DVec2) -> Option<([usize; 3], Vec3)> {
        let uv = ((p - self.centre) / self.span + 0.5) * self.n as f64;
        if uv.min_element() < 0. || uv.max_element() >= self.n as f64 {
            return None;
        }
        let a = uv.x as usize + uv.y as usize * (self.n + 1);
        let b = a + self.n + 1;
        let Vec2 { x, y } = uv.fract().as_vec2();
        Some(if x + y <= 1. {
            ([a, a + 1, b], Vec3::new(1. - x - y, x, y))
        } else {
            ([b + 1, b, a + 1], Vec3::new(x + y - 1., 1. - x, 1. - y))
        })
    }

    // Paint is a small sampled texture, independent of tile topology.
    pub fn paint(&self, coverage: bool, tags: bool) -> Vec<[u8; 4]> {
        let palette: Vec<_> = (0..self.weights.len())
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
                for (row, &tint) in self.weights.iter().zip(colours) {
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

impl Ground for Survey {
    fn sample(&self, p: DVec2) -> GroundSample {
        let Some((indices, w)) = self.triangle(p) else {
            return self.region.terrain().sample(p);
        };
        let [a, b, c] = indices.map(|i| self.points[i]);
        GroundSample {
            height: Vec3::new(a.height, b.height, c.height).dot(w),
            gradient: a.gradient * w.x + b.gradient * w.y + c.gradient * w.z,
        }
    }
    fn height(&self, p: DVec2) -> f32 {
        self.sample(p).height
    }
}

#[test]
fn survey_covers_the_seeded_region() {
    let preset = procgena_biome::BiomePreset::named("pine_glade").unwrap();
    let region = Region::new(&preset.biome, preset.default_seed).unwrap();
    let survey = Survey::sample(region, &preset.biome, Window::default(), true).unwrap();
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
    let preset = procgena_biome::BiomePreset::named("pine_glade").unwrap();
    let region = Region::new(&preset.biome, preset.default_seed).unwrap();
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
    let survey = Survey::sample(region.clone(), &preset.biome, window, false).unwrap();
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
    use procgena_core::preset::Preset;
    use procgena_gpu::Specimen;
    use std::time::Instant;
    for name in ["pine_glade", "rock_garden"] {
        let spec = Specimen::of(procgena_biome::BiomeFile::named(name).unwrap());
        let b = crate::presets::biome(&spec).unwrap();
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
                    assert!(sample.weights == reference.weights);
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
    let preset = procgena_biome::BiomePreset::named("pine_glade").unwrap();
    let region = Region::new(&preset.biome, preset.default_seed).unwrap();
    let window = Window {
        level: 4,
        offset: glam::IVec2::new(1, -2),
    };
    let mut old = Survey::sample(region.clone(), &preset.biome, window, false).unwrap();
    // Tag one interior sample to check that the diagonal overlap actually
    // came from the previous grid, even when a fresh query would look identical.
    let side = old.n + 1;
    let half = old.n / 2;
    let mark = 12345.5;
    let original = old.points[half * side + half].height;
    Arc::make_mut(&mut old.points)[half * side + half].height = mark;
    let old = Arc::new(old);
    let same = old.clone().refine(&preset.biome, window).unwrap();
    assert!(Arc::ptr_eq(&same, &old));
    let next = Window {
        offset: window.offset + glam::IVec2::new(-1, 2),
        ..window
    };
    let mut moved = old.clone().refine(&preset.biome, next).unwrap();
    let new_index = (half - old.n / 4) * side + half + old.n / 8;
    assert_eq!(moved.points[new_index].height, mark);
    Arc::make_mut(&mut Arc::get_mut(&mut moved).unwrap().points)[new_index].height = original;
    let fresh = Survey::sample(region.clone(), &preset.biome, next, false).unwrap();
    assert!(moved.points == fresh.points && moved.weights == fresh.weights);
    let other = Region::new(&preset.biome, preset.default_seed + 1).unwrap();
    let deeper = Window {
        level: window.level + 1,
        ..window
    };
    for (region, window) in [(region, deeper), (other, next)] {
        let sample =
            Survey::sample_from(region.clone(), &preset.biome, window, false, Some(&old)).unwrap();
        let fresh = Survey::sample(region, &preset.biome, window, false).unwrap();
        assert!(
            sample.points == fresh.points
                && sample.labels == fresh.labels
                && sample.inside == fresh.inside
        );
    }
}
