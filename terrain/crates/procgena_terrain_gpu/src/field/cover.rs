//! Survey a World's blended ground on the GPU and share its cover out among
//! the regions, one region to each spot.
use super::blended::{BLOCK_REACH, Blended, Lists, MAX_LISTED};
use super::*;
use procgena_terrain::{
    RegionKey,
    lookup::{self, CoverPatches, CoverSource, LookupError, Warp},
};
use std::collections::HashMap;

/// Fine cells along the side of a coarse cell of a region's pattern. The fine
/// ones roughen the edges of the patches.
const FINENESS: f64 = 3.;

/// A region's pattern of patches seen from one sample block. Matches
/// `patches.wesl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Patch {
    cell: [i32; 2],
    fraction: [f32; 2],
    fine_cell: [i32; 2],
    fine_fraction: [f32; 2],
    axis: [f32; 2],
    seed: u32,
    fineness: f32,
    region: [i32; 2],
}

impl Patch {
    fn new(key: RegionKey, cover: CoverPatches, origin: DVec2) -> Result<Self, String> {
        // Turn every region's pattern its own way, so that the squares it is
        // built from never line up with the World's axes or a neighbour's.
        let angle = f64::from(cover.seed) / f64::from(u32::MAX) * std::f64::consts::TAU;
        let axis = DVec2::from_angle(angle) / cover.wavelength;
        let at = DVec2::new(axis.dot(origin), axis.perp_dot(origin));
        let fine = at * FINENESS;
        if fine.abs().max_element() + 4096. >= f64::from(i32::MAX) {
            return Err("Cover patches outside supported coordinate range".into());
        }
        let split = |v: DVec2| {
            let cell = v.floor();
            (cell.as_ivec2().to_array(), (v - cell).as_vec2().to_array())
        };
        let ((cell, fraction), (fine_cell, fine_fraction)) = (split(at), split(fine));
        Ok(Self {
            cell,
            fraction,
            fine_cell,
            fine_fraction,
            axis: axis.as_vec2().to_array(),
            seed: cover.seed,
            fineness: FINENESS as f32,
            region: key.0.to_array(),
        })
    }
}

/// Caches the cover settings of the regions one request looks up.
struct Covers<'a> {
    world: &'a dyn CoverSource,
    known: HashMap<RegionKey, CoverPatches>,
}

impl Covers<'_> {
    /// Returns the checked settings for `key`, loading them on first use.
    fn get(&mut self, key: RegionKey) -> Result<CoverPatches, String> {
        if let Some(&known) = self.known.get(&key) {
            return Ok(known);
        }
        let cover = self.world.cover(key)?;
        let least = f64::from(procgena_terrain::MIN_BLEND);
        if !cover.width.is_finite() || cover.width < least {
            return Err(format!(
                "Cover must blend over a finite width of at least {least} m"
            ));
        }
        if !(1.0..=4096.).contains(&cover.wavelength) {
            return Err("Cover patches must be 1 to 4096 m wide".into());
        }
        self.known.insert(key, cover);
        Ok(cover)
    }
}

impl Generator {
    /// Records GPU commands in `encoder` to survey the blended ground of
    /// `world` on a rectangular grid, and to give every position's cover to
    /// one region (see [`CoverSource`]). The grid starts at `first` in world
    /// metres, with `width × depth` positions spaced `step` metres apart. The
    /// samples run along x first.
    ///
    /// The ground has no rivers or roads: no position is flagged as wet or as
    /// road, and each `water_distance` and `road_distance` is the farthest a
    /// survey reports.
    ///
    /// Two requests give a shared position the same bits when `first` and
    /// `step` are multiples of 1/256 m, and their first samples are a
    /// multiple of [`SAMPLE_BLOCK`] samples apart on each axis. Otherwise
    /// the results can differ in their last bits.
    ///
    /// # Errors
    ///
    /// Fails as [`sample_blended_area`](Self::sample_blended_area) does, and
    /// if a region's cover settings are missing or out of range.
    pub fn sample_cover_area(
        &self,
        encoder: &mut CommandEncoder,
        world: &dyn CoverSource,
        first: DVec2,
        step: f64,
        width: u32,
        depth: u32,
    ) -> Result<Area, String> {
        let lattice = Lattice {
            first: first + step,
            step,
            stride: width,
            rows: depth,
            survey: true,
            sites: None,
        };
        self.survey_cover(encoder, lattice, world)
    }

    /// Surveys points of your own as
    /// [`sample_cover_area`](Self::sample_cover_area) surveys a grid. Each
    /// input is a storage `vec4f` holding x and z relative to the blocks'
    /// origin in its first two floats. A zero in the last float marks a point
    /// as unused: it costs next to nothing, and its sample means nothing. The
    /// output keeps the input order.
    ///
    /// # Errors
    ///
    /// As for [`sample_cover_area`](Self::sample_cover_area), and if the
    /// blocks are misaligned or `positions` can't be read.
    pub fn sample_cover_points(
        &self,
        encoder: &mut CommandEncoder,
        world: &dyn CoverSource,
        blocks: PointBlocks,
        positions: &Buffer,
        count: u32,
    ) -> Result<Area, String> {
        let lattice = blocks.lattice(&self.device, positions, count)?;
        self.survey_cover(encoder, lattice, world)
    }

    fn survey_cover(
        &self,
        encoder: &mut CommandEncoder,
        lattice: Lattice<'_>,
        world: &dyn CoverSource,
    ) -> Result<Area, String> {
        let ground = self.blend_lattice(encoder, lattice, world)?;
        let d = &self.device;
        let limits = d.limits();
        let limit = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);
        let bytes = u64::from(ground.count) * size_of::<AreaSample>() as u64;
        if bytes > limit {
            return Err("Invalid or oversized terrain survey".into());
        }

        // Label the ground, then hand each position to a region.
        let samples = storage(d, "blended survey", bytes, U::COPY_SRC);
        let labels = planned::Settings::natural(&ground, world.scale());
        let (lists, patches) = cover_lists(world, &ground, lattice.step, limit)?;
        let groups = ground.count.div_ceil(64);
        let mut pass = encoder.begin_compute_pass(&Default::default());
        self.k
            .survey_natural
            .bind(
                d,
                &[
                    (0, &upload(d, "label settings", &[labels])),
                    (5, &ground.heights),
                    (8, &samples),
                ],
            )
            .run(&mut pass, groups);
        self.k
            .pick_regions
            .bind(
                d,
                &[
                    (0, &ground.settings),
                    (1, &ground.octaves),
                    (3, &ground.positions),
                    (9, &upload(d, "cover regions", &lists.words)),
                    (10, &upload(d, "cover widths and pairs", &lists.rows)),
                    (11, &upload(d, "cover patches", &patches)),
                    (12, &samples),
                ],
            )
            .run(&mut pass, groups);
        drop(pass);
        Ok(Area { samples })
    }
}

/// Lists the regions whose cover can reach each sample block of `ground`,
/// with the pattern of each. `step` is the sample spacing in metres and
/// `limit` the size limit of a buffer in bytes.
fn cover_lists(
    world: &dyn CoverSource,
    ground: &Blended,
    step: f64,
    limit: u64,
) -> Result<(Lists, Vec<Patch>), String> {
    let graph = world.graph();
    let warp = Warp::new(world.seed(), &graph.options().warp).map_err(|e| e.to_string())?;
    let reach = BLOCK_REACH * step + warp.amplitude();
    let widest = world.max_cover().min(0.5 * graph.options().size);
    if widest.is_nan() || widest < f64::from(procgena_terrain::MIN_BLEND) {
        return Err("The widest cover of a world is narrower than any cover may be".into());
    }
    let most = lookup::most_candidates(graph, reach, widest);
    if most.is_nan() || most > MAX_LISTED as f64 {
        return Err(
            "The samples are too far apart for the cover: a block of them spans too many regions"
                .into(),
        );
    }

    let mut covers = Covers {
        world,
        known: HashMap::new(),
    };
    let mut lists = Lists::new(ground.origins.len() as u32, limit);
    let mut patches = Vec::new();
    let columns = ground.columns as usize;
    let edge = (ground.margin / SAMPLE_BLOCK) as usize;
    let inside = |i: usize, blocks: usize| (edge..blocks - edge).contains(&i);
    for (block, &origin) in ground.origins.iter().enumerate() {
        // Only requested positions need lists of cover patches. Blocks in
        // the margin supply heights for shape probes only.
        let rows = ground.origins.len() / columns;
        if !inside(block % columns, columns) || !inside(block / columns, rows) {
            continue;
        }

        // Order by region key, so that the order never depends on the request.
        let centre = origin + DVec2::splat(4. * step);
        let mut listed = lookup::candidates(graph, centre, reach, widest, |key| {
            covers.get(key).map(|c| c.width)
        })
        .map_err(|error| match error {
            LookupError::OutOfRange => error.to_string(),
            LookupError::Width(reason) => reason,
        })?;
        listed.sort_by_key(|c| c.key);

        // Every region competes for itself, even beside one with the same
        // Biome.
        let first = patches.len() as u32;
        for candidate in &listed {
            patches.push(Patch::new(
                candidate.key,
                covers.get(candidate.key)?,
                origin,
            )?);
        }
        if patches.len() as u64 * size_of::<Patch>() as u64 > limit {
            return Err("Cover patches exceed the storage limit".into());
        }
        let listed = listed.into_iter().zip(0..).collect();
        lists.block(block, origin, listed)?;
        lists.words[4 * block + 3] = first;
    }
    if lists.rows.iter().flatten().any(|v| !v.is_finite()) {
        return Err("Cover borders outside supported coordinate range".into());
    }
    Ok((lists, patches))
}
