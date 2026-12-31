//! Work is split along lattice blocks with the full dependency halo. The
//! host supplies bounds and authored distributions, then decodes copies.
use super::blends::{BlendRule, SharedBlends};
use super::coverage::{Grid, accepted, flag_bits, stencil};
use super::gather::Gather;
use super::*;
use crate::{Algorithm, BlendedLand, Entry, Instance, Layer, PlacementInput, coverage::Transition};
use glam::{Affine3A, DVec2, I64Vec2, Vec2};
use procgena_core::{
    AddressPrefix, CellId, ChildKey, Ground, GroundShape, HeightGrid,
    placement::{
        DEFAULT_SPACING_ROUNDS, Disc, Fixed2, FixedRect, Footprints, Lattice, Mask, MaskLayer,
        lattice::{chance, to_fixed, to_metres},
    },
    placement_seed,
};
use procgena_terrain::{Boundary, RegionKey, Terrain};
use procgena_terrain_gpu::{
    Area, AreaSample, ClaimRecords, CoverLookups, Generator, PROBES, PointBlocks, SAMPLE_BLOCK,
    SurveyDetail, SurveyMemory,
};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, hash_map};
use std::rc::Rc;

#[derive(Clone, Copy)]
pub(crate) enum Surface<'a> {
    /// The ground each layer's plan brings.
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

/// The ground and mask a layer brings, and which of them the GPU can read.
#[derive(Clone, Copy)]
pub(crate) struct Inputs<'a> {
    ground: &'a dyn Ground,
    /// The ground the GPU reads. `None` if the host has to be asked, spot by
    /// spot, or if the request samples ground of its own instead.
    shape: Option<Shape<'a>>,
    /// Whether the host has to be asked for the ground.
    asks_ground: bool,
    mask: Option<&'a dyn Mask>,
    /// The mask, if the GPU can read it.
    texels: Option<&'a MaskLayer>,
}

/// Ground that a layer brings and the GPU can read.
#[derive(Clone, Copy)]
enum Shape<'a> {
    Flat,
    Grid(&'a HeightGrid),
}

impl<'a> Inputs<'a> {
    /// The ground and mask that a layer brings to `provider`, on a GPU whose
    /// shaders read at most `limit` bytes from one buffer.
    pub fn new(
        provider: Surface<'_>,
        ground: &'a dyn Ground,
        mask: Option<&'a dyn Mask>,
        limit: u64,
    ) -> Self {
        let fits = |bytes: usize| bytes as u64 <= limit;
        let custom = matches!(provider, Surface::Custom);
        let shape = match ground.shape() {
            _ if !custom => None,
            GroundShape::Flat => Some(Shape::Flat),
            GroundShape::Grid(grid)
                if GridView::fits(grid) && fits(size_of_val(grid.heights())) =>
            {
                Some(Shape::Grid(grid))
            }
            _ => None,
        };
        let texels = mask.and_then(|m| m.texels());
        Self {
            ground,
            shape,
            asks_ground: custom && shape.is_none(),
            mask,
            texels: texels.filter(|m| fits(MaskView::bytes(m.values().len()))),
        }
    }

    /// Whether the host has to be asked for the ground or the mask, spot by
    /// spot.
    pub fn asks(&self) -> bool {
        self.asks_ground || (self.mask.is_some() && self.texels.is_none())
    }
}

/// The density of each value of a texel, ahead of the texels on the GPU.
const DENSITIES: usize = 256;

/// GPU data shared across all layers and tiles in a request.
#[derive(Default)]
pub(crate) struct Uploads {
    /// Complete ground and mask uploads keyed by memory address.
    whole: RefCell<HashMap<usize, Buffer>>,
    /// Nearby regions for candidates on blended ground.
    lookups: CoverLookups,
}

impl Uploads {
    /// The buffer for `source`, which `upload` makes the first time.
    fn get<T>(
        &self,
        source: &T,
        upload: impl FnOnce() -> Result<Buffer, String>,
    ) -> Result<Buffer, String> {
        Ok(
            match self
                .whole
                .borrow_mut()
                .entry(std::ptr::from_ref(source).addr())
            {
                hash_map::Entry::Occupied(known) => known.get().clone(),
                hash_map::Entry::Vacant(new) => new.insert(upload()?).clone(),
            },
        )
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

    /// Returns the sample buffer for the first `count` points in `probes`.
    /// Blended ground uses the buffers and survey detail in `memory`. A single
    /// terrain uses its own buffers and always includes landforms.
    fn points(
        self,
        gpu: &Generator,
        e: &mut CommandEncoder,
        blocks: PointBlocks,
        (probes, count): (&Buffer, u32),
        memory: SurveyMemory<'_>,
    ) -> Result<Buffer, String> {
        match self {
            Self::Terrain(t) => {
                let area = gpu.sample_points(e, t, blocks, probes, count)?;
                Ok(area.samples().clone())
            }
            Self::Blended(land) => {
                #[cfg(test)]
                if memory.detail == SurveyDetail::Slopes {
                    tests::UNLABELLED.set(tests::UNLABELLED.get() + 1);
                }
                gpu.sample_cover_points(e, land, blocks, probes, count, memory)?;
                Ok(memory.samples.clone())
            }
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

/// Chooses what to measure at each candidate position. Rules that blend
/// between landforms get their density from nearby grid nodes, so they can
/// skip the candidate's own landform.
fn candidate_detail(field: &Transition<'_>) -> SurveyDetail {
    #[cfg(test)]
    if tests::LABELLED.get() {
        return SurveyDetail::Landforms;
    }
    if node_step(field).is_some() {
        SurveyDetail::Slopes
    } else {
        SurveyDetail::Landforms
    }
}

pub(crate) struct LayerPlan<'a> {
    pub key: &'a ChildKey,
    pub layer: &'a Layer,
    pub input: &'a PlacementInput<'a>,
    pub inputs: Inputs<'a>,
    pub provider: Surface<'a>,
    pub index: usize,
    pub seed: u32,
    pub prefix: AddressPrefix,
    /// A shared list of circular footprints in placement order.
    pub above: &'a [Disc],
    /// The layer avoids the first `seen` discs in `above`.
    pub seen: usize,
    pub window: FixedRect,
    pub reach: i64,
    pub stride: i64,
    pub transitions: &'a Transitions,
    pub uploads: &'a Uploads,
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

    /// Bounds of all possible placement sites in this layer.
    fn bounds(&self) -> FixedRect {
        let cell = Lattice::new(self.layer.cell).cell_fixed();
        self.window.grow(2 * cell * self.stride)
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
    base: [i32; 2],
    largest: i32,
    seen: i32,
    marks: u32,
    pad: [u32; 3],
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

/// A height grid as seen from one tile. Matches `Grid` in ground.wesl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GridView {
    size: [i32; 2],
    first: [i32; 2],
    across: i32,
    width: i32,
    pitch: [u32; 2],
    step: f32,
    pad: u32,
}

/// Where a World block starts on one axis of a height grid. Matches ground.wesl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Block {
    cell: i32,
    rest: [u32; 2],
}

/// The fraction of `n`, in units of 1/2⁶⁴, upper half first.
fn fraction(n: i128) -> [u32; 2] {
    [(n >> 32) as u32, n as u32]
}

/// A mask as seen from one tile. Matches `Mask` in ground.wesl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MaskView {
    texel: [i32; 2],
    rest: [i32; 2],
    size: [i32; 2],
    shift: u32,
    pad: u32,
}

impl GridView {
    /// Whether the samples of `grid` are far enough apart for this view.
    fn fits(grid: &HeightGrid) -> bool {
        grid.pitch() < 1 << 64
    }

    /// `grid` from a tile at `origin` that covers `bounds`, worked out in
    /// blocks of `width`, and where each block starts: along X, then along Z.
    fn new(grid: &HeightGrid, origin: Fixed2, bounds: FixedRect, width: i64) -> (Self, Vec<Block>) {
        let index = |p: Fixed2| {
            let [x, z] = relative(p, origin);
            [x, z].map(|n| i64::from(n).div_euclid(width))
        };
        let [first, last] = [index(bounds.min), index(bounds.max)];
        let along = |axis: usize| {
            (first[axis]..=last[axis]).map(move |block| {
                let offset = block * width;
                let corner = Fixed2::new(origin.x + offset, origin.z + offset);
                let at = grid.position(corner.to_world())[axis];
                Block {
                    cell: (at >> 64) as i32,
                    rest: fraction(at),
                }
            })
        };
        let view = Self {
            size: grid.size().map(|n| n as i32),
            first: first.map(|n| n as i32),
            across: (last[0] - first[0] + 1) as i32,
            width: width as i32,
            pitch: fraction(grid.pitch()),
            step: grid.cell() as f32,
            pad: 0,
        };
        (view, along(0).chain(along(1)).collect())
    }
}

impl MaskView {
    /// The bytes that `texels` texels and the densities take on the GPU.
    fn bytes(texels: usize) -> usize {
        4 * (DENSITIES + texels.div_ceil(4))
    }

    /// `mask` from a tile at `origin`.
    fn new(mask: &MaskLayer, origin: Fixed2) -> Self {
        // Further out than any mask reaches, in texels.
        const FAR: i64 = 1 << 30;
        let shift = mask.shift();
        let half = 1 << (shift - 1);
        let from = [origin.x - half, origin.z - half];
        let first = mask.first();
        Self {
            texel: std::array::from_fn(|i| ((from[i] >> shift) - first[i]).clamp(-FAR, FAR) as i32),
            rest: from.map(|n| (n & ((1 << shift) - 1)) as i32),
            size: mask.size().map(|n| n as i32),
            shift,
            pad: 0,
        }
    }
}

pub(super) fn relative(p: Fixed2, origin: Fixed2) -> [i32; 2] {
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

    /// Sets up the tile to read one density per node on the World grid. Any
    /// remaining values are validity flags, one per shared square.
    fn nodes(&mut self, nodes: Nodes, densities: &Buffer, origin: Fixed2) {
        let [width, height] = nodes.size;
        self.nodes = relative(nodes.first, origin);
        self.node_step = nodes.step as i32;
        self.pitch = width;
        self.marks = (densities.size() / 4) as u32 - width * height;
    }

    /// Tells the tile to avoid exclusions and the first `seen` discs.
    fn bar(&mut self, barriers: &Barriers, seen: usize, origin: Fixed2) {
        self.base = relative(origin, barriers.origin);
        self.edges = barriers.edges;
        self.bucket = barriers.corner;
        self.buckets = barriers.shape;
        self.bin_size = barriers.width;
        self.largest = barriers.largest;
        self.seen = seen as i32;
    }
}

/// The region outline and a grid of bins for finding nearby footprints.
struct Barriers {
    /// All positions are relative to this origin. Positions and distances
    /// use fixed units of 1/256 m.
    origin: Fixed2,
    data: Buffer,
    /// Number of edges in the region outline.
    edges: u32,
    /// Starting corner of the grid, with `shape` bins along each axis.
    corner: [i32; 2],
    shape: [i32; 2],
    /// Width of each square bin, or zero for an empty grid.
    width: i32,
    /// Radius of the largest disc in the grid.
    largest: i32,
}

/// Marks excluded discs that every layer must avoid.
const ALWAYS: i32 = -1;

/// Memory budget in bytes for all shared indexes in one request.
fn most_shared() -> u64 {
    #[cfg(test)]
    if tests::OWN.get() {
        return 0;
    }
    MOST_HELD
}

impl Barriers {
    /// Indexes the region outline and footprints that could overlap an
    /// instance centred in `bounds` with a radius up to `radius`. Choose a
    /// nearby `origin` so coordinates fit.
    fn new(
        gpu: &Engine,
        source: &LayerPlan<'_>,
        above: &[Disc],
        origin: Fixed2,
        bounds: FixedRect,
        radius: i64,
    ) -> Result<Self, String> {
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
        let edges = data.len();

        // Put excluded discs first in every bin with number -1. Keep the
        // original positions in `above` as disc numbers even when skipping
        // distant discs.
        let region = bounds.grow(radius);
        let excluded = source.input.exclude.into_iter();
        let excluded = excluded.flat_map(|x| x.within(region).map(|d| (d, ALWAYS)));
        let above = above.iter().zip(0..);
        let above = above.filter(|(d, _)| region.grow(d.radius).contains(d.centre));
        let discs: Vec<(&Disc, i32)> = excluded.chain(above).collect();
        let Some(largest) = discs.iter().map(|(d, _)| d.radius).max() else {
            if data.is_empty() {
                data.push([0; 4]);
            }
            return Ok(Self {
                origin,
                data: gpu.upload("Region edges", &data)?,
                edges: edges as u32,
                corner: [0; 2],
                shape: [0; 2],
                width: 0,
                largest: 0,
            });
        };
        if !(0..=i64::from(i32::MAX) / 4).contains(&largest) {
            return Err("External footprint exceeds placement coordinate limits".into());
        }

        // Use bins at least 4 m wide to limit the size of the grid.
        let area = region.grow(largest);
        let extent = I64Vec2::new(area.max.x - area.min.x, area.max.z - area.min.z);
        let width = (largest + radius)
            .max(4 * 256)
            .max(extent.max_element() / 256 + 1);
        let shape = (extent - 1) / width + 1;
        let bin = |d: &Disc| {
            let [x, z] = [d.centre.x - area.min.x, d.centre.z - area.min.z].map(|n| n / width);
            edges + (z * shape.x + x) as usize
        };

        // Reserve space for each bin, then fill it in disc order so the
        // shader can stop at the first number at or above `seen`.
        let first = edges + shape.element_product() as usize;
        data.resize(first + discs.len(), [0; 4]);
        for (d, _) in &discs {
            data[bin(d)][1] += 1;
        }
        let mut next = first as i32;
        for range in &mut data[edges..first] {
            let count = range[1];
            *range = [next, next, 0, 0];
            next += count;
        }
        for (d, number) in discs {
            let [x, z] = relative(d.centre, origin);
            let range = &mut data[bin(d)];
            let slot = range[1] as usize;
            range[1] += 1;
            data[slot] = [x, z, d.radius as i32, number];
        }
        Ok(Self {
            origin,
            data: gpu.upload("Exclusions and region edges", &data)?,
            edges: edges as u32,
            corner: relative(area.min, origin),
            shape: shape.as_ivec2().to_array(),
            width: width as i32,
            largest: largest as i32,
        })
    }

    /// Maximum index size in bytes for `above` additional discs.
    fn most_bytes(source: &LayerPlan<'_>, above: usize) -> u64 {
        let edges = match source.provider {
            Surface::Terrain(t, _) => match &t.region().boundary {
                Boundary::Polygon(points) => points.len(),
                _ => 0,
            },
            _ => 0,
        };
        let excluded = source.input.exclude.map_or(0, |x| x.discs().len());
        ((edges + 257 * 257 + above + excluded) * size_of::<[i32; 4]>()) as u64
    }

    /// Layers on the same ground with the same footprints and exclusions
    /// share an index. If shared indexes would exceed the memory budget or
    /// coordinates are too far apart, return `None` for that layer so each
    /// tile builds its own index.
    fn shared(gpu: &Engine, layers: &[LayerPlan<'_>]) -> Vec<Option<Rc<Self>>> {
        let bounds = layers.iter().map(LayerPlan::bounds).reduce(|a, b| {
            FixedRect::new(
                Fixed2::new(a.min.x.min(b.min.x), a.min.z.min(b.min.z)),
                Fixed2::new(a.max.x.max(b.max.x), a.max.z.max(b.max.z)),
            )
        });
        let Some(bounds) = bounds else {
            return Vec::new();
        };
        let radius = layers.iter().map(|src| src.reach / 2).max().unwrap_or(0);

        let mut left = most_shared();
        let mut known: Vec<(Option<*const Footprints>, Option<Rc<Self>>)> = Vec::new();
        let share = |src: &LayerPlan<'_>| {
            let excluded = src.input.exclude.map(std::ptr::from_ref);
            if let Some((_, barriers)) = known.iter().find(|(key, _)| *key == excluded) {
                return barriers.clone();
            }
            let room = left.checked_sub(Self::most_bytes(src, src.above.len()));
            let barriers = room.and_then(|_| {
                let origin = Fixed2::from_world(src.input.area.centre);
                Self::new(gpu, src, src.above, origin, bounds, radius).ok()
            });
            left -= barriers.as_ref().map_or(0, |b| b.data.size());
            let barriers = barriers.map(Rc::new);
            known.push((excluded, barriers.clone()));
            barriers
        };
        layers.iter().map(share).collect()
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

/// Site size and offsets of position and species, in 32-bit words.
/// These must match `Site` in copies.wesl.
const SITE_WORDS: u32 = 12;
const SITE_AT: u32 = 2;
const SITE_SPECIES: u32 = 6;

/// Bytes before the spacing flags of a tile: its probe and copy counts, and
/// how many of its passes ran.
const COUNTS: u64 = 12;

/// The passes of a tile that count themselves, before its copies are linked.
const PASSES: u32 = 4;

/// The most bytes of copies to read without knowing how many there are, which
/// saves waiting for the counts first.
const MOST_UNSEEN: u64 = 4 << 20;

/// The error for work that the GPU gave up on, which wgpu doesn't report.
pub(super) const STOPPED: &str = "The GPU stopped before it had placed everything";

/// How layers placed together keep clear of one another.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Order {
    /// Each is placed as if it were alone.
    Alone,
    /// They are in placement order, and later ones give way. The host can't be
    /// asked for ground or masks.
    Settled,
    /// Like `Settled`, and their copies stay on the GPU. The host only gets
    /// those of solid layers.
    Kept,
}

/// What placing some layers gives.
pub(crate) struct PlacedTogether {
    /// The copies and the footprints of each layer. With `gathered`, layers
    /// of cover have none here.
    pub copies: Vec<Copies>,
    /// Each layer's copies on the GPU. Only for [`Order::Kept`], unless they
    /// take too much memory while they are placed.
    pub gathered: Option<Vec<Gathered>>,
}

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
    /// The copies to keep on the GPU, if any are.
    gather: Option<Gather>,
    /// Shared footprint index for each layer, if available.
    barriers: Vec<Option<Rc<Barriers>>>,
    scratch: Scratch,
}

/// Successive tiles reuse these buffers in command order. Each tile must
/// allow for stale data and extra capacity from larger tiles.
#[derive(Default)]
struct Scratch {
    /// Storage for cells, probes, ground samples and heights.
    buffers: [Option<Buffer>; 4],
    /// Bytes still in GPU use, including buffers replaced by larger ones.
    held: u64,
}

impl Scratch {
    /// Returns the bytes needed in each working buffer for one tile. Pass the
    /// candidate survey detail for blended ground or `None` if the survey uses
    /// no shared storage.
    fn needed(cells: u32, candidates: u32, survey: Option<SurveyDetail>) -> [u64; 4] {
        let surveyed = if survey.is_some() { candidates } else { 1 };
        let heights = survey.map_or(1, SurveyDetail::heights);
        [
            u64::from(cells) * u64::from(SITE_WORDS) * 4,
            u64::from(candidates) * 16,
            u64::from(surveyed) * size_of::<AreaSample>() as u64,
            u64::from(surveyed) * u64::from(heights) * 8,
        ]
    }

    /// Additional bytes to allocate for `needed`.
    fn growth(&self, needed: [u64; 4]) -> u64 {
        let sizes = self
            .buffers
            .iter()
            .map(|b| b.as_ref().map_or(0, Buffer::size));
        let short = needed.into_iter().zip(sizes).filter(|(n, size)| n > size);
        short.map(|(n, _)| n).sum()
    }

    /// Returns buffers large enough for `needed`.
    fn space(&mut self, gpu: &Engine, needed: [u64; 4]) -> [Buffer; 4] {
        const LABELS: [&str; 4] = [
            "Ranked cells",
            "Candidate probes",
            "Ground at the probes",
            "Heights around the probes",
        ];
        self.held += self.growth(needed);
        std::array::from_fn(|i| {
            let fits = |b: &Buffer| b.size() >= needed[i];
            let buffer = self.buffers[i].take().filter(fits);
            #[cfg(test)]
            let buffer = buffer.or_else(|| tests::rubbish(gpu, needed[i]));
            let buffer = buffer.unwrap_or_else(|| gpu.output(LABELS[i], needed[i]));
            self.buffers[i].insert(buffer).clone()
        })
    }

    /// After the GPU finishes, removes replaced buffers from the byte count.
    /// Drops all buffers if growing them for `needed` would exceed `most` bytes.
    fn settle(&mut self, needed: [u64; 4], most: u64) {
        self.held = self.buffers.iter().flatten().map(Buffer::size).sum();
        if self.held + self.growth(needed) > most {
            *self = Self::default();
        }
    }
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
pub(super) struct Tile {
    /// The layer's index among those placed together.
    pub layer: usize,
    pub origin: Fixed2,
    /// The cells whose copies the tile holds. No other tile of the layer
    /// holds any of theirs.
    emit: FixedRect,
    capacity: u32,
    /// Room for its copies.
    pub room: u32,
    /// Working memory it takes until it is submitted, in bytes.
    held: u64,
    /// The passes that must have counted themselves.
    pub passes: u32,
    /// Whether nothing recorded later changes its copies.
    settled: bool,
    pub counts: Buffer,
    pub records: Buffer,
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
pub(crate) type Copies = (Vec<Instance>, Vec<Disc>);

/// What became of an attempt to place some layers.
enum Outcome {
    /// What the host got of each layer, and the rest.
    Found(Vec<Vec<Found>>, Option<Gather>),
    /// The solid copies need more than [`MOST_KEPT`].
    Crowded,
    /// A tile had more candidates than there was room for.
    Overflowed,
}

impl Engine {
    /// Places `layers`, which share an area. The result is `None` if they keep
    /// clear of one another and their solid copies take too much memory.
    pub(crate) fn place(
        &self,
        layers: &[LayerPlan<'_>],
        order: Order,
    ) -> Result<Option<PlacedTogether>, String> {
        // Start again with room for every cell if there turns out to be more
        // candidates than expected.
        let mut found = self.find(layers, order, room)?;
        if matches!(found, Outcome::Overflowed) {
            found = self.find(layers, order, |cells, _| cells)?;
        }
        let (found, gather) = match found {
            Outcome::Found(found, gather) => (found, gather),
            Outcome::Crowded => return Ok(None),
            Outcome::Overflowed => {
                return Err("Placement compute exceeded its batch capacity".into());
            }
        };

        // Only an attempt that worked out leaves anything on the GPU.
        let gathered = match (gather, layers) {
            (Some(gather), [first, ..]) => Some(gather.finish(self, first.input.area.centre)?),
            _ => None,
        };
        let copies = layers.iter().zip(found);
        Ok(Some(PlacedTogether {
            copies: copies.map(|(src, found)| src.copies(found)).collect(),
            gathered,
        }))
    }

    /// Finds the copies of each of `layers`, with as much space for the
    /// candidates of a tile as `room` allows for its cells and chance.
    fn find(
        &self,
        layers: &[LayerPlan<'_>],
        order: Order,
        room: fn(u32, u32) -> u32,
    ) -> Result<Outcome, String> {
        let ordered = order != Order::Alone;
        let gather = match order {
            Order::Kept => Some(Gather::new(self, layers)?),
            Order::Alone | Order::Settled => None,
        };

        // Record as many tiles as memory allows before waiting for the GPU.
        let mut batch = Batch {
            encoder: self.encoder(),
            tiles: Vec::new(),
            recorded: 0,
            tests: 0,
            kept: 0,
            crowded: false,
            overflowed: false,
            gather,
            barriers: Barriers::shared(self, layers),
            scratch: Scratch::default(),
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
            Outcome::Found(found, batch.gather)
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
    pub(super) fn run(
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
        let (mut tiles, open): (Vec<_>, Vec<_>) = all.into_iter().partition(|t| t.settled);
        batch.tiles = open;
        let record = size_of::<Record>() as u64;
        for tile in &mut batch.tiles {
            // The batch keeps count of what is left.
            tile.held = 0;
        }
        if tiles.is_empty() {
            return self.finish(&mut batch.encoder);
        }
        let mut encoder = std::mem::replace(&mut batch.encoder, self.encoder());
        if let Some(gather) = &batch.gather {
            gather.count(self, &mut encoder, &mut tiles);
        }

        // Read a few copies whole, along with their counts. Otherwise read
        // the counts first, then only as many copies as there are. Cover that
        // stays on the GPU isn't read.
        let stays = |t: &Tile| batch.gather.is_some() && !layers[t.layer].solid();
        let whole = |t: &Tile| {
            if stays(t) {
                0
            } else {
                u64::from(t.room) * record
            }
        };
        let unseen = tiles.iter().map(whole).sum::<u64>() <= MOST_UNSEEN;
        let mut slices: Vec<_> = tiles.iter().map(|t| (&t.counts, 0, COUNTS)).collect();
        if unseen {
            slices.extend(tiles.iter().map(|t| (&t.records, 0, whole(t))));
        }
        let before_groups = slices.len();
        slices.extend(batch.gather.iter().flat_map(Gather::counters));
        let mut counts = self.read(encoder, &slices)?;
        let groups = counts.split_off(before_groups);
        let mut copies = counts.split_off(tiles.len());
        let mut sizes = Vec::new();
        let mut committed_in = Vec::new();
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
            committed_in.push(committed);
            sizes.push(if stays(tile) {
                0
            } else {
                u64::from(committed) * record
            });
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
        Self::decode(layers, tiles.iter().zip(copies), found)?;

        // Keep the tiles until everything is placed. If they take too much
        // memory by then, the host gets the cover after all.
        let Some(gather) = &mut batch.gather else {
            return Ok(());
        };
        gather.set_counts(groups)?;
        for (tile, copies) in tiles.into_iter().zip(committed_in) {
            gather.keep(tile, copies);
        }
        if gather.held > most_kept() {
            let kept = batch.gather.take().map(Gather::into_tiles);
            let cover: Vec<_> = kept
                .into_iter()
                .flatten()
                .filter(|(t, _)| !layers[t.layer].solid())
                .collect();
            let slices: Vec<_> = cover
                .iter()
                .map(|(t, copies)| (&t.records, 0, u64::from(*copies) * record))
                .collect();
            let copies = self.read(self.encoder(), &slices)?;
            Self::decode(layers, cover.iter().map(|(t, _)| t).zip(copies), found)?;
        }
        Ok(())
    }

    /// Moves the copies in the records read from `tiles` into `found`, except
    /// those that gave way.
    fn decode<'t>(
        layers: &[LayerPlan<'_>],
        tiles: impl Iterator<Item = (&'t Tile, Vec<u8>)>,
        found: &mut [Vec<Found>],
    ) -> Result<(), String> {
        for (tile, bytes) in tiles {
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
                            stream: placement_seed(src.input.seeds.world, src.prefix, Some(key)),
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
                let own = match batch.barriers[index] {
                    Some(_) => 0,
                    None => Barriers::most_bytes(src, src.seen),
                };
                let cells = plan.size[0] * plan.size[1];
                plan.capacity = room(cells, plan.chance);

                // Count tile flags, copies, readback space and ground samples
                // stored outside the shared buffers.
                let survey = match src.provider {
                    Surface::Blended(_, fields) => Some(candidate_detail(&fields[src.index])),
                    _ => None,
                };
                let each = if survey.is_some() { 220 } else { 364 };
                let held = u64::from(cells) * 8 + u64::from(plan.capacity) * each + own;
                let needed = Scratch::needed(cells, plan.capacity, survey);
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
                let working = batch.scratch.held + batch.scratch.growth(needed);
                if before + held + working > MOST_HELD
                    || batch.recorded >= most_tiles()
                    || batch.tests + near.len() > MOST_TESTS
                {
                    self.collect(batch, layers, found)?;
                    batch.scratch.settle(needed, MOST_HELD.saturating_sub(held));
                }
                let scratch = batch.scratch.space(self, needed);
                let barriers = match &batch.barriers[index] {
                    Some(shared) => shared.clone(),
                    None => {
                        let (above, radius) = (&src.above[..src.seen], src.reach / 2);
                        Rc::new(Barriers::new(self, src, above, origin, bounds, radius)?)
                    }
                };
                plan.bar(&barriers, src.seen, origin);
                batch.recorded += 1;
                batch.tests += near.len();
                let encoder = &mut batch.encoder;
                let tile = self.dispatch(
                    encoder,
                    src,
                    plan,
                    copies,
                    origin,
                    bounds,
                    &species,
                    &barriers.data,
                    &near,
                    scratch,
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

    /// Returns the grid points (nodes) around `bounds` and the rule’s density
    /// at each point. Nodes are `step` fixed-point units apart.
    ///
    /// Submit commands in recording order because later calls can reuse results
    /// recorded in `encoder`.
    fn nodes(
        &self,
        transitions: &Transitions,
        encoder: &mut CommandEncoder,
        native: Native<'_>,
        generator: &Generator,
        field: &Transition<'_>,
        (bounds, step): (FixedRect, i64),
    ) -> Result<(Nodes, Buffer), String> {
        // Layers with the same spacing can share a grid if it fits in memory.
        let key = (step, address(field));
        let all = transitions.shared(step);
        let nodes = all.unwrap_or_else(|| Nodes::over(bounds, step));
        let keep = all.is_some();
        if keep && let Some(density) = transitions.densities.borrow().get(&key) {
            return Ok((nodes, density.clone()));
        }

        // Try shared squares first. Otherwise sample the ground for this
        // request alone.
        let blends = match native {
            Native::Blended(land) => land.blends(),
            Native::Terrain(_) => None,
        };
        let taps = stencil(field, to_metres(step));
        let mut density = None;
        if let Some(blends) = blends {
            let work = (transitions, &mut *encoder);
            let rule = (field, &*taps);
            density = self.shared_density(work, native, generator, rule, nodes, blends)?;
        }
        let density = match density {
            Some(density) => density,
            None => {
                let known = transitions.surveys.borrow().get(&step).cloned();
                let samples = match known.filter(|_| keep) {
                    Some(samples) => samples,
                    None => {
                        let mut samples = Vec::new();
                        for part in nodes.parts() {
                            self.make_way(transitions, encoder, SURVEY_WORK)?;
                            let area = native.area(generator, encoder, part.surveyed.grid())?;
                            samples.push(area.samples().clone());
                        }
                        if keep {
                            let mut surveys = transitions.surveys.borrow_mut();
                            surveys.insert(step, samples.clone());
                        }
                        samples
                    }
                };
                self.joined_density(transitions, encoder, (field, &taps), nodes, &samples)?
            }
        };
        if keep {
            let mut densities = transitions.densities.borrow_mut();
            densities.insert(key, density.clone());
        }
        Ok((nodes, density))
    }

    /// Assembles the requested densities from shared squares. Each square
    /// contributes one flag after the densities. A value of 1 means the GPU
    /// produced the samples.
    ///
    /// Submit new squares immediately so other requests can use them. If a
    /// whole square extends beyond available ground, return `None` so the
    /// caller can try just the requested nodes.
    fn shared_density(
        &self,
        (transitions, encoder): (&Transitions, &mut CommandEncoder),
        native: Native<'_>,
        generator: &Generator,
        (field, taps): (&Transition<'_>, &[u32]),
        nodes: Nodes,
        blends: &SharedBlends,
    ) -> Result<Option<Buffer>, String> {
        let rule = BlendRule {
            step: nodes.step,
            accepted: accepted(field),
            weight: field.rule.weight.to_bits(),
            stencil: taps.to_vec(),
        };
        let rule = blends.number(self, rule);

        // Count from the World’s origin so neighbouring requests agree on
        // square boundaries, even at negative coordinates.
        let (side, margin) = (i64::from(PART), i64::from(PART_MARGIN));
        let [width, height] = nodes.size.map(i64::from);
        let first = I64Vec2::new(nodes.first.x, nodes.first.z) / nodes.step;
        let end = first + I64Vec2::new(width, height);
        let along = |from: i64, to: i64| from.div_euclid(side)..=(to - 1).div_euclid(side);
        let squares: Vec<_> = along(first.y, end.y)
            .flat_map(|z| along(first.x, end.x).map(move |x| I64Vec2::new(x, z)))
            .collect();

        let row = |x: i64, z: i64, width: i64| 4 * (z * width + x) as u64;
        let marks = row(0, height, width);
        let bytes = marks + 4 * squares.len() as u64;
        let joined = self.output("Densities at the nodes", bytes);
        for (at, mark) in squares.into_iter().zip(0..) {
            let start = at * side;
            let across = side + 2 * margin;

            // Release the lock before waiting for GPU capacity. Another request
            // may fill the square during the wait, so check again afterwards.
            let square = blends.square(rule, at.to_array());
            let missing = square.lock().is_none();
            let survey = if missing { SURVEY_WORK } else { 0 };
            self.make_way(transitions, encoder, survey + DENSITY_WORK)?;
            let mut known = square.lock();
            let density = match &*known {
                Some(density) => density.clone(),
                None => {
                    let corner = (start - margin) * nodes.step;
                    let surveyed = Nodes {
                        first: Fixed2::new(corner.x, corner.y),
                        step: nodes.step,
                        size: [across as u32; 2],
                    };
                    let grid = surveyed.grid();
                    let mut own = self.encoder();
                    let Ok(area) = native.area(generator, &mut own, grid) else {
                        return Ok(None);
                    };
                    let samples = area.samples();
                    let density = self.density(&mut own, field, taps, samples, grid, false)?;
                    self.compute.queue().submit([own.finish()]);
                    known.insert(density).clone()
                }
            };
            drop(known);

            // Copy only the requested rows and columns, then the square’s
            // validity flag.
            let from = first.max(start);
            let to = end.min(start + side);
            let within = from - start + margin;
            let into = from - first;
            let mut copy = |from: u64, to: u64, bytes: u64| {
                encoder.copy_buffer_to_buffer(&density, from, &joined, to, bytes);
            };
            for i in 0..to.y - from.y {
                copy(
                    row(within.x, within.y + i, across),
                    row(into.x, into.y + i, width),
                    4 * (to.x - from.x) as u64,
                );
            }
            copy(row(0, across, across), marks + 4 * mark, 4);
        }
        Ok(Some(joined))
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

    /// Computes densities from each part’s ground samples and the rule’s
    /// [`stencil`]. The margins supply neighbours for blending. Only the
    /// interior densities go into the combined grid.
    fn joined_density(
        &self,
        transitions: &Transitions,
        encoder: &mut CommandEncoder,
        (field, taps): (&Transition<'_>, &[u32]),
        nodes: Nodes,
        samples: &[Buffer],
    ) -> Result<Buffer, String> {
        let row = |x: u32, z: u32, width: u32| 4 * (u64::from(z) * u64::from(width) + u64::from(x));
        let [width, height] = nodes.size;
        let joined = self.output("Densities at the nodes", row(0, height, width));
        for (part, samples) in nodes.parts().zip(samples) {
            self.make_way(transitions, encoder, DENSITY_WORK)?;
            let grid = part.surveyed.grid();
            let density = self.density(encoder, field, taps, samples, grid, false)?;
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

    /// Thins the first `count` of the probes of a tile at `origin` by `mask`.
    fn thin(
        &self,
        encoder: &mut CommandEncoder,
        uploads: &Uploads,
        mask: &MaskLayer,
        origin: Fixed2,
        probes: &Buffer,
        count: u32,
    ) -> Result<(), String> {
        let texels = uploads.get(mask, || {
            let densities = (0..DENSITIES).map(|value| (value as f32 / 255.).to_bits());
            let texels = mask.values().chunks(4).map(|four| {
                let mut word = [0; 4];
                word[..four.len()].copy_from_slice(four);
                u32::from_le_bytes(word)
            });
            self.upload("Mask", &densities.chain(texels).collect::<Vec<_>>())
        })?;
        self.run(
            &mut encoder.begin_compute_pass(&Default::default()),
            &self.k().mask,
            &[
                (3, probes),
                (4, &self.uniform("Mask", &MaskView::new(mask, origin))),
                (5, &texels),
            ],
            count,
        );
        Ok(())
    }

    /// Replaces the first `count` of a tile's probes with the ground of `grid`
    /// there. `view` is the grid from that tile, with its blocks.
    fn raise(
        &self,
        encoder: &mut CommandEncoder,
        uploads: &Uploads,
        grid: &HeightGrid,
        (view, blocks): (GridView, Vec<Block>),
        probes: &Buffer,
        count: u32,
    ) -> Result<(), String> {
        let heights = uploads.get(grid, || self.upload("Ground heights", grid.heights()))?;
        self.run(
            &mut encoder.begin_compute_pass(&Default::default()),
            &self.k().grid,
            &[
                (0, &self.uniform("Ground grid", &view)),
                (1, &self.upload("Blocks of a ground grid", &blocks)?),
                (2, &heights),
                (3, probes),
            ],
            count,
        );
        Ok(())
    }

    /// Records a tile in `encoder`, excluding candidates inside footprints
    /// from `above`. Returns count and copy buffers, or `None` for no candidates.
    /// Pass the tile's maximum copy count as `copies` and provide enough
    /// [`Scratch`] space for the tile. Ground and mask callbacks run immediately
    /// and trigger submission of the recorded commands.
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
        barriers: &Buffer,
        above: &[&Solid],
        [sites, probes, ground, around]: [Buffer; 4],
    ) -> Result<Option<(Buffer, Buffer)>, String> {
        let n = plan.size[0] * plan.size[1];
        let points = u64::from(n);
        let workgroups = n.div_ceil(64);
        let centre = origin.to_world();
        let entries = self.upload("Species distributions", species)?;
        let flags = self.output("Batch counts and spacing rounds", COUNTS + points * 8);
        let records = self.output(
            "Placed copies",
            u64::from(copies) * size_of::<Record>() as u64,
        );

        // Bind placeholder buffers for unused ground samples or densities.
        let mut weights = ground.clone();
        let mut samples = ground.clone();
        let mut terrain = None;
        let mut heights = None;
        // Use the land's cover map to check which candidates belong here.
        let mut claim = None;
        match src.provider {
            Surface::Custom => match src.inputs.shape {
                Some(Shape::Flat) => plan.mode = 1,
                Some(Shape::Grid(grid)) => heights = Some(grid),
                None => {}
            },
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
                if let Native::Blended(land) = native {
                    claim = Some((land, RegionKey::from_id(field.region)));
                }
                let rule = field.rule;
                plan.weight = rule.weight;
                plan.accepted = accepted(field);
                plan.required = flag_bits(rule.required);
                plan.excluded = flag_bits(rule.excluded);
                let gpu = self.terrain()?;
                if let Some(step) = node_step(field) {
                    let generator = gpu.as_ref().as_ref().unwrap();
                    let around = (bounds, step);
                    let nodes;
                    (nodes, weights) =
                        self.nodes(src.transitions, encoder, native, generator, field, around)?;
                    plan.nodes(nodes, &weights, origin);
                }
                terrain = Some((native, gpu, candidate_detail(field)));
            }
        }
        let uniform = self.uniform("Placement plan", &plan);
        let bind = |surface: &Buffer| {
            self.bind(
                &self.k().layout,
                &[
                    &uniform, &entries, barriers, &sites, &probes, &flags, &records, surface,
                    &weights,
                ],
            )
        };
        let candidates = bind(&samples);
        let kernels = &self.k().placement;

        // Group native ground samples by block.
        let reach = [bounds.min, bounds.max]
            .map(|p| (p.to_world() - centre).abs().max_element())
            .into_iter()
            .fold(0., f64::max);
        let cell = Lattice::new(src.layer.cell).cell_fixed();
        let blocks = PointBlocks {
            origin: centre,
            reach,
            width: to_metres(block_fixed(cell)),
        };

        // Assign probes only to candidates on this region's cover and
        // outside existing footprints.
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_bind_group(0, &candidates, &[]);
            pass.set_pipeline(&self.k().vacate);
            pass.dispatch_workgroups(plan.capacity.div_ceil(64), 1, 1);
            pass.set_pipeline(&kernels[0]);
            pass.dispatch_workgroups(workgroups, 1, 1);
            if let Some((land, region)) = claim {
                let records = ClaimRecords {
                    buffer: &sites,
                    count: n,
                    stride: SITE_WORDS,
                    at: SITE_AT,
                    used: SITE_SPECIES,
                };
                let gpu = self.terrain()?;
                let generator = gpu.as_ref().as_ref().unwrap();
                let lookups = &src.uploads.lookups;
                generator.claim_points(&mut pass, land, blocks, region, records, lookups)?;
            }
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
                    ],
                    n,
                );
            }
            pass.set_bind_group(0, &candidates, &[]);
            pass.set_pipeline(&self.k().number);
            pass.dispatch_workgroups(workgroups, 1, 1);
        }
        // Opaque callbacks, including caller-supplied canonical ground, are
        // spatial inputs. They only answer probes selected by the GPU.
        let inputs = &src.inputs;
        if inputs.asks() {
            let mut submit = || std::mem::replace(&mut *encoder, self.encoder());
            let values = self.read(submit(), &[(&flags, 0, COUNTS)])?;
            src.transitions.waiting.set(0);
            let [requested, _, done] = bytemuck::pod_read_unaligned::<[u32; 3]>(&values[0]);
            if requested > plan.capacity {
                // The counts tell the caller to start again.
                return Ok(Some((flags, records)));
            }
            if done != 2 {
                return Err(STOPPED.into());
            }
            if requested == 0 {
                return Ok(None);
            }
            let bytes = self.read(submit(), &[(&probes, 0, u64::from(requested) * 16)])?;
            let mut responses: Vec<[f32; 4]> = bytemuck::pod_collect_to_vec(&bytes[0]);
            for sample in &mut responses {
                let at = centre + DVec2::new(f64::from(sample[0]), f64::from(sample[1]));
                let density = inputs.mask.map_or(1., |m| m.density(at).clamp(0., 1.));
                if inputs.asks_ground {
                    let ground = inputs.ground.sample(at);
                    *sample = [ground.height, ground.gradient.x, ground.gradient.y, density];
                } else {
                    sample[2] = density;
                }
            }
            self.compute
                .queue()
                .write_buffer(&probes, 0, bytemuck::cast_slice(&responses));
        } else if let Some(mask) = inputs.texels {
            self.thin(encoder, src.uploads, mask, origin, &probes, plan.capacity)?;
        }
        if let Some(grid) = heights {
            let width = block_fixed(Lattice::new(src.layer.cell).cell_fixed());
            let view = GridView::new(grid, origin, bounds, width);
            self.raise(encoder, src.uploads, grid, view, &probes, plan.capacity)?;
        }
        if let Some((native, gpu, detail)) = terrain {
            samples = native.points(
                gpu.as_ref().as_ref().unwrap(),
                encoder,
                blocks,
                // Slots without a probe are marked as unused.
                (&probes, plan.capacity),
                SurveyMemory {
                    samples: &ground,
                    heights: &around,
                    lookups: &src.uploads.lookups,
                    detail,
                    owners: false,
                },
            )?;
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
    use crate::ecotope::{Source, evaluate};
    use crate::{
        CachedFootprints, Ecotope, EcotopePlacement, EcotopeRecipe, GpuLayer, GpuPlacement,
        PlacementArea,
    };
    use procgena_core::library::{Library, assets_dir};
    use procgena_core::{WorldSeeds, choose_slot, hash::pcg};

    thread_local! {
        /// Overrides the room for a tile's candidates.
        pub static ROOM: Cell<Option<u32>> = const { Cell::new(None) };
        /// Overrides the most tiles in a batch.
        pub static TILES: Cell<Option<usize>> = const { Cell::new(None) };
        /// Overrides the most memory for the solid copies of a request.
        pub static KEPT: Cell<Option<u64>> = const { Cell::new(None) };
        /// Forces each tile to build its own footprint index.
        pub static OWN: Cell<bool> = const { Cell::new(false) };
        /// Forces full surveys for comparison with normal placement.
        pub static LABELLED: Cell<bool> = const { Cell::new(false) };
        /// Counts surveys that skip landforms, regardless of point count.
        pub static UNLABELLED: Cell<u32> = const { Cell::new(0) };
        /// When set, oversized working buffers start filled with this word.
        pub static RUBBISH: Cell<Option<u32>> = const { Cell::new(None) };
    }

    /// Simulates reuse after a larger tile when [`RUBBISH`] is set.
    pub fn rubbish(gpu: &Engine, bytes: u64) -> Option<Buffer> {
        let words = vec![RUBBISH.get()?; bytes as usize / 4 + 4096];
        let contents = bytemuck::cast_slice(&words);
        let usage = BufferUsages::STORAGE | BufferUsages::COPY_SRC | BufferUsages::COPY_DST;
        let label = Some("Rubbish");
        Some(
            gpu.device()
                .create_buffer_init(&util::BufferInitDescriptor {
                    label,
                    contents,
                    usage,
                }),
        )
    }

    /// Alternating rows of rock gardens and pine glades, with a point on
    /// their shared cover border.
    fn two_biomes(library: &Library) -> (BlendedLand, DVec2) {
        let biomes = ["rock_garden", "pine_glade"]
            .map(|name| Arc::new(crate::BiomeRecipe::find(library, name).unwrap().biome));
        let graph = procgena_terrain::RegionGraph::new(Default::default(), 11).unwrap();
        let seeds = WorldSeeds {
            base: 11,
            world: 11,
        };
        let land = BlendedLand::new(graph, seeds, Default::default(), move |key| {
            Ok(biomes[key.0.y.rem_euclid(2) as usize].clone())
        })
        .unwrap();
        let row = |p| land.cover_region_at(p).unwrap().0.y.rem_euclid(2);
        let border = (0..2000)
            .map(|i| DVec2::new(432., 4. * f64::from(i)))
            .find(|&p| row(p) != row(p + DVec2::new(0., 4.)))
            .unwrap();
        (land, border)
    }

    /// Returns a full ground sample for each position in `spots`. Round
    /// `around` down to the 8 m grid to find the survey origin. Keep each spot
    /// within 48 m of that origin along each axis.
    fn ground_under(land: &BlendedLand, around: DVec2, spots: &[Fixed2]) -> Vec<AreaSample> {
        let gpu = Engine::get().unwrap();
        let blocks = PointBlocks {
            origin: (around / 8.).floor() * 8.,
            reach: 48.,
            width: 8.,
        };
        let spots: Vec<_> = spots
            .iter()
            .map(|spot| spot.relative_to(blocks.origin))
            .map(|at| [at.x, at.y, 1., 1.])
            .collect();
        let count = spots.len() as u32;
        let bytes = u64::from(count) * size_of::<AreaSample>() as u64;
        let samples = gpu.output("Ground under copies", bytes);
        let detail = SurveyDetail::Landforms;
        let heights = gpu.output("Heights", u64::from(count * detail.heights()) * 8);
        let memory = SurveyMemory {
            samples: &samples,
            heights: &heights,
            lookups: &CoverLookups::default(),
            detail,
            owners: true,
        };
        let mut encoder = gpu.encoder();
        let positions = gpu.upload("Copies", &spots).unwrap();
        let terrain = gpu.terrain().unwrap();
        let generator = terrain.as_ref().as_ref().unwrap();
        generator
            .sample_cover_points(&mut encoder, land, blocks, &positions, count, memory)
            .unwrap();
        let read = gpu.read(encoder, &[(&samples, 0, bytes)]).unwrap();
        bytemuck::pod_collect_to_vec(&read[0])
    }

    /// `SLOT_SALT` in placement.wesl.
    const SLOT_SALT: u32 = 0x510e_527f;

    #[test]
    fn the_gpu_chooses_the_slots_that_choose_slot_does() {
        let library = crate::library::test_library();
        let recipe = library.resolve::<EcotopeRecipe>("pine_stand").unwrap();
        let mut ecotope = recipe.ecotope.clone();
        for variants in [1, 4, 32] {
            for entry in ecotope
                .layers
                .values_mut()
                .flat_map(|l| l.entries.values_mut())
            {
                entry.placement.variants = variants;
            }
            let area = PlacementArea::new(DVec2::new(-40., 25.), Vec2::splat(48.));
            let placed = ecotope.place_flat(area, 5, 0).unwrap();
            let mut copies = 0;
            for layer in placed.layers() {
                let grid = Lattice::new(layer.settings.cell);
                for copy in layer.copies() {
                    let key = pcg(grid.hash(layer.seed(), copy.address.cell) ^ SLOT_SALT);
                    assert_eq!(copy.variant, choose_slot(key, variants));
                    copies += 1;
                }
            }
            assert!(copies > 50, "{copies}");
        }
    }

    #[test]
    fn copies_grow_only_where_a_survey_gives_their_region_the_ground() {
        let mut library = Library::new();
        crate::register(&mut library);
        library.register::<crate::BiomeFile>();
        library.load_assets(&assets_dir()).unwrap();
        let (land, border) = two_biomes(&library);

        // Test both Biomes together, then leave the pine glades bare.
        let source = land.clone();
        let bare = land.with_biomes(move |key| {
            let mut biome = (*source.biome(key)?).clone();
            if key.0.y.rem_euclid(2) == 1 {
                biome.ecotope_rules.clear();
            }
            Ok(Arc::new(biome))
        });
        for (land, regions) in [(&land, 2), (&bare, 1)] {
            let area = PlacementArea::new(border, Vec2::splat(64.));
            let input = PlacementInput::new(&procgena_core::FlatGround, area, 0);
            let placed = land.place(input).unwrap();
            let layers = placed.layers().iter();
            let copies: Vec<_> = layers
                .flat_map(|l| l.copies().iter().map(|c| (l.prefix.region, c.footprint)))
                .collect();
            let kinds: BTreeSet<_> = copies.iter().map(|&(region, _)| region).collect();
            assert!(copies.len() > 500 && kinds.len() >= regions, "{kinds:?}");

            // Check cover ownership at each copy's position.
            let spots: Vec<_> = copies.iter().map(|(_, disc)| disc.centre).collect();
            let samples = ground_under(land, border, &spots);
            for ((region, disc), sample) in copies.iter().zip(&samples) {
                assert_eq!(sample.region_key().id(), *region, "{disc:?}");
            }
        }
    }

    #[test]
    fn copies_do_not_depend_on_labels_that_nothing_reads() {
        let mut library = Library::new();
        crate::register(&mut library);
        library.register::<crate::BiomeFile>();
        library.load_assets(&assets_dir()).unwrap();
        let (land, border) = two_biomes(&library);

        // Compare placement at the border and 200 m to either side.
        for along in [0., 200., -200.] {
            let centre = border + DVec2::new(0., along);
            let area = PlacementArea::new(centre, Vec2::splat(64.));
            let place = |labelled: bool| {
                let input = PlacementInput::new(&procgena_core::FlatGround, area, 0);
                LABELLED.set(labelled);
                UNLABELLED.set(0);
                let placed = land.place(input).unwrap();
                LABELLED.set(false);
                // Compare debug output so even a change from 0.0 to -0.0 is
                // visible.
                let layers = placed.layers().iter();
                let copies = layers.flat_map(|l| l.copies().iter().map(|c| format!("{c:?}")));
                (copies.collect::<Vec<_>>(), UNLABELLED.get())
            };
            let (labelled, none) = place(true);
            let (copies, some) = place(false);
            assert!(labelled.len() > 200 && none == 0 && some > 0, "{along}");
            assert!(copies == labelled, "{along}");
        }
    }

    #[test]
    fn a_rule_that_does_not_blend_follows_the_landform_at_each_copy() {
        let mut library = Library::new();
        crate::register(&mut library);
        library.register::<crate::BiomeFile>();
        library.load_assets(&assets_dir()).unwrap();
        let (source, border) = two_biomes(&library);
        let blending = source.clone();
        let land = source.with_biomes(move |key| {
            let mut biome = (*blending.biome(key)?).clone();
            for rule in &mut biome.ecotope_rules {
                rule.blend_metres = 0.;
            }
            Ok(Arc::new(biome))
        });
        let mut rules = HashMap::new();
        for name in ["rock_garden", "pine_glade"] {
            let biome = &crate::BiomeRecipe::find(&library, name).unwrap().biome;
            for rule in &biome.ecotope_rules {
                rules.insert(rule.key.salt(), rule.landforms.clone());
            }
        }

        // Check only copies whose rules restrict which landforms they can
        // occupy.
        let area = PlacementArea::new(border, Vec2::splat(64.));
        let input = PlacementInput::new(&procgena_core::FlatGround, area, 0);
        let placed = land.place(input).unwrap();
        let copies: Vec<_> = placed
            .layers()
            .iter()
            .filter(|l| !rules[&l.prefix.ecotope].is_empty())
            .flat_map(|l| l.copies().iter().map(|c| (l.prefix.ecotope, c.footprint)))
            .collect();
        assert!(copies.len() > 500, "{}", copies.len());
        let spots: Vec<_> = copies.iter().map(|(_, disc)| disc.centre).collect();
        let samples = ground_under(&land, border, &spots);

        // Allow up to 0.5% of copies to disagree. Small differences in height
        // rounding can change the landform near a classification threshold.
        let astray = copies
            .iter()
            .zip(&samples)
            .filter(|((rule, _), sample)| !rules[rule].contains(&sample.labels().landform))
            .count();
        assert!(astray <= copies.len() / 200, "{astray} of {}", copies.len());
        let forms: BTreeSet<_> = samples.iter().map(|s| s.landform).collect();
        assert!(forms.len() >= 2, "{forms:?}");
    }

    #[test]
    fn what_earlier_tiles_leave_in_working_buffers_changes_no_copy() {
        let mut library = Library::new();
        crate::register(&mut library);
        library.register::<crate::BiomeFile>();
        library.load_assets(&assets_dir()).unwrap();
        let (land, border) = two_biomes(&library);
        let area = PlacementArea::new(border, Vec2::splat(40.));
        let copies = |placed: EcotopePlacement| {
            let layers = placed.layers().iter();
            layers.map(|l| l.copies().to_vec()).collect::<Vec<_>>()
        };

        // Exercise flat, gridded and host-sampled ground with one Ecotope,
        // then blended ground with two Biomes.
        let floor: Arc<EcotopeRecipe> = library.resolve("pine_forest_floor").unwrap();
        let rise = |p: DVec2| 0.1 * p.x as f32;
        let half = DVec2::splat(200.);
        let grid = HeightGrid::from_fn(area.centre - half, area.centre + half, 1.7, rise);
        let place = || {
            let grounds: [&dyn Ground; 3] = [&procgena_core::FlatGround, &grid, &rise];
            let mut all = Vec::new();
            for ground in grounds {
                let input = PlacementInput::new(ground, area, 5);
                all.push(copies(floor.ecotope.place(&input).unwrap()));
            }
            let input = PlacementInput::new(&procgena_core::FlatGround, area, 0);
            all.push(copies(land.place(input).unwrap()));
            all
        };
        let expected = place();
        assert!(expected.iter().all(|layers| layers.concat().len() > 100));
        let input = PlacementInput::new(&procgena_core::FlatGround, area, 0);
        let placed = land.place(input).unwrap();
        let grown = placed.layers().iter().filter(|l| !l.copies().is_empty());
        let regions: BTreeSet<_> = grown.map(|l| l.prefix.region).collect();
        assert!(regions.len() >= 2, "{regions:?}");

        // Nonzero flags mimic occupied cells and active probes.
        // The bit pattern for 1.0 also mimics full density.
        for word in [1, 1_f32.to_bits(), u32::MAX] {
            RUBBISH.set(Some(word));
            let same = place() == expected;
            TILES.set(Some(1));
            let same_alone = place() == expected;
            TILES.set(None);
            RUBBISH.set(None);
            assert!(same && same_alone, "{word:#x}");
        }
    }

    #[test]
    fn working_buffers_that_leave_no_room_for_a_tile_are_replaced() {
        let gpu = Engine::get().unwrap();
        let (large, small) = ([4096, 4096, 64, 64], [64, 64, 4096, 4096]);
        let sizes = |s: &Scratch| s.buffers.each_ref().map(|b| b.as_ref().map(Buffer::size));
        let mut scratch = Scratch::default();
        scratch.space(&gpu, large);
        assert_eq!(scratch.held, 8320);

        // Replaced buffers count until GPU work finishes.
        scratch.space(&gpu, small);
        assert_eq!(scratch.held, 16_512);
        scratch.settle(small, 16_384);
        assert_eq!(sizes(&scratch), [Some(4096); 4]);
        assert_eq!(scratch.held, 16_384);

        // Force a fresh allocation by lowering the budget below current use.
        scratch.settle(small, 16_383);
        assert_eq!((sizes(&scratch), scratch.held), ([None; 4], 0));
        scratch.space(&gpu, small);
        assert_eq!(sizes(&scratch), small.map(Some));
        assert_eq!(scratch.held, 8320);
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
                copies(recipe.ecotope.place_flat(area, 5, 0).unwrap()),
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
    fn cover_keeps_clear_of_the_known_footprints_that_rank_before_it() {
        let mut library = Library::new();
        crate::register(&mut library);
        library.load_assets(&assets_dir()).unwrap();
        let recipe: Arc<EcotopeRecipe> = library.resolve("pine_forest_floor").unwrap();

        // Place cover before, between and after solid layers to vary which
        // footprints each cover layer must avoid.
        let mut ecotope = recipe.ecotope.clone();
        let key = |name: &str| ChildKey::new(name).unwrap();
        let undergrowth = ecotope.layers.remove(&key("undergrowth")).unwrap();
        for (name, priority) in [
            ("first", 950),
            ("second", 870),
            ("third", 820),
            ("fourth", 195),
            ("last", 150),
        ] {
            let layer = Layer {
                priority,
                ..undergrowth.clone()
            };
            ecotope.layers.insert(key(name), layer);
        }
        let mut cover = ecotope.clone();
        cover.layers.retain(|_, l| l.algorithm == Algorithm::Cover);

        // Span several tiles to exercise index sharing.
        let area = PlacementArea::new(DVec2::new(-31., 1000.5), Vec2::new(100., 12.));
        let wider = PlacementArea::new(area.centre, area.size + 40.);
        let solids = ecotope.place_flat(wider, 5, 0).unwrap();
        let known = CachedFootprints::from_placement(&solids);
        let excluded: Footprints = (0..40)
            .map(|i| Disc {
                centre: Fixed2::from_world(area.centre + DVec2::new(f64::from(i * 4 - 78), 2.)),
                radius: 300,
            })
            .collect();

        let place = |ecotope: &Ecotope, exclude, known: Option<&CachedFootprints>| {
            let input = PlacementInput {
                exclude,
                ..PlacementInput::new(&procgena_core::FlatGround, area, 5)
            };
            let sources = [Source::new(ecotope, input)];
            let ground = |_| Some(input.ground);
            let placed = evaluate(&sources, ground, None, None, Surface::Flat, known).unwrap();
            let layers = placed.layers().iter();
            let layers = layers.filter(|l| cover.layers.contains_key(l.key()));
            layers
                .map(|l| (l.key().clone(), l.copies().to_vec()))
                .collect::<Vec<_>>()
        };
        let bare = place(&cover, None, None);
        let expected = place(&ecotope, None, None);
        assert_eq!(expected.len(), 5);
        assert!(expected.iter().all(|(_, copies)| copies.len() > 100));
        assert_eq!(expected[0], bare[0]);
        assert!(expected[1..].iter().zip(&bare[1..]).all(|(a, b)| a != b));

        // Remove instances that overlap excluded discs in any layer.
        let open = |layers: &[(ChildKey, Vec<Instance>)]| {
            let mut layers = layers.to_vec();
            for (_, copies) in &mut layers {
                copies.retain(|c| !excluded.overlaps(&c.footprint));
            }
            layers
        };
        let barred = open(&expected);
        assert!(barred.iter().zip(&expected).all(|(a, b)| a != b));

        // Shared and per-tile indexes must give identical placements.
        for own in [false, true] {
            OWN.set(own);
            assert_eq!(place(&cover, None, Some(&known)), expected, "{own}");
            let both = place(&cover, Some(&excluded), Some(&known));
            assert_eq!(both, barred, "{own}");
            OWN.set(false);
        }
    }

    #[test]
    fn copies_left_on_the_gpu_are_those_the_host_gets() {
        let mut library = Library::new();
        crate::register(&mut library);
        library.load_assets(&assets_dir()).unwrap();
        // The centre isn't a whole multiple of 1/256 m.
        let area = PlacementArea::new(DVec2::new(0.03, 1000.53), Vec2::splat(48.));
        let rise = |p: DVec2| 0.1 * p.x as f32;
        let half = DVec2::splat(200.);
        let grid = HeightGrid::from_fn(area.centre - half, area.centre + half, 1.7, rise);
        let grounds: [&dyn Ground; 2] = [&grid, &rise];
        for name in ["boulder_field", "pine_forest_floor"] {
            let recipe: Arc<EcotopeRecipe> = library.resolve(name).unwrap();
            let ecotope = &recipe.ecotope;
            for ground in grounds {
                let input = PlacementInput::new(ground, area, 5);
                let expected = ecotope.place(&input).unwrap();
                let check = |what: &str| {
                    let kept = ecotope.place_on_gpu(&input, None).unwrap();
                    assert_kept(&kept, &expected, &format!("{name} with {what}"));
                    kept
                };

                // Neither the room for candidates nor the tiles read together
                // matter.
                WAITS.set(0);
                let kept = check("the usual limits");
                let gridded = matches!(ground.shape(), GroundShape::Grid(_));
                assert!(!gridded || WAITS.get() == 1);
                ROOM.set(Some(1));
                check("too little room");
                ROOM.set(None);
                TILES.set(Some(1));
                check("one tile at a time");
                TILES.set(None);

                // With less and less memory, first the cover and then the
                // solid copies go through the host.
                for shift in 10..27 {
                    KEPT.set(Some(1 << shift));
                    check(&format!("{} bytes", 1 << shift));
                }
                KEPT.set(None);

                // Layers before a change are used again, copies and all.
                let mut edited = ecotope.clone();
                let last = kept.layers().last().unwrap().key().clone();
                let entries = &mut edited.layers.get_mut(&last).unwrap().entries;
                for entry in entries.values_mut() {
                    entry.placement.density *= 0.5;
                }
                let expected = edited.place(&input).unwrap();
                let again = edited.place_on_gpu(&input, Some(&kept)).unwrap();
                assert_kept(&again, &expected, "an edit");
                let pairs = again.layers().iter().zip(kept.layers());
                let mut same: Vec<_> = pairs.map(|(a, b)| a.buffer() == b.buffer()).collect();
                assert_eq!(same.pop(), Some(false));
                assert!(same.into_iter().all(|same| same));

                // Not for another area, even one with the same cells.
                let centre = area.centre + DVec2::new(0.001, 0.);
                let input = PlacementInput {
                    area: PlacementArea { centre, ..area },
                    ..input
                };
                let expected = ecotope.place(&input).unwrap();
                let moved = ecotope.place_on_gpu(&input, Some(&kept)).unwrap();
                assert_kept(&moved, &expected, "a nudge");
            }
        }
    }

    #[test]
    fn cover_that_takes_too_much_memory_on_the_gpu_goes_through_the_host() {
        let mut library = Library::new();
        crate::register(&mut library);
        library.load_assets(&assets_dir()).unwrap();
        let recipe: Arc<EcotopeRecipe> = library.resolve("meadow").unwrap();
        let area = PlacementArea::new(DVec2::splat(7.), Vec2::new(150., 20.));
        let input = PlacementInput::new(&procgena_core::FlatGround, area, 5);
        let expected = recipe.ecotope.place(&input).unwrap();

        // Read each tile on its own, and find out how much they take.
        TILES.set(Some(1));
        let place = |kept: Option<u64>| {
            KEPT.set(kept);
            WAITS.set(0);
            let placed = recipe.ecotope.place_on_gpu(&input, None).unwrap();
            KEPT.set(None);
            assert_kept(&placed, &expected, &format!("{kept:?} bytes"));
            WAITS.get()
        };
        let tiles = place(None);
        assert!(tiles >= 3, "{tiles} tiles");

        // Whichever tile is the first with too much, it and the ones before it
        // are read together, and the later ones as usual. The largest limit
        // that is too small is at least half of what all tiles take, so the
        // sweep reaches tiles past the first.
        let waits: Vec<_> = (10..27).map(|shift| place(Some(1 << shift))).collect();
        TILES.set(None);
        let enough = waits.iter().position(|&n| n == tiles).unwrap();
        assert!(enough > 1, "{waits:?}");
        assert!(waits[..enough].iter().all(|&n| n == tiles + 1), "{waits:?}");
        assert!(waits[enough..].iter().all(|&n| n == tiles), "{waits:?}");
    }

    /// Requires `kept` to hold exactly the copies of `expected`, each in the
    /// group of its entry and variant.
    fn assert_kept(kept: &GpuPlacement, expected: &EcotopePlacement, what: &str) {
        let read = kept.read().unwrap();
        for (a, b) in read.layers().iter().zip(expected.layers()) {
            assert_eq!(a.copies(), b.copies(), "{what}: {}", b.key());
        }
        // The buffers hold the solid copies too, which the host has already.
        let read = kept.read_buffers().unwrap();
        assert_eq!(read.layers().len(), expected.layers().len());
        for ((a, b), layer) in read
            .layers()
            .iter()
            .zip(expected.layers())
            .zip(kept.layers())
        {
            let what = format!("{what}: {}", b.key());
            assert_eq!(a.key(), b.key());
            assert_eq!(a.footprints(), b.footprints(), "{what}");
            assert_eq!(a.copies().len(), b.copies().len(), "{what}");
            for (a, b) in a.copies().iter().zip(b.copies()) {
                assert_eq!(a, b, "{what}");
            }

            // The groups follow one another and leave nothing out.
            let mut counts = BTreeMap::new();
            for copy in b.copies() {
                *counts
                    .entry((copy.entry.clone(), copy.variant))
                    .or_insert(0) += 1;
            }
            let mut end = 0;
            for group in layer.groups() {
                assert_eq!(group.copies.start, end, "{what}");
                end = group.copies.end;
                let count = counts.remove(&(group.entry, group.variant));
                assert_eq!(count, Some(group.copies.len()), "{what}");
            }
            assert!(counts.is_empty(), "{what}");
            assert_eq!(layer.len(), b.copies().len(), "{what}");
            let bytes = layer.buffer().map_or(0, |b| b.size());
            assert_eq!(bytes, layer.len() as u64 * GpuLayer::COPY_SIZE, "{what}");
        }
    }

    #[test]
    fn a_request_waits_for_the_gpu_once_however_many_priorities_it_has() {
        let mut library = Library::new();
        crate::register(&mut library);
        library.load_assets(&assets_dir()).unwrap();
        let recipe: Arc<EcotopeRecipe> = library.resolve("boulder_field").unwrap();
        let area = PlacementArea::new(DVec2::ZERO, Vec2::splat(48.));
        let placed = recipe.ecotope.place_flat(area, 5, 0).unwrap();
        let priorities: BTreeSet<_> = placed.layers().iter().map(|l| l.priority()).collect();
        assert!(priorities.len() >= 3);

        WAITS.set(0);
        recipe.ecotope.place_flat(area, 5, 0).unwrap();
        assert_eq!(WAITS.get(), 1);

        // Reading a grid and a mask adds no waits.
        let half = DVec2::splat(80.);
        let ground = HeightGrid::from_fn(-half, half, 0.5, |p| 0.1 * p.x as f32);
        let mask = MaskLayer::full(area.bounds(), 7);
        let input = PlacementInput::new(&ground, area, 5).with_mask(&mask);
        WAITS.set(0);
        let placed = recipe.ecotope.place(&input).unwrap();
        assert_eq!(WAITS.get(), 1);
        assert!(placed.layers().iter().any(|l| !l.copies().is_empty()));
    }

    /// Probes at `spots`, in fixed units from a tile's origin, after `answer`.
    fn answered(
        spots: &[[i32; 2]],
        answer: impl FnOnce(&Engine, &mut CommandEncoder, &Buffer, u32),
    ) -> Vec<[f32; 4]> {
        let gpu = Engine::get().unwrap();
        let live = spots.iter().map(|spot| {
            let [x, z] = spot.map(|n| n as f32 / 256.);
            [x, z, 1., 1.]
        });
        // The last one isn't in use.
        let rows: Vec<[f32; 4]> = live.chain([[0.; 4]]).collect();
        let probes = gpu.output("Probes", size_of_val(rows.as_slice()) as u64);
        gpu.compute
            .queue()
            .write_buffer(&probes, 0, bytemuck::cast_slice(&rows));
        let mut encoder = gpu.encoder();
        answer(&gpu, &mut encoder, &probes, rows.len() as u32);
        let bytes = gpu.read(encoder, &[(&probes, 0, probes.size())]).unwrap();
        let mut rows: Vec<[f32; 4]> = bytemuck::pod_collect_to_vec(&bytes[0]);
        assert_eq!(rows.pop(), Some([0.; 4]));
        rows
    }

    #[test]
    fn a_mask_reads_the_same_on_the_gpu_at_every_texel_width() {
        for shift in 1..=30 {
            // A few texels around a negative corner, some of them cleared.
            let texel = 1_i64 << shift;
            let corner = Fixed2::new(-5 * texel, 3 * texel);
            let bounds = FixedRect::new(
                corner,
                Fixed2::new(corner.x + 3 * texel, corner.z + 2 * texel),
            );
            let mut mask = MaskLayer::full(bounds, shift);
            for (x, z) in [(0, 0), (2, 1), (1, 1)] {
                mask.stamp(&[Disc {
                    centre: Fixed2::new(
                        corner.x + x * texel + texel / 2,
                        corner.z + z * texel + texel / 2,
                    ),
                    radius: 1,
                }]);
            }

            // Tiles near each corner of the texels, and well outside.
            let mut seen = BTreeSet::new();
            for (x, z) in [(0, 0), (1, 1), (2, 1), (3, 2), (-9, 14)] {
                let origin = Fixed2::new(corner.x + x * texel, corner.z + z * texel);
                let near = (3 * texel).min(1 << 20) as i32;
                let mut spots: Vec<[i32; 2]> = Vec::new();
                for i in -6..=6 {
                    for j in -6..=6 {
                        spots.push([i * near / 6 + j, j * near / 6 - i]);
                    }
                }
                let rows = answered(&spots, |gpu, encoder, probes, count| {
                    gpu.thin(encoder, &Uploads::default(), &mask, origin, probes, count)
                        .unwrap();
                });
                for (spot, row) in spots.iter().zip(rows) {
                    let [x, z] = spot.map(i64::from);
                    let at = Fixed2::new(origin.x + x, origin.z + z);
                    let expected = mask.density(at.to_world());
                    assert_eq!(row[2], expected, "shift {shift} at {at:?}");
                    assert_eq!([row[0], row[1]], spot.map(|n| n as f32 / 256.));
                    seen.insert(expected.to_bits());
                }
            }
            assert!(seen.len() > 1, "shift {shift}");
        }

        // A mask without texels allows everything.
        let nowhere = FixedRect::new(Fixed2::new(900, 900), Fixed2::new(100, 100));
        let empty = MaskLayer::full(nowhere, 7);
        assert!(empty.values().is_empty());
        let rows = answered(&[[0, 0], [500, 500]], |gpu, encoder, probes, count| {
            let origin = Fixed2::new(0, 0);
            gpu.thin(encoder, &Uploads::default(), &empty, origin, probes, count)
                .unwrap();
        });
        assert!(rows.iter().all(|row| row[2] == 1.));
    }

    #[test]
    fn a_grid_reads_the_same_on_the_gpu_at_edges_and_holes() {
        let width = 1 << 13;
        for start in [
            DVec2::ZERO,
            DVec2::new(-3.1, 40.7),
            // Here a spot falls almost halfway between two roundings.
            DVec2::new(10000.182, 0.9765625),
            DVec2::splat(2.0e6),
        ] {
            for cell in [0.004, 0.006, 0.1, 0.37, 0.5, 1.75, 23.] {
                for [columns, rows] in [[8, 13], [1, 9], [2, 2], [55, 3]] {
                    let hole = |i: u32| {
                        columns > 2 && (i % columns == columns - 1 || i == 3 * columns + 2)
                    };
                    let heights = (0..columns * rows).map(|i| {
                        let height = (i % 7) as f32 * 0.3 - (i / columns) as f32 * 0.1;
                        if hole(i) { f32::NAN } else { height }
                    });
                    let grid =
                        HeightGrid::from_samples(start, cell, columns, rows, heights.collect());

                    // The tile's origin is on a World block. Probe on the
                    // samples, beside them, between them and outside.
                    let first = Fixed2::from_world(start);
                    let origin = Fixed2::new(
                        first.x.div_euclid(width) * width,
                        first.z.div_euclid(width) * width,
                    );
                    let mut spots = Vec::new();
                    for i in -3..=2 * rows as i32 + 3 {
                        for j in -3..=2 * columns as i32 + 3 {
                            let half = cell * 0.5;
                            let at = start + DVec2::new(j.into(), i.into()) * half;
                            let [x, z] = relative(Fixed2::from_world(at), origin);
                            spots.extend([[x, z], [x + 1, z], [x, z - 1]]);
                        }
                    }
                    let [x, z] = [0, 1].map(|axis| spots.iter().map(move |s| s[axis]));
                    let corner = |x: i32, z: i32| {
                        Fixed2::new(origin.x + i64::from(x), origin.z + i64::from(z))
                    };
                    let bounds = FixedRect::new(
                        corner(x.clone().min().unwrap(), z.clone().min().unwrap()),
                        corner(x.max().unwrap(), z.max().unwrap()),
                    );
                    let rows = answered(&spots, |gpu, encoder, probes, count| {
                        let view = GridView::new(&grid, origin, bounds, width);
                        gpu.raise(encoder, &Uploads::default(), &grid, view, probes, count)
                            .unwrap();
                    });

                    let mut standing = 0;
                    for (spot, row) in spots.iter().zip(rows) {
                        let at = corner(spot[0], spot[1]).to_world();
                        let host = grid.sample(at);
                        let what = format!("{at} on {columns} by {cell} m from {start}");
                        if host.height.is_nan() || host.gradient.is_nan() {
                            assert_eq!(row, [0.; 4], "{what}");
                            continue;
                        }
                        standing += 1;
                        let expected = [host.height, host.gradient.x, host.gradient.y, 1.];
                        for (a, b) in row.iter().zip(expected) {
                            // Slopes divide the rounding of heights by a cell.
                            let rounding = 1e-6 / cell.min(1.) as f32;
                            let close = (a - b).abs() <= rounding + 1e-5 * b.abs();
                            assert!(close, "{what}: {row:?}, not {expected:?}");
                        }
                    }
                    // Between only two samples there is no slope, so a spot
                    // has to be on an edge.
                    let edges = start == DVec2::ZERO && [0.5, 1.75, 23.].contains(&cell);
                    match columns {
                        1 => assert_eq!(standing, 0),
                        2 => assert!(standing > 0 || !edges),
                        _ => assert!(standing > 0),
                    }
                }
            }
        }
    }

    #[test]
    fn the_host_is_asked_for_what_the_gpu_cannot_read() {
        let custom = Surface::Custom;
        let grid = |cell| HeightGrid::from_samples(DVec2::ZERO, cell, 3, 3, vec![0.; 9]);
        let asks = |cell| Inputs::new(custom, &grid(cell), None, 1 << 20).asks();
        assert!(asks(1. / 256.));
        assert!(asks(1e-6));
        assert!(!asks(1. / 255.));

        // Closures, unless the request has ground of its own.
        let closure = |_: DVec2| 1.;
        assert!(Inputs::new(custom, &closure, None, 1 << 20).asks());
        assert!(!Inputs::new(Surface::Flat, &closure, None, 1 << 20).asks());
        assert!(Inputs::new(Surface::Flat, &closure, Some(&closure), 1 << 20).asks());

        // More than fits a buffer: nine heights, or 25 texels rounded up to
        // whole words after the density of each value.
        let grid = grid(1.);
        assert!(!Inputs::new(custom, &grid, None, 36).asks());
        assert!(Inputs::new(custom, &grid, None, 35).asks());
        let texels = FixedRect::new(Fixed2::new(0, 0), Fixed2::new(384, 384));
        let mask = MaskLayer::full(texels, 7);
        assert_eq!(mask.values().len(), 25);
        let flat = procgena_core::FlatGround;
        assert!(!Inputs::new(custom, &flat, Some(&mask), 1024 + 28).asks());
        assert!(Inputs::new(custom, &flat, Some(&mask), 1024 + 27).asks());
    }
}
