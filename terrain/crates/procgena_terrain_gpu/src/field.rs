mod blended;
mod planned;
pub use planned::{Area, AreaSample};
mod regions;
use crate::{
    Generator,
    gpu::{storage, upload},
};
use bytemuck::{Pod, Zeroable};
use glam::DVec2;
use procgena_terrain::{
    ChunkKey, ElevationOptions, MAX_CHUNK_LEVEL, TerrainOptions,
    field::{self, Band, Octave},
};
pub use regions::Neighbourhood;
use regions::{Borders, Edge, MAX_EDGES, MAX_ZONES, Zone};
use wgpu::{Buffer, BufferUsages as U, CommandEncoder};

/// Resolved, world-scaled settings. The terrain's default_seed controls
/// relief. The world seed controls elevation across all regions.
#[derive(Clone, Debug)]
pub struct Source {
    pub terrain: TerrainOptions,
    pub elevation: ElevationOptions,
    pub world_seed: u32,
    pub border: Option<Border>,
}

/// A warped edge between two regions. The first terrain lies west of
/// the polyline, which must be monotone in Z and span the grid and halo.
/// Both ends meet just these two regions.
#[derive(Clone, Debug)]
pub struct Border {
    pub east: TerrainOptions,
    pub polyline: Vec<DVec2>,
    pub meeting: f32,
}
impl Source {
    pub fn new(mut terrain: TerrainOptions, seed: u32) -> Self {
        terrain.default_seed = seed;
        Self {
            terrain,
            elevation: ElevationOptions::default(),
            world_seed: seed,
            border: None,
        }
    }
}

/// A rectangular grid of chunks at one level. Samples include one extra
/// ring for normals. The layout is shared by every tile in the batch.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub first: ChunkKey,
    pub width: u32,
    pub depth: u32,
}
impl Grid {
    pub fn single(first: ChunkKey) -> Self {
        Self {
            first,
            width: 1,
            depth: 1,
        }
    }

    fn check(self) -> Result<(), String> {
        if self.first.level > MAX_CHUNK_LEVEL
            || !(1..=8).contains(&self.width)
            || !(1..=8).contains(&self.depth)
        {
            return Err("Terrain batches need 1–8 chunks per axis at a supported level".into());
        }
        // Enough precision for integral lattice offsets and halo in f64.
        if self.first.x.unsigned_abs() >= (1 << 45) || self.first.z.unsigned_abs() >= (1 << 45) {
            return Err("Chunk origin exceeds the exact lattice range".into());
        }
        Ok(())
    }

    pub(crate) fn tile(self, key: ChunkKey, revision: u32, slot: u32) -> Result<[u32; 12], String> {
        let x = key
            .x
            .checked_sub(self.first.x)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(u32::MAX);
        let z = key
            .z
            .checked_sub(self.first.z)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(u32::MAX);
        if key.level != self.first.level || x >= self.width || z >= self.depth || revision == 0 {
            return Err("Chunk outside sampled grid or revision zero".into());
        }
        let w = self.width;
        let stride = w * 64 + 3;
        let first = 1 + 64 * x + (1 + 64 * z) * stride;
        let top = z * w + x;
        let left = w * (self.depth + 1) + z * (w + 1) + x;
        Ok([
            stride,
            first,
            1 << key.level,
            revision,
            top,
            left + 1,
            top + w,
            left,
            slot,
            0,
            0,
            0, // Pad tile::Tile to its vec4 alignment.
        ])
    }
}

/// The GPU source lattice and edge contracts. Drop after all consuming
/// chunks have been encoded. The finished meshes are independent.
pub struct Field {
    pub(crate) grid: Grid,
    pub(crate) heights: Buffer,
    pub(crate) keep: Buffer,
    pub(crate) water: Option<Buffer>,
    // Centimetre error bounds for dry and wet probes, then bank width.
    pub(crate) domain: [u32; 3],
}
impl Field {
    /// Row-major pairs (ground height, world elevation) in metres,
    /// including the halo at grid offset (-1,-1).
    pub fn heights(&self) -> &Buffer {
        &self.heights
    }
    pub fn stride(&self) -> u32 {
        self.grid.width * 64 + 3
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BandDesc {
    first: u32,
    count: u32,
    norm: f32,
    amount: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Relief {
    bands: [BandDesc; 4],
    offset: f32,
    erosion: f32,
    threshold: f32,
    stiffness: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    elevation: [BandDesc; 2],
    relief: [Relief; 2],
    warp: [BandDesc; 2],
    tilt: [f32; 2],
    step: f32,
    stride: u32,
    blocks: u32,
    octaves: u32,
    bumps: u32,
    zone_count: u32,
    edge_count: u32,
    shared: u32,
    open: u32,
    stencil: f32,
    bump_base: u32,
    extent: f32,
    padding: [u32; 2],
    zones: [Zone; MAX_ZONES],
    edges: [Edge; MAX_EDGES],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Segment {
    start: [f32; 2],
    end: [f32; 2],
    direction: [f32; 2],
    length: f32,
    along: f32,
    first: u32,
    parts: u32,
    knot: u32,
    remainder: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Transform {
    cell: [i32; 2],
    fraction: [f32; 2],
    step: [f32; 2],
    seed: u32,
    weight: f32,
}

fn transform(o: &Octave, origin: DVec2, span: f64) -> Result<Transform, String> {
    let q = o.transform.rotate(origin);
    let radius = span * o.transform.abs().element_sum();
    // Allow the carry from the rounded fraction, all four gradient corners
    // and a cell of slack. Bound local f32 displacement independently.
    if !q.is_finite() || radius > 4096. || q.abs().max_element() + radius + 3. >= i32::MAX as f64 {
        return Err("Octave or halo outside supported split-coordinate range".into());
    }
    Ok(Transform {
        cell: q.floor().as_ivec2().to_array(),
        fraction: (q - q.floor()).as_vec2().to_array(),
        step: o.transform.as_vec2().to_array(),
        seed: o.seed,
        weight: o.weight,
    })
}

#[derive(Default)]
struct Descriptors {
    octaves: Vec<Octave>,
    transforms: Vec<Transform>,
    blocks: Vec<[f32; 4]>,
    bumps: Vec<[f32; 4]>,
}
impl Descriptors {
    fn band(&mut self, band: Band) -> BandDesc {
        let first = self.octaves.len() as u32;
        let count = band.octaves.len() as u32;
        self.octaves.extend(band.octaves);
        BandDesc {
            first,
            count,
            norm: band.normalization,
            amount: band.amount,
        }
    }

    fn relief(&mut self, t: &TerrainOptions) -> Result<Relief, String> {
        t.validate().map_err(|e| e.to_string())?;
        let (bands, threshold) = field::relief_bands(t);
        Ok(Relief {
            bands: bands.map(|b| self.band(b)),
            offset: t.base.elevation,
            erosion: t.base.erosion,
            threshold,
            stiffness: t.edges.stiffness,
        })
    }

    fn block(&mut self, e: &ElevationOptions, origin: DVec2, span: f64) -> Result<(), String> {
        for octave in &self.octaves {
            self.transforms.push(transform(octave, origin, span)?);
        }
        let tilt = origin.dot(e.tilt) as f32;
        if !tilt.is_finite() || tilt.abs() > 2.0e7 {
            return Err("Tilt outside supported height range".into());
        }
        self.blocks.push([0., 0., tilt, 0.]);
        for bump in &e.bumps {
            let delta = (bump.centre - origin).as_vec2();
            if !delta.is_finite() || !(bump.radius as f32).is_normal() {
                return Err("Bump outside supported coordinate range".into());
            }
            self.bumps
                .push([delta.x, delta.y, bump.radius as f32, bump.height]);
        }
        Ok(())
    }
}

/// First interior sample and the allocation size, including a one-cell halo.
#[derive(Clone, Copy)]
struct Lattice<'a> {
    first: DVec2,
    step: f64,
    stride: u32,
    rows: u32,
    survey: bool,
    sites: Option<(&'a Buffer, u32)>,
}
impl From<Grid> for Lattice<'_> {
    fn from(grid: Grid) -> Self {
        Self {
            first: grid.first.min_corner(),
            step: grid.first.step(),
            stride: grid.width * 64 + 3,
            rows: grid.depth * 64 + 3,
            survey: false,
            sites: None,
        }
    }
}

impl Generator {
    /// Evaluate the lattice, halo and one ordered chain per unique edge.
    pub fn sample(
        &self,
        encoder: &mut CommandEncoder,
        grid: Grid,
        source: &Source,
    ) -> Result<Field, String> {
        self.sample_sources(encoder, grid, source, None)
    }

    /// Sample a complete region of the world graph with a uniform choice of
    /// terrain recipe for all neighbours. The source controls the centre,
    /// both relief seeds and world elevation. Leave its open border unset.
    pub fn sample_region(
        &self,
        encoder: &mut CommandEncoder,
        grid: Grid,
        source: &Source,
        region: &Neighbourhood,
    ) -> Result<Field, String> {
        if source.border.is_some() {
            return Err("Choose either a region or an open terrain border".into());
        }
        self.sample_sources(encoder, grid, source, Some(region))
    }

    fn sample_sources(
        &self,
        encoder: &mut CommandEncoder,
        grid: Grid,
        source: &Source,
        region: Option<&Neighbourhood>,
    ) -> Result<Field, String> {
        grid.check()?;
        let heights =
            self.sample_lattice(encoder, grid.into(), source, Some(grid), region, None)?;
        Ok(self.finish_grid(
            encoder,
            grid,
            heights,
            None,
            procgena_terrain::tin::TinTolerance::GENERAL,
        ))
    }

    fn sample_lattice(
        &self,
        encoder: &mut CommandEncoder,
        lattice: Lattice<'_>,
        source: &Source,
        grid: Option<Grid>,
        region: Option<&Neighbourhood>,
        plan: Option<&field::RegionPlan>,
    ) -> Result<Buffer, String> {
        let e = &source.elevation;
        e.validate().map_err(|e| e.to_string())?;
        let mut desc = Descriptors::default();
        let elevation = field::elevation_bands(source.world_seed, e).map(|b| desc.band(b));
        let west = desc.relief(&source.terrain)?;
        let mut relief = [west; 2];
        let Lattice {
            first,
            step,
            stride,
            rows,
            survey,
            sites,
        } = lattice;
        let len =
            sites.map_or(stride * rows, |(_, n)| n) * if survey { planned::PROBES } else { 1 };
        let nx = (stride + 7).div_ceil(8);
        let nz = (rows + 7).div_ceil(8);
        let mut borders = Borders::new(first, nx * nz);
        let planned_profile = plan.map(|plan| borders.planned(plan)).transpose()?;
        let pair = region
            .map(|p| {
                let mut outside = p.neighbours.clone();
                outside.default_seed = source.terrain.default_seed;
                (outside, p.meeting)
            })
            .or_else(|| source.border.as_ref().map(|b| (b.east.clone(), b.meeting)));
        if let Some((outside, exponent)) = pair {
            outside.validate().map_err(|e| e.to_string())?;
            if !procgena_terrain::relief_meeting_is_valid(exponent) {
                return Err("Invalid convergence exponent".into());
            }
            if outside.default_seed != source.terrain.default_seed
                || outside.base != source.terrain.base
            {
                relief[1] = desc.relief(&outside)?;
                let max_weight = f64::from(relief[0].stiffness.max(relief[1].stiffness));
                for r in &mut relief {
                    r.stiffness = (f64::from(r.stiffness) / max_weight) as f32;
                }
                let sides = [&source.terrain, &outside];
                if let Some(region) = region {
                    borders.closed(region, sides)?;
                } else if let Some(border) = &source.border {
                    borders.open(
                        grid.expect("open divider requires a chunk grid"),
                        border,
                        sides,
                    )?;
                }
                if borders
                    .scales
                    .iter()
                    .flatten()
                    .flatten()
                    .any(|s| !s.is_finite())
                    || borders.zones[..borders.zone_count as usize]
                        .iter()
                        .any(|z| !z.valid())
                {
                    return Err("Border convergence outside supported range".into());
                }
            }
        }
        let d = &self.device;
        let limit = d
            .limits()
            .max_storage_buffer_binding_size
            .min(d.limits().max_buffer_size);
        let max_blocks = u64::from(nx * nz) + borders.blocks.len() as u64;
        let n = borders.knots + 4 * borders.edge_count;
        if e.bumps.len() as u64 + 1 > limit / (max_blocks * 16)
            || desc.octaves.len() as u64 * 32 * max_blocks > limit
            || borders.scales.len() as u64 * 32 > limit
            || u64::from(n) * 4 > limit
            || planned_profile
                .as_ref()
                .is_some_and(|k| k.len() as u64 * 8 > limit)
            || borders.knots.div_ceil(64) > d.limits().max_compute_workgroups_per_dimension
        {
            return Err("Terrain descriptors exceed storage or dispatch limit".into());
        }
        for z in 0..nz {
            for x in 0..nx {
                let origin = first + (DVec2::new(x.into(), z.into()) - 1.) * (8. * step);
                let radius = if sites.is_some() { 8. } else { 7. };
                desc.block(e, origin, radius * step)?;
                let delta = (origin - borders.anchor).as_vec2();
                let block = desc.blocks.last_mut().unwrap();
                block[..2].copy_from_slice(&delta.to_array());
            }
        }
        for &(origin, span) in &borders.blocks {
            desc.block(e, origin, span)?;
        }
        let params = Params {
            elevation,
            relief,
            warp: Zeroable::zeroed(),
            tilt: e.tilt.as_vec2().to_array(),
            step: step as f32,
            stride,
            blocks: nx,
            octaves: desc.octaves.len() as u32,
            bumps: e.bumps.len() as u32,
            zone_count: borders.zone_count,
            edge_count: borders.edge_count,
            shared: borders.shared,
            open: if plan.is_some() {
                2
            } else {
                u32::from(source.border.is_some())
            },
            stencil: if survey {
                (procgena_terrain::SHAPE_STEP * plan.unwrap().scale.horizontal) as f32
            } else {
                0.
            },
            extent: if sites.is_some() {
                (f64::from(stride) * step) as f32
            } else {
                0.
            },
            bump_base: desc.blocks.len() as u32,
            padding: [0; 2],
            zones: borders.zones,
            edges: borders.edges,
        };
        desc.blocks.extend_from_slice(&desc.bumps);
        let origin = upload(d, "field origins and bumps", &desc.blocks);
        let positions = sites.map_or(&origin, |(buffer, _)| buffer);
        let heights = storage(d, "terrain field", u64::from(len) * 8, U::COPY_SRC);
        let mut pass = encoder.begin_compute_pass(&Default::default());
        let params = upload(d, "field settings", &[params]);
        let octaves = upload(d, "octaves", &desc.transforms);
        let segments = upload(d, "border", &borders.segments);
        let scales = upload(d, "edge layer scales", &borders.scales);
        let profile = if let Some(knots) = &planned_profile {
            upload(d, "planned border profiles", knots)
        } else {
            storage(d, "profile", u64::from(n.max(1)) * 4, U::empty())
        };
        if borders.shared > 0 {
            self.k
                .corner_pins
                .bind(
                    d,
                    &[(0, &params), (1, &octaves), (6, &profile), (7, &scales)],
                )
                .run(&mut pass, (2 * borders.edge_count).div_ceil(64));
            self.k
                .edge_profile
                .bind(
                    d,
                    &[
                        (0, &params),
                        (1, &octaves),
                        (5, &segments),
                        (6, &profile),
                        (7, &scales),
                    ],
                )
                .run(&mut pass, borders.knots.div_ceil(64));
        }
        self.k
            .sample_field
            .bind(
                d,
                &[
                    (0, &params),
                    (1, &octaves),
                    (2, &origin),
                    (3, positions),
                    (4, &heights),
                    (5, &segments),
                    (6, &profile),
                    (7, &scales),
                ],
            )
            .run(&mut pass, len.div_ceil(64));
        Ok(heights)
    }

    fn finish_grid(
        &self,
        encoder: &mut CommandEncoder,
        grid: Grid,
        heights: Buffer,
        water: Option<Buffer>,
        tolerance: procgena_terrain::tin::TinTolerance,
    ) -> Field {
        let d = &self.device;
        let t = tolerance.at_level(grid.first.level);
        let cm = |h: f64| ((h * 100.).floor() as u32).saturating_sub(1);
        let band = if water.is_some() {
            t.water_band as f32
        } else {
            -1.
        };
        let domain = [cm(t.general.height), cm(t.water.height), band.to_bits()];
        let (w, h) = (grid.width, grid.depth);
        let stride = 64 * w + 3;
        let mut edges = Vec::new();
        for z in 0..=h {
            for x in 0..w {
                edges.push([
                    (1 + 64 * z) * stride + 1 + 64 * x,
                    1,
                    stride,
                    domain[0],
                    domain[1],
                    domain[2],
                ]);
            }
        }
        for z in 0..h {
            for x in 0..=w {
                edges.push([
                    (1 + 64 * z) * stride + 1 + 64 * x,
                    stride,
                    stride,
                    domain[0],
                    domain[1],
                    domain[2],
                ]);
            }
        }
        let keep = storage(d, "edge chains", edges.len() as u64 * 16, U::empty());
        let mut pass = encoder.begin_compute_pass(&Default::default());
        self.k
            .contracts
            .bind(
                d,
                &[
                    (0, &heights),
                    (1, &upload(d, "edges", &edges)),
                    (2, &keep),
                    (17, water.as_ref().unwrap_or(&heights)),
                ],
            )
            .run(&mut pass, (edges.len() as u32 * 4).div_ceil(64));
        Field {
            grid,
            heights,
            keep,
            water,
            domain,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_grids_and_out_of_range_transforms_are_rejected() {
        for key in [ChunkKey::new(i64::MIN, 1, 0), ChunkKey::new(0, 0, 17)] {
            assert!(Grid::single(key).check().is_err());
        }
        let grid = Grid::single(ChunkKey::new(-1, 3, 0));
        assert!(grid.tile(ChunkKey::new(0, 3, 0), 1, 0).is_err());
        assert!(grid.tile(grid.first, 0, 0).is_err());
        let o = Octave {
            seed: 0,
            weight: 1.,
            transform: DVec2::X,
        };
        assert!(transform(&o, DVec2::new(2147483640., 0.), 7.).is_err());
        assert!(transform(&o, DVec2::new(-2147483643., 0.), 7.).is_err());
        assert!(transform(&o, DVec2::ZERO, 8192.).is_err());
        let t = transform(&o, DVec2::new(-1.25, 0.125), 7.).unwrap();
        assert_eq!(t.cell, [-2, 0]);
        assert_eq!(t.fraction, [0.75, 0.125]);
    }
}
