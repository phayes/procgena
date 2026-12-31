//! Region and all its refinements use one fixed world-to-camera transform.
//! Only the density of samples and the visible working set change.
use super::eye::Eye;
use super::render::View;
use super::terrain::{Outline, outline, regions};
use glam::{DVec2, Vec2, Vec3, Vec3Swizzles};
use procgena_biome::{
    Biome, BlendedLand, EcotopePlacement, EcotopeRule, PlacementArea, PlacementInput, PoolSizes,
    SurveyCoverage, SurveyGrid,
};
use procgena_core::{FlatGround, Ground, GroundSample, WorldSeeds};
use procgena_gpu::Specimen;
use procgena_terrain::{BorderWarp, ElevationOptions, Labels, RegionKey};
use std::{collections::BTreeSet, sync::Arc};

/// How much wider the land shown is than the centre region, so that its
/// patches among the neighbours stay in view.
const SURROUNDINGS: f64 = 1.1;

/// The Biomes a preview shows: the one being edited, in the centre region,
/// and the one in every region around it.
#[derive(Clone)]
pub(super) struct Biomes {
    pub centre: Arc<Biome>,
    pub around: Arc<Biome>,
    /// The World seed: the own seed of the Biome being edited.
    pub seed: u32,
    /// The project's base seed.
    pub base_seed: u32,
    /// Controls the shape of ground borders between regions.
    pub warp: BorderWarp,
}

impl Biomes {
    /// Reads the settings of the Biome `spec`, and those of `around`, the
    /// Biome of the neighbouring regions. Without one, they hold `spec` too.
    /// Entries of both that share a recipe draw from one pool.
    pub fn read(
        spec: &Specimen,
        around: Option<&Specimen>,
        warp: BorderWarp,
        base_seed: u32,
    ) -> Result<Self, String> {
        let centre = crate::recipes::biome(spec)?;
        let around = around.map(crate::recipes::biome).transpose()?;
        let pools = PoolSizes::of_biomes(std::iter::once(&centre).chain(&around));
        let sized = |biome: &Biome| Arc::new(pools.biome(biome).into_owned());
        let centre = sized(&centre);
        let around = around.as_ref().map_or_else(|| centre.clone(), sized);
        Ok(Self {
            centre,
            around,
            seed: spec.seed(),
            base_seed,
            warp,
        })
    }

    /// `biome` in every region, with the default base seed.
    #[cfg(test)]
    pub fn alone(biome: &Biome, seed: u32) -> Self {
        let pools = PoolSizes::of_biomes([biome]);
        let centre = Arc::new(pools.biome(biome).into_owned());
        Self {
            around: centre.clone(),
            centre,
            seed,
            base_seed: 0,
            warp: BorderWarp::default(),
        }
    }

    /// Whether every region holds the same Biome.
    pub fn alike(&self) -> bool {
        self.centre == self.around
    }

    /// The same Biomes with `edit` applied to both.
    pub fn each(&self, edit: impl Fn(&mut Biome)) -> Self {
        let edited = |biome: &Arc<Biome>| {
            let mut biome = (**biome).clone();
            edit(&mut biome);
            Arc::new(biome)
        };
        Self {
            centre: edited(&self.centre),
            around: edited(&self.around),
            seed: self.seed,
            base_seed: self.base_seed,
            warp: self.warp,
        }
    }

    /// Whether both have the same ground, patches and base seed, whatever
    /// grows there.
    fn same_land(&self, other: &Self) -> bool {
        let same =
            |a: &Biome, b: &Biome| a.terrain.options == b.terrain.options && a.borders == b.borders;
        self.seed == other.seed
            && self.base_seed == other.base_seed
            && self.warp == other.warp
            && same(&self.centre, &other.centre)
            && same(&self.around, &other.around)
    }

    /// The Biome of each region, when `centre` is the centre one.
    fn by_region(
        &self,
        centre: RegionKey,
    ) -> impl Fn(RegionKey) -> Result<Arc<Biome>, String> + Send + Sync + 'static {
        let Self {
            centre: inside,
            around,
            ..
        } = self.clone();
        move |key| Ok(if key == centre { &inside } else { &around }.clone())
    }
}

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

/// A square of blended land around one region, which the preview frames.
pub(super) struct Region {
    /// The land, with the Biomes the region was made for. Its ground is the
    /// ground drawn.
    pub ground: BlendedLand,
    biomes: Biomes,
    /// The centre region.
    pub key: RegionKey,
    /// Its borders.
    pub outline: Outline,
    /// The Terrain settings of the centre region and of those around it.
    pub recipes: [Specimen; 2],
    overview: Samples,
    /// The centre region's area.
    pub km2: f64,
    /// The width of the square in metres.
    pub span: f64,
    /// The middle of the square.
    pub centre: DVec2,
    pub origin: f32,
}

impl Region {
    pub fn anchor(&self) -> Vec3 {
        Vec3::new(self.centre.x as f32, self.origin, self.centre.y as f32)
    }

    /// The land with `biomes` growing on it. They must have the ground and
    /// borders of those the region was made for: see [`suits`](Self::suits).
    pub fn land(&self, biomes: &Biomes) -> BlendedLand {
        self.ground.with_biomes(biomes.by_region(self.key))
    }

    /// Whether `biomes` have the same ground, patches and seeds as those the
    /// region was made for.
    pub fn suits(&self, biomes: &Biomes) -> bool {
        self.biomes.same_land(biomes)
    }

    /// The ground at `p`, in metres above sea level.
    #[cfg(test)]
    pub fn height(&self, p: DVec2) -> f32 {
        let grid = SurveyGrid::sample(&self.ground, p + 0.5, 1., 2).unwrap();
        grid.read().unwrap()[0].height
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
    /// The region whose cover grows at each sample.
    owners: Arc<[RegionKey]>,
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
    /// The Coverage colour of each row of `coverage`'s densities.
    palette: Vec<Vec3>,
    /// The ground colour under each.
    ground: Vec<Vec3>,
    points: Arc<[GroundSample]>,
    owners: Arc<[RegionKey]>,
}

impl Region {
    #[cfg(test)]
    pub fn new(biomes: &Biomes) -> Result<Arc<Region>, String> {
        Self::with_detail(biomes, false)
    }

    /// The land around the region at the World's origin. A `thumbnail` has
    /// fewer samples.
    pub fn with_detail(biomes: &Biomes, thumbnail: bool) -> Result<Arc<Region>, String> {
        let seeds = WorldSeeds {
            base: biomes.base_seed,
            world: biomes.seed,
        };
        let graph = regions(biomes.warp, seeds.world)?;
        let around = biomes.around.clone();
        let ground = BlendedLand::new(graph, seeds, ElevationOptions::default(), move |_| {
            Ok(around.clone())
        })?;
        let key = ground
            .region_at(DVec2::ZERO)
            .ok_or("No region at the world origin")?;
        let ground = ground.with_biomes(biomes.by_region(key));

        // Frame the region and a strip of land around it.
        let outline = outline(&ground, key)?;
        let points = || outline.centre.iter().flatten().copied();
        let lo = points().reduce(DVec2::min).ok_or("Empty region")?;
        let hi = points().reduce(DVec2::max).ok_or("Empty region")?;
        let centre = (lo + hi) * 0.5;
        let span = (hi - lo).max_element() * SURROUNDINGS;
        let recipes = [&biomes.centre, &biomes.around].map(|biome| {
            let options = biome.terrain_options(seeds.world);
            Specimen::new(
                crate::recipes::TERRAIN,
                procgena_core::recipe::to_value(&options),
            )
        });

        // Derive the camera anchor from the same GPU samples that will
        // be used for placement, picking and the first terrain upload.
        let n = intervals(span, thumbnail);
        let overview = Samples::read(&ground, centre, span, n, None)?;
        let origin = overview.points[overview.points.len() / 2].height;
        Ok(Arc::new(Region {
            ground,
            biomes: biomes.clone(),
            key,
            km2: outline.area_km2,
            outline,
            recipes,
            overview,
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
        land: &BlendedLand,
        centre: DVec2,
        span: f64,
        n: usize,
        overlap: Option<(&Survey, glam::IVec2)>,
    ) -> Result<Self, String> {
        let stride = n + 1;
        let grid = if let Some((old, delta)) = overlap {
            old.coverage.grid().pan(land, centre, delta)?
        } else {
            SurveyGrid::sample(land, centre, span, stride as u32)?
        };
        let samples = grid.read()?;
        let mut points = Vec::with_capacity(stride * stride);
        let mut labels = Vec::with_capacity(stride * stride);
        let mut owners = Vec::with_capacity(stride * stride);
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
                        owners.extend_from_slice(&old.owners[run]);
                        x += len;
                        continue;
                    }
                }
                let sample = samples[z * stride + x];
                labels.push(sample.labels());
                owners.push(sample.region_key());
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
            owners: owners.into(),
        })
    }
}

/// Gives subpixel cover a ground colour even when individual stems
/// are smaller than a pixel.
fn soil(rule: &EcotopeRule) -> Vec3 {
    let mut soil = Vec3::new(0.17, 0.13, 0.08);
    for layer in rule.ecotope.layers.values() {
        if let Some(appearance) = layer.appearance {
            let tint = appearance.ground_tint;
            soil = Vec3::new(0.057, 0.108, 0.032)
                .lerp(Vec3::from(tint.color.0).powf(2.2), tint.amount);
        }
    }
    let mut entries = rule
        .ecotope
        .layers
        .values()
        .flat_map(|l| l.entries.values());
    if entries.any(|e| e.asset.is_tree()) {
        soil = soil.lerp(Vec3::new(0.012, 0.038, 0.017), 0.92);
    }
    soil
}

impl Survey {
    /// Surveys `window` of `region` with `biomes` growing on it, which must
    /// [suit](Region::suits) the region.
    pub fn sample(
        region: Arc<Region>,
        biomes: &Biomes,
        window: Window,
        thumbnail: bool,
    ) -> Result<Self, String> {
        Self::sample_from(region, biomes, window, thumbnail, None)
    }

    // Only a job for the same recipe receives the displayed survey. The
    // full-density pass for the identical window can keep the whole thing.
    pub fn refine(self: Arc<Self>, biomes: &Biomes, window: Window) -> Result<Arc<Self>, String> {
        if self.window == window {
            return Ok(self);
        }
        Self::sample_from(self.region.clone(), biomes, window, false, Some(&self)).map(Arc::new)
    }

    fn sample_from(
        region: Arc<Region>,
        biomes: &Biomes,
        window: Window,
        thumbnail: bool,
        previous: Option<&Self>,
    ) -> Result<Self, String> {
        let span = region.span / f64::from(1u32 << window.level);
        let centre = region.centre + window.offset.as_dvec2() * (span / 8.);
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
            owners,
            ..
        } = if window == Window::default() && region.overview.n == n {
            region.overview.clone()
        } else {
            Samples::read(&region.ground, centre, span, n, overlap)?
        };

        // The transition stencil clamps at the current window's edges.
        // Re-evaluate it even when the underlying points were reusable.
        let regions: Vec<_> = owners
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let coverage = grid.coverage(&region.land(biomes), &regions)?;

        // One colour for each row of densities. A different Biome around the
        // centre one takes the colours after its rules'.
        let others = if biomes.alike() {
            0
        } else {
            biomes.centre.ecotope_rules.len()
        };
        let rows = regions.iter().flat_map(|&key| {
            let (biome, first) = if key == region.key {
                (&biomes.centre, 0)
            } else {
                (&biomes.around, others)
            };
            biome
                .ecotope_rules
                .iter()
                .enumerate()
                .map(move |(i, rule)| (linear(rule_colour(first + i)), soil(rule)))
        });
        let (palette, ground) = rows.unzip();
        Ok(Self {
            window,
            coverage,
            palette,
            ground,
            span,
            centre,
            n,
            labels,
            points,
            owners,
            region,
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

    /// Places the layers of `biomes` over the survey: all of their copies in
    /// a close view, and an even share of them in a wide one. `biomes` may
    /// leave out some of the layers surveyed. Copies keep clear of the
    /// `cached` footprints.
    pub fn placement(
        &self,
        biomes: &Biomes,
        cached: Option<&procgena_biome::CachedFootprints>,
    ) -> Result<EcotopePlacement, String> {
        let land = self.region.land(biomes);
        if self.span < 64. {
            let area = PlacementArea::new(self.centre, Vec2::splat(self.span as f32));
            let request = PlacementInput::new(&FlatGround, area, biomes.seed);
            return land.place_cached(request, cached);
        }
        self.coverage.preview(&land, 1_600_000, cached)
    }

    pub fn hit(&self, view: View, screen: Vec2) -> Vec3 {
        self.region.hit_on(view, screen, |p| self.height(p))
    }

    /// The perspective camera that shows what the parallel camera of `view` has
    /// in its middle, from above the ground.
    pub fn eye(&self, view: View) -> Eye {
        let span = self.region.span as f32;
        let eye = Eye::new(view, span, span * self.hit(view, Vec2::ZERO));
        eye.above(self.ground_at(eye.at.xz()).y)
    }

    /// Where a ray first meets the ground of the region from above, or `None` if
    /// it misses. Positions are as in [`ground_at`](Self::ground_at), and `ray`
    /// has a length of 1.
    pub fn along(&self, start: Vec3, ray: Vec3) -> Option<Vec3> {
        // Find the part of the ray above the region.
        let half = Vec2::splat(0.5 * self.region.span as f32);
        let (from, way) = (start.xz(), ray.xz());
        let steep = way.abs().cmplt(Vec2::splat(1e-6));
        if (steep & from.abs().cmpgt(half)).any() {
            return None;
        }
        let ends = [-half, half].map(|edge| (edge - from) / way);
        let enter = Vec2::select(steep, Vec2::NEG_INFINITY, ends[0].min(ends[1]));
        let leave = Vec2::select(steep, Vec2::INFINITY, ends[0].max(ends[1]));
        // No view is as far away as this.
        let last = leave.min_element().min(100. * half.x);

        let above = |far: f32| {
            let point = start + far * ray;
            point.y - self.ground_at(point.xz()).y
        };

        // Step further the higher the ray is above the ground.
        let mut near = enter.max_element().max(0.);
        if near > last || above(near) <= 0. {
            return None;
        }
        let mut far = near;
        loop {
            let gap = above(far);
            if gap <= 0. {
                break;
            }
            if far == last {
                return None;
            }
            near = far;
            far = (far + (0.4 * gap).max(0.1 + 0.002 * far)).min(last);
        }

        // Narrow down the last step.
        for _ in 0..20 {
            let middle = 0.5 * (near + far);
            if above(middle) > 0. {
                near = middle;
            } else {
                far = middle;
            }
        }
        Some(start + far * ray)
    }

    /// A lower bound for the distance from `at` to the ground of this survey, in
    /// metres and above 0. Positions are as in [`ground_at`](Self::ground_at).
    pub fn nearest(&self, at: Vec3) -> f32 {
        let cell = (self.span / self.n as f64) as f32;
        let corner = (self.centre - self.region.centre - 0.5 * self.span).as_vec2();
        let rows = self.points.chunks_exact(self.n + 1).zip(0u16..);
        let points = rows.flat_map(|(row, z)| {
            row.iter().zip(0u16..).map(move |(point, x)| {
                let xz = corner + cell * Vec2::new(x.into(), z.into());
                Vec3::new(xz.x, point.height - self.region.origin, xz.y)
            })
        });
        let nearest = points.map(|point| point.distance_squared(at));
        let nearest = nearest.fold(f32::INFINITY, f32::min).sqrt();
        // Ground between the samples can be closer.
        (nearest - cell).max(0.05 * nearest).max(0.01)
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
        let colours = if coverage {
            &self.palette
        } else {
            &self.ground
        };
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

    /// Returns one RGBA colour per sample. Green marks cover from the
    /// centre region and sand marks cover from its neighbours.
    pub fn paint_biomes(&self) -> Vec<[u8; 4]> {
        let colour = |&owner| {
            if owner == self.region.key {
                [85, 148, 99, 255]
            } else {
                [224, 185, 120, 255]
            }
        };
        self.owners.iter().map(colour).collect()
    }

    /// How many samples the survey has along each axis.
    pub fn side(&self) -> u32 {
        self.n as u32 + 1
    }

    /// The height of every sample in metres above sea level, along x first.
    pub fn heights(&self) -> Vec<f32> {
        self.points.iter().map(|p| p.height).collect()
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

/// The built-in Biome `key` in every region, at its own seed.
#[cfg(test)]
pub(super) fn built_in(key: &str) -> Biomes {
    let library = crate::recipes::builtin_library();
    let recipe = procgena_biome::BiomeRecipe::find(&library, key).unwrap();
    Biomes::alone(&recipe.biome, recipe.default_seed)
}

#[test]
fn survey_covers_the_seeded_region() {
    let biomes = built_in("pine_glade");
    let region = Region::new(&biomes).unwrap();
    let survey = Survey::sample(region.clone(), &biomes, Window::default(), true).unwrap();
    assert!(survey.region.km2 > 1. && survey.span > 1000.);

    // The samples nearest the centre region cover the area it reports.
    let cell = survey.span / survey.n as f64;
    let side = survey.n + 1;
    let position = |i: usize| {
        let at = DVec2::new((i % side) as f64, (i / side) as f64);
        survey.centre + at * cell - 0.5 * survey.span
    };
    let inside: Vec<_> = (0..side * side)
        .map(|i| region.ground.region_at(position(i)) == Some(region.key))
        .collect();
    assert!(inside.contains(&false));
    let area = inside.iter().filter(|&&b| b).count() as f64 * cell.powi(2);
    assert!((area * 1e-6 / survey.region.km2 - 1.).abs() < 0.02);

    // Its patches reach over the border, and its neighbours' into it.
    let owned = |i: usize| survey.owners[i] == region.key;
    assert!((0..inside.len()).any(|i| inside[i] && !owned(i)));
    assert!((0..inside.len()).any(|i| !inside[i] && owned(i)));

    let tags = survey.paint(false, true);
    let coverage = survey.paint(true, false);
    assert_ne!(coverage, survey.paint(false, false));
    let centre = Samples::read(&region.ground, survey.centre, 64., 8, None).unwrap();
    assert_eq!(
        tags[tags.len() / 2][..3],
        centre.labels[centre.labels.len() / 2].landform.colour()
    );
}

#[test]
fn coverage_tells_a_different_neighbour_from_the_centre_biome() {
    let alike = built_in("pine_glade");
    let mixed = Biomes {
        around: built_in("rock_garden").centre,
        ..alike.clone()
    };
    assert!(alike.alike() && !mixed.alike());
    let region = Region::new(&mixed).unwrap();
    assert!(region.suits(&mixed) && !region.suits(&alike));

    // Each sample takes its colour from the rules of the region it names.
    let survey = Survey::sample(region.clone(), &mixed, Window::default(), true).unwrap();
    let rules = mixed.centre.ecotope_rules.len();
    let own: Vec<_> = (0..rules).map(|i| linear(rule_colour(i))).collect();
    for (row, colour) in survey.coverage.densities.iter().zip(&survey.palette) {
        for (&density, &owner) in row.iter().zip(survey.owners.iter()) {
            if density > 0. {
                assert_eq!(own.contains(colour), owner == region.key);
            }
        }
    }

    // Editing a rule keeps the land. Editing the borders doesn't.
    let thinned = mixed.each(|b| b.ecotope_rules.truncate(1));
    assert!(region.suits(&thinned));
    let wider = mixed.each(|b| b.borders.blend_metres += 50.);
    assert!(!region.suits(&wider));
}

#[test]
fn the_biomes_picture_tells_the_centre_regions_cover_from_the_rest() {
    let biomes = Biomes {
        around: built_in("rock_garden").centre,
        ..built_in("pine_glade")
    };
    let region = Region::new(&biomes).unwrap();
    let survey = Survey::sample(region.clone(), &biomes, Window::default(), true).unwrap();
    let picture = survey.paint_biomes();
    let pixels = || picture.iter().zip(survey.owners.iter());
    let own: std::collections::HashSet<_> = pixels()
        .filter(|(_, owner)| **owner == region.key)
        .map(|(colour, _)| *colour)
        .collect();
    let others: std::collections::HashSet<_> = pixels()
        .filter(|(_, owner)| **owner != region.key)
        .map(|(colour, _)| *colour)
        .collect();
    assert!(!own.is_empty() && !others.is_empty() && own.is_disjoint(&others));
}

#[test]
fn orbit_and_refinement_keep_an_off_centre_terrain_point_under_the_camera() {
    let biomes = built_in("pine_glade");
    let region = Region::new(&biomes).unwrap();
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
    let survey = Survey::sample(region.clone(), &biomes, window, false).unwrap();
    let position = region.centre + DVec2::new(point.x.into(), point.z.into()) * region.span;
    assert!(survey.triangle(position).is_some());
    let centre = survey.midpoint();
    let world = region.centre + DVec2::new(centre.x.into(), centre.z.into());
    assert!(world.distance(survey.centre) < 0.001);
    assert!((centre.y + region.origin - region.height(world)).abs() < 0.005);
    view.fit();
    assert_eq!(region.window(view, size), Window::default());
}
#[test]
fn rays_from_the_perspective_camera_find_the_ground_they_show() {
    let biomes = built_in("pine_glade");
    let region = Region::new(&biomes).unwrap();
    let survey = Survey::sample(region.clone(), &biomes, Window::default(), false).unwrap();
    let half = 0.5 * region.span as f32;
    let height = |point: Vec3| point.y - survey.ground_at(point.xz()).y;

    for (zoom, pitch) in [(0.25, 0.6), (1., 1.05), (16., 0.3), (200., 1.54)] {
        let view = View {
            zoom,
            pitch,
            ..Default::default()
        };
        let eye = survey.eye(view);
        assert!(height(eye.at) > 0.);

        // The middle of the picture shows the ground, unless a hill hides it.
        let middle = survey.along(eye.at, eye.ray(Vec2::ZERO)).unwrap();
        assert!(eye.at.distance(middle) < eye.distance() + 0.01 * half);
        for screen in [
            Vec2::new(-0.3, 0.2),
            Vec2::new(0.6, 0.9),
            Vec2::new(0.1, -0.4),
        ] {
            let ray = eye.ray(screen);
            let Some(point) = survey.along(eye.at, ray) else {
                continue;
            };
            let far = eye.at.distance(point);
            assert!(height(point).abs() < 1e-3 * far, "{zoom}: {point}");
            assert!((eye.at + far * ray).distance(point) < 1e-3 * far);
            assert!(point.xz().abs().max_element() <= half * 1.001);
            assert!(survey.nearest(eye.at) <= far);
        }
    }

    // Other rays miss.
    let above = Vec3::new(0., 2. * half, 0.);
    let beside = Vec3::new(3. * half, half, 0.);
    assert!(survey.along(above, Vec3::Y).is_none());
    assert!(survey.along(above, Vec3::NEG_Y).is_some());
    assert!(survey.along(beside, Vec3::X).is_none());
    assert!(survey.along(beside, Vec3::NEG_Y).is_none());
}

#[test]
#[ignore = "benchmarks Biome window sampling"]
fn measure_biome_panning() {
    use std::time::Instant;
    for name in ["pine_glade", "rock_garden"] {
        let b = built_in(name);
        let region = Region::new(&b).unwrap();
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
                    assert!(sample.owners == reference.owners);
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
    let biomes = built_in("pine_glade");
    let region = Region::new(&biomes).unwrap();
    let window = Window {
        level: 4,
        offset: glam::IVec2::new(1, -2),
    };
    let mut old = Survey::sample(region.clone(), &biomes, window, false).unwrap();
    // Tag one interior sample to check that the diagonal overlap actually
    // came from the previous grid, even when a fresh query would look identical.
    let side = old.n + 1;
    let half = old.n / 2;
    let mark = 12345.5;
    let original = old.points[half * side + half].height;
    Arc::make_mut(&mut old.points)[half * side + half].height = mark;
    let old = Arc::new(old);
    let same = old.clone().refine(&biomes, window).unwrap();
    assert!(Arc::ptr_eq(&same, &old));
    let next = Window {
        offset: window.offset + glam::IVec2::new(-1, 2),
        ..window
    };
    let mut moved = old.clone().refine(&biomes, next).unwrap();
    let new_index = (half - old.n / 4) * side + half + old.n / 8;
    assert_eq!(moved.points[new_index].height, mark);
    Arc::make_mut(&mut Arc::get_mut(&mut moved).unwrap().points)[new_index].height = original;
    let fresh = Survey::sample(region.clone(), &biomes, next, false).unwrap();
    assert!(moved.points == fresh.points && moved.coverage.densities == fresh.coverage.densities);
    let other = Region::new(&Biomes {
        seed: biomes.seed + 1,
        ..biomes.clone()
    })
    .unwrap();
    let deeper = Window {
        level: window.level + 1,
        ..window
    };
    for (region, window) in [(region, deeper), (other, next)] {
        let sample =
            Survey::sample_from(region.clone(), &biomes, window, false, Some(&old)).unwrap();
        let fresh = Survey::sample(region, &biomes, window, false).unwrap();
        assert!(
            sample.points == fresh.points
                && sample.labels == fresh.labels
                && sample.owners == fresh.owners
        );
    }
}
