//! Grows hanging and climbing plants over the surface of another object. The shaders are
//! `vine_*.wesl`. After ProcThreeTree 2.31.0, `hanging/grow.js` and `climb.js`; see
//! `flora/LICENSE-TreeGen`.
//!
//! Upstream grows shoots one after another, and each one looks at those before it. Here all shoots
//! grow at once, so nothing depends on their order: numbers come from hashes of stable names, and
//! where plants compete for a place, a random rank decides.

mod host;
mod maps;
mod shapes;
mod tagged;
#[cfg(test)]
mod tests;

pub use host::VineHost;
pub use maps::Painter;

use crate::{Bounds, GpuMesh, Materials, Vertex};
use bytemuck::{Pod, Zeroable};
use glam::{Vec3, vec3};
use procgena_flora::GameLevel;
use procgena_flora::vine::{FlowerForm, VineHabit, VineMix, VineOptions, VinePlant};
use procgena_specimen::gpu::{
    params::{ParamSlots, params_and_arena},
    scan::{SCAN_PARAMS_SIZE, ScanLevel, Scanner, dispatch_groups, plan_scan, sums_words},
    sort::{SORT_PARAMS_SIZE, SortKey, SortPlan, Sorter, hist_words, plan_sort},
    triangle_tree::{MORTON_BITS, fit_passes},
};
use std::sync::OnceLock;
use wgpu::util::DeviceExt;

/// The shaders that grow a vine, in the order of [`Shader`].
const SHADERS: [&str; 8] = [
    include_str!(concat!(env!("OUT_DIR"), "/vine_host.wgsl")),
    include_str!(concat!(env!("OUT_DIR"), "/vine_climb.wgsl")),
    include_str!(concat!(env!("OUT_DIR"), "/vine_edges.wgsl")),
    include_str!(concat!(env!("OUT_DIR"), "/vine_sites.wgsl")),
    include_str!(concat!(env!("OUT_DIR"), "/vine_shoots.wgsl")),
    include_str!(concat!(env!("OUT_DIR"), "/vine_leaves.wgsl")),
    include_str!(concat!(env!("OUT_DIR"), "/vine_flowers.wgsl")),
    include_str!(concat!(env!("OUT_DIR"), "/vine_emit.wgsl")),
];
#[derive(Clone, Copy)]
enum Shader {
    Host,
    Climb,
    Edges,
    Sites,
    Shoots,
    Leaves,
    Flowers,
    Emit,
}

/// The shaders that grow a vine and paint its maps.
pub(crate) fn shaders() -> Vec<&'static str> {
    [&SHADERS[..], &maps::SHADERS].concat()
}

/// The most roots that one vine can have.
pub const MAX_VINE_ROOTS: usize = 24;
/// The most discs that the area of one vine can have.
pub const MAX_VINE_DISCS: usize = 1500;

/// A point from which a vine climbs by itself. A point on the ground stands
/// for the wall, trunk or rock beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VineRoot {
    /// The point, in the host's coordinates.
    pub position: [f32; 3],
    /// The direction that the surface faces there. It needn't have length 1.
    pub normal: [f32; 3],
}

/// Part of the area that a vine covers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VineDisc {
    /// The middle of the disc, on or near the host's surface.
    pub position: [f32; 3],
    /// The direction that the surface faces there. It needn't have length 1.
    pub normal: [f32; 3],
    /// From 0.05 to 5 m.
    pub radius: f32,
}

/// Where a vine grows.
///
/// With neither roots nor area, the vine starts where its settings say
/// ([`VineOptions::start`]).
#[derive(Clone, Copy, Debug)]
pub struct VineInput<'a> {
    /// What it grows on. Its up axis is y.
    pub host: &'a VineHost,
    /// Points from which it climbs: at most [`MAX_VINE_ROOTS`].
    pub roots: &'a [VineRoot],
    /// The area that it covers: at most [`MAX_VINE_DISCS`].
    pub area: &'a [VineDisc],
    /// The height of the ground, where strands stop. `f32::NEG_INFINITY` for
    /// none.
    pub ground: f32,
}

/// The most triangles of a vine at full detail. A vine that would need more starts from fewer
/// points.
const BUDGET: u32 = 400_000;
/// The points of shoots that a vine may need before it starts from fewer points, without those
/// of branches that grow longer than usual.
const POINT_BUDGET: u32 = 200_000;

// The sizes of the lists below are also in the shaders that use them.
const MOST_STEMS: u32 = 768;
const STEM_DISCS: u32 = 6000;
const EDGE_DISCS: u32 = 4096;
const MOST_CANDIDATES: u32 = 131_072;
const MOST_SITES: u32 = 32_768;
const SITE_SHOOTS: u32 = 3 * MOST_SITES;
const MOST_BRANCHES: u32 = 32_768;
const MOST_SHOOTS: u32 = SITE_SHOOTS + MOST_BRANCHES;
const MOST_POINTS: u32 = 262_144;
const MOST_LEAVES: u32 = 131_072;
const PARTS: u32 = MOST_STEMS + MOST_SHOOTS + MOST_LEAVES;
const STEM_WORDS: u32 = 16;
const BUD_WORDS: u32 = 12;
const STEM_BUDS: u32 = 64;
const SPOT_WORDS: u32 = 8;
const SURVEYED: u32 = 256;
const GRID_KEYS: u32 = 65_536;
const TALLIES: u32 = 458_752;
const STEP: f32 = 0.05;

/// The slots of each generation of climbing stems, and the longest that they climb as a share of
/// the climbing height.
const GENERATIONS: [(u32, f32); 4] = [(72, 1.8), (232, 0.6), (300, 0.36), (164, 0.216)];

/// The regions of the word buffer that shaders find by number, in the order of the constants in
/// `vine_common.wesl`.
#[derive(Clone, Copy)]
enum Region {
    Counts,
    Positions,
    Corners,
    Morton,
    TreeList,
    TreeSorted,
    Nodes,
    Ready,
    Marks,
    Keys,
    Ranks,
    List,
    NearStarts,
    CoverKeys,
    CoverList,
    CoverStarts,
    Candidates,
    Sites,
    Stems,
    Buds,
    Discs,
    Owners,
    Feet,
}

/// The words of the region `Counts` that hold the length of a list or the width of a grid, as in
/// `vine_common.wesl`.
#[derive(Clone, Copy)]
enum Count {
    Candidates = 3,
    Sites = 4,
    Leaves = 7,
    Triangles = 8,
    Spacing = 9,
    Tongue = 10,
    Sparse = 11,
    Cover = 12,
}
const COUNT_WORDS: u32 = 32;

/// Where the states of candidates, middles of tongues and starting points are in the tallies.
const CANDIDATE_STATE: u32 = 131_072;
const TONGUE_STATE: u32 = 262_144;
const SITE_STATE: u32 = 294_912;
const UNDECIDED: u32 = 0;
const STAYS: u32 = 1;

/// `Setup` in `vine_common.wesl`.
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
#[repr(C)]
struct Setup {
    low: [f32; 3],
    triangles: u32,
    high: [f32; 3],
    ground: f32,
    seed: u32,
    plants: u32,
    given_roots: u32,
    given_discs: u32,
    length: f32,
    spacing: f32,
    tongue: f32,
    uneven: f32,
    climb_height: f32,
    climb_width: f32,
    crowd_cell: f32,
    crowd_quota: u32,
    light_cell: f32,
    shares: f32,
    flowers: f32,
    budget: u32,
    discs_at: u32,
    from_foot: u32,
    point_budget: u32,
    detail: u32,
    wood: [f32; 3],
    woody: u32,
    map_side: u32,
    map_margin: f32,
    pad: [u32; 2],
    generations: [[u32; 4]; 4],
    regions: [u32; 24],
}

/// `Shoot` and `Leaf` in `vine_common.wesl`.
const SHOOT_BYTES: u64 = 64;
const LEAF_BYTES: u64 = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    Code,
    Link,
    Fit,
    Survey,
    PlantRoots,
    Climb,
    Claim,
    Sprout,
    Begin,
    MarkDiscs,
    ListDiscs,
    SeekEdges,
    ListEdges,
    Measure,
    Scatter,
    GridKeys,
    GridStarts,
    SetStates,
    Accept,
    Reject,
    MarkSites,
    ListSites,
    JoinTongues,
    Plan,
    MarkRoom,
    SpaceOut,
    PlaceShoots,
    CountPoints,
    Grow,
    MarkBranches,
    Branch,
    MarkLeaves,
    Unfold,
    Flourish,
    CrowdKeys,
    ThinOut,
    ClearShade,
    CastShade,
    Light,
    MarkTriangles,
    Trim,
    Finish,
    Emit,
}
const PASSES: usize = Pass::Emit as usize + 1;

impl Pass {
    /// Its shader, its entry point and the invocations in a workgroup.
    fn source(self) -> (Shader, &'static str, u32) {
        use Shader::{Climb, Edges, Emit, Flowers, Host, Leaves, Shoots, Sites};
        match self {
            Self::Code => (Host, "code", 64),
            Self::Link => (Host, "link", 64),
            Self::Fit => (Host, "fit", 64),
            Self::Survey => (Climb, "survey", 64),
            Self::PlantRoots => (Climb, "plant_roots", 1),
            Self::Climb => (Climb, "climb", 16),
            Self::Claim => (Climb, "claim", 64),
            Self::Sprout => (Climb, "sprout", 1),
            Self::Begin => (Sites, "begin", 1),
            Self::MarkDiscs => (Sites, "mark_discs", 64),
            Self::ListDiscs => (Sites, "list_discs", 64),
            Self::SeekEdges => (Edges, "seek_edges", 64),
            Self::ListEdges => (Edges, "list_edges", 64),
            Self::Measure => (Sites, "measure", 64),
            Self::Scatter => (Sites, "scatter", 64),
            Self::GridKeys => (Sites, "grid_keys", 64),
            Self::GridStarts => (Sites, "grid_starts", 64),
            Self::SetStates => (Sites, "set_states", 64),
            Self::Accept => (Sites, "accept", 64),
            Self::Reject => (Sites, "reject", 64),
            Self::MarkSites => (Sites, "mark_sites", 64),
            Self::ListSites => (Sites, "list_sites", 64),
            Self::JoinTongues => (Sites, "join_tongues", 64),
            Self::Plan => (Shoots, "plan", 64),
            Self::MarkRoom => (Shoots, "mark_room", 64),
            Self::SpaceOut => (Shoots, "space_out", 1),
            Self::PlaceShoots => (Shoots, "place_shoots", 64),
            Self::CountPoints => (Shoots, "count_points", 1),
            Self::Grow => (Shoots, "grow", 64),
            Self::MarkBranches => (Shoots, "mark_branches", 64),
            Self::Branch => (Shoots, "branch", 64),
            Self::MarkLeaves => (Leaves, "mark_leaves", 64),
            Self::Unfold => (Leaves, "unfold", 64),
            Self::Flourish => (Flowers, "flourish", 64),
            Self::CrowdKeys => (Leaves, "crowd_keys", 64),
            Self::ThinOut => (Leaves, "thin_out", 64),
            Self::ClearShade => (Leaves, "clear_shade", 64),
            Self::CastShade => (Leaves, "cast_shade", 64),
            Self::Light => (Leaves, "light", 64),
            Self::MarkTriangles => (Leaves, "mark_triangles", 64),
            Self::Trim => (Leaves, "trim", 64),
            Self::Finish => (Leaves, "finish", 1),
            Self::Emit => (Emit, "emit", 64),
        }
    }
}

/// `Turn` in `vine_common.wesl`.
type Turn = [u32; 8];

enum Step {
    /// A pass, its settings and its workgroups.
    Run(Pass, u32, u32),
    Scan(Vec<ScanLevel>, Vec<u32>),
    /// The sort, and the settings of its passes and of their scans.
    Sort(SortPlan, Vec<u32>, Vec<u32>),
}

/// The words that the regions take, and the steps that grow a vine.
struct Program {
    regions: [u32; 24],
    words: u32,
    /// Block totals of the marks, the second list of a sort, and the digits that it counts.
    mark_sums: u32,
    spare: u32,
    digits: u32,
    slots: ParamSlots,
    steps: Vec<Step>,
}

impl Program {
    /// Sets aside room to grow on `host`, with `stem_points` points of climbing stems.
    fn new(host: &VineHost, stem_points: u32, align: u32) -> Self {
        let triangles = host.triangles.len() as u32;
        let marks = (PARTS + 1).max(stem_points + 1);
        let mut words = 0;
        let mut room = |n: u32| {
            let at = words;
            words += n;
            at
        };
        let mut regions = [0; 24];
        for (region, size) in [
            (Region::Counts, COUNT_WORDS),
            (Region::Positions, 3 * host.positions.len() as u32),
            (Region::Corners, 3 * triangles),
            (Region::Morton, triangles),
            (Region::TreeList, triangles),
            (Region::Nodes, 16 * triangles),
            (Region::Ready, triangles),
            (Region::Marks, marks),
            (Region::Keys, MOST_CANDIDATES),
            (Region::Ranks, MOST_LEAVES),
            (Region::List, MOST_CANDIDATES),
            (Region::NearStarts, GRID_KEYS),
            (Region::CoverKeys, MOST_SITES),
            (Region::CoverList, MOST_SITES),
            (Region::CoverStarts, GRID_KEYS),
            (Region::Candidates, SPOT_WORDS * MOST_CANDIDATES),
            (Region::Sites, SPOT_WORDS * MOST_SITES),
            (Region::Stems, STEM_WORDS * MOST_STEMS),
            (Region::Buds, BUD_WORDS * STEM_BUDS * MOST_STEMS),
            (Region::Discs, SPOT_WORDS * (STEM_DISCS + EDGE_DISCS)),
            (Region::Owners, MOST_POINTS),
            (
                Region::Feet,
                SPOT_WORDS * (SURVEYED + MAX_VINE_ROOTS as u32),
            ),
        ] {
            regions[region as usize] = room(size);
        }
        // Sorting the triangles ends in the list that it started from.
        regions[Region::TreeSorted as usize] = regions[Region::TreeList as usize];
        let most = MOST_CANDIDATES.max(triangles);
        let [mark_sums, spare, digits] = [sums_words(marks), most, hist_words(most)].map(room);
        Self {
            regions,
            words,
            mark_sums,
            spare,
            digits,
            slots: ParamSlots::new(align),
            steps: vec![],
        }
    }

    fn at(&self, region: Region) -> u32 {
        self.regions[region as usize]
    }

    /// Runs `pass` for at least `items` invocations.
    fn run(&mut self, pass: Pass, items: u32, turn: Turn) {
        let offset = self.slots.push(bytemuck::cast_slice(&turn));
        let groups = items.div_ceil(pass.source().2);
        self.steps.push(Step::Run(pass, offset, groups));
    }

    /// Replaces each of the first `n` marks and the one after them with the total before it.
    fn scan(&mut self, n: u32) {
        let levels = plan_scan(n + 1, self.at(Region::Marks), self.mark_sums);
        let offsets = self.scan_params(&levels);
        self.steps.push(Step::Scan(levels, offsets));
    }

    fn scan_params(&mut self, levels: &[ScanLevel]) -> Vec<u32> {
        levels
            .iter()
            .map(|level| self.slots.push(&level.params()))
            .collect()
    }

    /// Sorts `list`, which has room for `capacity` numbers. `count` is the word that holds its
    /// length, or `u32::MAX` when it is full.
    fn sort(&mut self, capacity: u32, count: u32, list: u32, keys: &[SortKey]) {
        let plan = plan_sort(capacity, count, list, self.spare, keys, self.digits);
        assert_eq!(
            plan.result_offset, list,
            "sorts take an even number of passes"
        );
        let passes = plan
            .passes
            .iter()
            .map(|pass| self.slots.push(&pass.params()))
            .collect();
        let scans = self.scan_params(&plan.scan);
        self.steps.push(Step::Sort(plan, passes, scans));
    }

    /// Builds the search tree of the host.
    fn build_tree(&mut self, triangles: u32) {
        self.run(Pass::Code, triangles, Turn::default());
        let key = SortKey {
            offset: self.at(Region::Morton),
            // Whole digits, and an even number of them.
            bits: MORTON_BITS.next_multiple_of(8),
        };
        self.sort(triangles, u32::MAX, self.at(Region::TreeList), &[key]);
        self.run(Pass::Link, triangles, Turn::default());
        for number in 1..=fit_passes(triangles) {
            self.run(Pass::Fit, triangles, [number, 0, 0, 0, 0, 0, 0, 0]);
        }
    }

    /// Sorts a list of spots into a grid, and returns the settings of the passes that use it.
    fn grid(
        &mut self,
        spots: Region,
        length: Count,
        width: Count,
        [keys, list, starts]: [Region; 3],
        states: u32,
    ) -> Turn {
        let turn = [
            self.at(spots),
            length as u32,
            width as u32,
            self.at(keys),
            self.at(list),
            self.at(starts),
            states,
            0,
        ];
        let capacity = capacity(spots);
        self.run(Pass::GridKeys, capacity.max(GRID_KEYS), turn);
        let key = SortKey {
            offset: self.at(keys),
            bits: 16,
        };
        let count = self.at(Region::Counts) + length as u32;
        self.sort(capacity, count, self.at(list), &[key]);
        self.run(Pass::GridStarts, capacity, turn);
        turn
    }

    /// Chooses spots that are at least `width` apart. Their states must be undecided. The grid
    /// that it leaves behind has cells of that width.
    fn thin(&mut self, spots: Region, length: Count, width: Count, states: u32) -> Turn {
        /// Few spots are undecided after these, and those don't stay.
        const ROUNDS: u32 = 10;
        let grid = [Region::Keys, Region::List, Region::NearStarts];
        let turn = self.grid(spots, length, width, grid, states);
        for _ in 0..ROUNDS {
            self.run(Pass::Accept, capacity(spots), turn);
            self.run(Pass::Reject, capacity(spots), turn);
        }
        turn
    }

    /// Chooses the starting points that stay, as far apart as the vine's cost asks for.
    fn thin_sites(&mut self) {
        self.set_sites(UNDECIDED);
        self.thin(Region::Sites, Count::Sites, Count::Sparse, SITE_STATE);
    }

    fn set_sites(&mut self, state: u32) {
        let turn = [0, Count::Sites as u32, 0, 0, 0, 0, SITE_STATE, state];
        self.run(Pass::SetStates, MOST_SITES, turn);
    }

    /// Every step from the host up to the number of triangles. `edges` is whether the vine starts
    /// from the edges of the host, and `flowers` whether any of its plants flower.
    fn write(&mut self, host: &VineHost, setup: &Setup, edges: bool, flowers: bool) {
        let zero = Turn::default();
        self.run(Pass::Begin, 1, zero);
        self.build_tree(host.triangles.len() as u32);

        // Climbing stems, and the discs that leaves cover along them.
        self.run(Pass::Survey, SURVEYED, zero);
        self.run(Pass::PlantRoots, 1, zero);
        for (i, [_, slots, points, _]) in (0..).zip(setup.generations) {
            let turn = [i, 0, 0, 0, 0, 0, 0, 0];
            self.run(Pass::Climb, slots, turn);
            self.run(Pass::Claim, slots * points, turn);
            if i < 3 {
                self.run(Pass::Sprout, 1, turn);
            }
            self.run(Pass::MarkDiscs, slots * points + 1, turn);
        }
        let stem_points = setup.stem_points();
        self.scan(stem_points);
        self.run(Pass::ListDiscs, stem_points, zero);
        if edges {
            self.run(Pass::SeekEdges, EDGE_DISCS + 1, zero);
            self.scan(EDGE_DISCS);
            self.run(Pass::ListEdges, EDGE_DISCS, zero);
        }

        // Starting points over the discs.
        let discs = setup.given_discs + STEM_DISCS + EDGE_DISCS;
        self.run(Pass::Measure, discs + 1, zero);
        self.scan(discs);
        self.run(Pass::Scatter, MOST_CANDIDATES, zero);
        self.thin(
            Region::Candidates,
            Count::Candidates,
            Count::Spacing,
            CANDIDATE_STATE,
        );
        self.run(Pass::MarkSites, MOST_CANDIDATES + 1, zero);
        self.scan(MOST_CANDIDATES);
        self.run(Pass::ListSites, MOST_CANDIDATES, zero);
        let tongues = self.thin(Region::Sites, Count::Sites, Count::Tongue, TONGUE_STATE);
        self.run(Pass::JoinTongues, MOST_SITES, tongues);
        let cover = [Region::CoverKeys, Region::CoverList, Region::CoverStarts];
        self.grid(Region::Sites, Count::Sites, Count::Cover, cover, 0);

        // Shoots, from as many starting points as there is room for.
        self.set_sites(STAYS);
        self.run(Pass::Plan, MOST_SITES, zero);
        let all = [0, SITE_SHOOTS, 1, 0, 0, 0, 0, 0];
        self.run(Pass::MarkRoom, SITE_SHOOTS + 1, all);
        self.scan(SITE_SHOOTS);
        self.run(Pass::SpaceOut, 1, [SITE_SHOOTS, 1, 0, 0, 0, 0, 0, 0]);
        self.thin_sites();
        self.grow(0, SITE_SHOOTS, false);
        self.run(Pass::MarkBranches, SITE_SHOOTS + 1, zero);
        self.scan(SITE_SHOOTS);
        self.run(Pass::Branch, SITE_SHOOTS, zero);
        self.grow(SITE_SHOOTS, MOST_BRANCHES, true);

        // Leaves. If they cost too much, take away starting points and count again.
        self.unfold(flowers);
        self.run(Pass::SpaceOut, 1, [PARTS, 0, 0, 0, 0, 0, 0, 0]);
        self.thin_sites();
        self.unfold(flowers);
        self.run(Pass::Trim, MOST_LEAVES, zero);
        self.run(Pass::Light, MOST_LEAVES, zero);
        self.run(Pass::MarkTriangles, PARTS + 1, zero);
        self.scan(PARTS);
        self.run(Pass::Finish, 1, zero);
    }

    /// Grows `n` shoots from slot `first` on: those of the starting points, or their branches.
    fn grow(&mut self, first: u32, n: u32, branches: bool) {
        self.run(Pass::MarkRoom, n + 1, [first, n, 0, 0, 0, 0, 0, 0]);
        self.scan(n);
        let turn = [first, n, u32::from(branches), 0, 0, 0, 0, 0];
        self.run(Pass::PlaceShoots, n, turn);
        if !branches {
            self.run(Pass::CountPoints, 1, [n, 0, 0, 0, 0, 0, 0, 0]);
        }
        self.run(Pass::Grow, n, turn);
    }

    /// Lays out the leaves and flowers of the shoots that stay, and counts the triangles at full
    /// detail.
    fn unfold(&mut self, flowers: bool) {
        let zero = Turn::default();
        self.run(Pass::MarkLeaves, MOST_POINTS + 1, zero);
        self.scan(MOST_POINTS);
        self.run(Pass::Unfold, MOST_POINTS, zero);
        if flowers {
            self.run(Pass::Flourish, MOST_POINTS, zero);
        }
        self.run(Pass::CrowdKeys, MOST_LEAVES, zero);
        let keys = [(Region::Ranks, 16), (Region::Keys, 24)].map(|(region, bits)| SortKey {
            offset: self.at(region),
            bits,
        });
        let count = self.at(Region::Counts) + Count::Leaves as u32;
        self.sort(MOST_LEAVES, count, self.at(Region::List), &keys);
        self.run(Pass::ThinOut, MOST_LEAVES, zero);
        self.run(Pass::ClearShade, TALLIES - 327_680, zero);
        self.run(Pass::CastShade, MOST_LEAVES, zero);
        self.run(Pass::MarkTriangles, PARTS + 1, [1, 0, 0, 0, 0, 0, 0, 0]);
        self.scan(PARTS);
    }
}

/// How many spots a list has room for.
fn capacity(spots: Region) -> u32 {
    match spots {
        Region::Candidates => MOST_CANDIDATES,
        _ => MOST_SITES,
    }
}

impl Setup {
    fn stem_points(&self) -> u32 {
        let [_, slots, points, first] = self.generations[3];
        first + slots * points
    }
}

/// The compiled passes. Each is compiled the first time that a vine is grown.
pub(crate) struct Vines {
    layout: wgpu::BindGroupLayout,
    scanner: Scanner,
    sorter: Sorter,
    pipeline_layout: wgpu::PipelineLayout,
    modules: [wgpu::ShaderModule; SHADERS.len()],
    pipelines: [OnceLock<wgpu::ComputePipeline>; PASSES],
}

impl Vines {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        // The settings of a pass and of the vine, then the buffers.
        let entry = |binding, ty, has_dynamic_offset| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset,
                min_binding_size: None,
            },
            count: None,
        };
        let uniform = wgpu::BufferBindingType::Uniform;
        let mut entries = vec![entry(0, uniform, true), entry(1, uniform, false)];
        entries.extend((2..10).map(|i| {
            let read_only = i == 2;
            entry(i, wgpu::BufferBindingType::Storage { read_only }, false)
        }));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Vine"),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Vine"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });

        let modules = SHADERS.map(|source| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Vine"),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        });
        Self {
            scanner: Scanner::new(device),
            sorter: Sorter::new(device),
            layout,
            pipeline_layout,
            modules,
            pipelines: std::array::from_fn(|_| OnceLock::new()),
        }
    }

    fn pipeline(&self, device: &wgpu::Device, pass: Pass) -> &wgpu::ComputePipeline {
        self.pipelines[pass as usize].get_or_init(|| {
            let (shader, entry, _) = pass.source();
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&self.pipeline_layout),
                module: &self.modules[shader as usize],
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        })
    }

    /// Grows both levels of a vine and copies them from the GPU, as a specimen with tagged parts.
    ///
    /// # Errors
    ///
    /// Fails as [`grow`](Self::grow) does, and when the copy fails.
    pub(crate) fn specimen(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        options: &VineOptions,
        input: &VineInput,
    ) -> Result<procgena_specimen::Specimen, String> {
        let level = |lower| {
            let mesh = self.grow(device, queue, options, input, lower)?;
            Ok::<_, String>(tagged::level(&mesh.read_vertices(device, queue)?))
        };
        Ok(procgena_specimen::Specimen {
            levels: vec![level(false)?, level(true)?],
        })
    }

    /// Grows the vine `options` where `input` says, at its lower level when `lower` is set. Waits
    /// for the GPU to count the vine's triangles, so that the mesh takes no more room than they
    /// need.
    ///
    /// # Errors
    ///
    /// Fails when the options or the input are invalid, when nothing says where the vine starts,
    /// when nothing fits there, when the host is too large for the device, and when the device is
    /// lost.
    pub(crate) fn grow(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        options: &VineOptions,
        input: &VineInput,
        lower: bool,
    ) -> Result<GpuMesh, String> {
        options.validate()?;
        check(input)?;
        let automatic = input.roots.is_empty() && input.area.is_empty();
        if automatic && !options.start.foot && !options.start.edges {
            return Err("Choose where the vine grows: at the foot or the edges of its host, or from roots or an area that you give it".into());
        }

        // The settings, and room for everything that grows.
        let limits = device.limits();
        let (tables, mut setup) = tables(options, input, lower);
        let align = limits.min_uniform_buffer_offset_alignment;
        let mut program = Program::new(input.host, setup.stem_points(), align);
        setup.regions = program.regions;
        let flowers = options.flowers > 0.0
            && options
                .mix
                .plants()
                .any(|(p, _)| p.traits().flower.is_some());
        let edges = automatic && options.start.edges;
        program.write(input.host, &setup, edges, flowers);
        let limit = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);
        if u64::from(program.words) * 4 > limit {
            return Err("The host is too large for this device".into());
        }

        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            })
        };
        let filled = |label, contents: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        use wgpu::BufferUsages as U;
        let arena = buffer(
            "Vine words",
            u64::from(program.words) * 4,
            U::COPY_SRC | U::COPY_DST,
        );
        let bounds = Bounds::default().buffer(device);
        let stem_points = u64::from(setup.stem_points());
        let storage = [
            &filled("Vine tables", bytemuck::cast_slice(&tables), U::STORAGE),
            &arena,
            &buffer("Vine tallies", u64::from(TALLIES) * 4, U::empty()),
            &buffer(
                "Vine points",
                (stem_points + u64::from(MOST_POINTS)) * 16,
                U::empty(),
            ),
            &buffer(
                "Vine shoots",
                u64::from(MOST_SHOOTS) * SHOOT_BYTES,
                U::empty(),
            ),
            &buffer(
                "Vine leaves",
                u64::from(MOST_LEAVES) * LEAF_BYTES,
                U::empty(),
            ),
        ];
        let settings = filled("Vine settings", bytemuck::bytes_of(&setup), U::UNIFORM);

        // The host goes into the word buffer.
        let mut encoder = device.create_command_encoder(&Default::default());
        let host = input.host;
        for (region, contents) in [
            (Region::Positions, bytemuck::cast_slice(&host.positions)),
            (Region::Corners, bytemuck::cast_slice(&host.triangles)),
        ] {
            let staging = filled("Vine host", contents, U::COPY_SRC);
            let at = u64::from(program.at(region)) * 4;
            encoder.copy_buffer_to_buffer(&staging, 0, &arena, at, staging.size());
        }

        // Every pass has the same bindings, but only the last one writes vertices.
        let Program {
            slots,
            steps,
            regions,
            ..
        } = program;
        let slots = slots.finish(device);
        let bind = |vertices: &wgpu::Buffer| {
            let mut entries = vec![
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &slots,
                        offset: 0,
                        size: std::num::NonZeroU64::new(size_of::<Turn>() as u64),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: settings.as_entire_binding(),
                },
            ];
            let storage = storage.into_iter().chain([vertices, &bounds]);
            entries.extend(
                (2..)
                    .zip(storage)
                    .map(|(binding, buffer)| wgpu::BindGroupEntry {
                        binding,
                        resource: buffer.as_entire_binding(),
                    }),
            );
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Vine"),
                layout: &self.layout,
                entries: &entries,
            })
        };
        let none = buffer("No vine yet", size_of::<Vertex>() as u64, U::empty());
        let groups = Groups {
            grow: bind(&none),
            scan: params_and_arena(
                device,
                &self.scanner.layout,
                &slots,
                SCAN_PARAMS_SIZE,
                &arena,
            ),
            sort: params_and_arena(
                device,
                &self.sorter.layout,
                &slots,
                SORT_PARAMS_SIZE,
                &arena,
            ),
            most: limits.max_compute_workgroups_per_dimension,
        };
        self.record(device, &mut encoder, &groups, &steps);
        let count = regions[Region::Counts as usize] + Count::Triangles as u32;
        let triangles = read_word(device, queue, encoder, &arena, u64::from(count) * 4)?;
        if triangles == 0 {
            return Err("Nothing of the vine fits where it should grow".into());
        }

        // Write the triangles.
        let vertex_bytes = u64::from(triangles) * 3 * size_of::<Vertex>() as u64;
        if vertex_bytes > limit {
            return Err("The vine is too large for this device".into());
        }
        let vertices = buffer("Vine", vertex_bytes, U::VERTEX | U::COPY_SRC);
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(self.pipeline(device, Pass::Emit));
        pass.set_bind_group(0, &bind(&vertices), &[0]);
        let batches = triangles.div_ceil(Pass::Emit.source().2);
        dispatch_groups(&mut pass, batches, groups.most);
        drop(pass);
        queue.submit([encoder.finish()]);
        Ok(GpuMesh {
            vertices,
            vertex_count: triangles * 3,
            indirect: None,
            bounds,
            materials: materials(options),
            sprigs: None,
        })
    }

    fn record(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        groups: &Groups,
        steps: &[Step],
    ) {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Vine"),
            ..Default::default()
        });
        for step in steps {
            match step {
                Step::Run(kind, offset, count) => {
                    pass.set_pipeline(self.pipeline(device, *kind));
                    pass.set_bind_group(0, &groups.grow, &[*offset]);
                    dispatch_groups(&mut pass, *count, groups.most);
                }
                Step::Scan(levels, offsets) => {
                    self.scanner
                        .record(&mut pass, &groups.scan, levels, offsets, groups.most);
                }
                Step::Sort(plan, offsets, scans) => self.sorter.record(
                    &mut pass,
                    &self.scanner,
                    &groups.sort,
                    &groups.scan,
                    plan,
                    offsets,
                    scans,
                    groups.most,
                ),
            }
        }
    }
}

/// Submits the commands of `encoder` and returns the word at the byte `at` of `buffer` once they
/// have run.
fn read_word(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    mut encoder: wgpu::CommandEncoder,
    buffer: &wgpu::Buffer,
    at: u64,
) -> Result<u32, String> {
    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Vine size"),
        size: 4,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_buffer_to_buffer(buffer, at, &staging, 0, 4);
    queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    staging.map_async(wgpu::MapMode::Read, .., move |result| {
        let _ = tx.send(result);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| e.to_string())?;
    rx.recv()
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let bytes = staging.get_mapped_range(..).map_err(|e| e.to_string())?;
    Ok(bytemuck::pod_read_unaligned(&bytes))
}

/// The bindings of the passes, scans and sorts, and the most workgroups in a row.
struct Groups {
    grow: wgpu::BindGroup,
    scan: wgpu::BindGroup,
    sort: wgpu::BindGroup,
    most: u32,
}

/// Checks where a vine is asked to grow.
fn check(input: &VineInput) -> Result<(), String> {
    if input.roots.len() > MAX_VINE_ROOTS {
        return Err(format!("A vine can have at most {MAX_VINE_ROOTS} roots"));
    }
    if input.area.len() > MAX_VINE_DISCS {
        return Err(format!("A vine can cover at most {MAX_VINE_DISCS} discs"));
    }
    let usable = |p: [f32; 3], n: [f32; 3]| {
        p.iter().chain(&n).all(|x| x.is_finite()) && Vec3::from(n).length() > 1e-3
    };
    if !input.roots.iter().all(|r| usable(r.position, r.normal)) {
        return Err("A root of the vine has no usable position and normal".into());
    }
    let disc = |d: &VineDisc| usable(d.position, d.normal) && (0.05..=5.0).contains(&d.radius);
    if !input.area.iter().all(disc) {
        return Err(
            "A disc of the vine needs a position, a normal and a radius of 0.05 to 5".into(),
        );
    }
    if input.ground.is_nan() {
        return Err("The ground of the vine has no height".into());
    }
    Ok(())
}

/// Linear light, from an sRGB value written as `0xRRGGBB`.
fn linear(hex: u32) -> Vec3 {
    let channel = |shift: u32| {
        let c = (hex >> shift & 255) as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    vec3(channel(16), channel(8), channel(0))
}

/// The pale stem picture darkens what it covers. This makes up for it.
const STEM_TONE: f32 = 1.5;

/// The number of a form of flowers in the shaders.
fn form(form: FlowerForm) -> u32 {
    match form {
        FlowerForm::Cup => 1,
        FlowerForm::Pinwheel => 2,
        FlowerForm::Bracts => 3,
        FlowerForm::Trumpet => 4,
        FlowerForm::Petals => 5,
    }
}

/// The rows that shaders read (`tables` in `vine_common.wesl`), and the settings.
fn tables(options: &VineOptions, input: &VineInput, lower: bool) -> (Vec<[f32; 4]>, Setup) {
    let detail = match options.level(lower) {
        GameLevel::Full => 0,
        GameLevel::Game => 1,
        GameLevel::Mobile => 2,
    };
    let plants: Vec<_> = options.mix.plants().collect();
    let shares: f32 = plants.iter().map(|(_, share)| share).sum();
    let size = |plant: VinePlant| plant.traits().size * options.leaf_size;
    let typical: f32 = plants
        .iter()
        .map(|(p, share)| size(*p) * share / shares)
        .sum();

    // Eight rows for each plant, the roots, the discs, then the blades.
    let discs_at = 8 * plants.len() + 2 * input.roots.len();
    let mut corners = (discs_at + 2 * input.area.len()) as u32;
    let mut rows = vec![];
    let mut blades = vec![];
    for &(plant, share) in &plants {
        let traits = plant.traits();
        let blade = shapes::blade(traits, detail);
        let full = shapes::blade(traits, 0).len();
        let habit = match options.habit(plant) {
            VineHabit::Hang => 0.0,
            VineHabit::Climb => 1.0,
            VineHabit::Both => 2.0,
        };
        let young = linear(traits.young) / linear(traits.leaf).max(Vec3::splat(0.01));
        let young = young.clamp(Vec3::splat(0.5), Vec3::splat(2.4));
        let notch = traits.outline[traits.outline.len() - 1][1];
        let row = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
        rows.extend([
            [
                share,
                habit,
                size(plant),
                traits.gap * options.leaf_size.powf(0.8),
            ],
            [
                traits.petiole,
                traits.droop,
                traits.stem,
                if traits.pair { 1.0 } else { 0.0 },
            ],
            [
                traits.fingers as f32,
                corners as f32,
                blade.len() as f32,
                full as f32,
            ],
            row(linear(traits.bark) * STEM_TONE, notch),
            row(young, 0.0),
            row(linear(traits.leaf) * 1.1 * STEM_TONE, 0.0),
        ]);
        corners += 3 * blade.len() as u32;
        blades.extend(blade);

        // Its flowers.
        let Some(flower) = traits.flower else {
            rows.extend([[0.0; 4]; 2]);
            continue;
        };
        let shape = shapes::flower(traits, flower.form, detail);
        let full = shapes::flower(traits, flower.form, 0).len();
        rows.extend([
            [
                form(flower.form) as f32,
                flower.size,
                flower.count as f32,
                flower.bloom,
            ],
            [corners as f32, shape.len() as f32, full as f32, 0.0],
        ]);
        corners += 3 * shape.len() as u32;
        blades.extend(shape);
    }
    let row = |v: [f32; 3], w: f32| [v[0], v[1], v[2], w];
    for root in input.roots {
        rows.extend([row(root.position, 0.0), row(root.normal, 0.0)]);
    }
    for disc in input.area {
        rows.extend([row(disc.position, disc.radius), row(disc.normal, 0.0)]);
    }
    rows.extend(blades.iter().flatten().map(|p| [p.x, p.y, 0.0, 0.0]));

    // Room for the points of each generation of climbing stems.
    let [mut slot, mut point] = [0; 2];
    let generations = GENERATIONS.map(|(slots, reach)| {
        let steps = ((options.climb_height * reach).max(0.25) / STEP).ceil() as u32 + 2;
        let own = [slot, slots, steps, point];
        slot += slots;
        point += slots * steps;
        own
    });
    let climber = plants
        .iter()
        .position(|(p, _)| options.habit(*p) != VineHabit::Hang);
    let automatic = input.roots.is_empty() && input.area.is_empty();
    let setup = Setup {
        low: input.host.low.into(),
        triangles: input.host.triangles.len() as u32,
        high: input.host.high.into(),
        // Infinities are not portable in shaders.
        ground: input.ground.max(-1e9),
        seed: options.default_seed,
        plants: plants.len() as u32,
        given_roots: input.roots.len() as u32,
        given_discs: input.area.len() as u32,
        length: options.length,
        spacing: (typical * 0.95).clamp(0.03, 0.085) / options.thickness.sqrt(),
        tongue: (0.3 + 0.06 * options.length).clamp(0.22, 0.6),
        uneven: options.uneven,
        climb_height: options.climb_height,
        climb_width: options.climb_width,
        crowd_cell: (typical * 0.8).max(0.03),
        crowd_quota: (2.6 * options.thickness + 1.0).round().max(2.0) as u32,
        light_cell: (typical * 0.9).max(0.045),
        shares,
        flowers: options.flowers,
        budget: BUDGET,
        discs_at: discs_at as u32,
        from_foot: u32::from(automatic && options.start.foot),
        point_budget: POINT_BUDGET,
        detail: detail as u32,
        wood: (linear(0x6a_543e) * 0.7 * STEM_TONE).into(),
        woody: climber.unwrap_or(0) as u32,
        map_side: maps::layout(plants.len()).0,
        map_margin: maps::MARGIN,
        pad: [0; 2],
        generations,
        regions: [0; 24],
    };
    (rows, setup)
}

/// What every map key of a vine starts with.
const MAP_KEY: &str = "vine/";

/// The materials of a vine. One set of maps covers all of it, at every level.
fn materials(options: &VineOptions) -> Materials {
    // Vines of the same plants and flowers share their maps.
    let share = |plant| {
        if options.mix.share(plant) > 0.0 {
            1.0
        } else {
            0.0
        }
    };
    let painted = VineOptions {
        mix: VineMix::from_shares(share),
        flower_colors: options.flower_colors,
        ..VineOptions::default()
    };
    let settings = serde_json::to_string(&painted).expect("settings are plain numbers and names");
    let total: f32 = options.mix.plants().map(|(_, share)| share).sum();
    let rough = |(plant, share): (VinePlant, f32)| plant.traits().roughness * share / total;
    let roughness = Some(options.mix.plants().map(rough).sum());
    Materials {
        roughness,
        leaf_roughness: roughness,
        // A negative scale marks maps with normals along the surface.
        projection: [-1.0, 0.0],
        leaf: Some(format!("{MAP_KEY}{settings}")),
        ..Materials::default()
    }
}

/// The settings to paint the maps with that `key`, a material's
/// [`leaf`](Materials::leaf), names. `None` when the key names other maps
/// than those of a vine.
pub fn map_options(key: &str) -> Option<VineOptions> {
    serde_json::from_str(key.strip_prefix(MAP_KEY)?).ok()
}
