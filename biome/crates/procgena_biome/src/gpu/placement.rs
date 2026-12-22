//! Work is split along lattice blocks with the full dependency halo. The
//! host supplies bounds and authored distributions, then decodes copies.
use super::coverage::{Grid, accepted, flag_bits};
use super::*;
use crate::{Algorithm, BlendedLand, Entry, Instance, Layer, PlacementInput, coverage::Transition};
use glam::{Affine3A, DVec2, I64Vec2, Vec2};
use procgena_core::{
    AddressPrefix, CellId, ChildKey, Ground, child_seed,
    placement::{
        DEFAULT_SPACING_ROUNDS, Disc, Fixed2, FixedRect, Footprints, Lattice,
        lattice::{chance, to_fixed, to_metres},
    },
};
use procgena_terrain::{Boundary, RegionKey, Terrain};
use procgena_terrain_gpu::{Area, AreaSample, Generator, PROBES, PointBlocks, SAMPLE_BLOCK};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, hash_map};

#[derive(Clone, Copy)]
pub(crate) enum Surface<'a> {
    Custom,
    Flat,
    Survey(&'a SurveyCoverage),
    Terrain(&'a Terrain, &'a [Transition<'a>]),
    Blended(&'a BlendedLand, &'a [Transition<'a>]),
}

impl<'a> Surface<'a> {
    /// The ground surveyed at the candidates, and the rules in source order.
    fn native(self) -> Option<(Native<'a>, &'a [Transition<'a>])> {
        match self {
            Self::Terrain(terrain, fields) => Some((Native::Terrain(terrain), fields)),
            Self::Blended(land, fields) => Some((Native::Blended(land), fields)),
            _ => None,
        }
    }
}

/// Ground the GPU samples itself.
#[derive(Clone, Copy)]
enum Native<'a> {
    Terrain(&'a Terrain),
    Blended(&'a BlendedLand),
}

impl Native<'_> {
    /// Surveys `grid`.
    fn area(self, gpu: &Generator, e: &mut CommandEncoder, grid: Grid) -> Result<Area, String> {
        let Grid { size, first, step } = grid;
        let [width, depth] = size;
        match self {
            Self::Terrain(t) => gpu.sample_area(e, t, first, step, width, depth),
            Self::Blended(land) => gpu.sample_cover_area(e, land, first, step, width, depth),
        }
    }

    /// Surveys the first `count` points of `probes`.
    fn points(
        self,
        gpu: &Generator,
        e: &mut CommandEncoder,
        blocks: PointBlocks,
        probes: &Buffer,
        count: u32,
    ) -> Result<Area, String> {
        match self {
            Self::Terrain(t) => gpu.sample_points(e, t, blocks, probes, count),
            Self::Blended(land) => gpu.sample_cover_points(e, land, blocks, probes, count),
        }
    }
}

/// The World lattice a landform transition is worked out on, over one area.
#[derive(Clone, Copy)]
struct Nodes {
    first: Fixed2,
    /// Spacing in fixed units.
    step: i64,
    size: [u32; 2],
}

impl Nodes {
    /// The nodes `step` units apart that placing within `bounds` reads. They
    /// start on a sample block of their World lattice.
    fn over(bounds: FixedRect, step: i64) -> Self {
        let index = |p: Fixed2| I64Vec2::new(p.x, p.z).div_euclid(I64Vec2::splat(step));
        let sampled = I64Vec2::splat(SAMPLE_BLOCK.into());
        let start = (index(bounds.min) - 4).div_euclid(sampled) * sampled;
        let end = index(bounds.max) + 6;
        Self {
            first: Fixed2::new(start.x * step, start.y * step),
            step,
            size: (end - start + 1).as_uvec2().to_array(),
        }
    }

    fn grid(&self) -> Grid {
        Grid {
            size: self.size,
            first: self.first.to_world(),
            step: to_metres(self.step),
        }
    }

    /// Splits the nodes into squares small enough to survey on any device
    /// placement runs on, in a fixed order.
    fn parts(self) -> impl Iterator<Item = Part> {
        let [width, height] = self.size;
        let margin = i64::from(PART_MARGIN) * self.step;
        let along = |size: u32| (0..size).step_by(PART as usize);
        along(height).flat_map(move |z| {
            along(width).map(move |x| {
                let size = [width - x, height - z].map(|n| n.min(PART));
                let first = Fixed2::new(
                    self.first.x + i64::from(x) * self.step - margin,
                    self.first.z + i64::from(z) * self.step - margin,
                );
                Part {
                    at: [x, z],
                    size,
                    surveyed: Nodes {
                        first,
                        size: size.map(|n| n + 2 * PART_MARGIN),
                        ..self
                    },
                }
            })
        })
    }
}

/// Nodes along the longest side of a [`Part`], without its margin. Both are
/// whole sample blocks. Small enough that a part's samples and the terrain's
/// description of its blocks both fit a 16 MiB buffer.
const PART: u32 = 24 * SAMPLE_BLOCK;

/// Work on parts to record before waiting for the GPU, so that large surveys
/// never hold the memory and commands of all their parts.
const MOST_WAITING: u32 = 32;

/// How much of [`MOST_WAITING`] it takes to survey one part, and to work out
/// the density of one rule there.
const SURVEY_WORK: u32 = 4;
const DENSITY_WORK: u32 = 1;

/// Nodes surveyed around a part for the transitions inside it, which reach
/// four nodes.
const PART_MARGIN: u32 = SAMPLE_BLOCK;

const _: () = {
    let side = (PART + 2 * PART_MARGIN) as u64;
    assert!(side * side * PROBES as u64 * 8 <= 16 << 20);
};

/// The most nodes along one side of a grid that layers read.
const MOST_NODES: i64 = 1400;

/// The most bytes one request keeps in shared ground and densities.
const MOST_SHARED: u64 = 256 << 20;

/// One square of a larger grid of nodes.
struct Part {
    /// Its first node in the grid, and its size.
    at: [u32; 2],
    size: [u32; 2],
    /// Its nodes with the margin around them.
    surveyed: Nodes,
}

/// The landform transitions of one request. Its layers, tiles and regions
/// share the ground they are worked out from, and the density of each rule.
#[derive(Default)]
pub(crate) struct Transitions {
    /// The ground the layers of each node spacing cover together, and the
    /// addresses of their rules.
    windows: BTreeMap<i64, (FixedRect, BTreeSet<usize>)>,
    /// Work on parts recorded since the request last waited for the GPU.
    waiting: Cell<u32>,
    /// The ground at the shared nodes, one buffer for each of their parts.
    surveys: RefCell<HashMap<i64, Vec<Buffer>>>,
    /// By node spacing and the address of the rule.
    densities: RefCell<HashMap<(i64, usize), Buffer>>,
}

impl Transitions {
    /// Allows for a layer of rule `index` of `provider` placed over `window`,
    /// from cells `block` units wide. Do this for every layer first.
    pub fn include(&mut self, provider: Surface<'_>, index: usize, window: FixedRect, block: i64) {
        let Some((_, fields)) = provider.native() else {
            return;
        };
        let Some(step) = node_step(&fields[index]) else {
            return;
        };
        // Whole cells can reach past the window.
        let window = window.grow(block);
        let (all, rules) = self
            .windows
            .entry(step)
            .or_insert_with(|| (window, BTreeSet::new()));
        let [min, max] = [all.min, all.max];
        *all = FixedRect::new(
            Fixed2::new(min.x.min(window.min.x), min.z.min(window.min.z)),
            Fixed2::new(max.x.max(window.max.x), max.z.max(window.max.z)),
        );
        rules.insert(address(&fields[index]));
    }

    /// The nodes every layer with this spacing shares, or `None` if there are
    /// too many to keep.
    fn shared(&self, step: i64) -> Option<Nodes> {
        let mut left = MOST_SHARED;
        for (&spacing, (window, rules)) in &self.windows {
            let nodes = Nodes::over(*window, spacing);
            // Parts keep their margins, and densities don't.
            let along = |n: u32| u64::from(n + n.div_ceil(PART) * 2 * PART_MARGIN);
            let [width, height] = nodes.size;
            let samples = along(width) * along(height) * size_of::<AreaSample>() as u64;
            let densities = u64::from(width) * u64::from(height) * 4 * rules.len() as u64;
            let bytes = samples + densities;
            let fit = nodes.size.iter().all(|&n| i64::from(n) <= MOST_NODES) && bytes <= left;
            if spacing == step {
                return fit.then_some(nodes);
            }
            if fit {
                left -= bytes;
            }
        }
        None
    }
}

/// Tells the rules of a request apart by where they are in memory. Regions
/// with the same Biome share theirs.
fn address(field: &Transition<'_>) -> usize {
    std::ptr::from_ref(field.rule).addr()
}

/// Spacing in fixed units of the nodes `field` needs, or `None` if its rule
/// has no landforms to blend.
fn node_step(field: &Transition<'_>) -> Option<i64> {
    let blends = field.width > 0. && !field.rule.landforms.is_empty();
    blends.then(|| node_fixed(field.width))
}

pub(crate) struct LayerPlan<'a> {
    pub key: &'a ChildKey,
    pub layer: &'a Layer,
    pub input: &'a PlacementInput<'a>,
    pub surface: &'a dyn Ground,
    pub provider: Surface<'a>,
    pub index: usize,
    pub seed: u32,
    pub prefix: AddressPrefix,
    pub above: &'a Footprints,
    pub window: FixedRect,
    pub reach: i64,
    pub stride: i64,
    pub transitions: &'a Transitions,
}

impl LayerPlan<'_> {
    fn solid(&self) -> bool {
        self.layer.algorithm == Algorithm::Points
    }

    /// The largest radius of a copy in fixed units, without the clearance.
    fn radius(&self) -> i64 {
        let entries = self.layer.entries.values();
        let radii = entries.map(|e| crate::widest_radius(&e.placement));
        radii.max().unwrap_or(0)
    }

    fn clearance(&self) -> i64 {
        to_fixed(self.layer.clearance.into())
    }

    /// The entries that can grow, numbered from 1 in the GPU's records.
    fn entries(&self) -> Vec<(&ChildKey, &Entry)> {
        let grows = |(_, e): &(_, &Entry)| e.placement.density > 0.;
        self.layer.entries.iter().filter(grows).collect()
    }

    /// Makes the layer's copies from what was found in all its tiles.
    fn copies(&self, mut found: Vec<Found>) -> Copies {
        // Atomic compaction and independent batches must not leak dispatch
        // order into addresses, footprint order or the public layer arrays.
        found.sort_unstable_by_key(|r| r.0);
        let entries = self.entries();
        let mut instances = Vec::new();
        let mut footprints = Vec::new();
        for (_, r, centre) in found {
            let footprint = Disc {
                centre,
                radius: i64::from(r.clearance),
            };
            if self.solid() {
                footprints.push(footprint);
            }
            if r.owned != 0 {
                let [x, y, z] = r.axes;
                // Rounded once from the exact spot, whichever tile it is in.
                let at = centre.relative_to(self.input.area.centre);
                instances.push(Instance {
                    address: self.prefix.copy(CellId::new(r.cell[0], r.cell[1]), 0),
                    entry: entries[r.species as usize - 1].0.clone(),
                    variant: r.variant,
                    transform: Affine3A::from_cols_array(&[
                        x[0], x[1], x[2], y[0], y[1], y[2], z[0], z[1], z[2], at.x, y[3], at.y,
                    ]),
                    ground_gradient: Vec2::from_array(r.gradient),
                    radius: r.radius,
                    footprint,
                });
            }
        }
        (instances, footprints)
    }
}

// Matches placement.wesl. Corners and positions are split before upload so
// metre-scale jitter remains exact even at the world coordinate limit.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Plan {
    size: [u32; 2],
    seed: u32,
    chance: u32,
    first: [i32; 2],
    corner: [i32; 2],
    cell: i32,
    stride: i32,
    neighbours: i32,
    last_round: u32,
    window: [i32; 4],
    own: [i32; 4],
    emit: [i32; 4],
    shift: [f32; 2],
    total: f32,
    clearance: i32,
    bucket: [i32; 2],
    buckets: [i32; 2],
    bin_size: i32,
    edges: u32,
    mode: u32,
    weight: f32,
    accepted: u32,
    required: u32,
    excluded: u32,
    pitch: u32,
    grid_origin: [f32; 2],
    grid_step: f32,
    points: u32,
    nodes: [i32; 2],
    node_step: i32,
    capacity: u32,
    region: [i32; 2],
    pad_end: [u32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Species {
    stream: u32,
    variants: u32,
    density: f32,
    spacing: i32,
    size: [f32; 2],
    radius: f32,
    slope: f32,
    lean: f32,
    conform: f32,
    sink: f32,
    clustering: f32,
    patch_cell: [i32; 2],
    patch_rest: [i32; 2],
    patch_size: i32,
    pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Record {
    cell: [i32; 2],
    species: u32,
    variant: u32,
    axes: [[f32; 4]; 3],
    gradient: [f32; 2],
    radius: f32,
    owned: u32,
    at: [i32; 2],
    clearance: i32,
    link: u32,
}

/// Set in the link of a copy that an earlier layer took the place of. Matches
/// copies.wesl.
const GIVES_WAY: u32 = 1 << 31;

/// The solid copies of one tile sorted into bins, seen from another tile.
/// Matches exclude.wesl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Bins {
    corner: [i32; 2],
    count: [i32; 2],
    width: i32,
    largest: i32,
    offset: [i32; 2],
    clearance: i32,
    pad: [u32; 3],
}

fn relative(p: Fixed2, origin: Fixed2) -> [i32; 2] {
    [(p.x - origin.x) as i32, (p.z - origin.z) as i32]
}
fn rect(r: FixedRect, origin: Fixed2) -> [i32; 4] {
    let [x, z] = relative(r.min, origin);
    let [u, v] = relative(r.max, origin);
    [x, z, u, v]
}

/// Width in fixed units of the World blocks a layer's ground and positions
/// are worked out in, at most 64 m so that the finest legal relief can be
/// sampled. It depends on the cell alone, so every request for the layer
/// rounds alike.
fn block_fixed(cell: i64) -> i64 {
    (32 * cell as u64).next_power_of_two().min(1 << 14) as i64
}

/// Spacing in fixed units of the World lattice on which a landform
/// transition `width` metres wide is worked out: four nodes per width, at
/// least 1/8 m apart.
fn node_fixed(width: f64) -> i64 {
    ((width * 64.).ceil() as i64).max(32)
}

impl Plan {
    // The displayed survey, at whatever spacing the view needs.
    fn grid(&mut self, g: Grid, centre: DVec2) {
        self.grid_origin = (g.first - centre).as_vec2().to_array();
        self.grid_step = g.step as f32;
        self.pitch = g.size[0];
    }

    // Density nodes on the World's fixed-point grid.
    fn nodes(&mut self, first: Fixed2, step: i64, pitch: u32, origin: Fixed2) {
        self.nodes = relative(first, origin);
        self.node_step = step as i32;
        self.pitch = pitch;
    }

    // Pack a spatial index over already committed footprints. The shader
    // performs every overlap test, including an optional external exclusion.
    fn barriers(
        &mut self,
        source: &LayerPlan<'_>,
        origin: Fixed2,
        bounds: FixedRect,
    ) -> Result<Vec<[i32; 4]>, String> {
        let mut data = Vec::new();
        let boundary = match source.provider {
            Surface::Terrain(t, _) => Some(&t.region().boundary),
            _ => None,
        };
        if let Some(Boundary::Polygon(points)) = boundary {
            // Fixed-point corners, so that a spot on the outline belongs to
            // the same side in every request.
            for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
                let [a, b] = [a, b].map(|q| Fixed2::from_world(*q));
                let reach = [
                    a.x - origin.x,
                    a.z - origin.z,
                    b.x - origin.x,
                    b.z - origin.z,
                ];
                if reach.iter().any(|n| n.abs() > 1 << 29) {
                    return Err("Region outline exceeds placement coordinate limits".into());
                }
                data.push(reach.map(|n| n as i32));
            }
        }
        self.edges = data.len() as u32;
        let radius = source.reach / 2;
        let region = bounds.grow(radius);
        let obstacles = || {
            source.above.within(region).chain(
                source
                    .input
                    .exclude
                    .into_iter()
                    .flat_map(|x| x.within(region)),
            )
        };
        let Some(max_radius) = obstacles().map(|d| d.radius).max() else {
            if data.is_empty() {
                data.push([0; 4]);
            }
            return Ok(data);
        };
        if !(0..=i64::from(i32::MAX) / 4).contains(&max_radius) {
            return Err("External footprint exceeds placement coordinate limits".into());
        }
        let area = bounds.grow(radius + max_radius);
        let extent = I64Vec2::new(area.max.x - area.min.x, area.max.z - area.min.z);
        let bin = (max_radius + radius)
            .max(4 * 256)
            .max(extent.max_element() / 256 + 1);
        let shape = (extent - 1) / bin + 1;
        self.bin_size = bin as i32;
        self.bucket = relative(area.min, origin);
        self.buckets = shape.as_ivec2().to_array();
        let mut bins = vec![Vec::new(); shape.element_product() as usize];
        for d in obstacles() {
            let x = (d.centre.x - area.min.x) / bin;
            let z = (d.centre.z - area.min.z) / bin;
            let [dx, dz] = relative(d.centre, origin);
            bins[(z * shape.x + x) as usize].push([dx, dz, d.radius as i32, 0]);
        }
        let start = data.len();
        data.resize(start + bins.len(), [0; 4]);
        for (i, items) in bins.into_iter().enumerate() {
            let begin = data.len();
            data.extend(items);
            data[start + i] = [begin as i32, data.len() as i32, 0, 0];
        }
        Ok(data)
    }
}

/// The most working memory the cells, candidates and obstacles of a batch
/// hold, in bytes, unless one tile alone takes more.
const MOST_HELD: u64 = 48 << 20;

/// The most tiles in a batch. Metal allows 4096 command buffers at once, and
/// each tile can take a dozen on every thread that places.
const MOST_TILES: usize = 24;

fn most_tiles() -> usize {
    #[cfg(test)]
    if let Some(tiles) = tests::TILES.get() {
        return tiles;
    }
    MOST_TILES
}

/// The most memory the solid copies of a request take on the GPU, in bytes.
/// Requests with more settle their footprints on the host.
const MOST_KEPT: u64 = 128 << 20;

fn most_kept() -> u64 {
    #[cfg(test)]
    if let Some(kept) = tests::KEPT.get() {
        return kept;
    }
    MOST_KEPT
}

/// The most times that one tile is tested against another before waiting for
/// the GPU.
const MOST_TESTS: usize = 4096;

/// Bytes before the spacing flags of a tile: its probe and copy counts, and
/// how many of its passes ran.
const COUNTS: u64 = 12;

/// The passes of a tile that count themselves, before its copies are linked.
const PASSES: u32 = 3;

/// The most bytes of copies to read without knowing how many there are, which
/// saves waiting for the counts first.
const MOST_UNSEEN: u64 = 4 << 20;

/// The error for work that the GPU gave up on, which wgpu doesn't report.
const STOPPED: &str = "The GPU stopped before it had placed everything";

/// Tiles recorded in `encoder` whose copies have yet to be read.
struct Batch {
    encoder: CommandEncoder,
    tiles: Vec<Tile>,
    /// Tiles recorded in `encoder` itself. Solid ones stay in `tiles` for
    /// longer, until they are settled.
    recorded: usize,
    /// How often `encoder` tests one tile against another.
    tests: usize,
    /// Memory kept for the solid copies of the whole request, in bytes.
    kept: u64,
    /// Whether the solid copies need more than [`MOST_KEPT`].
    crowded: bool,
    /// Whether some tile had more candidates than there was room for.
    overflowed: bool,
}

/// Room for the candidates among `cells` cells, each of which has one with
/// the given [`chance`]. More are possible, but next to never happen.
fn room(cells: u32, chance: u32) -> u32 {
    #[cfg(test)]
    if let Some(room) = tests::ROOM.get() {
        return room;
    }
    let expected = f64::from(cells) * f64::from(chance) / f64::from(1 << 24);
    let enough = expected + 8. * expected.sqrt() + 64.;
    cells.min(enough.ceil() as u32)
}

/// One tile of a layer, and the buffers its copies end up in.
#[derive(Clone)]
struct Tile {
    /// The layer's index among those placed together.
    layer: usize,
    origin: Fixed2,
    /// The cells whose copies the tile holds. No other tile of the layer
    /// holds any of theirs.
    emit: FixedRect,
    capacity: u32,
    /// Room for its copies.
    room: u32,
    /// Working memory it takes until it is submitted, in bytes.
    held: u64,
    /// The passes that must have counted themselves.
    passes: u32,
    /// Whether nothing recorded later changes its copies.
    settled: bool,
    counts: Buffer,
    records: Buffer,
}

/// The solid copies of a tile, for others to keep clear of.
struct Solid {
    tile: Tile,
    prefix: AddressPrefix,
    /// The first copy in each bin.
    heads: Buffer,
    bins: Bins,
}

impl Solid {
    /// Whether discs of up to `radius` centred in `area` can overlap any of
    /// the copies' footprints.
    fn reaches(&self, area: FixedRect, radius: i64) -> bool {
        let near = self.tile.emit.grow(i64::from(self.bins.largest) + radius);
        near.min.x < area.max.x
            && area.min.x < near.max.x
            && near.min.z < area.max.z
            && area.min.z < near.max.z
    }

    /// The bins as seen from a tile with this origin, whose layer has this
    /// clearance.
    fn seen_from(&self, origin: Fixed2, clearance: i64) -> Bins {
        Bins {
            offset: relative(origin, self.tile.origin),
            clearance: clearance as i32,
            ..self.bins
        }
    }
}

/// A copy with its row and column among the layer's cells, and its exact spot.
type Found = ((i64, i64), Record, Fixed2);

/// A layer's copies, and the footprints of the solid ones.
type Copies = (Vec<Instance>, Vec<Disc>);

/// What became of an attempt to place some layers.
enum Outcome {
    /// Everything found for each layer.
    Found(Vec<Vec<Found>>),
    /// The solid copies need more than [`MOST_KEPT`].
    Crowded,
    /// A tile had more candidates than there was room for.
    Overflowed,
}

impl Engine {
    /// The copies and the footprints of each of `layers`. With `ordered`, the
    /// layers must be in placement order and keep clear of one another:
    /// ground and masks can't be closures then, and the result is `None` if
    /// the solid copies take too much memory. Without it, each is placed as
    /// if it were alone.
    pub(crate) fn place(
        &self,
        layers: &[LayerPlan<'_>],
        ordered: bool,
    ) -> Result<Option<Vec<Copies>>, String> {
        // Start again with room for every cell if there turns out to be more
        // candidates than expected.
        let mut found = self.find(layers, ordered, room)?;
        if matches!(found, Outcome::Overflowed) {
            found = self.find(layers, ordered, |cells, _| cells)?;
        }
        let found = match found {
            Outcome::Found(found) => found,
            Outcome::Crowded => return Ok(None),
            Outcome::Overflowed => {
                return Err("Placement compute exceeded its batch capacity".into());
            }
        };
        let copies = layers.iter().zip(found);
        Ok(Some(copies.map(|(src, found)| src.copies(found)).collect()))
    }

    /// Finds the copies of each of `layers`, with as much space for the
    /// candidates of a tile as `room` allows for its cells and chance.
    fn find(
        &self,
        layers: &[LayerPlan<'_>],
        ordered: bool,
        room: fn(u32, u32) -> u32,
    ) -> Result<Outcome, String> {
        // Record as many tiles as memory allows before waiting for the GPU.
        let mut batch = Batch {
            encoder: self.encoder(),
            tiles: Vec::new(),
            recorded: 0,
            tests: 0,
            kept: 0,
            crowded: false,
            overflowed: false,
        };
        let mut found: Vec<Vec<Found>> = layers.iter().map(|_| Vec::new()).collect();
        let mut record = |batch: &mut Batch, i: usize, above: &[&Solid]| {
            self.record(batch, i, layers, above, ordered, room, &mut found)
                .map_err(|e| format!("{}: {e}", layers[i].key))
        };
        if ordered {
            let mut solids: Vec<Solid> = Vec::new();
            let mut start = 0;
            for stage in layers.chunk_by(|a, b| a.layer.priority == b.layer.priority) {
                let stage = start..start + stage.len();
                start = stage.end;

                // Place the solid layers against the higher priorities alone,
                // then settle them among themselves.
                let higher = solids.len();
                let above: Vec<_> = solids.iter().collect();
                for i in stage.clone().filter(|&i| layers[i].solid()) {
                    record(&mut batch, i, &above)?;
                }
                if batch.crowded {
                    // Other requests can rely on ground surveyed in this
                    // batch, so submit it even if its copies are of no use.
                    self.finish(&mut batch.encoder)?;
                    layers.iter().for_each(|l| l.transitions.waiting.set(0));
                    return Ok(Outcome::Crowded);
                }
                self.settle(&mut batch, layers, &mut solids)?;

                // Then the cover, clear of the solid layers before it.
                for i in stage.filter(|&i| !layers[i].solid()) {
                    let (above, beside) = solids.split_at(higher);
                    let earlier = beside.iter().filter(|s| s.prefix < layers[i].prefix);
                    record(
                        &mut batch,
                        i,
                        &above.iter().chain(earlier).collect::<Vec<_>>(),
                    )?;
                }
            }
        } else {
            for i in 0..layers.len() {
                record(&mut batch, i, &[])?;
            }
        }

        self.collect(&mut batch, layers, &mut found)?;
        Ok(if batch.overflowed {
            Outcome::Overflowed
        } else {
            Outcome::Found(found)
        })
    }

    /// Makes the tiles of `batch` that aren't settled give way to one another
    /// where they overlap, and adds them to `solids`.
    fn settle(
        &self,
        batch: &mut Batch,
        layers: &[LayerPlan<'_>],
        solids: &mut Vec<Solid>,
    ) -> Result<(), String> {
        let first = solids.len();
        let unsettled = batch.tiles.iter_mut().filter(|t| !t.settled);
        let mut open: Vec<&mut Tile> = unsettled.collect();
        if open.is_empty() {
            return Ok(());
        }
        let mut pass = batch.encoder.begin_compute_pass(&Default::default());
        for tile in &mut open {
            tile.settled = true;
            tile.passes = PASSES + 1;

            // Bins at least 4 m wide, and at most 65 on each axis.
            let src = &layers[tile.layer];
            let FixedRect { min, max } = tile.emit;
            let extent = I64Vec2::new(max.x - min.x, max.z - min.z);
            let width = (extent.max_element() / 64 + 1).max(4 * 256);
            let count = (extent - 1) / width + 1;
            let bins = Bins {
                corner: relative(min, tile.origin),
                count: count.as_ivec2().to_array(),
                width: width as i32,
                largest: (src.radius() + src.clearance()) as i32,
                ..Zeroable::zeroed()
            };
            let heads = self.output("Bins of solid copies", 4 * count.element_product() as u64);
            self.run(
                &mut pass,
                &self.k().link,
                &[
                    (0, &self.uniform("Bins", &bins)),
                    (1, &heads),
                    (2, &tile.counts),
                    (3, &tile.records),
                ],
                tile.room,
            );
            solids.push(Solid {
                tile: Tile::clone(tile),
                prefix: src.prefix,
                heads,
                bins,
            });
        }
        drop(pass);

        // Compare each tile with those of every earlier layer. Each test counts
        // itself among the tile's passes.
        let mut pairs = Vec::new();
        for (tile, (i, target)) in open.iter_mut().zip(solids.iter().enumerate().skip(first)) {
            let radius = layers[target.tile.layer].radius();
            let earlier = solids[first..i]
                .iter()
                .filter(|s| s.prefix < target.prefix && s.reaches(target.tile.emit, radius));
            let before = pairs.len();
            pairs.extend(earlier.map(|source| (source, target)));
            tile.passes += (pairs.len() - before) as u32;
        }
        for pairs in pairs.chunks(MOST_TESTS) {
            if batch.tests + pairs.len() > MOST_TESTS {
                self.finish(&mut batch.encoder)?;
                batch.tests = 0;
            }
            batch.tests += pairs.len();
            let mut pass = batch.encoder.begin_compute_pass(&Default::default());
            for (source, target) in pairs {
                let clearance = layers[target.tile.layer].clearance();
                let bins = source.seen_from(target.tile.origin, clearance);
                self.run(
                    &mut pass,
                    &self.k().settle,
                    &[
                        (0, &self.uniform("Bins", &bins)),
                        (1, &source.heads),
                        (3, &source.tile.records),
                        (6, &target.tile.records),
                        (7, &target.tile.counts),
                    ],
                    target.tile.room,
                );
            }
        }
        Ok(())
    }

    /// Runs `kernel` over `items` in `pass`, with buffers at these bindings.
    fn run(
        &self,
        pass: &mut ComputePass<'_>,
        kernel: &Kernel,
        buffers: &[(u32, &Buffer)],
        items: u32,
    ) {
        let entries: Vec<_> = buffers
            .iter()
            .map(|(binding, buffer)| BindGroupEntry {
                binding: *binding,
                resource: buffer.as_entire_binding(),
            })
            .collect();
        let bind = self.device().create_bind_group(&BindGroupDescriptor {
            label: Some("Placement"),
            layout: &kernel.layout,
            entries: &entries,
        });
        pass.set_pipeline(&kernel.pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.dispatch_workgroups(items.div_ceil(64), 1, 1);
    }

    /// Submits `batch` and moves the copies of its settled tiles into `found`.
    /// The others stay in the batch.
    fn collect(
        &self,
        batch: &mut Batch,
        layers: &[LayerPlan<'_>],
        found: &mut [Vec<Found>],
    ) -> Result<(), String> {
        if batch.recorded == 0 && batch.tiles.is_empty() {
            return Ok(());
        }
        for src in layers {
            src.transitions.waiting.set(0);
        }
        batch.recorded = 0;
        batch.tests = 0;
        let all = std::mem::take(&mut batch.tiles);
        let (tiles, open): (Vec<_>, Vec<_>) = all.into_iter().partition(|t| t.settled);
        batch.tiles = open;
        let record = size_of::<Record>() as u64;
        for tile in &mut batch.tiles {
            // The batch keeps count of what is left.
            tile.held = 0;
        }
        if tiles.is_empty() {
            return self.finish(&mut batch.encoder);
        }
        let encoder = std::mem::replace(&mut batch.encoder, self.encoder());

        // Read a few copies whole, along with their counts. Otherwise read
        // the counts first, then only as many copies as there are.
        let mut slices: Vec<_> = tiles.iter().map(|t| (&t.counts, 0, COUNTS)).collect();
        let whole = |t: &Tile| u64::from(t.room) * record;
        let unseen = tiles.iter().map(whole).sum::<u64>() <= MOST_UNSEEN;
        if unseen {
            slices.extend(tiles.iter().map(|t| (&t.records, 0, whole(t))));
        }
        let mut counts = self.read(encoder, &slices)?;
        let mut copies = counts.split_off(tiles.len());
        let mut sizes = Vec::new();
        for (tile, bytes) in tiles.iter().zip(counts) {
            let [requested, committed, done] = bytemuck::pod_read_unaligned::<[u32; 3]>(&bytes);
            if requested > tile.capacity {
                batch.overflowed = true;
                return Ok(());
            }
            if done != tile.passes {
                return Err(STOPPED.into());
            }
            if committed > tile.room {
                return Err("Placement compute exceeded its batch capacity".into());
            }
            sizes.push(u64::from(committed) * record);
        }
        if unseen {
            for (bytes, &size) in copies.iter_mut().zip(&sizes) {
                bytes.truncate(size as usize);
            }
        } else {
            let slices: Vec<_> = tiles
                .iter()
                .zip(sizes)
                .map(|(t, size)| (&t.records, 0, size))
                .collect();
            copies = self.read(self.encoder(), &slices)?;
        }

        for (tile, bytes) in tiles.iter().zip(copies) {
            let stride = layers[tile.layer].stride;
            for raw in bytes.as_chunks::<{ size_of::<Record>() }>().0 {
                let r: Record = bytemuck::pod_read_unaligned(raw);
                if r.species == 0 {
                    return Err(STOPPED.into());
                }
                if r.link & GIVES_WAY != 0 {
                    continue;
                }
                let centre = Fixed2::new(
                    tile.origin.x + i64::from(r.at[0]),
                    tile.origin.z + i64::from(r.at[1]),
                );
                let row = i64::from(r.cell[1]).div_euclid(stride);
                let col = i64::from(r.cell[0]).div_euclid(stride);
                found[tile.layer].push(((row, col), r, centre));
            }
        }
        Ok(())
    }

    /// Records the tiles of layer `index` in `batch`, clear of `above`.
    /// Collects the batch first whenever another tile would take too much
    /// memory. With `ordered`, solid tiles stay unsettled, and nothing more is
    /// recorded once they are too many.
    #[allow(clippy::too_many_arguments)]
    fn record(
        &self,
        batch: &mut Batch,
        index: usize,
        layers: &[LayerPlan<'_>],
        above: &[&Solid],
        ordered: bool,
        room: fn(u32, u32) -> u32,
        found: &mut [Vec<Found>],
    ) -> Result<(), String> {
        let src = &layers[index];
        let radius = src.radius();
        let kept = ordered && src.solid();
        let grid = Lattice::new(src.layer.cell);
        let cell = grid.cell_fixed();
        let block = cell * src.stride;
        let coarse = src.window.grow(cell * (src.stride - 1));
        let first = |p: Fixed2| I64Vec2::new(-(-p.x).div_euclid(block), -(-p.z).div_euclid(block));
        let start = first(coarse.min);
        let total = first(coarse.max) - start;
        let entries = src.entries();
        let density = entries
            .iter()
            .map(|(_, e)| e.instance_density())
            .sum::<f32>();
        if density <= 0. || total.min_element() <= 0 {
            return Ok(());
        }
        let neighbours = (src.reach + block - 1) / block;
        let halo = neighbours * i64::from(DEFAULT_SPACING_ROUNDS);
        // Terrain uses thirteen probes per site. Each tile, including
        // its spacing halo, fits a 16 MiB storage binding.
        let mut limit = 352_i64;
        if let Some((_, fields)) = src.provider.native() {
            // At most 64 sample blocks across, each with its own origins.
            limit = limit.min(64 * block_fixed(cell) / block);
            let field = &fields[src.index];
            if field.rule.weight == 0. {
                return Ok(());
            }
            if let Some(step) = node_step(field)
                && src.transitions.shared(step).is_none()
            {
                // Leave room for the nodes around the cells.
                limit = limit.min((MOST_NODES - 24) * step / block);
            }
        }
        let tile = I64Vec2::new(
            if total.x <= limit {
                total.x
            } else {
                limit - 2 * halo
            },
            if total.y <= limit {
                total.y
            } else {
                limit - 2 * halo
            },
        );
        if tile.min_element() <= 0 {
            return Err("Spacing halo and terrain stencil exceed a placement batch".into());
        }
        for z in (0..total.y).step_by(tile.y as usize) {
            for x in (0..total.x).step_by(tile.x as usize) {
                let a = I64Vec2::new(x, z);
                let b = (a + tile).min(total);
                let lo = (a - halo).max(I64Vec2::ZERO);
                let hi = (b + halo).min(total);
                let min = (start + lo) * block;
                let max = (start + hi) * block;
                // The middle, moved to a corner of the layer's World blocks.
                let anchor = block_fixed(cell);
                let origin = ((min + max) / 2 + anchor / 2).div_euclid(I64Vec2::splat(anchor));
                let origin = Fixed2::new(origin.x * anchor, origin.y * anchor);
                let bounds = FixedRect::new(Fixed2::new(min.x, min.y), Fixed2::new(max.x, max.y));

                // Most tiles near a border lie beyond some region's cover.
                if let Surface::Blended(land, fields) = src.provider {
                    let [low, high] = [bounds.min, bounds.max].map(Fixed2::to_world);
                    let radius = 0.5 * low.distance(high);
                    let near = land.regions_near((low + high) * 0.5, radius)?;
                    if !near.contains(&RegionKey::from_id(fields[src.index].region)) {
                        continue;
                    }
                }
                let mut plan = Plan {
                    size: (hi - lo).as_uvec2().to_array(),
                    seed: src.seed,
                    chance: chance(f64::from(density * grid.cell_metres().powi(2))),
                    first: ((start + lo) * src.stride).as_ivec2().to_array(),
                    corner: relative(bounds.min, origin),
                    cell: cell as i32,
                    stride: src.stride as i32,
                    neighbours: neighbours as i32,
                    last_round: if neighbours > 0 {
                        DEFAULT_SPACING_ROUNDS % 2
                    } else {
                        0
                    },
                    window: rect(src.window, origin),
                    own: rect(src.input.area.bounds(), origin),
                    emit: rect(
                        FixedRect::new(Fixed2::new(a.x, a.y), Fixed2::new(b.x, b.y)),
                        Fixed2::new(lo.x, lo.y),
                    ),
                    shift: origin.relative_to(src.input.area.centre).to_array(),
                    total: density,
                    clearance: to_fixed(src.layer.clearance as f64) as i32,
                    points: u32::from(src.layer.algorithm == Algorithm::Points),
                    ..Plan::zeroed()
                };
                let species = entries
                    .iter()
                    .map(|(key, e)| {
                        let d = &e.placement;
                        let patch = to_fixed(f64::from(d.patch_size)).max(1);
                        let at = I64Vec2::new(origin.x, origin.z);
                        let patches = I64Vec2::splat(patch);
                        Species {
                            stream: child_seed(src.seed, "ecotope.entry", key),
                            variants: d.variants,
                            density: e.instance_density(),
                            spacing: to_fixed(f64::from(d.spacing)) as i32,
                            size: d.size,
                            radius: d.radius,
                            slope: d.max_slope,
                            lean: d.lean.to_radians(),
                            conform: d.conform,
                            sink: d.sink,
                            clustering: d.clustering,
                            patch_cell: at.div_euclid(patches).as_ivec2().to_array(),
                            patch_rest: at.rem_euclid(patches).as_ivec2().to_array(),
                            patch_size: patch as i32,
                            pad: 0,
                        }
                    })
                    .collect::<Vec<_>>();
                let barriers = plan.barriers(src, origin, bounds)?;
                let cells = plan.size[0] * plan.size[1];
                plan.capacity = room(cells, plan.chance);
                let held = u64::from(cells) * 56
                    + u64::from(plan.capacity) * 380
                    + size_of_val(barriers.as_slice()) as u64;
                let near: Vec<_> = above
                    .iter()
                    .copied()
                    .filter(|s| s.reaches(bounds, radius))
                    .collect();

                // Copies, spacing flags, bins and the buffers' own overhead
                // last as long as the request.
                let copies = plan.capacity.min((b - a).element_product() as u32);
                if kept {
                    let record = size_of::<Record>() as u64;
                    batch.kept += u64::from(copies) * record + u64::from(cells) * 8 + (64 << 10);
                    batch.crowded |= batch.kept > most_kept();
                }
                if batch.crowded {
                    return Ok(());
                }

                let before: u64 = batch.tiles.iter().map(|t| t.held).sum();
                if before + held > MOST_HELD
                    || batch.recorded >= most_tiles()
                    || batch.tests + near.len() > MOST_TESTS
                {
                    self.collect(batch, layers, found)?;
                }
                batch.recorded += 1;
                batch.tests += near.len();
                let encoder = &mut batch.encoder;
                let tile = self.dispatch(
                    encoder, src, plan, copies, origin, bounds, &species, &barriers, &near,
                )?;
                let corner = |p: I64Vec2| (start + p) * block;
                let [min, max] = [corner(a), corner(b)].map(|p| Fixed2::new(p.x, p.y));
                batch.tiles.extend(tile.map(|(counts, records)| Tile {
                    layer: index,
                    origin,
                    emit: FixedRect::new(min, max),
                    capacity: plan.capacity,
                    room: copies,
                    held,
                    passes: PASSES,
                    settled: !kept,
                    counts,
                    records,
                }));
            }
        }
        Ok(())
    }

    /// The nodes of `field`'s landform transition around `bounds`, with the
    /// density of its rule at each. Commands for what isn't known yet go to
    /// `encoder`. Later calls rely on them, so submit in the order recorded.
    fn nodes(
        &self,
        transitions: &Transitions,
        encoder: &mut CommandEncoder,
        native: Native<'_>,
        generator: &Generator,
        field: &Transition<'_>,
        bounds: FixedRect,
    ) -> Result<(Nodes, Buffer), String> {
        let step = node_step(field).ok_or("The rule has no landforms to blend")?;
        let survey = |encoder: &mut CommandEncoder, nodes: Nodes| {
            let mut samples = Vec::new();
            for part in nodes.parts() {
                self.make_way(transitions, encoder, SURVEY_WORK)?;
                let area = native.area(generator, encoder, part.surveyed.grid())?;
                samples.push(area.samples().clone());
            }
            Ok::<_, String>(samples)
        };
        let Some(nodes) = transitions.shared(step) else {
            let nodes = Nodes::over(bounds, step);
            let samples = survey(encoder, nodes)?;
            return Ok((
                nodes,
                self.joined_density(transitions, encoder, field, nodes, &samples)?,
            ));
        };

        let key = (step, address(field));
        let mut densities = transitions.densities.borrow_mut();
        if let Some(density) = densities.get(&key) {
            return Ok((nodes, density.clone()));
        }
        let mut surveys = transitions.surveys.borrow_mut();
        let samples = match surveys.entry(step) {
            hash_map::Entry::Occupied(known) => known.into_mut(),
            hash_map::Entry::Vacant(new) => new.insert(survey(encoder, nodes)?),
        };
        let density = self.joined_density(transitions, encoder, field, nodes, samples)?;
        densities.insert(key, density.clone());
        Ok((nodes, density))
    }

    /// Waits for the GPU if `encoder` has no room for this much more work on
    /// parts.
    fn make_way(
        &self,
        transitions: &Transitions,
        encoder: &mut CommandEncoder,
        work: u32,
    ) -> Result<(), String> {
        let mut waiting = transitions.waiting.get() + work;
        if waiting > MOST_WAITING {
            self.finish(encoder)?;
            waiting = work;
        }
        transitions.waiting.set(waiting);
        Ok(())
    }

    /// The density of `field`'s rule at each of `nodes`. `samples` holds the
    /// ground of each of their parts.
    fn joined_density(
        &self,
        transitions: &Transitions,
        encoder: &mut CommandEncoder,
        field: &Transition<'_>,
        nodes: Nodes,
        samples: &[Buffer],
    ) -> Result<Buffer, String> {
        let row = |x: u32, z: u32, width: u32| 4 * (u64::from(z) * u64::from(width) + u64::from(x));
        let [width, height] = nodes.size;
        let joined = self.output("Densities at the nodes", row(0, height, width));
        for (part, samples) in nodes.parts().zip(samples) {
            self.make_way(transitions, encoder, DENSITY_WORK)?;
            let grid = part.surveyed.grid();
            let density = self.density(encoder, field, samples, grid, false)?;
            let [x, z] = part.at;
            for i in 0..part.size[1] {
                encoder.copy_buffer_to_buffer(
                    &density,
                    row(PART_MARGIN, i + PART_MARGIN, grid.size[0]),
                    &joined,
                    row(x, z + i, width),
                    4 * u64::from(part.size[0]),
                );
            }
        }
        Ok(joined)
    }

    /// Records one tile in `encoder`. Returns the buffers its counts and its
    /// copies end up in, or `None` if it has no candidates. Ground and masks
    /// given as closures are asked at once, which submits what is recorded.
    /// Candidates in the footprints of `above` are dropped. `copies` is the
    /// most copies that the tile can have.
    #[allow(clippy::too_many_arguments)]
    fn dispatch(
        &self,
        encoder: &mut CommandEncoder,
        src: &LayerPlan<'_>,
        mut plan: Plan,
        copies: u32,
        origin: Fixed2,
        bounds: FixedRect,
        species: &[Species],
        obstacles: &[[i32; 4]],
        above: &[&Solid],
    ) -> Result<Option<(Buffer, Buffer)>, String> {
        let n = plan.size[0] * plan.size[1];
        let points = u64::from(n);
        let candidates = u64::from(plan.capacity);
        let workgroups = n.div_ceil(64);
        let centre = origin.to_world();
        let entries = self.upload("Species distributions", species)?;
        let barriers = self.upload("Exclusions and region edges", obstacles)?;
        let sites = self.output("Ranked cells", points * 48);
        let probes = self.output("Candidate probes", candidates * 16);
        let flags = self.output("Batch counts and spacing rounds", COUNTS + points * 8);
        let records = self.output(
            "Placed copies",
            u64::from(copies) * size_of::<Record>() as u64,
        );
        let empty = self.output("No terrain samples", size_of::<AreaSample>() as u64);
        let mut weights = empty.clone();
        let mut samples = empty.clone();
        let mut terrain = None;
        match src.provider {
            Surface::Custom => {}
            Surface::Flat => plan.mode = 1,
            Surface::Survey(s) => {
                plan.mode = 2;
                plan.grid(s.survey.grid, centre);
                weights = s.weights[src.index].clone();
                samples = s.survey.samples.clone();
            }
            Surface::Terrain(..) | Surface::Blended(..) => {
                let (native, fields) = src.provider.native().unwrap();
                plan.mode = 3;
                let field = &fields[src.index];
                if matches!(native, Native::Blended(_)) {
                    plan.region = RegionKey::from_id(field.region).0.to_array();
                }
                let rule = field.rule;
                plan.weight = rule.weight;
                plan.accepted = accepted(field);
                plan.required = flag_bits(rule.required);
                plan.excluded = flag_bits(rule.excluded);
                let gpu = self.terrain()?;
                if let Some(step) = node_step(field) {
                    let generator = gpu.as_ref().as_ref().unwrap();
                    let nodes;
                    (nodes, weights) =
                        self.nodes(src.transitions, encoder, native, generator, field, bounds)?;
                    plan.nodes(nodes.first, step, nodes.size[0], origin);
                }
                terrain = Some((native, gpu));
            }
        }
        let uniform = self.uniform("Placement plan", &plan);
        let bind = |surface: &Buffer| {
            self.bind(
                &self.k().layout,
                &[
                    &uniform, &entries, &barriers, &sites, &probes, &flags, &records, surface,
                    &weights,
                ],
            )
        };
        let candidates = bind(&samples);
        let kernels = &self.k().placement;
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&kernels[0]);
            pass.set_bind_group(0, &candidates, &[]);
            pass.dispatch_workgroups(workgroups, 1, 1);
            for solid in above {
                let bins = solid.seen_from(origin, src.clearance());
                self.run(
                    &mut pass,
                    &self.k().exclude,
                    &[
                        (0, &self.uniform("Bins", &bins)),
                        (1, &solid.heads),
                        (3, &solid.tile.records),
                        (4, &sites),
                        (5, &probes),
                    ],
                    n,
                );
            }
        }
        let custom = matches!(src.provider, Surface::Custom);
        // Opaque callbacks, including caller-supplied canonical ground, are
        // spatial inputs. They only answer probes selected by the GPU.
        if custom || src.input.mask.is_some() {
            let mut submit = || std::mem::replace(&mut *encoder, self.encoder());
            let values = self.read(submit(), &[(&flags, 0, COUNTS)])?;
            src.transitions.waiting.set(0);
            let [requested, _, done] = bytemuck::pod_read_unaligned::<[u32; 3]>(&values[0]);
            if requested > plan.capacity {
                // The counts tell the caller to start again.
                return Ok(Some((flags, records)));
            }
            if done == 0 {
                return Err(STOPPED.into());
            }
            if requested == 0 {
                return Ok(None);
            }
            let bytes = self.read(submit(), &[(&probes, 0, u64::from(requested) * 16)])?;
            let mut responses: Vec<[f32; 4]> = bytemuck::pod_collect_to_vec(&bytes[0]);
            for sample in &mut responses {
                let at = centre + DVec2::new(f64::from(sample[0]), f64::from(sample[1]));
                let density = src.input.mask.map_or(1., |m| m.density(at).clamp(0., 1.));
                if custom {
                    let ground = src.surface.sample(at);
                    *sample = [ground.height, ground.gradient.x, ground.gradient.y, density];
                } else {
                    sample[2] = density;
                }
            }
            self.compute
                .queue()
                .write_buffer(&probes, 0, bytemuck::cast_slice(&responses));
        }
        if let Some((native, gpu)) = terrain {
            let reach = [bounds.min, bounds.max]
                .map(|p| (p.to_world() - centre).abs().max_element())
                .into_iter()
                .fold(0., f64::max);
            let cell = Lattice::new(src.layer.cell).cell_fixed();
            let area = native.points(
                gpu.as_ref().as_ref().unwrap(),
                encoder,
                PointBlocks {
                    origin: centre,
                    reach,
                    width: to_metres(block_fixed(cell)),
                },
                &probes,
                // Slots without a probe are marked as unused.
                plan.capacity,
            )?;
            samples = area.samples().clone();
        }
        let resolved = bind(&samples);
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_bind_group(0, &resolved, &[]);
            let mut dispatch = |i: usize| {
                pass.set_pipeline(&kernels[i]);
                pass.dispatch_workgroups(workgroups, 1, 1);
            };
            dispatch(1);
            if plan.neighbours > 0 {
                for r in 0..DEFAULT_SPACING_ROUNDS {
                    dispatch(2 + r as usize % 2);
                }
            }
            dispatch(4);
        }
        Ok(Some((flags, records)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EcotopePlacement, EcotopeRecipe, PlacementArea};
    use procgena_core::library::{Library, assets_dir};

    thread_local! {
        /// Overrides the room for a tile's candidates.
        pub static ROOM: Cell<Option<u32>> = const { Cell::new(None) };
        /// Overrides the most tiles in a batch.
        pub static TILES: Cell<Option<usize>> = const { Cell::new(None) };
        /// Overrides the most memory for the solid copies of a request.
        pub static KEPT: Cell<Option<u64>> = const { Cell::new(None) };
    }

    #[test]
    fn a_tile_with_more_candidates_than_expected_is_placed_again() {
        let mut library = Library::new();
        crate::register(&mut library);
        library.load_assets(&assets_dir()).unwrap();
        let recipe: Arc<EcotopeRecipe> = library.resolve("boulder_field").unwrap();
        let area = PlacementArea::new(DVec2::ZERO, Vec2::splat(48.));
        let ground = |p: DVec2| 0.1 * p.x as f32;
        let copies = |placed: EcotopePlacement| {
            let layers = placed.layers().iter();
            layers.map(|l| l.copies().to_vec()).collect::<Vec<_>>()
        };

        // On flat ground, and on ground that is asked from the host.
        let place = || {
            let input = PlacementInput::new(&ground, area, 5);
            [
                copies(recipe.ecotope.place_flat(area, 5).unwrap()),
                copies(recipe.ecotope.place(&input).unwrap()),
            ]
        };
        let expected = place();
        assert!(expected.iter().flatten().any(|layer| layer.len() > 1));
        ROOM.set(Some(1));
        let crowded = place();
        ROOM.set(None);
        assert_eq!(crowded, expected);

        // Nor does it matter how many tiles are read together.
        TILES.set(Some(1));
        let alone = place();
        TILES.set(None);
        assert_eq!(alone, expected);

        // Nor whether the footprints are settled on the host.
        KEPT.set(Some(0));
        let staged = place();
        KEPT.set(None);
        assert_eq!(staged, expected);
    }

    #[test]
    fn a_request_waits_for_the_gpu_once_however_many_priorities_it_has() {
        let mut library = Library::new();
        crate::register(&mut library);
        library.load_assets(&assets_dir()).unwrap();
        let recipe: Arc<EcotopeRecipe> = library.resolve("boulder_field").unwrap();
        let area = PlacementArea::new(DVec2::ZERO, Vec2::splat(48.));
        let placed = recipe.ecotope.place_flat(area, 5).unwrap();
        let priorities: BTreeSet<_> = placed.layers().iter().map(|l| l.priority()).collect();
        assert!(priorities.len() >= 3);

        WAITS.set(0);
        recipe.ecotope.place_flat(area, 5).unwrap();
        assert_eq!(WAITS.get(), 1);
    }
}
