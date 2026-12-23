//! Sample a World's ground on the GPU. Near borders, each sample combines the
//! heights of neighbouring terrains.
use super::*;
use procgena_terrain::{
    RegionKey,
    lookup::{self, Bisector, BlendSource, Candidate, LookupError, Warp},
};
use std::collections::HashMap;

/// Distance from the centre of an 8 × 8 block to its first sample, measured in
/// sample steps.
const BLOCK_REACH: f64 = 4.0 * std::f64::consts::SQRT_2;

/// Maximum number of candidates in one sample block. Keep this in sync with
/// `MOST` in `field.wesl`.
const MAX_LISTED: usize = 96;

/// Largest offset in grid steps used to measure how the ground bends.
/// Beyond this limit, sample the eight surrounding heights separately
/// to avoid adding too many blocks around the grid.
const MOST_RING: f64 = 48.;

/// Distance in metres to each of the four nearby points used to measure
/// slope. Keep this in sync with `EPSILON` in `stencil.wesl`.
const SLOPE_STEP: f64 = 0.03125;

/// Maximum number of distinct regions whose settings a single request can
/// look up, including regions later excluded from the blend.
const MAX_REGIONS: usize = 1 << 16;

/// Caches region settings and shared terrain data for one sampling request.
struct Terrains<'a> {
    world: &'a dyn BlendSource,
    /// Validated settings by region, with the World seed applied.
    options: HashMap<RegionKey, TerrainOptions>,
    /// Index into `reliefs` for each region added to a block.
    indices: HashMap<RegionKey, u32>,
    /// Maps each distinct combination of ground settings to a relief index.
    grounds: HashMap<Vec<u64>, u32>,
    /// Maps each relief to its key in `grounds`.
    keys: Vec<Vec<u64>>,
    reliefs: Vec<Relief>,
}

impl<'a> Terrains<'a> {
    fn new(world: &'a dyn BlendSource) -> Self {
        Self {
            world,
            options: HashMap::new(),
            indices: HashMap::new(),
            grounds: HashMap::new(),
            keys: Vec::new(),
            reliefs: Vec::new(),
        }
    }

    /// Returns cached settings for `key`, loading them on first use. Fails if
    /// the region limit is reached or the settings are missing or invalid.
    fn options(&mut self, key: RegionKey) -> Result<&TerrainOptions, String> {
        if !self.options.contains_key(&key) {
            if self.options.len() >= MAX_REGIONS {
                return Err("The request covers too many regions for the blended ground".into());
            }
            let mut options = self.world.terrain(key)?;
            options.validate().map_err(|e| e.to_string())?;
            options.default_seed = self.world.seed();
            self.options.insert(key, options);
        }
        Ok(&self.options[&key])
    }

    /// Returns the region's configured blend width in metres before any cap.
    fn width(&mut self, key: RegionKey) -> Result<f64, String> {
        Ok(f64::from(self.options(key)?.edges.blend))
    }

    /// Returns the region's index in `reliefs`, registering new noise bands in
    /// `desc` as needed. Regions with identical ground share an index.
    fn terrain(&mut self, desc: &mut Descriptors, key: RegionKey) -> Result<u32, String> {
        if let Some(&known) = self.indices.get(&key) {
            return Ok(known);
        }
        let base = self.options(key)?.base.clone();
        let (mut bands, threshold) = field::relief_bands(&self.options[&key]);
        // Trailing noise layers (octaves) with zero weight add no height.
        // Drop them so equivalent terrains can share an index.
        for band in &mut bands {
            while band.octaves.last().is_some_and(|o| o.weight == 0.) {
                band.octaves.pop();
            }
        }
        let next = self.reliefs.len() as u32;
        let ground = ground_key(&bands, threshold, &base);
        let index = *self.grounds.entry(ground.clone()).or_insert(next);
        if index == next {
            self.keys.push(ground);
            self.reliefs.push(Relief {
                bands: bands.map(|b| desc.band(b)),
                offset: base.elevation,
                erosion: base.erosion,
                threshold,
                stiffness: 0.,
            });
        }
        self.indices.insert(key, index);
        Ok(index)
    }

    /// Groups regions by ground in a stable order determined solely by
    /// ground and region key.
    fn sort(&self, listed: &mut [(Candidate, u32)]) {
        listed.sort_by(|(a, i), (b, j)| {
            let ground = |&terrain: &u32| &self.keys[terrain as usize];
            ground(i).cmp(ground(j)).then(a.key.cmp(&b.key))
        });
    }
}

/// Returns a key for comparing ground heights. Matching keys mean the
/// terrains produce the same ground even if their inactive layers differ.
fn ground_key(bands: &[Band; 4], threshold: f32, base: &procgena_terrain::BaseOptions) -> Vec<u64> {
    // Treat elevations of −0 and +0 as equal.
    let mut key = vec![u64::from((base.elevation + 0.).to_bits())];
    for band in bands {
        key.push(band.octaves.len() as u64);
        if band.octaves.is_empty() {
            continue;
        }
        key.push(u64::from(band.amount.to_bits()));
        key.push(u64::from(band.normalization.to_bits()));
        for octave in &band.octaves {
            key.extend([
                u64::from(octave.seed),
                u64::from(octave.weight.to_bits()),
                octave.transform.x.to_bits(),
                octave.transform.y.to_bits(),
            ]);
        }
    }
    // Only hills use erosion and only mountain ridges use the threshold.
    let [_, hills, _, ridges] = bands;
    key.push(u64::from(!hills.octaves.is_empty()) * u64::from((base.erosion + 0.).to_bits()));
    key.push(u64::from(!ridges.octaves.is_empty()) * u64::from(threshold.to_bits()));
    key
}

/// Candidate data for all sample blocks, packed for `lists` and `pairs` in
/// `field.wesl`.
struct Lists {
    words: Vec<u32>,
    rows: Vec<[f32; 4]>,
    /// Size limit in bytes for each buffer.
    limit: u64,
}

impl Lists {
    pub fn new(blocks: u32, limit: u64) -> Self {
        Self {
            words: vec![0; 3 * blocks as usize],
            rows: Vec::new(),
            limit,
        }
    }

    /// Packs `block` candidates and terrain indices in shader summation order.
    /// Pass the first sample's world position in metres as `origin` and group
    /// candidates with the same terrain together. Returns an error for an
    /// empty `listed`, an oversized list or a buffer beyond its size limit.
    ///
    /// Keep each pair in the same order across requests, even when other
    /// candidates change, so repeated samples agree.
    pub fn block(
        &mut self,
        block: usize,
        origin: DVec2,
        mut listed: Vec<(Candidate, u32)>,
    ) -> Result<(), String> {
        // One terrain index covers the whole block when every candidate has
        // the same ground. No border data is needed.
        let &(_, whole) = listed.first().ok_or("A block of samples has no region")?;
        if listed.iter().all(|&(_, terrain)| terrain == whole) {
            listed = vec![];
        }
        let pairs = listed.len() * listed.len().saturating_sub(1) / 2;
        if listed.len() > MAX_LISTED
            || (self.words.len() + listed.len().max(1)) as u64 * 4 > self.limit
            || (self.rows.len() + listed.len() + pairs) as u64 * 16 > self.limit
        {
            return Err(
                "The samples are too far apart for the blended ground: a block of them spans \
                 too many regions"
                    .into(),
            );
        }
        if listed.is_empty() {
            let header = [self.words.len() as u32, 1, 0];
            self.words[3 * block..3 * block + 3].copy_from_slice(&header);
            self.words.push(whole);
            return Ok(());
        }

        let header = [
            self.words.len() as u32,
            listed.len() as u32,
            self.rows.len() as u32,
        ];
        self.words[3 * block..3 * block + 3].copy_from_slice(&header);
        self.words
            .extend(listed.iter().map(|&(_, terrain)| terrain));

        // Write each width and site position, then the line halfway between
        // each pair of sites. Measure positions and line offsets from the
        // block origin in metres.
        self.rows.extend(listed.iter().map(|(c, _)| {
            let site = (c.site - origin).as_vec2();
            [c.width as f32, site.x, site.y, 0.]
        }));
        for (i, (a, _)) in listed.iter().enumerate() {
            for (b, _) in &listed[i + 1..] {
                let line = Bisector::new(a.site, b.site, origin);
                let normal = line.normal.as_vec2();
                self.rows.push([normal.x, normal.y, line.offset as f32, 0.]);
            }
        }
        Ok(())
    }
}

/// Regions and terrain data for each sample block. Any set of points in
/// those blocks can reuse the lookup.
pub(super) struct Lookup {
    pub settings: Buffer,
    /// Settings for point surveys that skip landforms. Grid surveys always
    /// include landforms, so they leave this unset.
    slopes: Option<Buffer>,
    octaves: Buffer,
    blocks: Buffer,
    reliefs: Buffer,
    lists: Buffer,
    rows: Buffer,
    /// First sample of each block in world coordinates, in metres.
    pub origins: Vec<DVec2>,
}

impl Lookup {
    /// Total buffer size in bytes.
    pub fn size(&self) -> u64 {
        let buffers = [
            &self.settings,
            &self.octaves,
            &self.blocks,
            &self.reliefs,
            &self.lists,
            &self.rows,
        ];
        let all = buffers.into_iter().chain(&self.slopes);
        all.map(Buffer::size).sum()
    }
}

/// Sample positions and storage requirements including the grid margin.
#[derive(Clone, Copy)]
pub(super) struct Layout<'a> {
    /// Sample lattice extended by the required margin.
    lattice: Lattice<'a>,
    /// Total height count, including probe samples.
    len: u64,
    /// Selects which heights to sample. Both detail levels use the same region
    /// lookup for a given set of point blocks.
    pub detail: SurveyDetail,
    /// Shape probe offset in metres, or zero for probes taken from the grid.
    stencil: f64,
    /// Extra reach in metres for heights sampled separately from the grid. For
    /// individual points, allow for a full survey even when skipping
    /// landforms.
    around: f64,
    /// Extra samples on each side of the grid, as in [`Blended`].
    pub margin: u32,
    ring: u32,
    pub count: u32,
}

impl Layout<'_> {
    /// Sample spacing in metres.
    pub fn step(&self) -> f64 {
        self.lattice.step
    }

    /// Bytes required for all heights.
    pub fn bytes(&self) -> u64 {
        self.len * 8
    }

    /// Identifies the sample blocks independently of the point count.
    pub fn blocks(&self) -> [u64; 5] {
        let Lattice {
            first,
            step,
            stride,
            rows,
            ..
        } = self.lattice;
        let [x, z, step] = [first.x, first.y, step].map(f64::to_bits);
        [x, z, step, stride.into(), rows.into()]
    }
}

/// Sampled ground, with the buffers that locate its samples.
pub(super) struct Blended {
    /// Ground height and World elevation for each sample, followed by any
    /// separately sampled probes. When `ring` is nonzero, the grid includes
    /// the margin and supplies the shape probes. Only slope probes follow.
    pub heights: Buffer,
    pub positions: Buffer,
    /// Number of samples per row, including both margins.
    pub stride: u32,
    /// Number of extra samples on each side of the grid, rounded up to
    /// a whole number of blocks.
    pub margin: u32,
    /// Offset along each applicable axis to the eight heights used to
    /// measure how the ground bends, in grid steps. Zero when the grid
    /// doesn't supply these heights.
    pub ring: u32,
    /// Number of requested positions, excluding the margin and probes.
    pub count: u32,
}

impl Generator {
    /// Records GPU commands in `encoder` to sample the blended ground of
    /// `world` over `grid`. The ground height includes the World's underlying
    /// elevation. Use 1 to 8 chunks per axis at a supported level.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid grid, an out-of-range search, invalid
    /// World settings or a missing or invalid terrain. Sampling also fails if
    /// the spacing could span too many regions, the request covers too many
    /// regions or the data exceeds device limits.
    pub fn sample_blended(
        &self,
        encoder: &mut CommandEncoder,
        grid: Grid,
        world: &dyn BlendSource,
    ) -> Result<Field, String> {
        grid.check()?;
        let tolerance = world.mesh_tolerance();
        ground::check_tolerance(&tolerance, grid, false)?;
        let heights = self.blend_lattice(encoder, grid.into(), world)?.heights;
        Ok(self.finish_grid(encoder, grid, heights, None, tolerance))
    }

    /// Records GPU commands in `encoder` to sample `world` on a rectangular
    /// grid starting at `first` in world metres. Supply non-zero `width` and
    /// `depth` and a positive spacing `step` in metres along both axes.
    ///
    /// The buffer contains `width × depth` pairs of `f32` values, with x
    /// varying fastest. Each pair gives the ground height followed by the
    /// underlying World elevation, both in metres.
    ///
    /// # Errors
    ///
    /// Returns an error if `first` is non-finite, either dimension is zero or
    /// `step` fails to convert to a positive normal `f32`. The same search,
    /// terrain and device limits apply as for
    /// [`sample_blended`](Self::sample_blended). The spacing limit applies
    /// even to a single sample.
    pub fn sample_blended_area(
        &self,
        encoder: &mut CommandEncoder,
        world: &dyn BlendSource,
        first: DVec2,
        step: f64,
        width: u32,
        depth: u32,
    ) -> Result<Buffer, String> {
        let lattice = Lattice {
            first: first + step,
            step,
            stride: width,
            rows: depth,
            survey: false,
            sites: None,
        };
        Ok(self.blend_lattice(encoder, lattice, world)?.heights)
    }

    pub(super) fn blend_lattice(
        &self,
        encoder: &mut CommandEncoder,
        lattice: Lattice<'_>,
        world: &dyn BlendSource,
    ) -> Result<Blended, String> {
        let layout = self.layout(lattice, world, SurveyDetail::Landforms)?;
        let lookup = self.look_up(&layout, world)?;
        Ok(self.sample_layout(encoder, &layout, &lookup, None))
    }

    /// Plans the heights to sample for `lattice` at the scale of `world`. Use
    /// [`SurveyDetail::Slopes`] only for individual points. Passing it for a
    /// grid triggers a debug assertion. Returns an error for an invalid scale
    /// or lattice, or if the samples exceed device limits.
    pub(super) fn layout<'a>(
        &self,
        lattice: Lattice<'a>,
        world: &dyn BlendSource,
        detail: SurveyDetail,
    ) -> Result<Layout<'a>, String> {
        let Lattice {
            first,
            step,
            stride,
            rows,
            survey,
            sites,
        } = lattice;
        debug_assert!(detail == SurveyDetail::Landforms || sites.is_some());
        let limits = self.device.limits();
        let limit = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);

        // A survey probes the ground around each position for its landform.
        let scale = world.scale();
        if !scale.is_valid() {
            return Err("The World's scale must be finite and positive".into());
        }
        let shape = procgena_terrain::SHAPE_STEP * scale.horizontal;
        let count = sites.map_or(u64::from(stride) * u64::from(rows), |(_, n)| n.into());
        let ring = (survey && sites.is_none())
            .then(|| ring(shape, step))
            .flatten();

        // When shape probes land on grid points, extend the grid so even
        // positions at the edge can use those heights. Adding whole blocks
        // keeps block boundaries aligned across overlapping requests.
        let margin = ring.map_or(0, |ring| ring.next_multiple_of(SAMPLE_BLOCK));
        let first = first - f64::from(margin) * step;
        let wider = |n: u32| n.checked_add(2 * margin);
        let (Some(stride), Some(rows)) = (wider(stride), wider(rows)) else {
            return Err("Invalid or oversized terrain lattice".into());
        };
        let (len, stencil) = match (survey, ring) {
            (true, Some(_)) => {
                let lattice = u64::from(stride) * u64::from(rows);
                (lattice.saturating_add(count.saturating_mul(4)), 0.)
            }
            (true, None) => (count.saturating_mul(detail.heights().into()), shape),
            (false, _) => (count, 0.),
        };

        // Allow for probes sampled separately from the grid. If the grid
        // supplies the shape probes, only the slope probes need extra room.
        let around = if survey { stencil.max(SLOPE_STEP) } else { 0. };
        if !first.is_finite()
            || !(step as f32).is_normal()
            || step <= 0.
            || count == 0
            || len > limit / 8
            || len.div_ceil(64) > u64::from(limits.max_compute_workgroups_per_dimension)
        {
            return Err("Invalid or oversized terrain lattice".into());
        }
        Ok(Layout {
            lattice: Lattice {
                first,
                stride,
                rows,
                ..lattice
            },
            len,
            detail,
            stencil,
            around,
            margin,
            ring: ring.unwrap_or(0),
            count: count as u32,
        })
    }

    /// Finds the regions that can affect each block in `layout`. Point surveys
    /// of the same blocks can reuse the result at either detail level. Returns
    /// an error for invalid World data or if the lookup exceeds region,
    /// coordinate or storage limits.
    pub(super) fn look_up(
        &self,
        layout: &Layout<'_>,
        world: &dyn BlendSource,
    ) -> Result<Lookup, String> {
        let &Layout {
            lattice,
            stencil,
            around,
            margin,
            ring,
            count,
            ..
        } = layout;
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

        // All regions share the underlying elevation and border warp.
        let e = world.elevation();
        e.validate().map_err(|e| e.to_string())?;
        let graph = world.graph();
        let warp = Warp::new(world.seed(), &graph.options().warp).map_err(|e| e.to_string())?;
        let mut desc = Descriptors::default();
        let elevation = field::elevation_bands(world.seed(), e).map(|b| desc.band(b));
        let warp_bands = warp.bands().clone().map(|b| desc.band(b));

        // Spacing must respect the candidate limit everywhere in the World,
        // even for a single sample.
        let reach = BLOCK_REACH * step + std::f64::consts::SQRT_2 * around;
        let widest = world.max_blend().min(0.5 * graph.options().size);
        if widest < f64::from(procgena_terrain::MIN_BLEND) {
            return Err("The widest blend of a world is narrower than any blend may be".into());
        }
        let most = lookup::most_on_ground(graph, &warp, reach, widest);
        if most.is_nan() || most > MAX_LISTED as f64 {
            return Err(
                "The samples are too far apart for the blended ground: a block of them spans \
                 too many regions"
                    .into(),
            );
        }

        // Build a candidate list for each block, including the outer samples.
        let nx = (stride + 7).div_ceil(8);
        let nz = (rows + 7).div_ceil(8);
        let mut terrains = Terrains::new(world);
        let mut lists = Lists::new(nx * nz, limit);
        let mut origins = Vec::with_capacity((nx * nz) as usize);

        // Skip region lookups for whole blocks beyond the reach of any
        // probe. Rounding up the margin can add blocks in unknown regions.
        let spare = margin - ring;
        let read = |block: u32, samples: u32| {
            let last = block * SAMPLE_BLOCK;
            last >= spare && (last + 1).saturating_sub(SAMPLE_BLOCK) < samples - spare
        };
        for z in 0..nz {
            for x in 0..nx {
                let origin = first + (DVec2::new(x.into(), z.into()) - 1.) * (8. * step);
                if !read(x, stride) || !read(z, rows) {
                    origins.push(origin);
                    continue;
                }
                let centre = origin + DVec2::splat(4. * step);
                let candidates =
                    lookup::candidates_on_ground(graph, &warp, centre, reach, widest, |key| {
                        terrains.width(key)
                    })
                    .map_err(|error| match error {
                        LookupError::OutOfRange => error.to_string(),
                        LookupError::Width(reason) => reason,
                    })?;
                let mut listed = Vec::with_capacity(candidates.len());
                for candidate in candidates {
                    listed.push((candidate, terrains.terrain(&mut desc, candidate.key)?));
                }
                terrains.sort(&mut listed);
                lists.block(origins.len(), origin, listed)?;
                origins.push(origin);
            }
        }

        // With all terrain bands registered, check storage before computing
        // each octave's coordinates for every block.
        let blocks = origins.len() as u64;
        if e.bumps.len() as u64 + 1 > limit / (blocks * 16)
            || desc.octaves.len() as u64 * 32 * blocks > limit
            || terrains.reliefs.len() as u64 * size_of::<Relief>() as u64 > limit
            || lists.rows.iter().flatten().any(|v| !v.is_finite())
        {
            return Err("Blended terrain descriptors exceed storage or coordinate limits".into());
        }
        let span = if sites.is_some() { 8. } else { 7. } * step + around;
        for &origin in &origins {
            desc.block(e, origin, span)?;
        }

        let params = Params {
            elevation,
            relief: Zeroable::zeroed(),
            warp: warp_bands,
            tilt: e.tilt.as_vec2().to_array(),
            step: step as f32,
            stride,
            blocks: nx,
            octaves: desc.octaves.len() as u32,
            bumps: e.bumps.len() as u32,
            zone_count: 0,
            edge_count: 0,
            open: 0,
            stencil: stencil as f32,
            bump_base: desc.blocks.len() as u32,
            extent: if sites.is_some() {
                (f64::from(stride) * step) as f32
            } else {
                0.
            },
            margin,
            ring,
            sites: if margin > 0 { count } else { 0 },
            probes: if survey {
                SurveyDetail::Landforms.heights()
            } else {
                1
            },
            pad: 0,
            zones: Zeroable::zeroed(),
            edges: Zeroable::zeroed(),
        };
        let slopes = Params {
            probes: SurveyDetail::Slopes.heights(),
            ..params
        };
        desc.blocks.extend_from_slice(&desc.bumps);
        Ok(Lookup {
            settings: upload(d, "field settings", &[params]),
            slopes: sites.map(|_| upload(d, "slope survey settings", &[slopes])),
            octaves: upload(d, "octaves", &desc.transforms),
            blocks: upload(d, "field origins and bumps", &desc.blocks),
            reliefs: upload(d, "terrains", &terrains.reliefs),
            lists: upload(d, "candidate regions", &lists.words),
            rows: upload(d, "candidate widths and pairs", &lists.rows),
            origins,
        })
    }

    /// Records sampling commands for `layout` in `encoder`. Supply a `lookup`
    /// with the same first sample, spacing and size. Results start at the
    /// beginning of `heights`, or in a new buffer if omitted.
    pub(super) fn sample_layout(
        &self,
        encoder: &mut CommandEncoder,
        layout: &Layout<'_>,
        lookup: &Lookup,
        heights: Option<&Buffer>,
    ) -> Blended {
        let d = &self.device;
        let bytes = layout.bytes();
        let sites = layout.lattice.sites;
        let positions = sites.map_or(&lookup.blocks, |(buffer, _)| buffer).clone();
        let heights = match heights {
            Some(heights) => heights.clone(),
            None => storage(d, "blended terrain field", bytes, U::COPY_SRC),
        };
        let settings = match layout.detail {
            SurveyDetail::Landforms => &lookup.settings,
            SurveyDetail::Slopes => lookup
                .slopes
                .as_ref()
                .expect("only points are surveyed without landforms"),
        };
        let whole = |i: u32, buffer| (i, buffer, Buffer::size(buffer));
        let mut pass = encoder.begin_compute_pass(&Default::default());
        self.k
            .sample_blended
            .bind_sized(
                d,
                &[
                    whole(0, settings),
                    whole(1, &lookup.octaves),
                    whole(2, &lookup.blocks),
                    whole(3, &positions),
                    (4, &heights, bytes),
                    whole(8, &lookup.reliefs),
                    whole(9, &lookup.lists),
                    whole(10, &lookup.rows),
                ],
            )
            .run(&mut pass, (layout.len as u32).div_ceil(64));
        Blended {
            heights,
            positions,
            stride: layout.lattice.stride,
            margin: layout.margin,
            ring: layout.ring,
            count: layout.count,
        }
    }
}

/// Returns the shape probe offset in grid steps. Both the offset
/// `shape` along an axis and the grid spacing `step` are in metres.
/// Returns `None` unless the offset spans 1 to [`MOST_RING`] whole steps.
///
/// Keep this choice independent of the grid dimensions. Sampling probes
/// separately can round heights differently and change the landform
/// assigned to a position shared by two grids.
fn ring(shape: f64, step: f64) -> Option<u32> {
    let ring = shape / step;
    ((1.0..=MOST_RING).contains(&ring) && ring.fract() == 0.).then_some(ring as u32)
}
