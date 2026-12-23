//! Survey a World's blended ground on the GPU and share its cover out among
//! the regions, one region to each spot.
use super::blended::{Layout, Lookup};
use super::*;
use procgena_terrain::{
    RegionKey,
    lookup::{CoverPatches, CoverSource},
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Fine cells along the side of a coarse cell of a region's pattern. The fine
/// ones roughen the edges of the patches.
const FINENESS: f64 = 3.;

/// Patch pattern relative to one sample block. Must match `Patch` in `patches.wesl`.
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
}

impl Patch {
    /// Builds the pattern for the block at `origin` from `seed`.
    /// Patches are roughly `wavelength` metres wide.
    fn new(seed: u32, wavelength: f64, origin: DVec2) -> Result<Self, String> {
        // Rotate the pattern per World to hide alignment with the world axes.
        let angle = f64::from(seed) / f64::from(u32::MAX) * std::f64::consts::TAU;
        let axis = DVec2::from_angle(angle) / wavelength;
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
            seed,
            fineness: FINENESS as f32,
        })
    }
}

/// Checks that cover reach and patch size are within the supported ranges.
fn check(cover: CoverPatches) -> Result<(), String> {
    let least = f64::from(procgena_terrain::MIN_BLEND);
    if !cover.width.is_finite() || cover.width < least {
        return Err(format!(
            "Cover must blend over a finite width of at least {least} m"
        ));
    }
    if !(1.0..=4096.).contains(&cover.wavelength) {
        return Err("Cover patches must be 1 to 4096 m wide".into());
    }
    Ok(())
}

/// GPU memory limit in bytes for each [`CoverLookups`] cache.
const MOST_LOOKED_UP: u64 = 16 << 20;

/// Caches nearby regions for surveys that use the same sample blocks.
///
/// Share one cache across [`Generator::sample_cover_points`] calls in a
/// request. Use it with a single [`Generator`] and an unchanged World.
/// Reusing it after switching either can return the previous World's ground.
/// The cache retains up to 16 MiB of GPU memory until dropped.
#[derive(Default)]
pub struct CoverLookups(RefCell<Known<CoverLookup>>);

/// Working storage for [`Generator::sample_cover_points`]. Supply three
/// distinct buffers for input positions, samples and heights.
///
/// Reuse these buffers only after recording all commands that read the
/// previous samples. Submit those commands before the next survey.
#[derive(Clone, Copy)]
pub struct SurveyMemory<'a> {
    /// Output storage buffer with room for at least one [`AreaSample`] per point.
    pub samples: &'a Buffer,
    /// Temporary storage for sampled heights. Allow at least 8 bytes per
    /// height (`detail.heights() * 8` bytes per point). The contents are
    /// unspecified after the survey.
    pub heights: &'a Buffer,
    pub lookups: &'a CoverLookups,
    /// Choose [`SurveyDetail::Slopes`] if you do not need landforms. This
    /// reduces temporary height storage from 104 to 40 bytes per point.
    pub detail: SurveyDetail,
    /// Set to include the cover region at each point. Ignore sample region
    /// fields when false.
    pub owners: bool,
}

/// Describes your point records for [`Generator::claim_points`].
/// Measure record size and field offsets in 32-bit words.
#[derive(Clone, Copy)]
pub struct ClaimRecords<'a> {
    /// Shader-writable storage buffer containing the records.
    pub buffer: &'a Buffer,
    /// Number of records to process from the start of the buffer.
    pub count: u32,
    /// Words per record.
    pub stride: u32,
    /// Offset of two consecutive signed integers for x and z, measured
    /// from the blocks' origin in units of 1/256 m.
    pub at: u32,
    /// Offset of the usage flag. Zero marks an unused record.
    pub used: u32,
}

/// Record layout parameters. Must match `Claim` in `field.wesl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Claim {
    region: [i32; 2],
    count: u32,
    stride: u32,
    at: u32,
    used: u32,
}

/// Cached lookups keyed by sample blocks.
struct Known<T> {
    lookups: HashMap<[u64; 5], Rc<T>>,
    /// Total bytes held by cached lookups.
    held: u64,
}

impl<T> Default for Known<T> {
    fn default() -> Self {
        Self {
            lookups: HashMap::new(),
            held: 0,
        }
    }
}

impl<T> Known<T> {
    /// Caches a lookup of `size` bytes, clearing earlier entries if needed
    /// to stay within [`MOST_LOOKED_UP`]. Skips oversized entries.
    fn keep(&mut self, key: [u64; 5], found: &Rc<T>, size: u64) {
        if size > MOST_LOOKED_UP {
            return;
        }
        if self.held + size > MOST_LOOKED_UP {
            *self = Self::default();
        }
        self.held += size;
        self.lookups.insert(key, found.clone());
    }
}

impl CoverLookups {
    /// Returns nearby regions for the blocks in `layout`, calling `look_up`
    /// on a cache miss.
    fn get(
        &self,
        layout: &Layout<'_>,
        look_up: impl FnOnce() -> Result<CoverLookup, String>,
    ) -> Result<Rc<CoverLookup>, String> {
        let key = layout.blocks();
        if let Some(known) = self.0.borrow().lookups.get(&key) {
            return Ok(known.clone());
        }
        let found = Rc::new(look_up()?);
        self.0.borrow_mut().keep(key, &found, found.size());
        Ok(found)
    }
}

/// Ground and cover data for regions near the lattice's sample blocks.
struct CoverLookup {
    ground: Lookup,
    /// Settings for the local cover map window. See [`Mapped`].
    map: Buffer,
    texels: Buffer,
    blocks: Buffer,
    reaches: Buffer,
}

impl CoverLookup {
    /// Total buffer size in bytes.
    fn size(&self) -> u64 {
        let cover = [&self.map, &self.texels, &self.blocks, &self.reaches];
        self.ground.size() + cover.into_iter().map(Buffer::size).sum::<u64>()
    }

    /// Pairs cover ownership buffers with their bindings in `field.wesl`.
    fn owners(&self) -> [(u32, &Buffer, u64); 5] {
        [
            (0, &self.ground.settings),
            (13, &self.map),
            (14, &self.texels),
            (15, &self.blocks),
            (16, &self.reaches),
        ]
        .map(|(binding, buffer)| (binding, buffer, buffer.size()))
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
        self.survey_cover(encoder, lattice, world, None)
    }

    /// Records a survey of `count` points at the detail level set by
    /// [`SurveyMemory::detail`]. If you request regions, a point on the grid
    /// of [`sample_cover_area`](Self::sample_cover_area) gets the same region
    /// in both surveys. Heights can round differently, so a point near a
    /// classification threshold can get a different landform.
    ///
    /// Supply `positions` as a storage buffer of `vec4f` values. Put x and z
    /// in metres relative to the blocks' origin in the first two floats.
    /// Keep points within the reach of `blocks`. A zero last float skips
    /// the point and leaves its sample undefined.
    ///
    /// The first `count` samples in `memory` follow input order. You can
    /// reuse the buffers without clearing them.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`sample_cover_area`](Self::sample_cover_area).
    /// Also fails for misaligned blocks, unreadable `positions` or
    /// undersized buffers in `memory`.
    pub fn sample_cover_points(
        &self,
        encoder: &mut CommandEncoder,
        world: &dyn CoverSource,
        blocks: PointBlocks,
        positions: &Buffer,
        count: u32,
        memory: SurveyMemory<'_>,
    ) -> Result<(), String> {
        let lattice = blocks.lattice(&self.device, positions, count)?;
        self.survey_cover(encoder, lattice, world, Some(memory))?;
        Ok(())
    }

    /// Records commands in `pass` to clear the usage flag of each point
    /// outside `region`'s cover. Other records stay unchanged. Supply points
    /// relative to the origin of `blocks` and within their reach. Use
    /// `lookups` for this generator and World only.
    /// Ownership agrees with [`sample_cover_points`](Self::sample_cover_points)
    /// without the cost of a full survey.
    ///
    /// # Errors
    ///
    /// Shares the block and World errors of [`sample_cover_points`](Self::sample_cover_points).
    /// Also fails if fields exceed the record stride or the records exceed
    /// the storage buffer or device binding limit.
    pub fn claim_points(
        &self,
        pass: &mut wgpu::ComputePass<'_>,
        world: &dyn CoverSource,
        blocks: PointBlocks,
        region: RegionKey,
        records: ClaimRecords<'_>,
        lookups: &CoverLookups,
    ) -> Result<(), String> {
        // Validate field offsets and the full storage binding range.
        let ClaimRecords {
            buffer,
            count,
            stride,
            at,
            used,
        } = records;
        let words = u64::from(count) * u64::from(stride);
        let bytes = words.saturating_mul(4);
        if at.checked_add(1).is_none_or(|z| z >= stride)
            || used >= stride
            || buffer.size() < bytes
            || bytes > self.device.limits().max_storage_buffer_binding_size
            || !buffer.usage().contains(U::STORAGE)
        {
            return Err("Expected records of terrain points in a storage buffer".into());
        }

        // Use the same region lookup as a full survey of these blocks.
        let around = blocks.around((buffer, count))?;
        let layout = self.layout(around, world, SurveyDetail::Slopes)?;
        let lookup = lookups.get(&layout, || self.look_up_cover(&layout, world))?;
        let d = &self.device;
        let claim = Claim {
            region: region.0.to_array(),
            count,
            stride,
            at,
            used,
        };
        let claim = upload(d, "claimed region", &[claim]);
        let own = [(17, &claim, claim.size()), (18, buffer, bytes)];
        self.k
            .claim_mapped
            .bind_sized(d, &[&lookup.owners()[..], &own].concat())
            .run(pass, count.div_ceil(64));
        Ok(())
    }

    /// Loads ground and cover data for the blocks in `layout`.
    fn look_up_cover(
        &self,
        layout: &Layout<'_>,
        world: &dyn CoverSource,
    ) -> Result<CoverLookup, String> {
        let d = &self.device;
        let limits = d.limits();
        let limit = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);
        let ground = self.look_up(layout, world)?;
        let mapped = Mapped::new(world, &ground.origins, layout.step(), limit)?;
        Ok(CoverLookup {
            ground,
            map: upload(d, "cover map", &mapped.settings),
            texels: upload(d, "cover map texels", &mapped.texels),
            blocks: upload(d, "cover map blocks", &mapped.blocks),
            reaches: upload(d, "cover map patches", &mapped.reaches),
        })
    }

    /// Surveys `lattice`, allocating buffers if `memory` is absent.
    fn survey_cover(
        &self,
        encoder: &mut CommandEncoder,
        lattice: Lattice<'_>,
        world: &dyn CoverSource,
        memory: Option<SurveyMemory<'_>>,
    ) -> Result<Area, String> {
        let detail = memory.map_or(SurveyDetail::Landforms, |memory| memory.detail);
        let layout = self.layout(lattice, world, detail)?;
        let d = &self.device;
        let limits = d.limits();
        let limit = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);
        let bytes = u64::from(layout.count) * size_of::<AreaSample>() as u64;
        if bytes > limit {
            return Err("Invalid or oversized terrain survey".into());
        }
        let (samples, heights) = match memory {
            Some(memory) => {
                if memory.samples.size() < bytes || memory.heights.size() < layout.bytes() {
                    return Err("The memory for a terrain survey is too small".into());
                }
                (memory.samples.clone(), Some(memory.heights))
            }
            None => (storage(d, "blended survey", bytes, U::COPY_SRC), None),
        };
        let look_up = || self.look_up_cover(&layout, world);
        let lookup = match memory {
            Some(memory) => memory.lookups.get(&layout, look_up)?,
            None => Rc::new(look_up()?),
        };
        let ground = self.sample_layout(encoder, &layout, &lookup.ground, heights);

        // Measure the ground, then hand each position to a region.
        let labels = planned::Settings::natural(&ground, world.scale(), detail);
        let owners = memory.is_none_or(|memory| memory.owners);
        let pick = owners.then(|| {
            let positions = &ground.positions;
            let own = [(3, positions, positions.size()), (12, &samples, bytes)];
            let all = [&lookup.owners()[..], &own].concat();
            self.k.pick_mapped.bind_sized(d, &all)
        });
        let groups = ground.count.div_ceil(64);
        let mut pass = encoder.begin_compute_pass(&Default::default());
        let labels = upload(d, "label settings", &[labels]);
        self.k
            .survey_natural
            .bind_sized(
                d,
                &[
                    (0, &labels, labels.size()),
                    (5, &ground.heights, layout.bytes()),
                    (8, &samples, bytes),
                ],
            )
            .run(&mut pass, groups);
        if let Some(pick) = pick {
            pick.run(&mut pass, groups);
        }
        drop(pass);
        Ok(Area { samples })
    }
}

/// Group marker for regions beyond cover reach of all samples.
/// Must match `NOBODY` in `field.wesl`.
const NOBODY: u32 = u32::MAX;

/// Patch pattern and reach for regions sharing border settings in one
/// sample block. Must match `Reach` in `field.wesl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Reach {
    shape: Patch,
    metres: f32,
    pad: f32,
}

/// Map coordinates of a sample block's origin. Must match `MapBlock` in `field.wesl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MapBlock {
    cell: [i32; 2],
    fraction: [f32; 2],
}

/// Cover map window for a single request.
struct Mapped {
    /// Packed words that must match `CoverMap` in `field.wesl`.
    settings: Vec<u32>,
    /// Index of each texel's region in the settings.
    texels: Vec<u32>,
    blocks: Vec<MapBlock>,
    reaches: Vec<Reach>,
}

impl Mapped {
    /// Reads the cover map around block origins `blocks` in `world`.
    /// Pass sample spacing `step` in metres and per-buffer `limit` in bytes.
    fn new(
        world: &dyn CoverSource,
        blocks: &[DVec2],
        step: f64,
        limit: u64,
    ) -> Result<Self, String> {
        let map = world.cover_map();

        // Everywhere a sample can lie, and the regions with cover there.
        let origins = || blocks.iter().copied();
        let min = origins().reduce(DVec2::min).ok_or("No samples")?;
        let max = origins().reduce(DVec2::max).ok_or("No samples")?;
        let max = max + f64::from(SAMPLE_BLOCK) * step;
        let near = map.cover_near(world, min, max)?;
        near.iter().try_for_each(|&(_, cover)| check(cover))?;

        // Regions with the same settings share their patches.
        let mut groups: Vec<CoverPatches> = Vec::new();
        let mut members = HashMap::new();
        for (key, cover) in near {
            let known = groups.iter().position(|&g| g == cover);
            members.insert(key, known.unwrap_or(groups.len()) as u32);
            if known.is_none() {
                groups.push(cover);
            }
        }

        // Read the map as far as any patch can reach.
        let furthest = groups.iter().map(|g| g.width).fold(0., f64::max);
        let [low, high] = map
            .texels(min, max, furthest)
            .map_err(|error| error.to_string())?;
        let size = (high - low + 1).as_u64vec2();
        if size.element_product() * 4 > limit {
            return Err("The samples span too much of the cover map".into());
        }
        let window = map.window(low, high).map_err(|error| error.to_string())?;

        // Number the regions by rank, which settles who wins a spot.
        let mut keys: Vec<_> = window
            .iter()
            .copied()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        keys.sort_by_key(|&key| (map.rank(key), key));
        let numbers: HashMap<_, _> = keys.iter().copied().zip(0u32..).collect();
        let texels = window.iter().map(|key| numbers[key]).collect();

        // The settings, then every region.
        let across = map.texel_at(DVec2::X).as_vec2();
        let down = map.texel_at(DVec2::Y).as_vec2();
        let mut settings: Vec<u32> = [across.x, across.y, down.x, down.y]
            .map(f32::to_bits)
            .into();
        settings.extend([size.x as u32, groups.len() as u32]);
        for key in &keys {
            let group = members.get(key).copied().unwrap_or(NOBODY);
            settings.extend([key.0.x as u32, key.0.y as u32, group, 0]);
        }

        let count = blocks.len() * groups.len();
        if count as u64 * size_of::<Reach>() as u64 > limit {
            return Err("Cover patches exceed the storage limit".into());
        }
        let mut blocks = Vec::with_capacity(blocks.len());
        let mut reaches = Vec::with_capacity(count);
        for origin in origins() {
            let at = map.texel_at(origin);
            let cell = at.floor();
            blocks.push(MapBlock {
                cell: (cell.as_ivec2() - low).to_array(),
                fraction: (at - cell).as_vec2().to_array(),
            });
            for &cover in &groups {
                reaches.push(Reach {
                    shape: Patch::new(map.edge_seed(), cover.wavelength, origin)?,
                    metres: cover.width as f32,
                    pad: 0.,
                });
            }
        }
        Ok(Self {
            settings,
            texels,
            blocks,
            reaches,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookups_kept_for_later_surveys_never_exceed_their_limit() {
        let key = |i: u64| [i, 0, 0, 0, 0];
        let third = MOST_LOOKED_UP / 3;
        let mut known = Known::default();
        for i in 0..3 {
            known.keep(key(i), &Rc::new(i), third);
        }
        assert_eq!((known.lookups.len(), known.held), (3, 3 * third));

        // An oversized entry leaves the cache unchanged.
        let large = Rc::new(9);
        known.keep(key(9), &large, MOST_LOOKED_UP + 1);
        assert_eq!((known.lookups.len(), known.held), (3, 3 * third));
        assert!(!known.lookups.contains_key(&key(9)));
        assert_eq!(Rc::strong_count(&large), 1);

        // An entry that fits only on its own evicts earlier entries.
        known.keep(key(3), &Rc::new(3), MOST_LOOKED_UP);
        assert_eq!((known.lookups.len(), known.held), (1, MOST_LOOKED_UP));
        assert_eq!(*known.lookups[&key(3)], 3);
    }
}
