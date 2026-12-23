//! Evaluate resolved regional plans on chunk lattices or arbitrary survey
//! positions. The host only packs spatial control data and a segment index.
use super::blended::Blended;
use super::*;
use procgena_terrain::field::{Cut, RegionPlan};
use procgena_terrain::{
    ChunkSource, FeatureLevel, Flags, Labels, Landform, RegionKey, SHAPE_CURVATURE, SHAPE_STEP,
    WorldScale,
};

/// Number of heights needed to survey one position. This includes the
/// height there, eight nearby heights to measure how the ground bends,
/// and four more to measure slope. Each stored sample takes 8 bytes.
/// Grid positions can share samples.
pub const PROBES: u32 = 13;
const CELL: f64 = 64.;

/// Whether to identify the landform at each survey point. Both options measure
/// height and slope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurveyDetail {
    /// Sample 13 heights per point to identify landforms such as ridges and
    /// valleys.
    Landforms,
    /// Sample five heights per point and set [`AreaSample::landform`] to
    /// [`AreaSample::UNLABELLED`]. All other fields are bit-for-bit identical
    /// to those from [`Self::Landforms`].
    Slopes,
}

impl SurveyDetail {
    /// Returns the number of heights sampled per point, including the height
    /// at the point itself.
    pub const fn heights(self) -> u32 {
        match self {
            Self::Landforms => PROBES,
            Self::Slopes => 5,
        }
    }
}

/// One row-major survey result. Gradients are symmetric differences over a
/// 1/16 m interval; the bending stencil is scaled with the regional plan.
#[repr(C)]
#[derive(Debug, Clone, Copy, Zeroable, Pod)]
pub struct AreaSample {
    pub height: f32,
    pub elevation: f32,
    pub gradient: [f32; 2],
    /// Index into [`Landform::ALL`]. A [`SurveyDetail::Slopes`] survey sets
    /// this to [`Self::UNLABELLED`].
    pub landform: u32,
    /// Bits in [Flags::NAMED] order.
    pub flags: u32,
    pub water_distance: f32,
    pub road_distance: f32,
    /// The [`RegionKey`] of the region whose cover takes this position, x
    /// then z. Zero unless the survey is of a World's cover (see
    /// [`Generator::sample_cover_area`]).
    pub region: [i32; 2],
}
impl AreaSample {
    /// Value of [`Self::landform`] when the survey skipped landforms. Check
    /// for this value before calling [`Self::labels`].
    pub const UNLABELLED: u32 = u32::MAX;

    /// The key in [`region`](Self::region).
    pub fn region_key(&self) -> RegionKey {
        RegionKey(self.region.into())
    }

    /// Returns the landform and flags at this point. If the survey skipped
    /// landforms, read the flag bits from [`Self::flags`] directly.
    ///
    /// # Panics
    ///
    /// Panics if [`Self::landform`] is [`Self::UNLABELLED`] or any other
    /// invalid index into [`Landform::ALL`].
    pub fn labels(&self) -> Labels {
        assert_ne!(
            self.landform,
            Self::UNLABELLED,
            "This survey didn't measure landforms"
        );
        let mut flags = Flags::NONE;
        for (i, (flag, _)) in Flags::NAMED.into_iter().enumerate() {
            if self.flags & (1 << i) != 0 {
                flags |= flag;
            }
        }
        Labels {
            landform: Landform::ALL[self.landform as usize],
            flags,
        }
    }
}

/// The square World blocks that arbitrary points are sampled in.
///
/// A point gets the same bits from every request with the same `width`,
/// provided its offset from `origin` is a multiple of 1/256 m.
#[derive(Clone, Copy, Debug)]
pub struct PointBlocks {
    /// World position the points are relative to. It must be a multiple of
    /// `width` on each axis.
    pub origin: DVec2,
    /// How far the points lie from `origin` along either axis, in metres:
    /// less than 1024 blocks and less than 32,768 m.
    pub reach: f64,
    /// Width of a block in metres: a power of two up to 4096.
    pub width: f64,
}

impl PointBlocks {
    /// The lattice whose blocks hold `count` points at `positions`. Checks
    /// that the blocks are aligned and that `device` can read the points.
    pub(super) fn lattice<'a>(
        self,
        device: &wgpu::Device,
        positions: &'a Buffer,
        count: u32,
    ) -> Result<Lattice<'a>, String> {
        let lattice = self.around((positions, count))?;
        if positions.size() < u64::from(count) * 16
            || !positions.usage().contains(U::STORAGE)
            || positions.size() > device.limits().max_storage_buffer_binding_size
        {
            return Err("Expected terrain points in a readable vec4f storage buffer".into());
        }
        Ok(lattice)
    }

    /// Builds a lattice for `sites`, a buffer of any format paired with its
    /// point count. Rejects misaligned blocks.
    pub(super) fn around(self, sites: (&Buffer, u32)) -> Result<Lattice<'_>, String> {
        let Self {
            origin,
            reach,
            width: block,
        } = self;
        // A point at exactly `reach` belongs to the block starting there.
        let blocks = (reach / block).floor() + 1.;
        if !(1. / 256.0..=4096.).contains(&block)
            || block.log2().fract() != 0.
            || (origin / block).fract() != DVec2::ZERO
            || !(1.0..=1024.).contains(&blocks)
            || blocks * block > 32_768.
        {
            return Err(
                "Terrain points need a power-of-two block, an origin on one and a reach under \
                 1024 blocks and 32 km"
                    .into(),
            );
        }
        Ok(Lattice {
            first: origin - blocks * block,
            step: block / f64::from(SAMPLE_BLOCK),
            stride: 2 * blocks as u32 * SAMPLE_BLOCK,
            rows: 2 * blocks as u32 * SAMPLE_BLOCK,
            survey: true,
            sites: Some(sites),
        })
    }
}

/// A GPU survey, one [AreaSample] for each requested position.
pub struct Area {
    pub(super) samples: Buffer,
}
impl Area {
    pub fn samples(&self) -> &Buffer {
        &self.samples
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Settings {
    first: [f32; 2],
    step: f32,
    stride: u32,
    cells: [i32; 2],
    columns: u32,
    rows: u32,
    gully: [i32; 2],
    seed: u32,
    edges: u32,
    count: u32,
    stencil: f32,
    curvature: f32,
    points: u32,
    /// Offset to the shape probes in grid steps, or zero for separate
    /// probes. Together with `margin`, this locates them in [`Blended`].
    ring: u32,
    margin: u32,
    /// Number of heights per point. Only a full survey includes the eight
    /// heights used to classify the landform.
    probes: u32,
    pad: u32,
}

/// Returns the bend in 1/m at which ground counts as curved at `scale`.
fn curvature(scale: WorldScale) -> f32 {
    (f64::from(SHAPE_CURVATURE) * scale.vertical / scale.horizontal.powi(2)) as f32
}

impl Settings {
    /// Configures a survey of ground without water or roads. Use the same
    /// World scale and survey detail that produced `ground`.
    pub(super) fn natural(ground: &Blended, scale: WorldScale, detail: SurveyDetail) -> Self {
        Self {
            probes: detail.heights(),
            count: ground.count,
            stride: ground.stride,
            ring: ground.ring,
            margin: ground.margin,
            stencil: (SHAPE_STEP * scale.horizontal) as f32,
            curvature: curvature(scale),
            ..Self::zeroed()
        }
    }
}

/// Water and road stations share the first two rows. For water, ab and
/// cd hold left/right geometry at each end; for a road these hold section
/// parameters and the two open-end frames.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Station {
    line: [f32; 4],
    section: [f32; 4],
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
    d: [f32; 4],
    road: u32,
    pond: u32,
    depth: f32,
    gullies: u32,
}

fn pair(a: DVec2, b: DVec2) -> [f32; 4] {
    [a.x as f32, a.y as f32, b.x as f32, b.y as f32]
}

impl Station {
    fn pack(cut: Cut, origin: DVec2) -> (Self, DVec2, DVec2) {
        let mut out = Self::zeroed();
        let (points, levels, widths, reach) = match cut {
            Cut::Water {
                points,
                levels,
                half_width,
                depth,
                valley,
                gullies,
            } => {
                let [[a, b], [c, d]] = valley;
                let pad = |[x, y, z]: [f32; 3]| [x, y, z, 0.];
                [out.a, out.b, out.c, out.d] = [a, b, c, d].map(pad);
                out.depth = depth;
                out.pond = u32::from(points[0] == points[1]);
                out.gullies = u32::from(gullies);
                (
                    points,
                    levels,
                    [half_width; 2],
                    valley
                        .as_flattened()
                        .iter()
                        .map(|v| v[2])
                        .fold(0., f32::max),
                )
            }
            Cut::Road {
                road,
                points,
                levels,
                half_widths,
                sections,
                ends,
            } => {
                out.road = road + 1;
                [out.a, out.b] = sections;
                [out.c, out.d] =
                    ends.map(|e| e.map_or([0.; 4], |(at, dir)| pair(at - origin, dir)));
                (points, levels, half_widths, field::BANK_REACH)
            }
        };
        let [a, b] = points.map(|p| p - origin);
        out.line = pair(a, b);
        out.section = [levels[0], levels[1], widths[0], widths[1]];
        let radius = f64::from(widths[0].max(widths[1]) + reach);
        (out, a.min(b) - radius, a.max(b) + radius)
    }
}

struct Index {
    settings: Settings,
    edges: Vec<[f32; 4]>,
    stations: Vec<Station>,
    cells: Vec<u32>,
}
impl Index {
    fn new(
        plan: &RegionPlan,
        lattice: Lattice<'_>,
        min: DVec2,
        max: DVec2,
        limit: u64,
    ) -> Result<Self, String> {
        let Lattice {
            first,
            step,
            stride,
            rows,
            sites,
            survey,
        } = lattice;
        // 320 metres aligns both gully octaves and the feature index. Use a
        // region-stable origin so adjacent chunks share sub-metre offsets.
        let origin = (plan.anchor / 320.).floor() * 320.;
        let scale = plan.scale;
        let shape = if survey {
            SHAPE_STEP * scale.horizontal
        } else {
            0.
        };
        let halo = shape.max(0.03125);
        let low = ((min - origin - halo) / CELL).floor();
        let high = ((max - origin + halo) / CELL).floor();
        let size = high - low + 1.;
        if !size.is_finite()
            || size.element_product() > 1_048_576.
            || (origin / 20.).abs().max_element()
                + ((max - origin).abs().max_element() + (min - origin).abs().max_element()) / 20.
                + 2.
                >= i32::MAX as f64
        {
            return Err("Terrain feature index outside its supported range".into());
        }
        let [w, h] = size.as_uvec2().to_array();
        let mut cells = vec![Vec::new(); (w * h) as usize];
        let mut stations = Vec::with_capacity(plan.cuts.len());
        let mut words = 3 * u64::from(w * h);
        for cut in &plan.cuts {
            let (station, lo, hi) = Station::pack(*cut, origin);
            if lo.cmpgt(max - origin + halo).any() || hi.cmplt(min - origin - halo).any() {
                continue;
            }
            let begin = ((lo / CELL).floor() - low).max(DVec2::ZERO).as_uvec2();
            let end = ((hi / CELL).floor() - low).min(size - 1.).as_uvec2();
            words += u64::from(end.x - begin.x + 1) * u64::from(end.y - begin.y + 1);
            if words * 4 > limit
                || (stations.len() as u64 + 1) * size_of::<Station>() as u64 > limit
            {
                return Err("Terrain station index exceeds storage limit".into());
            }
            for z in begin.y..=end.y {
                for x in begin.x..=end.x {
                    cells[(z * w + x) as usize].push(stations.len() as u32);
                }
            }
            stations.push(station);
        }
        let mut packed = vec![0u32; cells.len() * 3];
        for (k, mut list) in cells.into_iter().enumerate() {
            list.sort_by_key(|i| stations[*i as usize].road);
            let start = packed.len() as u32;
            let middle = list.partition_point(|i| stations[*i as usize].road == 0);
            packed[3 * k] = start;
            packed[3 * k + 1] = start + middle as u32;
            packed[3 * k + 2] = start + list.len() as u32;
            packed.extend(list);
        }
        if plan.boundary.len() as u64 * 16 > limit {
            return Err("Terrain ownership polygon exceeds storage limit".into());
        }
        let edges = plan
            .boundary
            .iter()
            .map(|[a, b]| pair(*a - origin, *b - origin))
            .collect();
        let start = if sites.is_some() {
            first + f64::from(stride) * step * 0.5
        } else {
            first - step
        };
        let settings = Settings {
            first: (start - origin).as_vec2().to_array(),
            step: step as f32,
            stride,
            cells: low.as_ivec2().to_array(),
            columns: w,
            rows: h,
            gully: (origin / 40.).as_ivec2().to_array(),
            seed: field::GULLY_SEED,
            edges: plan.boundary.len() as u32,
            count: sites.map_or(stride * rows, |(_, n)| n),
            stencil: shape as f32,
            curvature: curvature(scale),
            points: u32::from(sites.is_some()),
            ring: 0,
            margin: 0,
            probes: PROBES,
            pad: 0,
        };
        Ok(Self {
            settings,
            edges,
            stations,
            cells: packed,
        })
    }
}

pub(super) struct Evaluation {
    pub heights: Buffer,
    context: Buffer,
    settings: Buffer,
}

impl Generator {
    pub(super) fn evaluate(
        &self,
        encoder: &mut CommandEncoder,
        source: &dyn ChunkSource,
        lattice: Lattice<'_>,
    ) -> Result<Evaluation, String> {
        let Lattice {
            first,
            step,
            stride,
            rows,
            survey,
            sites,
        } = lattice;
        let d = &self.device;
        let limits = d.limits();
        let limit = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);
        let count = sites.map_or(u64::from(stride) * u64::from(rows), |(_, n)| u64::from(n));
        let len = count.saturating_mul(if survey { PROBES.into() } else { 1 });
        if !first.is_finite()
            || !(step as f32).is_normal()
            || step <= 0.
            || count == 0
            || len > limit / 8
            || count > limit / size_of::<AreaSample>() as u64
            || len.div_ceil(64) > u64::from(limits.max_compute_workgroups_per_dimension)
        {
            return Err("Invalid or oversized terrain survey".into());
        }
        let min = if sites.is_some() { first } else { first - step };
        let spans = DVec2::new(f64::from(stride), f64::from(rows));
        let max = min + if sites.is_some() { spans } else { spans - 1. } * step;
        let plans = source.field_plans(min, max, FeatureLevel::FINEST)?;
        let heights = storage(d, "carved field", len * 8, U::COPY_SRC);
        let context = storage(d, "water and road context", count * 16, U::COPY_SRC);
        let mut settings = None;
        for plan in plans {
            let index = Index::new(&plan, lattice, min, max, limit)?;
            let descriptor = Source {
                terrain: plan.terrain.clone(),
                world_seed: plan.world_seed,
                elevation: plan.elevation.clone(),
                border: None,
            };
            let natural = self.sample_lattice(encoder, lattice, &descriptor, None, Some(&plan))?;
            let params = upload(d, "feature parameters", &[index.settings]);
            let edges = upload(d, "ownership polygon", &index.edges);
            let stations = upload(d, "water and road stations", &index.stations);
            let cells = upload(d, "feature cells", &index.cells);
            let positions = sites.map_or(&edges, |(points, _)| points);
            self.k
                .carve
                .bind(
                    d,
                    &[
                        (0, &params),
                        (1, &edges),
                        (2, &stations),
                        (3, &cells),
                        (4, &natural),
                        (5, &heights),
                        (6, &context),
                        (7, positions),
                    ],
                )
                .run(
                    &mut encoder.begin_compute_pass(&Default::default()),
                    (len as u32).div_ceil(64),
                );
            settings = Some(params);
        }
        Ok(Evaluation {
            heights,
            context,
            settings: settings.ok_or("No terrain field plans")?,
        })
    }

    /// Assemble the finest regional plans over a regular chunk grid. Both
    /// shared-edge contracts and mesh refinement use the carved elevations.
    pub fn sample_planned(
        &self,
        encoder: &mut CommandEncoder,
        grid: Grid,
        source: &dyn ChunkSource,
    ) -> Result<Field, String> {
        grid.check()?;
        let tolerance = source.tin_tolerance();
        ground::check_tolerance(&tolerance, grid, true)?;
        let product = self.evaluate(encoder, source, grid.into())?;
        Ok(self.finish_grid(
            encoder,
            grid,
            product.heights,
            Some(product.context),
            tolerance,
        ))
    }

    /// Sample a rectangular survey lattice at arbitrary world spacing. The
    /// first position is the first sample, with X advancing fastest.
    ///
    /// Two requests give a shared position the same bits when `first` and
    /// `step` are multiples of 1/256 m, and their first samples are a
    /// multiple of [`SAMPLE_BLOCK`] samples apart on each axis. Otherwise
    /// the results can differ in their last bits.
    pub fn sample_area(
        &self,
        encoder: &mut CommandEncoder,
        source: &dyn ChunkSource,
        first: DVec2,
        step: f64,
        width: u32,
        depth: u32,
    ) -> Result<Area, String> {
        self.survey(
            encoder,
            source,
            Lattice {
                first: first + step,
                step,
                stride: width,
                rows: depth,
                survey: true,
                sites: None,
            },
        )
    }

    /// Classify caller-owned points. Each input is a storage vec4f with XZ
    /// relative to the blocks' origin in its first two floats. A zero in the
    /// last float marks a point as unused: it costs next to nothing, and its
    /// sample means nothing. The output retains the input order.
    pub fn sample_points(
        &self,
        encoder: &mut CommandEncoder,
        source: &dyn ChunkSource,
        blocks: PointBlocks,
        positions: &Buffer,
        count: u32,
    ) -> Result<Area, String> {
        let lattice = blocks.lattice(&self.device, positions, count)?;
        self.survey(encoder, source, lattice)
    }

    fn survey(
        &self,
        encoder: &mut CommandEncoder,
        source: &dyn ChunkSource,
        lattice: Lattice<'_>,
    ) -> Result<Area, String> {
        let out = self.evaluate(encoder, source, lattice)?;
        let count = out.context.size() / 16;
        let d = &self.device;
        let samples = storage(
            d,
            "terrain survey labels",
            count * size_of::<AreaSample>() as u64,
            U::COPY_SRC,
        );
        self.k
            .survey_labels
            .bind(
                d,
                &[
                    (0, &out.settings),
                    (5, &out.heights),
                    (6, &out.context),
                    (8, &samples),
                ],
            )
            .run(
                &mut encoder.begin_compute_pass(&Default::default()),
                (count as u32).div_ceil(64),
            );
        Ok(Area { samples })
    }
}
