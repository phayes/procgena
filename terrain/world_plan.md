# WorldTerrain: plan

`WorldTerrain` builds a whole world: an infinite tiling of regions, each
with its own terrain type, joined seamlessly. It lives in
`procgena_terrain` (module `world`) and replaces `StitchedWorld`, which
stays as a small test fixture.

## Bottom line

> **Read with the new architecture (2026-11-26;** [ARCHITECTURE.md](../ARCHITECTURE.md)
> "The World and regional planning", [reconciliation](../docs/coordination/architecture-reconciliation-2026-11-26.md)
> A01, A10, A14, A15). WorldTerrain stays independent of Biomes and
> Ecotopes. Its `height` and `Terrain` answers are the analytic source
> `H*`; realized ground in a World is the canonical TIN per chunk level.
> Borders meet through TB's shared profiles in height only, with no work
> between equivalent reliefs ([cheap_borders.md](cheap_borders.md)); the
> offer and negotiate seams below are history except for crossing ports.
> Region builds run on the caller's thread (TS). Biome choice is
> directed to a bounded field-conditioned selector (see "Choosing
> biomes").

- **One low-frequency world elevation field, E(x, z).**
  - It is pure: a function of the world seed and position only (plus any
    authored overrides, which are a fixed input).
  - Every region's ground is `E(p) + relief(p)`.
  - E is the "dynamic starting height". Mountains sit high because E is
    high there, not because they ramp up from the plains. A plains region
    on high E is a high steppe.
  - Its slope `∇E` is the **drainage tilt**: it is part of the ground the
    rivers trace over. Whether that is enough is a hypothesis: preset
    relief slopes are several times any allowed `|∇E|`, so hollows will
    still catch many rivers. Phase W1 ends by measuring the crossing rate
    on a sloped E; if the gain is small, a separate drainage hint (for
    example, tracing rivers over E plus damped relief) follows.
  - Its zero is the **sea level**. An ocean is a terrain type whose relief
    sits below zero; the crate never models water bodies beyond that.
  - Its slope is bounded (about a gentle road grade, `|∇E| ≤ 0.05`), so
    neighbouring regions never differ by a cliff's worth of base height.
- **Seams need no change for E.**
  - Both sides of a border evaluate the same E, so base height is
    continuous automatically.
  - Offers keep carrying absolute heights, but negotiation smooths, mixes
    and bends towards the corners only the heights above E, then adds E
    back (decided by the user 2026-11-23, built after W1). So the
    agreement is E plus the agreed relief exactly, on bent edges and
    curved land too; each terrain keeps its border profiles as heights
    above E and adds E at the point itself.
- **Preset base offsets become equal.** `base.elevation` turns into an
  offset above E. The presets' current 20 m / 50 m / 120 m elevations
  would otherwise bring back a 100 m step at every plains–mountains
  border, so they are set to the same offset and E carries the
  differences.
- **Relief convergence (terrain Phase 2.5) handles the rest of the wall.**
  Near each edge both sides fade their relief toward one agreed relief
  amplitude, so mountains fade their peaks to foothills over about a
  kilometre (see "Relief convergence" in `plan.md`). In the measured
  plains–mountains border, E absorbs about 105 m of the 239 m mean gap and
  convergence is expected to absorb most of the ridge relief (to be
  measured).
  - **Order of work:** convergence changes a region's own relief, so it
    acts *before* offers are made. The target comes from each neighbour's
    stated relief amplitude, computed from the neighbour's options (pure,
    no negotiation round), and from `WorldOptions::relief_meeting`, a
    power-mean exponent (−∞ = only the rougher side fades, −1 = in
    proportion to roughness, the default, 1 = meet halfway). WorldTerrain passes each region its
    neighbours' amplitudes when it builds the generator: step 1 converge
    own relief, step 2 make offers, step 3 negotiate, step 4 build.
  - **Shared world noise (also Phase 2.5):** every region's noise layers
    are seeded from the world seed and the layer's role, so neighbours of
    the same family match point by point once their weights converge, and
    mountain ranges continue across borders. WorldTerrain passes the world
    seed into every region's `TerrainOptions`.
  - **E is the same idea one level up.** E is a value every region shares
    exactly, so it needs no convergence; region values that differ are
    converged near edges. A later "ruggedness" field, if adopted, would be
    another shared field of this kind.
- **WorldTerrain also defines the region graph: regions, edges, corners.**
  - Regions are cells of a jittered lattice (a Voronoi diagram of one
    seeded site per lattice cell), so the graph is a pure function of
    position. Any region's polygon, neighbours and corner incidence are
    computed from the sites in a fixed neighbourhood of lattice cells.
  - Borders are the Voronoi edges, subdivided and displaced by noise seeded
    from the edge id, so they wander naturally. Both regions compute the
    same polyline.
  - Because the graph is pure, it is known arbitrarily far ahead. The
    "neighbour appears later" problem (terrain plan, open question 7)
    disappears, and exploration order (single or multiplayer) never
    matters.
- **WorldTerrain gives the land; the World chooses what fills it**
  (decided 2026-11-23, see "Choosing biomes").
  - This crate owns geometry and height: the region graph, E, and E's
    height bumps.
  - The World crate (see ARCHITECTURE.md) owns the choice: which Biome
    fills each region, picked **field first, with authored pins**, from
    E plus its own selector fields (ruggedness, moisture). Each Biome
    names its one Terrain.
  - WorldTerrain gets each region's `TerrainOptions` from a **terrain
    source** it is handed, and never sees Biomes.
  - Land with nothing on it is built through the World with **empty
    Biomes**: a Biome holding a Terrain and no Ecotopes.
- **Caches, all rebuildable:**
  - region plans (`Terrain`), built lazily from the region's own options
    and its neighbours' offers (neighbours are never fully built);
  - optional per-region feature plans, in stages cached on their own
    (relief and seam offers, rivers, roads, local features), so a far
    region can be drawn from its relief and offers before its roads are
    routed (see [terrain-features.md](../docs/decisions/terrain-features.md), "Real-time
    generation and far vistas");
  - chunks, which stay pure and disposable.

## Why a field, not a starting height chosen while exploring

- **Determinism.** A height chosen from whatever was generated first
  differs with exploration order, so two players (or two runs) would get
  different worlds. A chunk must be the same whatever order it is built
  in.
- **Loops.** Going round any loop of neighbouring regions, the base height
  steps must add up to zero. That holds only if every region's base comes
  from one field over the world.

## What E looks like

```rust
pub struct ElevationOptions {
    pub continents: NoiseLayer,   // very long wavelength (50–200 km): land and ocean
    pub uplift: NoiseLayer,       // 10–50 km: highlands and lowlands within land
    pub tilt: DVec2,              // a constant slope (added 2026-11-23)
    pub max_slope: f32,           // bound on |∇E|, about 0.05
    pub bumps: Vec<HeightBump>,   // hand-placed rises: centre, radius, height
}
```

- Built from the crate's calibrated fBm, so heights are in metres.
- **No `sea_level` field** (decided 2026-11-23): E is in metres above sea
  level, so its zero is the sea level. The World owns the sea level as a
  world-wide setting (ARCHITECTURE "The World and regional planning").
- **`tilt`** (added 2026-11-23, not in the first plan): a constant slope
  added everywhere. Heights grow without limit with distance along it, so
  it suits test worlds and bounded areas; the plane-shift check and the
  drainage measurement on a steady slope use it.
- The slope bound is enforced by construction. Each layer's slope is at
  most half its height times its fBm's slope bound over its wavelength;
  the fBm's bound comes from the noise's measured steepest gradient
  (`NOISE_SLOPE_MAX`, 2.1 per lattice unit), summed over the octaves. That
  is several times stricter than amplitude ÷ wavelength: a 2-octave layer
  can be about 16 times as steep as height ÷ wavelength. The tilt and the
  bumps count too; overlapping bumps add. `validate()` rejects settings
  that could exceed `max_slope`.
- Bumps (see below) add `height · (1 − t²)³`, with `t` the distance over
  the radius: smooth, and zero beyond the radius.
- E is evaluated per sample (cheap: a few octaves at long wavelengths) and
  cached per chunk where useful.

## Region graph

```rust
pub struct RegionKey(pub I64Vec2);        // lattice cell of the region's site
pub struct RegionGraphOptions {
    pub size: f32,                         // lattice spacing, metres (2–8 km)
    pub jitter: f32,                       // 0..1, how far sites move in their cell
    pub border_warp: f32,                  // amplitude of border wander, metres
    pub border_wavelength: f32,            // wavelength of border wander, metres
}
```

- **Sites:** one per lattice cell, jittered by a hash of the cell. The
  lattice is **staggered** (alternate rows offset by half a cell, a
  hexagonal arrangement). On a square lattice, near-square groups of four
  sites make many near-zero Voronoi edges.
- **Short edges:** crossings need edges of at least about 400 m (195 m
  clear of each end), and very short edges give fragile corners. Edges
  shorter than a minimum (an option, default 2 × `CORNER_CLEARANCE`) are
  collapsed: their two corners merge into one corner touched by four or
  more regions, which `negotiate_corner` already accepts. Jitter is capped
  so collapsing never merges more than a handful of corners.
- **Polygon of a region:** the Voronoi cell of its site, computed from the
  sites within a window of lattice cells. The window size is derived from
  the maximum jitter (with full jitter a Voronoi neighbour can be up to
  about 2√2 cells away), and a brute-force test against a much larger
  window confirms it.
- **Region size:** at least several times (margin + taper) for the
  terrain the source gives that region, so seams, tapers and crossings
  have room. WorldTerrain can't see every terrain the source might
  return, so it checks each region when it builds it; the World can check
  its whole set of Biomes up front.
- **Edges:** each Voronoi edge between two sites becomes a `RegionEdge`.
  It is subdivided every few tens of metres and each interior point is
  moved along the edge normal by 1D noise seeded from the `EdgeId`.
  Displacement fades to zero at the corners. The warp amplitude is bounded
  so neighbouring edges never cross (checked in `validate()`).
- **Warped borders against the seam code.** Warping adds many segments
  per edge, which the seam code is sensitive to:
  - every height sample currently loops over all border segments, so a
    spatial index of border segments in `Terrain` comes first;
  - the soft border distance shrinks the margin slightly where many
    segments are about equally near;
  - crossings are refused near bends that bring another segment within
    reach.

  So the warp wavelength must be well above the 65 m feature clearance
  (default several hundred metres, with points every few tens of metres),
  and W3 ends by running the existing border, crack and feature suites on
  warped fixtures before W4 builds on them.
- **Corners:** Voronoi vertices, each touched by exactly three regions
  (generically). Incidence comes from the same site neighbourhood.
- **Owner lookup:** a point's region is the nearest site, adjusted by the
  border warp. It is found by testing the point against the warped
  polygons of the few nearest sites.
- **Bounded regions** (an island, a designed area) are supported by
  passing explicit polygons instead of the lattice, as `StitchedWorld`
  does today.

## Choosing biomes

Two ways E and terrain types can relate:

| | Field first (recommended) | Biomes first |
|---|---|---|
| How | E (and other low-frequency fields) are pure noise. Each region's type is chosen by rules on the field values at its site. | Regions get types first (by rules or by hand). Each type has a target base height; E is made by smoothing those targets over a few kilometres. |
| Purity | Fully pure per point. | Each point's E depends on the region types within the smoothing radius: a bounded ring, still order-free. |
| Control | Through the rules table and overrides. | Direct: you say where mountains go. |
| Fit | The type always suits its base height. | Base height follows the layout, slope-bounded. |

**Decided (2026-11-23): field first, and the choice belongs to the
World.** The rules below are the World crate's, not this crate's; they
are kept here because they shape what E must offer.

**Direction since 2026-11-26** (reconciliation A15; not settled in
detail): world-seeded fields (E, ruggedness, moisture and any configured
climate selectors) feed each Biome's suitability and prevalence, plus soft
neighbour preferences, and a fixed number of synchronous updates on the
**unwarped** region graph gives the assignment. It is not a global
solver; pins stay fixed, height bumps stay separate, and one region can
be resolved alone from a bounded neighbourhood. The weights, the number
of updates, position-pin ownership and the switch from today's ordered
rules are open in
[the world-generation plan](../docs/procgena-world-generation-plan.md);
today's rule mode stays until a versioned switch exists.

- The World's Biome rules map field values to Biome presets, for example:
  - high E with high ruggedness → an alpine Biome on mountains;
  - high E with low ruggedness → a steppe Biome on the plains preset;
  - mid E → a Biome on rolling hills;
  - E near zero → a coast Biome;
  - below zero → an ocean-floor Biome.

  Each Biome names its `TerrainOptions` preset, and the World hands
  WorldTerrain a terrain source that returns it per region. Until
  Ecotopes exist, every rule names an **empty Biome**: a Terrain and no
  Ecotopes. WorldTerrain gives every region the world seed, so all regions
  sample the same shared noise layers (terrain Phase 2.5) and differ only
  in their layer weights. A rule does not vary the seed; per-region
  variation, if wanted, is an optional variation layer that fades out at
  the region's edges (terrain open question 9).
- **Ruggedness and moisture** (proposed; not yet agreed) are the World's
  selector fields. They decide *which* Biome sits at a given height, so
  not every highland is mountains. They are selectors, not heights or
  relief scales, so they live in the World, not here.
- **Overrides split in two.** A **height bump** `{ area, target base
  height }` belongs to E in this crate: it adds a smooth bump with a
  bounded radius, so a hand-placed mountain range actually stands high. A
  **pin** `{ region, Biome }` belongs to the World. A hand-placed range is
  usually both.

## Interface to the terrain crate

```rust
pub struct WorldTerrainOptions {
    pub seed: u64,
    pub elevation: ElevationOptions,       // includes the height bumps
    pub regions: RegionGraphOptions,
    /// Where neighbouring regions' relief meets at their shared edge, as
    /// a power-mean exponent: −∞ = only the rougher side fades, −1 = each
    /// side changes in proportion to its roughness (default), 1 = halfway.
    pub relief_meeting: f32,
}

/// Gives each region its terrain. The World passes one that reads each
/// region's Biome; tests and examples pass a closure.
pub trait TerrainSource: Send + Sync {
    fn terrain_options(&self, region: RegionKey, elevation: &Elevation) -> TerrainOptions;
}

impl WorldTerrain {
    pub fn new(
        options: WorldTerrainOptions,
        source: Arc<dyn TerrainSource>,
    ) -> Result<Self, WorldError>;
    pub fn elevation(&self, p: DVec2) -> f32;                 // E
    pub fn region_at(&self, p: DVec2) -> RegionKey;
    pub fn region(&self, key: RegionKey) -> Region;            // polygon, edges, corners
    pub fn terrain(&self, key: RegionKey) -> Arc<Terrain>;     // cached, built on demand
    pub fn height(&self, p: DVec2) -> f32;                     // E + the owner's relief
    pub fn water_level(&self, p: DVec2) -> Option<f32>;
}
impl HeightField for WorldTerrain { … }
```

- **Terrain changes (built in W1):** `TerrainGenerator::with_elevation`
  gives a terrain its `Elevation`, and every height becomes E plus the
  relief; it may come before or after `with_edge_targets` with the same
  result. The fade (scaling and blending) works on the relief alone.
  Offers carry absolute heights, E included; `StitchedWorld::build`
  takes the `Elevation` (`Elevation::flat()` for land at sea level).
  `TerrainOptions::base.elevation` is documented as an offset above E.
  - **E through the border, exactly** (built after W1, 2026-11-23):
    `negotiate` takes the `&Elevation`. It takes E's height and
    cross-slope away from both offers' samples, smooths and mixes what is
    left, bends it towards each corner's agreement less E there, and adds
    E back. Offers, agreements and crossings keep heights above sea
    level: river and road crossings are checked against the absolute
    profile as before. On flat land nothing changes. A terrain's border
    targets are heights above E, with E at the point added after mixing,
    and its gradient is E's analytic gradient plus the relief's by
    central differences (more precise than differencing E plus relief in
    f32). Before this, E went through the smoothing: up to 29 cm off at
    the test border's sharp bends on a 0.02 tilt, and up to 0.71 m on
    bare ground on curved land.
- **Thread safety:** `terrain(key)` builds under a per-key once-lock, so
  several threads asking for the same region build it once. The cache is
  bounded (LRU); evicted regions rebuild identically.
- **Cost:** about 0.3 s per 10 km region when measured (two 10 km
  regions together: 556 ms, before TB). Region builds run on the
  caller's thread, scheduled by the host (TS); chunks never wait on
  regions beyond their own and their neighbours' settings.

## Tests

- **Purity:** the same region, edge, corner and height whatever order
  regions are requested in, and on several threads.
- **Graph consistency:** for many random regions, every shared edge is
  identical from both sides (points and id), every corner lists the same
  three regions from each, and the polygons tile the plane (no gaps or
  overlaps, by sampling).
- **Border warp:** neighbouring edges never cross, and warped polygons
  stay simple.
- **E:** the slope bound holds (sampled); sea level is E's zero;
  height bumps raise E within their radius only.
- **Seams with E:** the existing border tests (height and slope
  continuity, triple junctions, cracks) on lattice-generated worlds.
- **Drainage:** on a world with a steady E slope, own rivers flow down it
  and cross borders far more often than in the fixed test worlds (measure
  before and after; the current rate is 6 seeds in 300).
- **Terrain source:** each region builds from the options its source
  returns, and the same source gives the same world. (Biome rules and pins
  are tested in the World crate.)

## Phases

| Phase | Work | Depends on |
|---|---|---|
| W1 ✅ | E: options, calibration, slope bound, `Terrain` adds E, the plane-shift check, seams on curved E, the river crossing rate on a sloped E | terrain 2.5 |
| W2 ✅ | Region graph: staggered jittered lattice, exact corners, short-edge merging, owner lookup | — |
| W3 ✅ | Border segment index; border warp; no-crossing check | W2 |
| W3b ✅ | Cheaper border pulls: an exact skip and a faster integral | W3 |
| W4 ✅ | `WorldTerrain`: `TerrainSource`, per-stage region caches, `height`, `water_level`, `HeightField` | W1, W3b |
| W5 ✅ | Selector fields, Biome rules and pins: built as ROADMAP milestone W0, in `procgena_world` | — |
| W6 🟡 | Image example of a large world (built as `procgena_world`'s `--example large_world`); drainage measurement (not built) | W4 |

Equal preset offsets, deferred from W1, wait for the user (open question
5). The sections below say what each phase built where it differs from
the design above, and what is still open. Git keeps the build logs and
their measurements.

### W1 as built

- **New:** `Elevation`, `ElevationOptions`, `HeightBump`, `ElevationError`
  (`src/elevation.rs`); `TerrainGenerator::with_elevation`;
  `StitchedWorld::build` takes `&Elevation`. Noise: `fbm_gradient`,
  `fbm_slope_bound` and the measured `NOISE_SLOPE_MAX` (the ignored test
  `measure_steepest_noise` tries every choice of corner gradients).
- **Defaults:** continents 400 m over 150 km and uplands 120 m over
  40 km, both 2 octaves at roughness 0.4: a worst-case slope of 0.047
  against `max_slope` 0.05.
- **River sources are ranked by height above E**, not by absolute
  height, so on a tilt they stay spread over the region; rivers still
  trace over E plus the relief, so they run down E.
- **The drainage tilt works:** with hills draining into plains, a tilt
  of 0.02 towards the plains gives a river crossing in 63 of 300 seeds,
  against 19 on flat land and 4 tilted the other way (2026-11-24).
- **Bare ground is E everywhere**, borders and bends included, to f32
  rounding (`bare_ground_is_e_everywhere`).
- The far-from-origin seam test doesn't run on the tilt: 10 000 km out a
  tilt of 0.02 stands 250 km high, beyond f32.

### W2 as built

- **Public types** (`src/graph.rs`): `RegionKey(IVec2)`, the lattice
  cell of a region's site, with `id()` and `from_id()` to and from the
  region's `RegionId` (bijective); `RegionGraphOptions { size, jitter,
  min_edge }` (defaults 4 km, 0.6, 390 m) with `validate()`;
  `RegionGraphError`; `MAX_JITTER` (0.8) and `MIN_EDGE` (390 m,
  2 × `CORNER_CLEARANCE`, a hard floor: shorter edges can't carry a
  crossing); `RegionGraph` with `new`, `options`, `site`, `region` and
  `region_at`. The public surface keys on `RegionId`, not `RegionKey`,
  since designer polygons have no lattice. Region size is a World
  setting (ROADMAP RS).
- **Exact corners:** sites are snapped to whole millimetres, and a corner
  is an empty circle through three or more sites, found with exact
  integer predicates, so any number of cocircular sites make one corner
  and every region sees the same corners by construction.
- **Merging:** corners joined by edges shorter than the minimum merge at
  the mean of their positions, computed identically by every region.

### W3 as built: border pull along whole edges

A border pulls on nearby ground by a closed-form integral along each
straight piece (`src/border.rs`), with a soft distance of power 16, so
cutting an edge into more pieces doesn't move heights. Pieces are found
through a grid index one reach wide. TB has since changed how borders
blend; see [cheap_borders.md](cheap_borders.md).

### W3 as built: border warp

- **What it does** (`src/warp.rs`): each straight polygon side between
  two corners becomes a wiggly polyline with a point every eighth of a
  wavelength. The offset is amplitude × noise, faded to zero over half a
  wavelength at each corner, so corners stay put. The noise seed comes
  from the world seed and the two corner positions, taken in a fixed
  order, so both regions on a side get identical bits.
- **Bounds per side:** the amplitude is cut down where a side meets
  another at a sharp corner (half the room the corner's angle leaves over
  the fade) or runs close to another side (half the gap above the minimum
  edge length). Neighbouring regions compute the same bound.
- **Settings:** `BorderWarp { amplitude, wavelength }`, default
  100 m / 800 m, with a wavelength of at least 260 m and a border slope
  of at most 1. `RegionGraphOptions::warp` warps lattice graphs;
  `warp_borders` warps a designer's polygons.
- **Follow-up:** keep the height path in f64 until the final cast, so
  the warped seam test can measure slope changes over steps shorter than
  0.5 m (f32 height noise swamps them today).

### W3b as built: cheaper border pulls

An exact skip (`border::surely_beyond`) proves a point is beyond the fade
or the bending before any pull is added, and the far-from-foot integral
is a series worked out at compile time. Heights stayed bit-identical;
warped borders still cost about 2.7× straight ones.

- **Left for later:** the gap comes from the number of pieces, which only
  height-moving changes can cut: points every quarter wavelength instead
  of every eighth, cheaper approximate integrals for far pieces, or
  shared target nodes (at most about 10%, and the per-edge anchor must
  stay continuous at bends). These wait for the performance sweep unless
  the user decides otherwise.

### W4 as built

- **Public types** (`src/world.rs`): `WorldTerrain`, `WorldTerrainOptions
  { seed, elevation, regions, convergence, cache }`, `TerrainSource`
  (any `Fn(RegionId, DVec2, &Elevation) -> TerrainOptions + Send + Sync`
  closure is one), `WorldError` and `DEFAULT_CACHE` (64). `WorldTerrain`
  has `new`, `options`, `elevation`, `graph`, `site`, `region_at`,
  `region`, `terrain`, `terrain_at`, `height` and `water_level`, and
  implements `HeightField` and `procgena_core::Ground` (the owner's
  height). Since G2 merged (2026-11-24), both traits' `sample` and
  `Ground::gradient` come from the owning terrain's analytic
  `Terrain::sample` (test `the_slope_is_the_owners_own`); NaN where the
  owner can't be built.
- **Deviations from the sketch above:** the surface keys on `RegionId`
  (see W2); the seed is `u32`, as for the graph and E; `convergence`
  (meeting and blend) replaces `relief_meeting`; the source is given the
  region's id, its site and E, not a `RegionKey`; `region` returns
  `Arc<Region>`; `terrain` returns `Result<Arc<Terrain>, WorldError>`, and
  `height` is NaN (and `water_level` `None`) where the region can't be
  built. The source's `default_seed` is replaced by the world seed.
- **Stages, each cached per region** (bounded, least recently used;
  dropped entries rebuild identically): the region from the graph; the
  source's settings (a generator standing on E, and its relief amplitude);
  the **plan** (the generator converged towards every region on its edges
  and corners, and its edge offers, rivers traced); the built `Terrain`.
  Building a terrain reads the plans of the region and every region
  touching its corners, and those read the settings one ring further out,
  so no neighbour is ever fully built. Corners and edges are negotiated
  by each region for itself from the cached plans; both sides get
  identical bits, since negotiation doesn't depend on which side asks.
  Each cache holds a per-key once-lock, so several threads asking for one
  stage build it once; the map lock is never held while building. The
  plan stage is where the staged feature plans (terrain-features-review,
  step 2) will split: relief and offers first, then rivers, roads and
  local features.
- **Owner lookup:** the 25 nearest lattice cells, nearest site first,
  tested against their cached warped outlines; a point no outline holds
  (right on a border) goes to the region whose border is nearest. It
  depends only on the point, so tiles stay bit-identical.
  `RegionGraph::region_at` would rebuild the neighbourhood on every call.
- **Not done:** edge agreements are worked out once by each side, not
  cached; the caches take a mutex on every lookup, so heavy
  multi-threaded sampling may contend. `WorldTerrainOptions` has no
  serde support. The converge and negotiate steps repeat
  `StitchedWorld`'s in `world.rs`; `StitchedWorld` could be rebuilt on
  the same stage functions.

### W5: the World chooses Biomes

Built as ROADMAP milestone W0, in `procgena_world`
(`world/crates/procgena_world`); its README and the W0 block describe it.
Still open from it: designer polygons with stable ids (open question 4),
scaling Terrain presets (G7), the drainage half of W6, and Biomes from
files.

## Open questions

1. ~~**Biome choice:** field first with overrides, or biomes first?~~
   Decided 2026-11-23: field first, and the World makes the choice (see
   "Choosing biomes").
2. ~~**Region size and shape.**~~ Settled by ROADMAP milestone RS (the
   user, 2026-11-25), which closed decision gate D4: region size is a
   World setting, regions can be about 1 km, and larger Biome areas are
   same-preset neighbours. Planning stays per region; macro cells were
   dropped.
3. ~~**Moisture:** include it now as a Biome selector (deserts, wetlands)
   or later?~~ Included in W0 (2026-11-24) as a World selector field
   beside ruggedness. With only bare-land Biomes it decides little (the
   default rules put dry high land on plains, and keep very wet lowland
   off rolling hills); wet and dry Biomes come with Ecotopes.
4. **Bounded worlds:** besides infinite lattice worlds, should
   `WorldTerrain` take a designer's polygon map directly (as
   `StitchedWorld` does), or keep that in `StitchedWorld`?
5. **Equal preset offsets** (deferred from W1, left for the user in W4):
   which common `base.elevation` should the presets share? Today plains,
   rolling hills and mountains sit 20, 50 and 120 m above E. **20 m**
   leaves plains unchanged and lowers hills by 30 m and mountains by
   100 m; **50 m** raises plains by 30 m and lowers mountains by 70 m;
   **0** puts plains' mean at E (sea level on flat land) and lowers every
   preset. Each changes how the hills and mountains worlds look, and moves
   the border gap probe and the river crossing counts, which would be
   re-recorded. Recommended: 20 m, the smallest visible change.
   **Deferred by the user (2026-11-24).** The user is considering a hybrid
   instead of one fixed offset: a terrain preset declares where on the
   large low-frequency E it wants to sit (a mountains preset asking for
   high E, for example), and can also adjust E locally within its own
   region. Not designed yet; it matters once one World mixes presets
   across borders (W0).
