# procgena: roadmap

This document puts the work in [ARCHITECTURE.md](ARCHITECTURE.md) in an
order that respects what depends on what. ARCHITECTURE.md says *where*
procgena is going, and [docs/asset-alignment.md](docs/asset-alignment.md)
gives the numbered rules every asset follows ("rule 7" below means its
rule 7). This document says *in what order*, which pieces can run side by
side, and which decisions must be made before each piece starts. It does
not repeat the design: each milestone names the work items and plans it
covers.

Each milestone becomes its own plan when it starts.

## Bottom line

- **Three tracks run side by side, then meet.**
  - **Foundations**: shared crates, the `procgena_specimen` rename, `Ground`
    with slope, the content hash and specimen id, seeds, the recipe
    pattern.
  - **Ground**: finish the terrain, give it slope and labels, then
    WorldTerrain, then its mesher and Bevy crate.
  - **Cover** uses Ecotope layers, shared placement inputs, masks and
    world-anchored instance addresses.

  They meet at the **Biome**, then the **World**, then **streaming**.
- **Bare worlds come early.** A Biome with a Terrain and no Ecotopes (an
  **empty Biome**) is valid, so the Biome type and a World of bare land
  (milestones B0 and W0) follow straight on from WorldTerrain, long before
  the Ecotope. The full Biome and World then add cover to types that
  already exist. WorldTerrain gives the land; the World chooses which
  Biome fills each region (decided 2026-11-23).
- **The spine** runs from shared ground queries through keyed Ecotope
  placement and masks, Biome coverage, the World and streaming.
- **The terrain is the likely long pole.** Slope, labels (Phase 5) and the
  heightfield mesher and Bevy crate (Phases 7 and 8) are built; Phase 3's
  landforms, Phase 4's bridges, lakes (LK), volume patches (Phase 6) and
  exports (Phase 9) are not.
- **The first Ecotope needs no Terrain.** Two or more layers with masks in
  and out, on a `HeightGrid` or `FlatGround`, are enough to prove mask
  chaining. That keeps the cover track from waiting on the terrain.
- **The largest item is off the spine.** GPU *building* for tree, deadwood
  and mushroom (rule 1) can run at any time after the shared crates. GPU
  *placement* and masks (open question 1) is on the spine, as a research
  gate (D2), then built as milestone GP after C3, ahead of streaming.
- **The Ecotope profile sets the GPU order** (2026-11-24,
  [docs/decisions/ecotope-gpu.md](docs/decisions/ecotope-gpu.md)). The goal
  stays GPU everywhere. Stone building is about 94% of the CPU work
  (provisional, measured on a loaded machine), and placing copies is under
  20 ms in the studio. So the order is:
  - ED (cheap Ecotope draw wins) and R3a (stone's existing GPU mesher)
    first;
  - then R3's deadwood, mushroom and tree;
  - then GP, whose payoff comes with streaming.
- **Decisions are gates.** Each gate (D1–D6, see "Decision gates") sits
  just before the first work it blocks, not all up front.
- **Churn windows.** A change that touches every crate and rebuilds most
  of the workspace runs once, in a wave of its own (see "Churn
  windows").
- **Canonical ground and roads** (2026-11-25): a road builder redesign
  (RB) and a canonical, feature-constrained ground mesh (CT). The road
  wins that need no new representation (RB0–RB3) start at once. The rest
  waits on gate D6. The track stays off the spine.
- **The new architecture** (adopted by the user 2026-11-26,
  [reconciliation](docs/coordination/architecture-reconciliation-2026-11-26.md)):
  four levels (World, Biome and Terrain, Ecotope, Asset), with placement
  as Ecotope layers (EL); a canonical TIN at every chunk level, each
  finer level refined from its parent; GPU `H*` and Pecania construction
  as core work (CT6–CT9), with the CPU terrain height deprecated and due
  for removal ([TR](#tr-retire-the-cpu-terrain-height)); chunk-local `f32` metres
  in place of integer centimetres (D6d); Biome paint independent of
  placement (BP). Completed CPU milestones and their measurements stand.
  F4 (coordinates and an optional `big_space` bridge) and the proposed
  GPU work order are suggestions the user has not accepted yet.
- **Open decisions** for the user, with their context, are listed under
  "For the user" at the end, most urgent first.

## The dependency graph

Arrows mean "must be done first". Hexagons are decisions. Bold outlines
mark the spine.

```mermaid
flowchart TD
    M0["M0 Land in-flight work"]

    D1{{"D1 Crate names, YAML crate, coordinates (OQ 8)"}}
    D2{{"D2 GPU masks and placement (OQ 1), chunk reach (OQ 6)"}}
    D3{{"D3 Stable keys (OQ 4, 5), slot choice"}}

    F1["F1 Shared crates, specimen rename, Ground slope"]
    F2["F2 Content hash, SpecimenId, seed hashing"]
    F3["F3 Recipes, YAML files, default_seed"]

    G1["G1 Finish terrain 2.8"]
    G2["G2 Terrain as Ground"]
    G3["G3 Terrain phases 3 and 4"]
    G4["G4 Terrain labels: phase 5"]
    TG["TG Progressive terrain classification"]
    G5["G5 WorldTerrain W1 to W4"]
    G6["G6 Terrain volume, mesher, Bevy, studio: phases 6 to 10"]

    C1["C1 Shared placement inputs"]
    C2["C2 Masks, spacing and world ids"]
    C3a["C3a Early Ecotope, in procgena_biome"]
    EL["EL Ecotope layers and keys"]
    C3["C3 Ecotope"]

    R1["R1 Shared LOD, dither, quality"]
    R2["R2 Shared renderer and specimen cache"]
    R3["R3 GPU generation and plant alignment"]
    FL1["FL1 TreeGen vegetation on the GPU"]
    FL2["FL2 Plant classification and skeletal rigging"]
    R4["R4 Promotion and Bevy queries"]
    I1["I1 Impostors per specimen"]
    I1b["I1b Fruit as an attached asset"]
    I2["I2 Impostors prepared per Ecotope"]

    B0["B0 Empty Biomes"]
    W0["W0 World of bare land"]
    B1["B1 Biome with Ecotopes"]
    W1["W1 World with cover"]
    S1["S1 Streaming"]
    X1["X1 Edits, interaction, queries, hooks, mesh entries"]

    BP["BP Biome ground paint from labels"]

    TE1["TE1 Stop wasted terrain work"]
    TE2["TE2 First picture fast"]
    TE3["TE3 Content-keyed stage cache"]
    TE3b["TE3b Chunk reuse by footprint"]
    TE4a["TE4a Relief bands"]
    TE4b["TE4b Per-tier border negotiation"]
    TE5["TE5 Road planning revamp"]
    TE6["TE6 River speed"]
    TE7["TE7 Intermediate terrain detail levels"]
    GPU1["GPU1 Relief preview on the GPU"]

    D5{{"D5 World and Biome scale"}}
    D6{{"D6 Canonical ground: numeric profile, authority, region constraints"}}

    RB0["RB0 Road baseline and corpus"]
    RB1["RB1 Cheap road search wins"]
    RB2["RB2 Shared reverse cost field"]
    RB3["RB3 Linear-time vertical alignment"]
    RB4["RB4 Canonical road network"]
    RB5["RB5 Cross-sections and earthworks"]
    CT0["CT0 Numeric profile, canonical mesh types"]
    CT1["CT1 Chunk edge contracts, chunk CDT"]
    CT2["CT2 Adaptive refinement"]
    CT3["CT3 Rivers, ponds, stamps in the ground"]
    CTA["CT-A Adaptive TIN sampling"]
    CTT["CT-T Every chunk level a canonical TIN"]
    TF["TF Terrain features as proper features"]
    IB["IB Implicit region blending"]
    SF["SF SDF terrain features"]
    CT4["CT4 Roads in the ground"]
    CT5["CT5 TIN products and streaming"]
    G7["G7 Scale-aware terrain lengths"]
    RS["RS Region size and shape"]
    LK["LK Lakes"]
    IX["IX Impostor-heavy experiment"]
    I3["I3 One shared impostor baker"]
    IX2["IX2 Impostors that ignore quality"]
    FF["FF Far field to the horizon"]
    ED["ED Ecotope draw speed"]
    R3a["R3a Stone GPU building in the Ecotope"]
    GP["GP GPU placement and masks"]

    ST0["ST0 Studio shell"]
    ST1["ST1 Settings metadata, Inspector"]
    ST2["ST2 Saving recipes, project folder"]
    ST3["ST3 Library and Outline"]
    ST4["ST4 Capture and thumbnails"]
    ST5a["ST5a Picking by tags"]
    ST5b["ST5b Picking by part paths"]
    ST6["ST6 Texture library"]
    ST7a["ST7a Problems, overlays, stats"]
    ST7b["ST7b Chain preview"]
    ST8["ST8 Export and commands"]
    ST9["ST9 Studio later"]

    M0 --> F1
    D1 --> F1
    D1 --> F3
    F1 --> F2
    F1 --> F3
    M0 --> F3

    M0 --> G1
    F1 --> G2
    G1 --> G3
    G2 --> G4
    G3 --> G4
    M0 --> G5
    G3 --> G6
    G4 --> G6

    F1 --> C1
    C1 --> C2
    F2 --> C2
    D2 --> C2
    D3 --> C2
    C1 --> C3a
    F3 --> C3a
    B0 --> C3a
    C3a --> EL
    C2 --> EL
    EL --> C3
    C2 --> C3
    F3 --> C3
    D2 --> D3

    F1 --> R1
    R1 --> R2
    F2 --> R2
    F1 --> R3
    F2 --> R3
    F3 --> R3
    R2 --> FL1
    FL1 --> FL2
    C2 --> FL2
    R2 --> R4
    C2 --> R4
    R1 --> I1
    F2 --> I1
    I1 --> I2
    C3 --> I2
    F1 --> I1b
    F2 --> I1b
    D3 --> I1b
    R1 --> I1b
    I1 --> I1b

    M0 --> B0
    B0 --> W0
    G5 --> W0
    F2 --> W0
    D3 --> W0

    B0 --> B1
    C3 --> B1
    G2 --> B1
    G4 --> B1
    B1 --> W1
    W0 --> W1
    D3 --> W1
    W1 --> S1
    G6 --> S1
    R2 --> S1
    I2 --> S1
    C2 --> X1
    R4 --> X1
    B1 --> X1

    G4 --> TG
    TG --> BP
    B1 --> BP

    G6 --> TE1
    TE1 --> TE2
    TE2 --> TE3
    F2 --> TE3
    TE3 --> TE3b
    TE3 --> TE4a
    TE4a --> TE4b
    G6 --> TE5
    TE2 --> GPU1

    D5 --> G7
    D5 --> W0
    G7 --> RS
    G6 --> TE6
    G6 --> TE7
    IX --> I3
    IX --> IX2
    IX --> FF

    TE5 --> RB0
    RB0 --> RB1
    RB1 --> RB2
    RB1 --> RB4
    RB3 --> RB4
    D6 --> RB4
    RB4 --> RB5
    D5 --> D6
    D6 --> CT0
    CT0 --> CT1
    CT1 --> CT2
    CT2 --> CT3
    CT3 --> CT4
    CT3 --> CTA
    CTA --> CTT
    TF --> CTT
    IB --> SF
    CT5 --> CTT
    RB5 --> CT4
    CT4 --> CT5
    I1 --> IX
    I1b --> IX
    C3a --> ED
    R2 --> R3a
    C2 --> GP
    C3 --> GP
    R2 --> GP
    R3 -- "P3, P4" --> GP
    D2 --> GP
    GP --> S1

    I1b --> ST0
    ST0 --> ST1
    ST0 --> ST2
    ST1 --> ST3
    ST2 --> ST3
    ST0 --> ST4
    I1b --> ST4
    ST3 --> ST5a
    R4 --> ST5a
    X1 --> ST5b
    ST2 --> ST6
    ST3 --> ST6
    ST4 --> ST6
    ST1 --> ST7a
    IX --> ST7b
    ST0 --> ST7b
    ST0 --> ST8
    ST4 --> ST8
    B1 --> ST9
    W1 --> ST9

    classDef spine stroke-width:3px
    class M0,F1,C1,D2,C2,C3,B1,W1,S1 spine
```

The graph has no cycles: every arrow points from an item to one described
later in this document (the gates first, then the milestones in order).

## Decision gates

Each decision is made, with the user, before the first milestone it
blocks. Until then, nothing that depends on it starts.

| Gate | Decides | Blocks | Notes |
|------|---------|--------|-------|
| D1 | Names of the engine-free core crate and the shared Bevy crate; the YAML crate; whether `Ground` takes chunk-local `f32` or World `f64` coordinates (open question 8) | F1 (names, coordinates), F3 (YAML) | Decided 2026-11-23 ([docs/decisions/D1.md](docs/decisions/D1.md)): `procgena_core` and `procgena_core_bevy`, core at the bottom, `serde-saphyr` 2.2 (added in F3), `Ground` on World `f64` positions with `height`, `gradient` and `sample`. |
| D2 | **Masks on the GPU** (TODO, open question 1): how masks live on the GPU and how layers place there; tree's lattice or plant's blue-noise tiles; each layer's reach across chunks, and how grove spacing stays chunk-local (open question 6) | C2, D3 | Research and design decided 2026-11-23 ([docs/decisions/D2.md](docs/decisions/D2.md); ARCHITECTURE "Placement contracts"). The GPU spike passed on an M1 Max (parity, build order, the stack budget with window B); a timing run on a low-end integrated GPU and on a discrete GPU is still owed. |
| D3 | Stable named keys for layers and Ecotopes, instead of list positions (open question 4); a Terrain id distinct from its Biome's (open question 5); jump or rendezvous hashing for slots; hook keys in the specimen id (open question 7); addresses | C2 (ids), W0 (Biome and Terrain seeds), W1 (budget) | Decided 2026-11-23 ([docs/decisions/D3.md](docs/decisions/D3.md)): frozen `ChildKey`s with no aliases; seeds chained World → region's Biome → Ecotope → layer; the Terrain's noise on the World seed plus sibling region seeds for the Terrain and the Biome; `priority` on one World-wide scale; rendezvous slots with `N` ≤ 256 and no excluded slots; no hook keys (pool id = generator kind plus options hash); integer `CopyAddress` plus pinned part paths, with batched `resolve`; groups addressed where they are defined. It also decided that each region has its own Biome instance, seeded per region (corrected 2026-11-24: neighbours never share an instance but may share a Biome type), which opened D4. |
| D4 | **Region size and shape** (world_plan open question 2): how large regions are, and whether they are even or a multi-scale mix | Nothing now | **Settled by milestone RS** (the user, 2026-11-25): region size is a World setting, regions can be about 1 km, and larger Biome areas are same-recipe neighbours with invisible borders (see RS and the world-generation plan). Research record: [docs/decisions/D4.md](docs/decisions/D4.md). |
| D5 | **World and Biome scale:** how a World sets its scale, from Minecraft-like to Valheim-like and the large open-world games (required), up to real-life (a stretch goal) | G7 (scale-aware terrain lengths), and W0's scale pair and class recipes (built at scale 1; its image examples tune the class numbers) | Mechanism decided by the user 2026-11-24 ([docs/decisions/D5.md](docs/decisions/D5.md)): a World scale pair `{ horizontal, vertical }` stretches landscape lengths (Terrain recipes written at scale 1, E, selector fields), with only E's background slope limit checked (cliffs and relief are not capped); World recipes per class; objects, road and river widths, chunks, LOD and masks never scale; no landscape length fixed in metres; huge Biomes from many same-type regions. Scale 1 is the Valheim-like medium-small class and the default World (the user, 2026-11-24): small 0.5, medium 2, large 6 × 4, real-life 20 × 8; the earlier recipes are test fixtures. Draft: the other class numbers. Open: a World-level river-size field, whether the bank reach scales (the rest of the region floor is settled by RS), Ecotope geometry, floating origin. |
| D6 | **Canonical ground** (opened 2026-11-25 by the reviews of the road and TIN plans): D6a the deterministic profile (cross-platform bitwise with pinned maths, or same-platform first); D6b what is authoritative at a distance (TIN, `H*`, or `H*` for placement and labels with the TIN for physical ground); D6c whether region borders are mesh constraints; D6d coordinate units and range | CT0 and RB4, and everything after them. RB0–RB3 are not gated | **Decided 2026-11-25:** same-platform bitwise first; `H*` for spots, masks, slope and labels with the TIN for collision and near rest heights (revised by the user 2026-11-26: the TIN is the ground at every chunk level, `H*` only its generator; CT-T); chunk borders only; integer centimetres (`i64` x/z, `i32` heights; decided by the user 2026-11-26: cm, superseding mm). **Amended 2026-11-26 with the new architecture:** D6a a qualified float profile for GPU `H*` and topology, no fixed-point prerequisite; D6b each finer level refined from its parent, copies re-rest on the drawn TIN; D6d chunk-local `f32` metres, superseding cm. Details under "D6 (gate)". |

Questions that wait for later milestones, and are decided inside them:
open questions 2 (Ecotope overlap, in C3), 9 (far copies on coarse
terrain, in S1) and 10 (state of promoted copies, in X1). Open question
3 (wide assets) was decided in C1, with D3's addresses, and 7 (hook keys)
in D3.

## Churn windows

A change that rewrites code in every crate is a churn window. While one
is running, other agents' work in the same files stalls or conflicts, and
every agent rebuilds Bevy. So each runs in a wave of its own, with
everything that touches the same code batched into it. F1 and F3 were
the first two.

Before each window: every in-flight change is committed, and the user
confirms no other agent is active. No compatibility shims are kept for old
names or file formats.

## Milestones

Each milestone lists what it covers, what it needs, and what you can see
when it is done. A quoted TODO name ("TODO "Streaming"") is a work item
from the old architecture's "Architectural TODOs" list, which was retired
on 2026-11-26; the milestone that names it now holds it, and its Covers
line says what it contains. Open items that had no milestone are under
"Later". "Open question N" (all decided but 2, 9 and 10, which C3,
S1 and X1 now hold) and design references in quotes ("Loading by
chunk", "Masks and placement") are of the old architecture; their content now lives
in ARCHITECTURE.md ("Streaming, loading and scheduling", "Placement
contracts") and the decision records.

### M0: Land the work in flight

**Done 2026-11-23.**

- **Covers:** commit the tree impostor and grove-loading work, the
  `procgena_impostor_bevy` crate, deadwood's leaf cards, mushroom's whole-growth
  change and terrain Phase 2.8 as far as it goes. Tick Phase 2.5 in
  [terrain/plan.md](terrain/plan.md). Review terrain Phases 1–2.8 with the
  user (see "For the user").
- **Needs:** nothing.
- **Done when:** the coordinator's full suite passes on a clean tree.
  Both churn windows (F1 and F3) can then start from a committed base.

### Foundations track

#### F1: Shared crates, specimen rename, `Ground` slope (churn window 1)

**Done 2026-11-23** (merged at `6055455`; full suite green except plant
goldens, which have no baseline on this machine).

- **Covers:** TODOs "Shared crates", the rename to `procgena_specimen`,
  and "Add a gradient to `Ground`". Shared hashing,
  seeds and random numbers move first (clump drops its copy of stone's).
  Mushroom's local tags move into `procgena_specimen::tags` (first half of
  TODO "Tags"). Per D1: F1 creates only `procgena_core` (the Bevy crate
  waits for R1), moves `mesh/` to `specimen/crates/procgena_specimen`,
  and moves only stone's and clump's random numbers. Tree's, deadwood's
  and mushroom's wait for F2. `ChunkFrame` waits for C2.
- **Needs:** M0, D1 (crate names, coordinates).
- **Done when:** every crate builds on `procgena_specimen` and the core
  crate, `FlatGround`, `HeightGrid` and closures answer slope, and the full
  suite passes.

#### F2: Content hash, `SpecimenId`, seed hashing

**Done**, except plant's content hash, which waits for R3.

- **Covers:** TODO "Content hash" for every options type (tree's `tree_id`
  is the model), replacing the JSON-string cache keys in stone, deadwood and
  mushroom and adding one to plant and clump. The options hash and the
  `SpecimenId` type from TODO "Specimen budget" (the budget itself waits
  for W1); open question 7 was decided in D3 (no hook keys; the pool id
  is the generator kind plus the options hash). The one shared seed function
  (parent seed plus child id) from TODO "Seeds from outside". Variants
  seeded by one shared function instead of four (rule 4).
- **Needs:** F1. Additive per crate, so each crate can be a separate worker
  once the core crate holds the hash.
- **Done when:** each options type has a stable hash tested across runs,
  and each generator's cache is keyed by its `SpecimenId`.

#### F3: Recipes, YAML files and `default_seed`

- **Done.** Asset files describe specimens. Ecotope files describe placement
  using keyed layers and entries. The library resolves built-in and project
  recipes. See [EL](#el-ecotope-layers).
- **Needs:** F1, M0, D1 (YAML crate).

#### F4: Coordinate contract and scene bridge (proposed, not accepted)

Suggested with the new architecture on 2026-11-26
([reconciliation](docs/coordination/architecture-reconciliation-2026-11-26.md)
A05, A09); the user has not accepted it as a milestone yet.

- **Would cover:**
  - F4a: the versioned float-metre numeric and coordinate contract (D6d),
    with the legacy centimetre reference, robust predicates and seam and
    serialization tests.
  - F4b: a shared coordinate bridge in `procgena_core_bevy` that
    reconstructs World camera and query positions and maps chunk-local
    geometry into the host scene; ordinary Bevy transforms first. Every
    custom instance buffer, culling, shadow, picking and physics proxy
    uses the same frame. Today `procgena_terrain_bevy` narrows chunk
    origins to `f32` too early.
  - F4c: an optional `big_space` adapter, once a release supports the
    workspace's Bevy version. No dependency is added before then.
- **Needs:** nothing for F4a and F4b; F4c a compatible `big_space`.
- **Done when (proposed):** origin shifts change no canonical mesh hash,
  placement id, `H*` output or cache key, and far-coordinate round trips
  match an `f64` reference.

### Ground track

#### G1: Finish terrain Phase 2.8

- **Covers:** the planned rest of Phase 2.8 in
  [terrain/plan.md](terrain/plan.md) (valleys from the distance to the
  river, stream-power profiles). Deep cuts from breached hollows wait for
  lakes (LK), as the user decided.
- **Needs:** M0.
- **Done when:** the Phase 2.8 exit measurements are recorded.
- **Status (2026-11-24): done, as a first cut.** Valleys were already
  built. Drainage area (per region, carried along rivers) and the
  steady-state stream-power profile are built as measurements, and the
  exit measurements are in plan.md ("As built in G1"). No height changed.
  Left for the user: river levels, widths and types from drainage area
  (stream-power levels would cut up to 176 m deeper in mountains, so they
  need lakes or ground that conforms to the river first).

#### G2: Terrain as `Ground`

- **Covers:** TODO "Terrain slope": an analytic gradient through relief,
  border bending and carving; `Ground` implemented for `Terrain`; a
  gradient grid in `HeightTile`.
- **Needs:** F1 (`Ground` has slope, in its settled coordinates).
- **Done when:** a grove planted directly on a `Terrain` matches its
  analytic slope against central differences, and the seam suites still
  pass.
- **Status (2026-11-24): done.** `Terrain` implements `Ground`
  (`Terrain::sample`, `Terrain::gradient`), `HeightField::sample` and
  `HeightTile::gradients` carry the gradient. Analytic through relief
  (noise derivatives, erosion through the noise's second derivatives),
  fade, border bending and carving; the border's and fade's pulls are
  differenced 0.5 m apart in f64. Heights are bit-identical to before.
  Test `tests/ground.rs` (`a_grove_on_a_terrain_matches_its_slope`): worst
  error 1.1e-3 against central differences over 4 m spans.

#### G3: Terrain Phases 3 and 4

- **Covers:** Phase 3 (options and recipes as data, base relief,
  landforms, analytic erosion) and Phase 4 (rivers, roads, bridges).
  Lakes are milestone LK.
- **Needs:** G1. Not `Ground` or slope.
- **Done when:** Phase 3's landforms and Phase 4's rivers, roads and
  bridges are built, and the feature suites pass with them.
- **Terrain features:** steps 1 and 2 of
  [docs/decisions/terrain-features.md](docs/decisions/terrain-features.md) (one feature type,
  staged planning, one sample path, benchmarks) come first in G3, before
  Phase 3's landforms and Phase 4. Step 2's sample path is where G2's
  gradient and G4's labels live; see the review's "Milestone order" for
  which goes first. Planning stays per region (macro cells were dropped
  by the user, 2026-11-25).
- **Status (2026-11-24):** steps 1 and 2 are built, with results
  unchanged: one feature type and index, stable ids, a river trace shared
  by offers and build, roads as a stage of their own
  (`Terrain::with_roads`), one sample path (`Terrain::query`), and cold
  and warm benchmarks (plan.md, "Terrain features"). Roads are most of a
  cold region plan (p95 1.6 s); without them p95 is about 0.4 s. Phase
  3's landforms and Phase 4 are next.

#### G4: Terrain labels (Phase 5)

- **Covers:** TODO "Terrain labels": classification, `annotate(x, z)` with
  `Landform`, `Flags` and `Measures`, and labelled `HeightTile`s.
  `Measures::slope` comes from G2's gradient.
- **Needs:** G2, G3. Non-water labels need only Phase 3, so if the Biome
  needs labels sooner, they can land before lakes and water labels follow.
- **Done when:** an image example shows labelled regions.
- **Split (decided by the user 2026-11-24, for ground materials):**
  **G4a** adds `Measures` to `Terrain::query` first (water and road
  distance, height above water, curvature, from the feature index), so
  Biome rules can use them early. **G4b** adds `Landform`, `Flags` and
  labelled tiles.
- **Status (2026-11-24): G4a built.** `Terrain::query(p, SampleDetail)`
  gives `Measures` at `SampleDetail::Measures`: slope (sine of the
  angle, from G2's gradient), curvature (4 m stencil on the carved
  ground), height above the nearby water (surfaces mixed by nearness),
  and water and road distance from the feature index, capped at
  `MEASURE_REACH` (40 m, `BANK_REACH`; height above water within
  `WATER_HEIGHT_REACH`, 30 m). The cap keeps the measures per
  region: every feature within 40 m of a border is known to both sides,
  since own features stay `FEATURE_CLEARANCE` from borders and crossing
  pieces are shared. Longer reaches need the neighbours' features (a
  World-level follow-up). Tests in `tests/measures.rs`, images from
  `--example measures_dump`. The relief height (`GroundSite::relief_height`)
  is not filled: see the G4a report. G4b is next.
- **Status (2026-11-25): G4b built.** `Terrain::annotate(p)` (and
  `SampleDetail::Labels` on `query`, the `LabelField` trait, `HeightTile::sample_labelled`) gives `Labels`: one
  `Landform` (plain, slope, cliff, ridge, peak, valley, basin, riverbed,
  pondbed, road, riverbank, shore), each with a name and a colour, and
  `Flags` (underwater, river, pond, road, road bank, wet). Water and
  roads come first, then cliffs (55°), banks, then shape from the
  height's principal bends on a 3 × 3 stencil, then slope (20°). The
  shape step and bend threshold follow the World's scale (12 m and
  0.012 /m at scale 1, chosen by the user as 24 m and 0.006 /m on the
  medium worlds): the World's `WorldScale` now reaches the terrain crate
  (`WorldTerrainOptions::scale`, `Terrain::with_scale`), default 1. Labels
  from water and roads, and the flags, agree exactly across borders;
  shape labels may differ in a thin strip along borders (2.9% of border
  points on the medium test worlds; accepted by the user 2026-11-25, see
  [terrain/cheap_borders.md](terrain/cheap_borders.md); with
  [IB](#ib-implicit-region-blending) the ground is one function across
  borders, so this strip goes). No label needs relief height
  (item 31). Hill, mountain and plateau labels (a 150 m relief ring)
  would need the neighbours' ground at World level. Tests in
  `tests/labels.rs`, images from `--example labels_dump`.
- **Follow-up:** TG separates a narrow gully from its wider valley.
  Keep the G4 trial distances (4 m at scale 1, 8 m at medium) as a
  comparison. The extra eight analytic height evaluations per point are
  a baseline for cost. The trial was not evaluated on maps or at borders.

#### TG: Progressive terrain classification

[Design](docs/progressive-terrain-classification.md) ·
[Shared performance decisions](docs/terrain-performance.md#what-to-investigate-together) ·
[Architecture §5.7](ARCHITECTURE.md#57-progressive-terrain-classification)

- **Status (2026-12-15)** — GPU preview profile 1 has geometric
  classification. Studio requests it on demand for visible chunks and
  their ancestors. No user tuning, authored basins, hydrology or feature
  planning. The preview uses soft determinism and its extent's base as
  root. Persistent World use depends on CT8 and CT9.
- **Goal** — A committed level supplies geometry, multiple tags per face
  and selected measures to finer feature generators. Preserve coarse
  context on changed triangles. Share the rules with point queries,
  Ecotope placement and Biome paint.
- **TG0 — Library primitives.** The linked shaders use Pecania's integer
  projection and unique probe ownership, plus Nibe's sampled Hessian,
  gradient and symmetric matrix operations. See the
  [library contracts](docs/progressive-terrain-classification.md#library-boundaries).
- **TG1 — Rules and fixtures.** The fixed profile has eleven observations,
  separate local and inherited masks, pending support and eligibility
  checks. The CPU shape view shares the one-third aspect rule. Analytic
  GPU fixtures cover inclined planes, diagonal ridges and valleys, basins,
  peaks, saddles, cliffs, bluffs, ledges and incisions. Extend coverage to
  representative labelled sites in shipped worlds.
- **TG2 — GPU classification.** The final audit captures 256 heights in
  retired per-slot scratch. A separate projection checks the published
  mesh. Shared patches supply both stencils, four tile summaries, measures
  and face words. Sliced builds support early per-slot publication with
  separate geometry and classification readiness. Studio admits complete
  sibling groups after reports arrive. It batches classification by
  level. All 32 slots have capture versus projection coverage. Compare
  their costs, allow slot refill and support off-grid feature vertices.
- **TG3 — Inheritance.** Direct XZ lookup reads original 16 × 16 ancestor
  grids. The preview requests missing neighbours for visible chunks
  and their ancestors, retains just the supporting heights and invalidates
  dependent classifications. Missing cliff context leaves eligible
  inclination tags pending. Tests cover negative keys, diagonal support,
  replacement, source eviction and complete five-level margins. A
  plains-to-mountains rebuild checks every face against the parent
  address and preserves inherited masks at 256 fixed sites. Compare
  real footprint error at 8, 16, 32 and 64 cells per side. Integrate
  the CT8 root, cold direct requests and persistent revision keys.
- **TG4 — Features.** With TF, plan gullies from earlier valley-wall
  tags and slope. Carry stable paths through refinement, retain the
  surviving carve contribution and detect geometric gullies separately.
  Prove no duplicate carving. Allow an explicit pre-feature classification
  only for rules that need it. Check edits invalidate dependent geometry.
  Compare candidate loss and changed paths when evaluating approximate
  borders or level-dependent octave filtering.
- **TG5 — Consumers and qualification.** GPU point and vertex queries
  share the face classifier. Studio overlays tags and four local
  measurements on relief, contours or wireframe. A depth-tested
  asynchronous hover reads one visible face, including overlapping
  local and inherited tags. Add missed-candidate
  comparisons, connect CT-T stage 2, BP and GP, and qualify CPU/GPU
  decisions and failure recovery with CT9 before persistent use.
- **Performance gate:** measure cold and warm GPU time, total latency,
  memory, extra chunks, skipped work and detection recall. Aim for
  under 5% added GPU construction time at fixed geometry. Up to roughly
  10% footprint disagreement is acceptable for a substantial speed gain
  in inheritance. Report losses per tag and keep hard constraints exact.
  Compare with pruning disabled and time the complete feature workload.
- **Done when:** the same sites and features survive direct and
  progressive requests, changed draw levels and rebuilds. Publication
  preserves coherent revisions. Record the selected grid sizes, costs
  and error tradeoffs on representative hardware. No per-frame
  reclassification of unchanged ground or synchronous GPU readback.

#### G5: WorldTerrain (W1–W4)

- **Covers:** [terrain/world_plan.md](terrain/world_plan.md) phases W1
  (world elevation E and its height bumps), W2 (region graph, which can
  run beside W1), W3 (border warp), W4 (`WorldTerrain` with its region
  cache and `TerrainSource`) and W6 (image example and drainage
  measurement, with a closure source). TODO "WorldTerrain". W5 moved to
  W0.
- **Needs:** M0. W1 needs only Phase 2.5, which is built, so G5 doesn't
  wait for G1. Region size and shape (RS) come later and change the
  graph's merge rule and warp, not W4's region cache.
- **Done when:** a lattice world of many regions builds on demand from a
  closure source, and the seam suites pass on warped borders.
- **Status (2026-11-24):** W1–W3 and W3b are built. W3b skips border pulls
  that can't reach and uses a faster far integral, 10–17% quicker with
  bit-identical heights. Shared border nodes were measured (at most about
  10% gain) and not built. Warped borders still cost about 2.7× straight
  ones, from their piece count; that is left for the performance sweep.
  **W4 is built:** `WorldTerrain` gives an endless world's regions, their
  borders and their settings from a `TerrainSource` closure. Its ground is
  sampled on the GPU ([IB](#ib-implicit-region-blending)). The
  region size check moves to RS. Terrain base elevation is local (item 11).
  W6 covers the image example and drainage measurement.

#### G6: Terrain volume, mesher, Bevy crate and studio (Phases 6–10)

- **Covers:** Phase 6 (SDF and volume features), 7 (chunk mesher, after the
  Transvoxel licence check), 8 (`procgena_terrain_bevy`), 9 (exports) and
  10 (textures and the studio's Terrain kind).
- **Needs:** G3 (Phase 6), G4 (Phase 7 splits meshes by label). Phase 8
  sets the one chunk grid (64 m, doubling per level) that streaming uses.
- **Done when:** the studio shows Terrains, and a viewer streams terrain
  chunks around a camera.
- **Decided 2026-11-23:** Phases 6 and 7 mesh a heightfield by default,
  with volume patches only for caves and overhangs, and rock outcrops are
  meshes the terrain builds. See
  [docs/decisions/terrain-features-review.md](docs/decisions/terrain-features-review.md),
  "Decisions".
- **Status (2026-11-24): heightfield part built.** Chunk meshes on the
  shared grid with crack-free level transitions, feature tiers (rough and
  fine; far chunks and a coarse first load use the rough tier, with
  skirts sized by how far each tier moves the ground), loading progress
  through a hook, water surfaces (`procgena_terrain`, `src/chunk.rs`;
  plan.md "Chunks and meshing", "As built"); `procgena_terrain_bevy`
  streams them around the camera with a slope- and height-coloured
  material, a cull-distance dither and a chunk-level debug overlay, with a
  headless viewer; the studio edits Terrains (recipes, `.terrain.yml`
  save and load, seed, every setting). Labels (G4b) are built since; the
  ground textures were built and then removed with ground paint (see
  "Ground paint"). Not done: Phase 6 volume patches, parts by label, and
  exports (Phase 9).

#### G7: Scale-aware terrain lengths

From D5 (decided by the user 2026-11-24; see
[docs/decisions/D5.md](docs/decisions/D5.md)).

- **Covers:** every landscape length in the terrain crate that is fixed in
  metres today (fades, margins, ramps, clearances, the region-size floor)
  derived instead from the World's scale pair and the local size; noise
  octaves scaled with their wavelength; the border, seam and feature
  suites re-run at the small and large scale classes. Object sizes, road
  and river widths, chunks, LOD and masks never scale. Terrain recipes
  are written at scale 1, the medium-small (Valheim) class since
  2026-11-24; until G7 lands, the medium, large and real-life classes
  build those Valheim-sized recipes on their larger regions.
- **Needs:** D5. Runs before or with W0.
- **Churn:** it changes terrain results everywhere, so it runs in a wave
  where no other terrain work is in flight.
- **Done when:** the seam and feature suites pass at the small, medium
  and large classes, and the region floor follows from scale (about
  1.4 km with today's fixed widths; see D5's "floor tension").
- **Started in G4b (2026-11-25):** the scale pair now reaches the terrain
  crate (`WorldScale` moved to `procgena_terrain` and re-exported by
  `procgena_world`; `WorldTerrainOptions::scale`; `Terrain::scale`).
  Only the labels read it so far.

#### RS: Region size and shape

Decided by the user 2026-11-25; it settles gate D4. Each region holds
one Biome instance. A larger Biome area is not a thing of its own: it is
what appears where neighbouring regions pick the same Biome recipe, and
[docs/procgena-world-generation-plan.md](docs/procgena-world-generation-plan.md)
(the guide for how regions and Biomes relate) makes the borders between
them invisible. The goal is regions that can be smaller (about 1 km,
against 4 km² today) and more varied in shape, set directly at the World
level.

- **Today:** `regions.size` is already a World setting, floored at
  1.95 km. The floor is 5 × the minimum edge (390 m), and the minimum
  edge does two jobs: it merges short borders away (shape), and it
  guarantees room for a river or road crossing 195 m clear of each
  corner (features). The 5× ratio is a guard chosen in W2, not measured.
- **Decided:**
  - **Merge as far as it goes.** Drop the 5× rule. Short borders merge
    by a share of the region size, so merging scales with it. Settings
    are refused only when an outline crosses itself or is degenerate (a
    sliver), checked directly; a sweep test over size, jitter, warp and
    seed finds the real limit. Regions losing borders or getting
    irregular outlines is wanted.
  - **No compound regions.** Regions are never merged into larger
    addressable units; elongated or irregular Biome areas come from
    same-recipe neighbours meeting across invisible borders.
  - **Stronger border warp** on every border: larger amplitude and a
    longer wavelength, so borders meander. Its strength is settled in
    [IB](#ib-implicit-region-blending).
  - **Rivers and roads on small regions:** revisit whether they can
    cross smaller regions (for example, sizing the crossing clearance
    from the widest river or road this World's recipes make, not a fixed
    worst case). Where they can't, they don't go there; that is
    acceptable. Short borders simply carry no crossing.
- **Also covers:**
  - the fixed 500 m corner and road ramps and the border wiggle scaled
    with region size (shared with G7);
  - the World view's readout: the floor this World allows, and the
    measured Biome areas in km² (smallest, median, largest) from the
    Biome map;
  - selector-field wavelengths set as "typical Biome area" in km².
- **Needs:** nothing blocking; runs with or after G7, in a wave with no
  other terrain work in flight (it changes results everywhere).
- **Done when:** a World with 1 km regions builds with clean outlines,
  the seam, feature and shipped suites pass on it, rivers and roads
  either cross or avoid small regions without broken carving, and the
  studio shows the measured Biome areas.

#### LK: Lakes, with rivers flowing in and out

Decided by the user 2026-11-25. LK owns lakes. Today a river that
reaches a hollow cuts through its lowest rim by up to `breach` metres
(about 32 m in mountains), which leaves deep trenches (31% of mountain
river points are cut more than 10 m), and stops in a small pond only
where the rim is higher still. Instead, when a river can't cut through a
small rise, it floods the hollow until it finds a way out or reaches its
limit.

**Tentative design** (agreed by the user 2026-11-25; a more efficient
algorithm may replace it):

- **A small breach first.** A river may still cut through a low rim, but
  only by a few metres (`breach` made much smaller). Anything deeper
  floods, so most of today's trenches become lakes.
- **Fill upwards from the hollow's floor** (a bounded priority flood): a
  queue of the lake's edge cells by ground height. The lowest edge cell
  at or above the water raises the water to its height and joins the
  lake. A cell below the water means the flood has gone over a saddle:
  a candidate outlet.
- **What counts as a way out.** From the far side of the saddle, walk
  downhill for a bounded number of steps:
  - reaching ground that drains (an existing river, a border port, the
    sea, or ground at least `D` metres below the lake) is an outlet: a
    new river starts at the saddle and is traced onward;
  - bottoming out in a shallow dip (floor less than `D` below the lake)
    is more lake: the dip joins it and flooding continues;
  - bottoming out in a deep, separate hollow is a short river into it,
    and that hollow floods as its own lake, giving chains of lakes.

  `D` is a few metres, scaled with the World's `vertical`.
- **Limits:** the lake's area (the "lake size" setting, in m², scaled
  with the World; it also replaces the escape search's fixed 4,096-cell
  limit), its rise above the inflowing water, and the region's border
  clearance (lakes stay inside their region for now). A limit reached
  before an outlet leaves a **terminal lake** with no outflow, where the
  river ends.
- **Stays analytic:** every lake's work is bounded by its limits, and
  everything is per region; no iteration over the World and no
  simulation.
- **Lakebed:** a new label (`Landform::Lakebed` or a flag), carved below
  the water level across the whole flooded area, with shores labelled as
  today. Ground materials and the segmentation overlay pick it up.
- **Still to settle when it starts:** the defaults for `D`, area and
  rise; lake depth and bed shape below the water; whether small ponds
  remain as their own feature; lakes shared across region borders
  (later).
- **Needs:** nothing blocking; keeps to the river, plan and carve files,
  so it is sequenced with TE5 and TE6, which also edit them.
- **Done when:** basins in the shipped recipes fill as lakes with rivers
  in and out, terminal lakes appear where a limit applies, mountain
  rivers no longer cut deep trenches, the labels
  and overlay show lakebed, and the seam, feature and shipped suites
  pass.

### Bare worlds

#### B0: Empty Biomes

**Done** (`procgena_biome`, tests in `tests/empty_biomes.rs`).

- **Covers:** TODO "Empty Biomes": the Biome crate's first version, a
  Biome holding exactly one Terrain (by recipe or inline) and an empty
  list of Ecotope rules, with a default empty Biome for each Terrain
  recipe. Recipes in the new struct style from the start.
- **Needs:** M0. Adding the crate edits the root `Cargo.toml`, a shared
  file: one agent, coordinator told first.
- **Done when:** each Terrain recipe has an empty Biome, and building it
  gives the same land as building the Terrain alone.

#### W0: World of bare land

- **Covers:** the first part of TODO "World crate": region graph options,
  Biome choice per region (selector fields such as ruggedness and
  moisture, rules from field values to Biome recipes, pins), seed
  derivation for each Biome and its Terrain, and the terrain source it
  hands WorldTerrain. This is world_plan's former phase W5. The large-world
  image example, redone through the World. A Studio World editor with
  a map of the regions and their Biomes.
- **Needs:** B0, G5, F2 (seed hashing), D3 (open question 5: Terrain and
  Biome ids). D4 (region size and shape) sets only the final region size;
  W0 starts on today's 2 km default and chooses each region's Biome type
  freely, so neighbours may share a type. D3 adds: `region_seed` with
  `"terrain.region.local"` and `"biome.region.local"`, `terrain_seed`
  removed, `Biome::terrain_options` passing the World seed, stable ids for
  designer polygons, and gully cells and seam detail kept fixed.
- **Done when:** a World of empty Biomes builds the same land whatever order
  its regions are asked for, pinned regions keep their Biome, and the
  image example shows Biomes following E and the selector fields.
- **Status (2026-11-24): done, at scale 1 on 2 km regions, except stable
  ids for designer polygons (lattice worlds only so far).** New crate
  `procgena_world` (`world/crates/procgena_world`): `WorldOptions` (seed,
  scale pair, region graph, E, convergence, ruggedness and moisture
  fields, ordered Biome rules with a fallback, pins by a point or a
  region id) in F3's
  recipe pattern, with one `WorldRecipe` per D5 scale class
  (`.world.yml`); `World` picks each region's Biome (pin, else the first
  matching rule at the region's site, else the fallback; neighbours may
  share a type), gives each region its own Biome seed
  (`region_seed(W, "biome.region.local", id)`, `procgena_biome::biome_seed`)
  and Terrain seed (`"terrain.region.local"`,
  `procgena_terrain::region_local_seed`), and hands `WorldTerrain` a source
  reading the Biome. `terrain_seed` is gone; `Biome::terrain_options` sets
  the World seed. The scale pair stretches E's layers and tilt (hand-placed bumps and pins
  stay in real metres, decided by the user 2026-11-24) and the
  selector fields, and the rules' elevation bounds follow `vertical`;
  Terrain recipes, region size and border warp are not scaled (G7). Image
  example `--example large_world`; see world_plan.md, "W0 as built", for
  what it shows and what is left.
- **Weighted selection (2026-11-25, plan
  `docs/procgena-world-generation-plan.md`): W0a–W0f.1
  done. W0g still open.** An optional, versioned
  `biome_selection` in `WorldOptions` (absent: the first-match rules, as
  before) draws each unpinned region's Biome from field suitability
  (prevalence and Gaussian preferences) and a symmetric affinity table, then
  redraws it `iterations` times from its six lattice neighbours' previous
  draws (seed key `"world.biome.selection"`). Adjacency is the six
  neighbours of the hexagonal lattice and fields are read at the
  unjittered lattice point, so selection never depends on the regions'
  shapes. The regions themselves follow [IB](#ib-implicit-region-blending):
  every border is warped, and sites move off the lattice by at most a
  `jitter` of 0.25, which never changes which regions touch. A pin given
  as a point pins the region `region_at` gives there. Built as
  `RegionGraph::lattice`, `RegionKey::lattice_neighbours` and
  `WorldTerrain::with_lattice_regions`. One
  selector serves `World::biome`, the batch `World::biomes` and the
  terrain source, with its own graph and E, so there is no cycle.
  Random access matches a whole-patch simulation. Cost: about 28 µs per
  single query at K = 3 and 2 µs per region in a batch; no cache needed.
  `large_world` draws weighted maps (`--weighted`, `--iterations`,
  `--temperature`, `--strength`) through one `World::biomes` batch and
  reports patch sizes and lone regions. Left: tuning
  the default selection settings (W0g).
- **Interactive World editor (W0f.1) built.** Studio opens native World
  recipes with a pannable regional map, field overlays, initial draw,
  region inspection and pins. The inspector edits first-match rules,
  weighted candidates, suitability, symmetric affinity and geography.
  Project saves, reset and undo use the shared Studio library. Archipelago,
  Rain Shadow and Headlands use weighted selection. The five scale
  classes keep their rules. Seven new Terrain recipes and matching bare
  Biomes cover Desert, Dunes, Badlands, Tidal Flats, Islands, Shallow
  Ocean and Deep Ocean. The map displays assignments. Terrain previews
  open separately. Every new view draws a new picture from the cover
  map in the background.

### Cover track

#### C1: Shared placement inputs

- **Done.** `procgena_core::placement` provides `PlacementArea`,
  `PlacementInput`, ground masks, lattices, footprint and spacing helpers.
  `Ecotope::place` consumes them for all five asset families. Host surface
  attachments use the host specimen and its tags.
- **Needs:** F1. See [C1](docs/decisions/C1.md) and [EL](#el-ecotope-layers).

#### C2: Masks, spacing and world-anchored ids

- **Built on the CPU.** Placement uses the integer lattice and bounded
  spacing rounds. `CopyAddress` records region, Ecotope and layer salts,
  `CellId` and index. Footprints from higher layers exclude later copies.
  Tests compare adjacent tiles with one whole request.
- **Remaining** work includes canopy shade masks, `DrawHandle`, quantised
  slope, per-layer spacing rounds and GPU placement (GP).
- **Needs:** C1, F2, D2 and D3. See [C2](docs/decisions/C2-plan.md).

#### C3a: Early Ecotope

- **Done.** `procgena_biome` owns placement. `procgena_biome_bevy`
  draws a `GpuPlacement` through `spawn_ecotope` and places in
  the background through `EcotopeParams`. Studio edits keyed layers.
- **Needs:** C1, F3 and B0. See [EL](#el-ecotope-layers).

#### EL: Ecotope layers

- **Covers:** placement in keyed Ecotope layers, each with one
  of a closed set of algorithms (`points`, `cover`) and keyed entries;
  one identity rule at every level (a frozen map key names each child,
  and what it points at is never identity); asset crates take options
  and a seed. A `points` layer may mix asset kinds. Custom assets
  also use entries. See the design in
  [docs/decisions/ecotope-layers.md](docs/decisions/ecotope-layers.md).
- **Needs:** C3a, C2.
- **Status (2026-12-16):** keyed Ecotope files, mixed points, plant
  cover, per-layer placement levels, the Bevy adapter and Studio editing
  are built. Studio instances GPU specimens over a 24 m flat patch.
  The two forest recipes use layers. Sunbreak Meadow is an
  additional example. This supersedes C3a's adapters.
  The asset consumers now use Ecotopes. The 8 tree mixes, 40 plant
  fields, boulder field and 3 deadwood mixes are Ecotope recipes.
  Each entry owns its density, spacing, orientation and specimen count.
  Placement selects a stable specimen slot for each copy. Cover places
  seeded clumps at authored crown densities. Studio shares full and reduced
  meshes across copies. Bevy feeds placed roots to the plant field renderer
  for appearance, motion and distance detail.
- **Remaining:** GPU-native realization of negotiated cover and custom
  asset entries. The reference path enumerates clumps and expands their
  roots on the CPU for Bevy.
- **Done when:** the shipped `.ecotope.yml` files use `layers:` and
  `entries:` maps, all five asset families use those layers,
  renaming a tree recipe leaves every tree where it stood, and the
  studio's Ecotope document edits layers and entries by key.

#### C3: Ecotope

- **Covers:** the full Ecotope, grown from EL in `procgena_biome`:
  `priority` on one World-wide
  scale (D3) with its documented bands, mask chaining with exact
  exclusion. Matching rules may overlap with independent continuous
  weights. Border agreements supply complementary shares before filtering
  (the per-point cover blend of [IB](#ib-implicit-region-blending)
  replaces them).
  The Ecotope warning about a dense layer above a long-range one (TODO
  "Per-layer ranges") lands here too.
- **Needs:** EL, C2. Not the terrain: it runs on a `HeightGrid` or
  `FlatGround`.
- **Plant can join late.** Plants sit at the bottom of most Ecotopes and
  already take a density function, so a first Ecotope can draw grass
  through that hook. Staged in [plant/alignment_plan.md](plant/alignment_plan.md):
  P1 and P2 put plants in the C3a Ecotope through an adapter. In C3, plant
  joins through P4: a sibling trait inside the `cover` algorithm, for
  placement on the GPU, with addresses but no listed copies. That changes `procgena_core`, so the
  coordinator agrees it first.
- **Done when:** a "pine forest floor" recipe shows trees, boulders, logs and
  grass on uneven ground, and no lower-priority copy stands inside a
  higher one.

### Drawing and alignment track (off the spine)

These make the assets consistent and fast. R2, R4, I1 and I2 feed later
milestones.

#### R1: Shared LOD, dither and quality setting

**Done**, and since reworked by IX: the shared LOD type is now the chain
in `procgena_core::chain`.

- **Covers:** TODO "Shared LOD type, dither shader and quality setting"
  (rule 2): one LOD type, one dither module in every pass, one
  `LOW`..`ULTRA` setting.
- **Needs:** F1 (the shared Bevy crate).

#### R2: Shared instanced renderer and specimen cache

- **Covers:** TODO "Shared instanced renderer" (rule 6), from stone's pool
  and tree's grove renderer, drawing I1's impostors as the last level once
  both land. Deadwood and
  mushroom move off entity-per-copy. One cache keyed by `SpecimenId` and
  detail level, pruned by use. TODO "One wind" (rule 9) fits here, since
  the renderer carries the wind phase per copy.
- **Needs:** R1, F2.
- **Done when:** tree, stone, deadwood and mushroom layers draw through one
  renderer, with dither in every pass and shadow culling.
- **Status (2026-11-24):** the renderer and specimen cache are built in
  `procgena_core_bevy::instanced`: GPU culling per camera and shadow view
  into per-part indirect draws, each part drawn with its own material's
  pipelines, dither in the main, prepass and deferred passes, one level per
  copy in shadow maps (switching mid-band, only levels that cast shadows),
  and a wind phase per copy. Tree groves (with their baked impostors as
  the last level), stone's pool, deadwood's stick layers and mushroom's
  layers draw through it; single pieces stay entities. Done.

#### R3: GPU generation and plant alignment

- The [generator audit](docs/gpu-generation.md) covers the production
  paths. Stone and clump mesh on the GPU. Fruit, flower, mushroom,
  deadwood and plant generation use compute in Studio and native clients.
  Native queries and exports can request a bulk readback.
- Terrain compute samples planned fields and builds land and water meshes.
  Boundaries share metre samples through level 4. Coarser transitions
  use skirts. Check constrained shorelines and parent features across
  levels. Regional planning and scalar queries still run on the host.
  The reference meshers are available for development comparisons.
- Compare full and reduced meshes, bounds, placement, materials, collision
  products and bakes against independent fixtures. Review remaining CPU
  assembly, editor masks, percentile calibration and map readbacks.
- Finish plant alignment with stable copy IDs, `Ground`, validation, content
  hashes, export and the shared Bevy model.
- **Needs:** F1, F2, and F3 for plant.
- **Parallel:** one worker per asset; none blocks the others.
- **Plant's part is staged** ([plant/alignment_plan.md](plant/alignment_plan.md),
  decided with the user 2026-11-24), so Ecotopes get grass before the full
  move-over:
  - P1: split into the engine-free `procgena_plant` (settings, recipes,
    files, with an optional `reflect` feature) and `procgena_plant_bevy`,
    under `plant/crates/`.
  - P2: Ecotope cover layers, compiled plant parameters and a ground bake.
  - P3: World tile cells and integer placement.
  - P4: GPU realization of Ecotope cover in C3.
  - GPU export, promotion, hash, shared LOD, the Bevy pattern,
    wind and edits come after.

#### FL1: TreeGen vegetation on the GPU

**Botanical catalogue integrated.** See the [port plan](docs/treegen-port-plan.md)
and [recipe guide](flora/README.md). The Flora library exposes 2,058 TreeGen
profiles with a shared reader and inspector. It includes 958 trees, 229
shrubs, 573 field plants and 298 other plants. Flora supplies trees for
Studio and Ecotopes. Independent `plant` cover remains available. The renderer
uses GPU growth, mesh generation, distance reduction, atlas projection and
material synthesis. The two Procgena bigleaf maples have authored sprays and
grow with the [branch settings](flora/README.md#tree-architecture) of all
ordinary trees. Their older algorithm, `branching: continuation`, stays until
the user approves the new pictures ([issue 22](https://github.com/phayes/procgena/issues/22)).
Studio can import the base plant when the user chooses
to omit an unsupported v1 shader graph.

- Compare the crowns and trunk flares against the source at close range.
  Check fir spray attachments, blend bark across branch collars and add
  young bark, underside lighting and transmission. Check wind with FL2.
  Resolve local canopy tint differences at voxel boundaries. Improve the
  sword fern transition from detailed fronds to six triangles, especially
  in views looking down on the cards.
- Compare specialist flowers, epiphytes, conifer shoots and close-up organ
  solids with the reference. Expand coverage for different seeds and
  distance transitions across the catalogue. Keep diagnostics for
  unsupported sketches, seasonal edits, custom paint and shader graphs.
- Measure cold generation, memory, transitions and overdraw on the mixed
  forest and a ground-cover control before changing default worlds.
- Describe more field plants as data. 758 of them are drawn from
  [plans](flora/README.md#plants-described-by-plans), and 113 by shaders of
  their own, some of them simpler than TreeGen's. Seven settings that
  TreeGen has and Flora doesn't are still to come: `spines`, `stemCount`,
  `stemThickness`, `branchCount`, `subBranches`, `bladeCount` and
  `bladeScale`. [pending.json](flora/tools/pending.json) lists them for the
  tools.
- Finish the days of the year. The 402 species with a calendar can be drawn
  on [any day](flora/README.md#days-of-the-year). Still missing are
  snow and frost, and cards and impostors for a day.
- Give each piece of a field plant a fixed place in the mesh. Pieces are drawn
  in parallel and stored in whatever order they finish. The plant looks the
  same, but where two surfaces are equally near, either can win in its
  texture: Stinkgrass and Wood Club-Rush textures differ between runs.
- Replace leaf cards with modelled leaves. The 573 field plants use modelled
  leaves by default. Trees and shrubs grow *sprigs* (`detail: sprigs`) by
  default: modelled twigs, small branches, single leaves, flowers, fruit and
  cones, placed many times over the crown. [flora/README.md](flora/README.md)
  lists the settings that keep cards. Studio's specimen preview (as meshes or
  with LODlets), its Ecotope and Biome viewers (with LODlets) and file export
  draw them. Next, add them
  to Bevy and impostors, and give the pears on a tree a shape of their own.
- Finish cut and pruned plants. Trees and shrubs can be cut, coppiced,
  pollarded and pruned to a box, as [flora/README.md](flora/README.md#cut-and-pruned-plants)
  describes. Next, show end grain on lopped and broken ends too, and tighten
  the triangle estimates that decide how many leaves the fullest trees keep.
- Place single fruits and vegetables. The 40 `produce` recipes, whole or cut
  open, are drawn by Studio and Bevy and can be exported. Ecotopes can't
  place them yet, and they have no impostors.
- Place hanging and climbing plants. The ten `vine` recipes grow over any mesh,
  and Studio shows and exports them on a sample wall or trunk, as
  [their design](docs/hanging-plants.md) describes. Next, cache them, draw them
  in Bevy, bake them into their host's impostor, and let Ecotopes place them
  with the other modifiers.

#### FL2: Plant classification and skeletal rigging

**GPU rig for TreeGen flora.** The [rig](specimen/crates/procgena_gpu/src/flora_rig.rs)
holds one joint per woody axis or frond. Leaves and leaflets follow the
carrier. Studio reads a class and source ordinal when picking a specimen.
The GLB includes the hierarchy, inverse bind matrices, weights and
`_PROCGENA_PART`. The GPU bend pass poses one subtree without mutating the
shared rest mesh. The reduced fern cards bind to the origin.

- Tree and shrub picks distinguish fruit, cones, flowers, blades, needle
  sprays and authored cards. Align attached assets and dense cover with
  the same vocabulary. Keep dense cover instanced.
- Resolve a hit via `CopyAddress` and part path in Studio and Bevy.
  Preserve IDs through pruning, promotion and reloading. Map collapsed
  parts to surviving ancestors. Add part-level wind controls, conservative
  culling bounds and animation for promoted instances.
- Check reloaded GLBs and picking across levels of detail. Extend the
  classification to new organs when their generators arrive.

#### TX1: Procedural texture recipes

The [texture library](texture/README.md) provides 73 surface recipes and 43
GPU patterns. Of the recipes, 69 cover 101 entries in six family catalogues.
Bigleaf Maple Bark serves both continuation trees. Arbutus bark, polished
marble and clouded ice are standalone recipes.
The [comparison tool](texture/README.md#compare-surface-maps) renders the
catalogue, checks original map hashes and can compare a previous GPU export.
Flora and deadwood cards keep their authored images.
Studio embeds them in GLB and exposes project recipes for bark and stone.

Bevy queues surfaces in the Flora, stone, deadwood, mushroom and clump
plugins. Terrain arrays and standalone export clients still need integration.

- Review each pair at the intended physical scale. Preserve the aspect ratio
  of tall bark maps. Check wrapping, colour, relief and roughness.
- Check additional bark and rock treatments against the pinned reference.
  Port the six-face rock atlas, nature organ maps and shader graphs with
  their corresponding UV layouts.
- Use the [library metadata review](docs/library-metadata.md) to guide
  aliases, facets, dependency search and collection attribution.

#### R4: Promotion and Bevy queries everywhere

- **Covers:** TODO "Bevy queries and promotion" (rule 7), generalising
  Flora's promotion (`procgena_flora_bevy`'s `promote.rs`). Picking
  returns a `DrawHandle`, turned into an address through each loaded
  chunk's map (D3).
- **Needs:** R2, C2 (copy ids). Plant needs stable GPU identifiers from R3.

#### I1: Impostors per specimen

With I2, this is TODO "Impostors per specimen, prepared per Ecotope".
`procgena_impostor` and `procgena_impostor_bevy` stay utility crates. Their
work belongs to the shared LOD model: the impostor is the last step of every asset's chain
(rule 2).

- **Covers:** the bake key comes from the specimen's settings and seed
  plus the bake settings, instead of a kind name and the tree's own id. Any asset's
  `Specimen` can be baked, not only trees: stone, deadwood and mushroom
  gain an impostor level where their draw range calls for one. The
  impostor's place in the shared LOD type, its dither transition and
  quality scaling come from R1. Bakes per pool are capped by the specimen
  budget's `N` slots (ARCHITECTURE "Specimen pools").
  View coverage becomes a lowest viewer elevation, in the bake key, with
  the octahedral layout warped so the atlas covers only that range. The
  default is −90°, the full sphere. Tree recipes declare −45° at 10×10
  views, so trees look right from below on a mountain slope, at today's
  view density. 0° reproduces today's layout exactly. Stone declares its
  own value, and so do deadwood and mushroom if they ever gain an
  impostor. Done when a tree seen from 40° below, up a slope, shows a
  baked view rather than a horizon view.
- **Needs:** R1, F2.
- **Done when:** a tree and a boulder share one bake path and cache keyed
  by their settings and seed, and fade from mesh to impostor in the same
  way.
- **Status: done.** `ImpostorKey` comes from the settings' content hash
  and the build seed plus `BakeSettings` (view count, size and view coverage per bake);
  `Impostors::request` is the one bake path and cache, with a shared
  material per key. Stone's bake keeps its projected textures. Under IX
  every kind ends its chain in an impostor, single pieces and GPU pools
  alike. `ViewCoverage`: every kind declares −45°, at 8 × 8 views, or
  6 × 6 for Flora's trees; 0° reproduces the old layout. A tree seen from about 42°
  below, up a 40° hillside, shows a baked view from below. Not built:
  per-pool bake caps (they need the specimen budget's `N`, W1).

#### I1b: Fruit as an attached asset

Decided by the user 2026-11-23. Plan: [fruit/plan.md](fruit/plan.md). Its steps are named AC1, B1, B2, D1
and D2 there; below they are called "fruit steps" so they are not
confused with the B1 milestone or the D1 and D2 gates.

- **Covers:** TODO "Fruit as an attached asset": the `procgena_fruit`
  crate, the tree's `AttachedFruit`, per-tree-specimen slots, fruit LOD
  levels and impostors, cluster-table instancing, and TODO "Impostor
  bake options".
- **Needs:** F1, F2 and D3 with Addresses for the crate and pools (fruit
  step AC1); R1 for fruit levels (fruit step B1); I1 for impostors (fruit
  steps D1 and D2).
- **Done when:**
  - Apple, Flowering Dogwood and Spring Pussy Willow draw their fruit
    from fruit pools with a World `N`, and the slots visibly differ.
  - The outline test passes with fruit composed in.
  - A grove of Willows draws its catkins through the cluster table, with
    no record per cluster, and with a per-cluster detail check only on
    trees that span levels.
  - Catkins draw as full-sphere impostors seen from below.
  - The tree impostor includes the fruit and is rebaked when the fruit
    `N` changes.
  - A part path `/ fruit i / item k` resolves on every level.
- **Studio (decided by the user 2026-11-24):** fruit and flowers are
  each a kind of their own, Fruit and Flower, with their own recipes and
  viewer, and the tree's settings pick a fruit recipe and a flower recipe
  by key.
- **Status: done** (see the "As built" sections in
  [fruit/plan.md](fruit/plan.md)).
  - Fruit step AC1: the crate, slots, part paths and export; the
    superseded cluster cards are removed.
  - Fruit steps B1 and B2: fruit levels, and attached copies in the
    shared renderer (`InstancedAttached`) for tree layers and single
    trees. The coarse step per host runs on the GPU (approved
    2026-11-24).
  - Fruit step D1: `ViewCoverage` in the bake key with the warped
    octahedral layout, and a material hook for drawing impostors with a
    host-composed transform and a world offset (`impostor_vertex`,
    `impostor_prepass_vertex`).
  - Fruit step D2: each cluster specimen bakes its own full-sphere
    impostor, drawn attached with the branch's sway; the tree's impostor
    key names its cluster specimens, so a new fruit `N` or seed rebakes
    it.
  - Under IX Step 3, clusters draw game level → lower mesh → impostor by
    size on screen until their tree's impostor takes over.

#### I2: Impostors prepared per Ecotope

- **Covers:** baking ahead for the Ecotope. Preparing an Ecotope bakes
  every specimen slot its layers can draw, across all their asset kinds.
  Streaming (S1) then prepares the Ecotopes of regions it
  plans ahead, and a World prepares the union of its Ecotopes' slots
  without baking a shared slot twice.
- **Needs:** I1, C3 (Ecotopes, and each layer offering its slots' `Specimen`s
  from C2).
- **Done when:** preparing a "pine forest floor" Ecotope bakes its trees,
  boulders and logs once each, and the Ecotope then draws its far copies
  as impostors with no bakes while it is on screen.

#### IX: Experiment: lean heavily on impostors

Asked for by the user 2026-11-24, instead of a harsher quality level:
find out how far impostors can carry the scene, so that detail budgets
go to the few copies near the camera.

- Keep distant tree impostors moving with the wind using a vertex offset.

- **Planning step first (with the user).** Before any build work, a
  planning session talks the experiment through in detail with the user
  and the advisor, and writes `docs/decisions/IX-plan.md`. It settles at
  least:
  - **How detail levels and impostors interact** (the user, 2026-11-24).
    Lower mesh levels serve two different purposes that should not be
    tied together: a simply lower-poly game (low-poly meshes used near the
    camera, for speed or for the look), and distance drawing, which may
    lean heavily on impostors. Both must be configurable per game and per
    asset, so the plan designs a clear API that describes and sets them:
    which mesh levels exist and when each is used near the camera,
    where impostors take over for distance, and how the quality setting
    moves each. It replaces or extends today's shared LOD type and
    quality factors (R1), so the plan says what changes there.
  - **Default detail per kind** (superseded the early "level 1 is the
    default for everything", the user, 2026-11-25): each recipe names its
    own `game_level`, and different kinds default differently (see
    "Decided by the user" below).
  - **The question and the measures:** how close impostors can come
    (per asset kind and size) before they look wrong, and what that saves
    in frame time, draw calls, triangles, memory and bake time.
  - **What "looks wrong" means:** parallax, lighting and shadow
    mismatches, the fade from mesh, views from below on slopes (view
    coverage), wind, and how it is judged (side-by-side shots, a
    walk-through, the user's eye).
  - **Variants to try:** impostor distances pulled in per asset; more
    views or larger frames for near impostors; depth or normal-based
    impostor lighting and shadows; impostors for clusters of small
    copies (a patch of stones or a stand of grass as one impostor); fewer
    mesh levels between the near mesh and the impostor.
  - **Scenes and hardware:** which Ecotopes and Worlds, which camera
    paths, and which machines (ties to "Test machines and performance
    budgets" under "For the user").
  - **Bake cost and memory:** the specimen budget's `N` slots per pool
    against atlas memory, and baking ahead per Ecotope (I2).
  - **What would make it the default:** the bar for each result to change
    the shared LOD model and the assets' default levels.
  - **The studio's viewing distance** (added 2026-11-24 from
    [procgena/studio_plan.md](procgena/studio_plan.md)): a per-view LOD
    distance override and level forcing, honoured by entity levels, the
    instanced renderer, plant's shader, fruit's detail check and the
    impostor level, plus a read-back of the level drawn. Milestone ST7b
    waits for it.
  - **Build time as well as frame time** (added 2026-11-24 from
    [docs/decisions/ecotope-gpu.md](docs/decisions/ecotope-gpu.md)): a
    stone's level 0 is about 70% of its CPU build, so a coarser
    `game_level` also shortens loads and edits when level 0 is never
    built.
- **Decided by the user (2026-11-25), ahead of the planning talk:**
  - **The game level (`game_level`) is a setting of the recipe** (named
    by the user 2026-11-25; first called the "near level"). It is a style, and different kinds
    of object may want different ones, so each recipe says which built
    level is the object's game level. Defaults differ by kind: trees
    level 0, stone Medium Low, mushroom and dead wood `HIGH`. It
    is more than the level drawn nearest the camera: it is
    the shape the rest of the game uses, so physics colliders, picking,
    CPU queries and impostor bakes all read it, and coarser levels exist
    only for drawing at a distance.
  - **The distance chain is not part of the recipe** (the user,
    2026-11-25): a recipe says what the thing's shape and style are, not
    how far away it is drawn. For now one default distance chain, from
    the game level out to the impostor, is worked out and used,
    scaled by the quality level; how a Bevy game hooks in to change it
    comes later.
  - **A game cannot override a recipe's game level** (the user,
    2026-11-25); a game that wants a different look uses different
    recipes.
  - **The chain is `game_level` → a lower mesh level (if there is one)
    → impostor** (the user, 2026-11-25). The ribbon-like far forms are
    dropped in favour of impostors: `FarForm::Strips`,
    `BillboardLeaves`, `Card` and `FlatCapRibbon`, and the levels that
    use them in tree, dead wood and mushroom. Grass's
    `GroundMaterial` is not a ribbon form and stays for now (see the
    plant open item in the planning talk).
    Settled further by the user the same day:
    - **At most one lower mesh level** (revisit if needed), and every
      asset kind has one: mushrooms and small dead wood pass through
      their simple geometry too, just quickly, since the switch is by
      size on screen. The switches are based on size on screen alone,
      with the same thresholds for every kind; no kind has its own
      switching rule.
    - **The recipe carries only its `game_level` detail.** The lower
      mesh level is derived from it by a default rule, not listed in
      the recipe.
    - **One table, not many:** the shared LOD type shrinks from up to 8
      levels to these three steps.
  - **Levels switch by size on screen, not by metres.** Thresholds are
    in on-screen size, so copy size, field of view and resolution are
    handled together; the quality level moves the thresholds. This
    replaces size-scaled metre distances in the shared LOD type.
  - **Impostors are baked from the game level**, not
    always from level 0, so the fade from mesh to impostor keeps the same
    detail and level 0 need not be built for a game that never draws it.
  - **A cluster is just a specimen** (the user, 2026-11-25). There is no
    separate cluster concept for drawing: a specimen may be one object
    or a cluster of them, and it gets one impostor either way. Follow-up:
    add cluster specimens to stone entries.
  - **Impostors for clusters are expected to be the biggest win** (a
    patch of stones, a ring of mushrooms, a stand of grass as one
    impostor). Follow-up: give more objects clusters of their own (trees,
    stones and others), so cluster impostors have more to work on.
  - **The rest of the planning talk, settled 2026-11-25 (the user):**
    - **Unit:** size on screen is a copy's largest dimension (its
      bounding-sphere diameter, so fallen logs don't switch early) as a
      fraction of the screen's height, so the chain is the same at any
      resolution. Good enough to build on; follow-up: revisit the unit
      after the experiment.
    - **Impostor frames are baked once per recipe**, sized for the
      largest on-screen size any quality level can show (at
      `Quality::Low`, where the impostor takes over soonest), with
      mipmaps so higher quality levels sample a smaller copy. A quality
      change never rebakes, and an impostor is never shown larger than
      its frame. The experiment reports the memory cost against a
      High-sized bake.
    - **Build answers (2026-11-25):** terrain's chunk table moves into
      `procgena_terrain` as its own type; `procgena_specimen` levels
      drop their metre distances too; cull stays (about 3 px); the
      proposed default thresholds are the starting point; stone keeps
      its six resolutions with Medium Low as the default `game_level`;
      new types land beside the old and the last asset step deletes the
      old. Details: `docs/decisions/IX-plan.md`.
    - **The conversion is one churn window**, after the current wave
      lands, with no compatibility layer: the three-step `Lod` and a
      default chain in the engine-free core first, then stone, then
      dead wood, mushroom, tree and fruit, then the renderers and the
      studio. The impostor experiment runs on the new model. Stone
      cluster specimens are a separate follow-up after it.
    - **Physics is deferred.** Colliders reading `game_level` are not
      built now.
    - **The studio** shows `game_level` by default, except Flora recipes,
      which are always viewed at full resolution. ST7b's viewing
      distance becomes previewing the chain: pretend a distance, force
      the lower mesh or the impostor, and read back which is drawn and
      why.
    - **Impostors bake while loading**, cached on disk by the recipe's
      content hash plus the impostor settings. The studio runs a
      low-priority background task that pre-bakes the impostors of every
      recipe. Shipping pre-baked impostors with a game is a later option.
    - **Grass is deferred**: it keeps its own thinning and far ground
      colour for now.
    - **Machine:** this Mac only, since there is no low-end machine.
      Follow-up: a performance pass on other machines later.
    - **Impostors cast no shadows and carry normals**, so their lighting
      matches the mesh. Shadows and tree sway are later variants. The
      experiment goes stones first, then dead wood and mushrooms, trees
      last, judged by a blind side-by-side on the oak and maple forest,
      the pine floor and one walk through a Valheim-scale World. The bar
      for a new default (no visible difference, at least 20% less frame
      time) is the coordinator's proposal, not yet confirmed by the user.
- **Needs:** I1 and fruit's impostors (I1b's fruit steps D1, D2) for the
  build; the planning step can start any time.
- **Done when:** the plan is agreed with the user, the variants are
  built behind settings and measured on the agreed scenes and machines,
  and the results and the user's decision on defaults are recorded in
  the plan.
- **Build status (plan and API in
  [docs/decisions/IX-plan.md](docs/decisions/IX-plan.md); each step's
  "As built" section there has the details):**
  - **Steps 0–3 done:** `procgena_core::chain` (`Step`, `Lod<D>`,
    `LowerDetail`, `DistanceChain`, `ViewScale`, `ChainError`) and
    `procgena_impostor_bevy::frame_size_for`; `game_level` on stone (default
    Medium Low), tree and fruit (trees level 0), mushroom and dead wood
    (default `HIGH`), each with one lower mesh; single pieces, layers,
    GPU pools and fruit clusters drawn game level → lower mesh → impostor
    by size on screen, impostors baked from the game level, with no
    impostor shadows. The old metre table (`Lod`, `LodLevel`, `LevelForm`,
    `LodError`, the ribbon `FarForm`s, `ImpostorLevel`,
    `procgena_specimen::Level::start`) and the ribbon, billboard, flat-cap
    and `STRIP` forms are deleted; terrain's chunk table is
    `procgena_terrain::ChunkLevels`. Left: a headless screenshot check of
    mushrooms across the chain, and cluster specimens inside mushroom
    layers.
  - **Step 4, renderer done:** the instanced renderer takes each slot's
    chain and stepped parts, with per-view bands from each view's field
    of view.
  - **Step 4, left:** the disk cache keyed by the bake
    key; the studio's low-priority background pre-bake; ST7b's chain
    preview. The ED worker's gate that bakes only impostors that can be
    on screen was deferred by the user (2026-11-25); see the follow-up
    below.
  - **Step 5:** the experiment, including the memory cost of Low-sized
    impostor frames against High-sized ones. [I3](#i3-one-shared-impostor-baker)'s
    measurements cover draw times and looks for five recipes.
  - **Other TODOs:** the comment pass for Steps 1–2 (item 21);
    IX2 (the quality-independent impostor switch, later).
- **Follow-up (from IX Step 2, 2026-11-25): real bounds for stones.**
  Done 2026-11-25: a rock's size on screen is now its game-level mesh's
  bounding-box diagonal, measured on the CPU for single rocks
  (`Stone::bounding_diameter`) and by a GPU pass for pooled rocks
  (`GpuStoneStatus::bounding_diameter`, handed back to the pool's copies).
  On the recipes it is 1.04–1.43 times the mesh's widest span (it was
  1.5–4.5 times). The pool still culls with a fixed radius.
- **Follow-up TODO (deferred from IX Step 4 by the user, 2026-11-25):
  bake only impostors that can be on screen.** A farthest-view-distance
  resource beside `LodQuality` (default unlimited; the studio sets it from
  its orbit limits), and a shared gate assets ask before requesting a
  bake, so a viewer whose camera stays close (the studio's 40 m Ecotope
  bakes 10 tree and 7 stone impostors it can never show) skips them.
  Partial work, not merged: branch `claude/project-thread-r7ngjq` (core
  resource, gate and `BakeAhead` marker; stone, dead wood and mushroom
  wired; trees, fruit and the studio's limit not done). Design and what
  was settled: `docs/decisions/IX-plan.md`, Step 4. It will need
  rebasing onto the Step 4 renderer change.

#### I3: One shared impostor baker

Asked for by the user 2026-12-17, to replace the three bakers that the
Bevy assets, Flora and Studio had. The design and its eight steps
are in [the impostor plan](docs/decisions/impostor-plan.md). The drawing
chain and its distances stay as they are.

- **Covers:** a new engine-free crate, `procgena_impostor`; every
  asset and Studio moved over to it; the three old bakers deleted; lighting
  that makes impostors as bright as their meshes; and everything that
  doesn't need Bevy moved into that standalone crate, with a thin Bevy
  layer, `procgena_impostor_bevy`, beside it.
- **Needs:** IX Steps 1–4. Step 5, Flora's move, also needs the asset
  library's [AL2](#asset-library-track).
- **Done when:** one baker serves Flora, stone, dead wood, mushrooms and
  Studio, each move has met the plan's limits against the figures below,
  no other code makes impostor textures, every recipe measured has a median
  brightness between 0.95 and 1.05, and the standalone crate has no Bevy in
  it.
- **Put off until the user decides:** impostors nearer the camera. They
  were the reason for this work (the user, 2026-12-16), and the plan's
  "Put off" section says what they need first.
- **Status (2026-12-18): all eight steps are done, but step 5 is undone
  for Flora and step 6 is undone: the user judged the trees' shared-baker
  impostors to look worse, so Flora's trees and Studio are back on their
  own bakers. Two follow-ups at
  the end of this block remain: the Douglas fir's needles, which wait for
  the user's decision, and a timing run on a quiet machine.**
  Step 1 built the `impostor_compare` example in
  `procgena_biome_bevy`, which measures how an impostor looks beside its
  mesh, and with `--time` what each costs the GPU. Stones, dead wood and
  mushrooms finish their bakes on the GPU with the new crate, and the
  disk cache stores every mip level. Bake keys cover the bake shaders
  (the impostor crate's, the finisher's and each asset's), what dead
  wood's leaf card files hold rather than where they are, and the
  textures each asset paints. In a timing run on a busy machine, crowded
  scenes cost the same as before, but sparse ones measured 2–5 ms slower
  while other builds were running. Step 4 found most of the fly agaric's
  and the fir's causes, listed under the faults below. The new crate finishes a half-size
  material texture, keeps the averaged length of normals, and reads the
  material back in the surface shader. It also has the light calculation
  for a texel whose surfaces face different ways, which gives Bevy's
  lighting where they all face one way. `procgena_impostor_bevy` bakes, saves
  and draws the material texture for a bake whose settings ask for one
  (`BakeSettings::with_material`), from each part's `BakeOutput::Material`
  copy; stones, dead wood and mushrooms ask for one. It stores
  averaged normals unless a bake asks for unit ones, and lights every
  impostor with the light calculation through Bevy's lights, shadows and
  fog (`shaders/lit.wesl`). Stones, dead wood and mushrooms use both now,
  and so does the deprecated tree crate, with default settings and no
  tuning. Flora's trees use the light calculation with their own
  baker's atlases, which have no material texture and unit-length
  normals. With each lit by its own material, the median
  brightness against the mesh at sizes 0.04, 0.18 and 0.5 is 1.00, 1.00
  and 1.00 for the boulder, 1.06, 1.00 and 0.98 for the limb, and 1.03,
  1.01 and 1.00 for the agaric; no outline or area figure moved. In a
  trial with matched materials the oak came within 0.03 of its mesh at
  every size, and the fir stayed 5–7% dark, from side views of its
  needles.
  Step 5 built a way for a caller to draw an impostor's first level and
  have the new crate frame, fill and shrink it (`Impostors::request_drawn`,
  `FirstLevelsToDraw`), with coverage averaged in the smaller levels
  (`LevelCoverage::Averaged`), and the light calculation now averages
  Bevy's ambient reflection over the surfaces' angles to the viewer.
  Flora's trees used it for a time, and the user judged them to look
  worse (2026-12-18), so Flora bakes, filters and measures its trees'
  impostors with its own shaders again, in memory, with no key or disk
  cache. Nothing calls `request_drawn` now.
  Step 6 is undone: Studio bakes and filters its impostors with its own
  code again, 25 views of 64 texels in its own atlas, after the user
  judged its biome previews on the shared format to look worse and draw
  slower (2026-12-18). On the shared format, Studio's
  `impostor_pictures` test had measured the oak at 1.03 of its mesh's
  brightness and 1.04 of its area, against 0.89 and 1.35 on Studio's
  own baker, and the boulder at 1.01 and 1.01 against 1.01 and 1.05.
  Step 7 is done: the view directions, card placement, the depth search
  and the saved-file format have moved into the engine-free
  `procgena_impostor`, and the Bevy layer is `procgena_impostor_bevy`.
  The shaders are each one WESL source that Bevy loads and Studio can
  link; the format (`procgena_impostor::saved`) writes and reads a whole
  impostor's files without Bevy, and the Bevy crate keeps only the
  folders, the background tasks and the `Image`s. Saved impostors are now KTX2 only, with Zstd, and by
  default BC7, with depth as BC4 in a file of its own and none in the
  normal file. Loaded again, all five subjects stay within the plan's
  limits of their fresh bakes at 0.04, 0.18 and 0.5; the closest are the
  fallen limb's `edge_95` at 0.04 (4.74 to 5.00, limit 5.24) and the
  Douglas fir's at 0.18 (6.24 to 6.52, limit 6.87). A 2048-texel
  impostor loaded from disk takes 14.0 MB without its material texture,
  against 44.7 MB for a fresh bake. Compressing one takes several seconds
  on one background thread. A fresh bake still keeps depth in the normal
  atlas's alpha, so its GPU memory is unchanged.
- **What step 1 found:** today's impostors save GPU time only for trees
  that are small on screen. At larger sizes, and for the stone, dead wood
  and mushroom tested at every size timed, the lower mesh is faster. Each
  impostor pixel costs much more than a mesh pixel, and the cost grows with
  the area covered. So today's impostor can't simply be moved closer.
- **GPU time**, in ms, for the same number of overlapping copies drawn as
  game mesh / lower mesh / impostor, with the fastest in bold. Size is the
  share of screen height, and an empty frame's time is taken off. Apple M1
  Max, 2560×1440, 4× multisampling, no shadows, best of two runs. Times
  above 1 ms agreed within 6% between the runs:

  | Subject | 0.04 (1,024 copies) | 0.08 (1,024) | 0.18 (420) | 0.5 (50) |
  |---|---|---|---|---|
  | English oak | 101 / 36 / **15** | 275 / 60 / **56** | 100 / **40** / 93 | 23 / **11** / 64 |
  | Douglas fir | 49 / 19 / **12** | 66 / **26** / 44 | 44 / **22** / 74 | 14 / **7.4** / 51 |
  | Lichen boulder | 6.9 / **3.4** / 8.1 | 11 / **6.5** / 33 | 6.6 / **3.4** / 67 | 0.9 / **0.3** / 44 |
  | Fallen limb | 3.1 / **0.5** / 12 | 6.3 / **1.4** / 50 | 5.6 / **1.3** / 101 | 1.4 / **0.3** / 76 |
  | Fly agaric | 1.4 / **0.5** / 3.8 | 2.4 / **1.3** / 20 | 2.0 / **1.2** / 77 | 0.5 / **0.3** / 62 |

  Nothing below 0.04, where the chain switches to impostors today, has been
  timed. One specimen's impostor textures take 13.5 MiB for a tree and
  42.7 MiB for the others.
- **Look**, as the median of twelve views against the game mesh. 1.00 is a
  match for brightness and for covered area:

  | Subject | Brightness at 0.04 | at 0.18 | at 0.5 | Area at 0.04 | at 0.18 | at 0.5 |
  |---|---|---|---|---|---|---|
  | English oak | 1.20 | 1.08 | 1.09 | 0.96 | 1.07 | 1.08 |
  | Douglas fir | 0.80 | 0.88 | 0.85 | 0.82 | 1.09 | 1.04 |
  | Lichen boulder | 1.01 | 1.01 | 1.01 | 0.97 | 0.99 | 1.00 |
  | Fallen limb | 1.34 | 1.15 | 1.14 | 0.70 | 0.88 | 0.90 |
  | Fly agaric | 1.07 | 1.08 | 1.07 | 0.97 | 0.98 | 0.99 |

- **Every size and measure**, for judging each move, is in
  [docs/decisions/impostor](docs/decisions/impostor/README.md).
- **Faults found and not fixed.** Step 4 is for the brightness ones. No step
  covers the others yet:
  - **Bake keys miss shared shader modules.** Each key covers the impostor
    crate's bake and finishing shaders, each asset's own bake shaders, the
    linked shaders that generate the asset on the GPU (stone, mushroom
    and dead wood), and a per-crate
    `IMPOSTOR_REVISION` raised by hand when CPU code changes the result.
    It doesn't cover the modules the bake shaders import (such as the
    shared dither and triplanar code) or Bevy's, so a change there doesn't
    re-bake. The finisher's list of shaders (`FINISHER_SHADERS`) is kept
    by hand beside the code that builds them. Keys are made from
    the settings and seed only, so a placed copy and one built on its own
    share a bake, except for stone: a pool's rock is meshed by the pool's
    own GPU path and hashes its settings with the pool's stretch jitter, so
    it never shares a key with the same rock built on its own.
  - **Every tree impostor is as rough and as reflective as every other.**
    Flora's impostors have no material texture, so the shader uses
    roughness 0.9 and reflectance 0.5 for all of them. The fir's needles
    are about 0.48 rough, which is the fir's biggest fault, making it
    12–15% too dark.
  - **The oak is too bright**, most of all when small. Flora's impostors
    make the averaged normal full length again, which throws away how much
    the normals under a pixel disagree, so the light calculation can't
    spread their light.
  - **A tree's bark back faces** reach its impostor textures.
  - **Tree impostors are never saved**: Flora bakes them in memory each
    run, so the viewers and `impostor_compare --cache` bake every tree
    afresh.
  - **The light calculation leaves out a few of Bevy's lighting
    features**: textures projected by lights, a point or spot light's
    radius (each lights impostors as a point), the atmosphere's dimming of
    sunlight, and a tinted reflectance. No scene in procgena uses them
    today. It also costs about 230 shader operations per light, against
    about 80 for Bevy's.
  - **The fir with the sun behind it** is 10–40% darker than its mesh, more
    when small. Cause not found.
  - **The fir's impostor gets darker in sunlight when small.** Lit by the
    sun alone, its median brightness falls from 0.128 at 0.18 to 0.118 at
    0.04 while its colour and material stay the same at every level. The
    light calculation treats the normals under a texel as spread evenly
    around their average. Under a small fir texel they form two groups:
    most lie near the average, and 5–18% point nearly the opposite way.
    The opposite group catches a bright rim of sunlight on the mesh that
    the calculation mostly loses. The error depends on the sun: 16–33%
    too dark with the sun 45–75° high, and up to 17% too bright at 15°,
    so no fixed correction helps. Two fixes wait for the user's decision.
    One stores the average of the facing needles and of the grazing ones
    separately: a texture more per impostor and twice the work per
    light, recovering about half the loss with a high sun. The other
    changes Flora's needle shading so needles facing away from the
    viewer don't shine, which changes the mesh's look as well. The
    figures are in the lighting worker's notes, `impostor_brightness/fir_sun/NOTES.md`.
    They were measured on the shared baker's averaged normals, which
    Flora's own baker doesn't keep, so they need measuring again before
    either fix is chosen.
  - **Ambient light on smooth, dark surfaces strays when spread.** The
    light calculation averages Bevy's ambient reflection over the cosines
    to the viewer as an even interval, which strays up to 15% from the
    average over the cone for a dark surface 0.5 rough. It stays within 4%
    at the fir's roughness.
  - **The fir's mesh gets about 15% brighter when small**, through its leaf
    texture's smaller mip levels. The impostor doesn't follow it. Flora's
    bake reads that texture without the mesh's anisotropic filtering. Read
    with the mesh's own sampler, the fir's impostor covered 11–12% less
    area at every size and the oak's 4% less at 0.04, which misses the
    plan's limits by more, so the bake keeps its own sampler.
  - **The fir loses area when small.** Flora's small mip levels aren't the
    cause: the ones used at these sizes hold 2–8% more leaf than full size.
  - **The limb loses area when small**, because twigs thinner than a texel
    average below the 0.5 cut-off in the smaller mip levels. Parallax adds
    5–8%.
  - **Studio's canopy tiles** are lit as if in full sun.
  - **Naga's Metal output can't multiply some vectors by a matrix.** In a
    WESL struct, a three-component vector followed by a scalar is written
    as a packed vector, which Metal won't multiply by a matrix. The surface
    shader keeps its scalars ahead of its vectors to avoid it (the user,
    2026-12-17), and a test builds it into a Metal pipeline. Fixing Naga
    would mean a patched copy for Bevy as well.
- **Follow-up (waits for the user's decision, 2026-12-18): the Douglas
  fir's needles.** The fir's impostor is still 11–25% darker than its
  mesh, so it misses the "Done when" brightness range. Under a small
  texel its needles face two opposite ways, which the light calculation's
  even spread can't hold (the fault "The fir's impostor gets darker in
  sunlight when small" above has the figures). One of two fixes:
  - Store the average of the facing needles and of the grazing ones
    separately: a texture more per impostor and twice the work per light,
    recovering about half the loss with a high sun.
  - Change Flora's needle shading so needles facing away from the viewer
    don't shine, which changes the mesh's look as well.
- **Follow-up: a timing run on a quiet machine.** In one run on a busy
  machine, tree impostors drew about twice as slowly as in step 1. Run
  `impostor_compare --time` with nothing else working, and find how much
  of the cost is the three-view blend with the depth search, and how much
  the light calculation. The user put performance off until then
  (2026-12-17).
- **Follow-up (asked for by the user, 2026-12-18): find out why the
  shared baker failed for trees and Studio.** The user judged Flora's
  trees and Studio's biome previews on the shared baker to look much
  worse and draw slower, and both went back to their own bakers. The
  measures said the opposite: against the mesh, `impostor_compare` had
  the oak at 0.98–1.02 of its brightness on the shared baker against
  1.08–1.20 on Flora's, and Studio's `impostor_pictures` had the oak at
  1.03 and 1.04 of its brightness and area against 0.89 and 1.35. So the
  medians miss what the user saw. To do:
  - Draw both bakers side by side at the same sizes and views, the trees
    in a placed scene as well as alone, and have the user point at what
    looks wrong (blur, blotches, outline, colour, flicker between views
    or levels).
  - Find the measures that catch it, such as detail lost inside the
    outline, contrast, or change between frames, and add them to
    `impostor_compare` so a change like this can't pass on medians alone.
  - Time both bakers' drawing on a quiet machine, in Studio's biome
    preview and in `impostor_compare --time`, and split the cost between
    the three-view blend with the depth search and the light
    calculation.
  - Look first at what the shared bake changed for trees: averaged
    coverage and normals in the smaller levels, the material texture,
    4 samples per texel in Studio, Studio's averaged card lighting, and
    the canopy tiles built from the new format's top view.
  - Done when the cause is known and written here, and the user has
    decided whether trees and Studio go back to the shared baker with a
    fix or keep their own.

#### IX2: Impostors that ignore the quality level (later)

Asked for by the user 2026-11-25, as a later milestone, not part of the
IX build. If impostors are good enough, they should look great at every
quality level, so the quality level should not move where they take
over.

- **The idea:** IX's experiment finds the closest point X where an
  impostor still looks right. Inside X a mesh is needed at every quality
  level; beyond X the impostor looks right at every quality level. So
  the impostor switch is fixed at X for all of them, and the quality
  level moves only the lower-mesh switch and the cull point (and perhaps
  cluster impostors later). The bake is then sized for X alone, which
  removes the extra image memory of IX's bake sized for
  `Quality::Low`.
- **Covers:** experiments that find X per scene (and check whether one
  X holds for every kind), quality scaling taken off `impostor_below`,
  the bake size following X, and frame time on Low measured against
  IX's results.
- **Risk:** Low loses its biggest lever, pulling impostors closer. If Low
  is then too slow, an opt-in "Low pulls impostors in" setting can
  come back.
- **Needs:** IX built and measured. IX's `DistanceChain` applies quality
  scaling per threshold and sizes frames from a threshold, so this is a
  small change.
- **Done when:** X is measured on IX's scenes, the user has judged the
  impostors at every quality level, and the decision is recorded in
  `docs/decisions/IX-plan.md`.

#### FF: The far field, drawn to the horizon (later)

**Studio Biome and Ecotope previews.** Both draw point placements with
LODlets, at four quality settings. Biomes can still draw them as full
meshes, a reduced mesh when available, then 25-view cards. Next, compare the
two and delete the older one. Also open: shadows beyond the refined window,
and frame times for dense regions. Dense cover has its own mesh allocation, 25-view cards and
top-down coverage tiles. Biomes use the Terrain viewer’s GPU
field, refinement worker, resident meshes and joins. They refine toward
1 m sampling even at region scale and keep the finest visible detail
within Terrain’s separate triangle and cache budgets. Ecotope changes
reuse the terrain. The
[Studio benchmarks](procgena/README.md#measure-full-region-biome-placement-and-drawing)
measure placement, atlas bytes and draw time separately.
[Scene checks](procgena/README.md#check-placed-assets-on-a-saved-biome)
exercise every level on a saved project. Point placements are cached by
the level-1 chunk (`ChunkKey`, 128 m) that owns them, and a Biome scene
indexes its instances by owning chunk: each chunk's run in every
specimen's instance buffer, whether the survey shows all the chunk owns,
and conservative bounds. Nothing reads the index yet: chunk culling and
far-field aggregation remain open. Tuning crossover sizes and
measuring dense point placements on other adapters remain open.
Low-angle tile views, raised canopy geometry and horizon streaming
remain open.

Decided by the user 2026-11-25; the design is in ARCHITECTURE
("Impostors and far-field hierarchy"). Far tints, canopy layers and
grouped impostors are cover rendering products: they never change
Biome ground paint, material queries or placement, and a vegetation
edit invalidates only them (A11). The target is the horizon. Beyond the
specimen impostors, copies are drawn per grid tile, each level baked
from the one below it: an impostor made of impostors.

- **Chain beyond IX:** tile impostors on a grid lined up with terrain
  chunks (128 m tiles merging four at a time), baked from the specimen
  impostors of every copy in the tile; then a canopy height, colour and
  normal layer per large tile; then the terrain chunk's far colour and
  height out to the horizon.
- **Decided:**
  - the unit is a grid tile, not an Ecotope;
  - each level bakes from the level below;
  - switching is by size on screen;
  - no shadows at all this far out (darkening under canopy is baked into
    the terrain);
  - normals are carried.
- **Steps (proposed):**
  1. **FF0, measure:** add a far-view option to the Ecotope editor
     (queued after IX by the user): extend the Ecotope's far distance
     with many chunks, or one very large patch. Use it to count copies,
     frame time and memory at distance, judge the look of many far
     impostors, and pick tile sizes and switch points.
  2. **FF1, tile impostors:** GPU bake of a tile from its copies'
     impostors, a few mostly low views per tile, a quadtree of tile
     sizes, a cache keyed by the placing content and the tile.
  3. **FF2, canopy layer:** a top-down height, colour and normal image
     per large tile, drawn as a raised surface with skirts.
  4. **FF3, into the terrain:** fold the canopy into the terrain's far
     colour and height out to the horizon.
- **Deferred:** when a tile re-bakes (edits, seasons), likely a hook for
  the game.
- **Needs:** IX done (an impostor for every kind), and FF0's numbers.
- **Done when (proposed):** forest on a Valheim-scale World draws to the
  horizon through tile impostors, the canopy layer and the terrain's far
  colour, with no visible pop at the switches, and frame time and memory
  are measured against FF0's numbers.

The next three milestones come from profiling the studio's Ecotope tab
(2026-11-24, [docs/decisions/ecotope-gpu.md](docs/decisions/ecotope-gpu.md)).
The goal is settled: GPU placement, masks and building for every layer.
The profile sets the order. In the pine forest floor, placing copies costs
under 20 ms of CPU. Building stones is about 94% of the CPU work, and the
first view stalls on shader pipeline compiles. Edits re-place everything,
and lose cached stones.

#### ED: Ecotope draw speed

Real work in its own right, next to the GPU milestones, not instead of
them. Split by the user (2026-11-24): its stone-cache fix and "re-place
only from the edited layer down" were built first; the rest follows.

- **Covers:**
  - Edits re-place only from the edited layer down, keeping each
    layer's prepared shapes by settings and seed.
  - Specimen caches survive a layer redraw. Today stone's prune drops all
    7 cached stones on an edit to the pines.
  - Dead wood is built once per variant, not once per copy (built
    2026-11-24: the Ecotope's logs draw through `DeadwoodPlacedParams`).
  - The render pipelines an Ecotope needs are warmed up when one opens.
    macOS compiles them synchronously, which stalls frames (with warm
    caches the stalls are 0.3–1.6 s, mostly first compiles). Add a warm-up API that
    games can run behind a loading screen.
    It should cover Bevy's own first-frame setup too: a terrain load
    stalls 0.5–1.6 s in its first seconds, before any terrain is drawn
    (buffers, bind groups and prepass specialisation, 2026-11-26).
  - In the studio, impostors are baked only when they could be on screen:
    moved to IX's follow-up TODO "bake only impostors that can be on
    screen" (deferred by the user, 2026-11-25).
- **Needs:** C3a. Its cache and dead wood parts touch only the asset
  Bevy crates. Its re-placing, warm-up and bake parts edit
  `procgena_biome_bevy` and the studio, so they wait for plant P2 and
  ST1.
- **Done when:** on a quiet machine, a mushroom-only edit shows in under
  0.3 s, an edit to the top layer rebuilds no unchanged specimen, and a
  second open of an Ecotope in the same session has no frame over 100 ms.

#### R3a: Stone GPU building in the Ecotope

Ecotope stone classes use a shared `StonePool`. Each pool builds the
surface and its lower level on the GPU and supplies game geometry to
the impostor bake. Consumers can request the game surface through
`PoolDefinitions::game_surface`. Compare settling, footprints, seams,
pool replacement during a bake and oversized requests across both meshers.

#### GP: GPU placement and masks

The Ecotope placement and coverage kernels generate candidates, apply
masks, choose slots and transforms and enforce exclusions. Studio survey
grids and labels use GPU samples. External callbacks can supply terrain
and mask values for batched probes. Verify quantised slope thresholds,
cross-boundary exclusions, sparse readbacks and streaming throughput.

- **Needs:**
  - C3 for Ecotope layer order and exclusions;
  - C2 and R2;
  - plant P3 and P4 (in R3), so that grass joins the same mask chain;
  - D2 (decided).
- **Done when:**
  - The pine forest floor, with grass, is placed on the GPU chunk by
    chunk.
  - Positions, slots and exclusion decisions match independent fixtures
    across chunk build orders. Measure readback traffic per layer.
  - It stays within D2's budget of 2 ms per chunk on an integrated GPU.
- **Decided by the user 2026-12-21:**
  - The GPU's placement is the authority. Queries, physics and export read
    asynchronous snapshots of placed chunks; nothing places on the CPU.
  - Studio may place cover on the sampled blended ground
    ([IB](#ib-implicit-region-blending)) as a preview, without water or
    road rules. Placement in a World reads the committed TIN.
  - Copies of two Biomes may stand closer than either's spacing where
    their patches meet. Hard footprints still never overlap. Add shared
    spacing if it looks wrong.
- **Order of work**, each stage committed on its own:
  1. The same copies for any request. **Built 2026-12-21** for a Biome on
     its own terrain: ground, patches, transitions and outlines are worked
     out from World-fixed origins, and a test compares a whole area with
     uneven pieces of it bit for bit. Masks and grounds given as closures
     are as repeatable as the closure. Zoomed-out previews are not covered.
  2. Biome patches on the blended ground, shown in Studio. **Built
     2026-12-21** (`BlendedLand`, a Biome's `borders`, and Studio's Biome
     preview with a choice of neighbours). Layers that share a priority
     are settled together across regions, so the margin of a request stays
     bounded.
  3. Every layer of a request in one GPU submission, with one read at the
     end. **Built 2026-12-21.** On a quiet M1 Max, Studio places the solid
     copies of a whole Pine glade in 0.76 s, of a Rock garden in 1.7 s and
     of a Coastal glade in 1.1 s. The 2 ms per chunk on an integrated GPU
     and the readback per layer are still to be measured. A request samples
     the ground of its landform blends once for each blend width, and works
     out each rule's density once. Studio's chunks also share those densities with their neighbours
     (`BlendedLand::with_shared_ground`), in up to about 70 MB on the GPU.
     The nodes of a blend double as each other's probes for landforms if
     those lie 1 to 48 whole nodes away, as they do for the built-in Biomes
     at the default scale. A candidate of a rule that blends takes its
     density from those nodes, so on blended ground only its height and
     slope are sampled: 5 heights instead of 13. Footprints and ties are
     settled on the GPU, so the number of priorities adds no reads. Buffers
     fit the candidates a layer's density leads to expect, and a tile with
     more is placed again.
     Limits that remain:
     - A request waits for the GPU more than once if it has more than 24
       tiles, 48 MiB of working memory or 4096 comparisons between tiles, if
       it reads more than 4 MiB of copies, if its landform blends take
       several steps, or if a tile has to be placed again.
     - Footprints are still settled on the host, one priority after another,
       for masks and grounds given as closures, and for requests whose solid
       copies take more than 128 MiB with their working memory.
     - Blends that need more than 1400 nodes along a side, or 256 MiB in
       all, repeat their samples for every layer and tile. Keeping the
       samples of tiles that cover the same nodes would save up to half of
       that work where several regions meet.
     - Each node of a blend still samples four heights 1/32 m away for its
       slope, about 70% of the heights a blend samples. Slopes worked out
       from the noise itself were tried on 2026-12-23 and dropped: they made
       placement up to 10% faster, but moved some copies and tilted rocks on
       sharp ridges differently.
     - After a lost device, Ecotopes are placed again and new assets are
       generated on the new renderer (`procgena_core_bevy::RenderCompute`),
       but an app doesn't recover fully yet. The render world still keeps
       GPU objects of the old renderer: Flora meshes, stone pools, the
       texture painter, the impostor finishers, and the instanced
       renderer's view buffers and pipelines. An asset build that is running
       when the device is lost can also panic inside wgpu, or fail without
       being started again. Recovery in a running app is untested.
     - Layers that exclude the same footprints share one index of those
       placed before the request. A request's indices take at most 48 MiB
       together. Beyond that, each tile packs its own.
     - wgpu's Metal backend doesn't report work the GPU gave up on.
       Placement notices only when one of its own passes is missing. If the
       pass that works out the ground's heights is, copies can be wrong
       without an error, and on a land that shares ground they stay wrong
       until the square is let go.
     - A blend much narrower than the layer's spacing reach (1/34 at best,
       less extreme for wide cells) can fail with "Spacing halo and terrain
       stencil exceed a placement batch".
     - On a device with 16 MiB bindings, large tiles can fail with hundreds
       of elevation bumps or a million outside footprints.
  4. Cover from several Biomes placed together. **Built 2026-12-21**: every
     pair of the built-in Biomes with cover is tested at a border, and
     Studio's tests can save pictures of one. The borders looked at showed
     no need for shared spacing. In samples 600 m long, one pair of trees
     stood closer than their spacing across regions among 903 pines of pine
     glades, and one among the 388 trees of a pine glade beside a coastal
     glade. No stones did in rock gardens, or beside pine glades. The ground
     colour still changes in small steps along patch edges, as it
     is sampled more coarsely than the plants are placed.
  5. Copies drawn from GPU buffers without a CPU round trip, in Studio and
     then in Bevy.
     - **Studio: built 2026-12-21** for the solid copies of a Biome. A
       region's copies are uploaded once. For each view, the GPU drops those
       outside the window and seats the rest on the ground. For each frame,
       it picks the detail of every copy that is large enough on screen to
       need a choice. Dense cover, flat Ecotope previews and the first quick
       view still list their copies on the CPU. On a quiet M1 Max, showing a
       whole region takes the render thread 1.0 ms for a Pine glade (3.6 ms
       before) and 0.9 ms for a Rock garden (4.8 ms before). Preparing that
       view in the background takes about 17 ms and 11 ms, nearly all of it
       cover. Close-up views gain little. Picking the
       detail there costs the CPU up to 0.4 ms a frame, more than before,
       while whole frames took about as long as before or less.
     - **Still on the CPU in Studio:** the placed solid copies. Placement
       reads them back itself as it places each chunk, and Studio doesn't
       read them again. It uses them to keep cover clear of them, to count
       those in a window and to find the copies of a chunk, and uploads them
       once per region (5.4 MB for a Pine glade, 9.0 MB for a Rock garden).
       Gathering them on the GPU, as `Ecotope::place_on_gpu` does for Bevy,
       would save only that upload, as it reads solid copies back too.
       Studio stays as it is (decided by the user 2026-12-22).
     - **Keeping them on the GPU isn't worth it for Studio** (measured
       2026-12-22, [issue 19](https://github.com/phayes/procgena/issues/19)).
       Cover takes about as long to place clear of a Pine glade's 113,008
       trees as with none. Counting the copies in a window takes the CPU
       0.1 ms, and grouping a region's copies about 2% of the time it takes
       to place them. S1 may still want chunks whose copies stay on the GPU.
     - **Bevy: built 2026-12-22**, before S1 by the user's choice. In
       `procgena_biome`, placement reads flat ground,
       `HeightGrid`s and `MaskLayer`s on the GPU, and `Ecotope::place_on_gpu`
       leaves each layer's copies in a GPU buffer, sorted by entry and
       variant. The shared instanced renderer draws straight from such a
       buffer (`InstancedCopies::Placed`), but never more copies in one Batch
       than fit one storage binding (176 bytes each) or one dispatch (about
       4 million). A layer's mushrooms are one Batch, in which every member of
       a cluster counts as a copy: with 128 MiB bindings, about 54,000
       14-stem clusters fit. A larger Batch isn't drawn, and a warning says
       so. `EcotopeParams` draws Flora, dead wood, mushrooms, plants and, with
       the `gpu` feature, stones from those buffers. Each member of a mushroom
       cluster switches steps by its own size and has its own impostor. The
       plant renderer sorts a layer's plants into its 16 m chunks on the GPU
       (`ClumpCopies::Placed`), again whenever the chunks, masks or
       heightmaps of any cover are uploaded. The CPU learns the ground's
       height under them a few frames later; until then height limits such as
       `PlantInteractor::max_height` work as they do outside every cover.
       Solid layers are still read back once while they are placed, to settle
       their footprints. Drawing doesn't read cover back, except for stones
       without the `gpu` feature: the Ecotope then waits for that read, and
       each stone is an entity. Otherwise cover is read if a game asks for
       the copies (`EcotopeParams::read_copies`), or if a placement is too
       large to keep on the GPU until it is done.
       Dead wood and mushrooms that a layer already drew are not grown again
       when it is placed again.
       Times to place an Ecotope again after its ground changed and hand it
       to the renderers, on an M1 Max (dev build, 40 m areas): in an app that
       draws 30 frames a second, about 38 ms, or one frame. Before the Bevy
       half, a boulder field and mature bracken took as long, but a pine
       forest floor took 1.8 s. These come from single runs on a machine in
       use. With frames drawn back to back with no limit, on a quiet machine
       (medians of three runs): 8 ms for a boulder field (20 ms before),
       0.27 s for mature bracken (2.4 s before) and 0.6 s for a pine forest
       floor, whose slowest frame takes about 90 ms. S1 adds the ground of
       committed TINs and streaming.
     - **Open:** why placing a pine forest floor is slow without a frame
       limit. It then mostly takes 0.6 to 0.9 s, but sometimes 20 to 60 ms,
       and can change from one to the other within a run. At 30 frames a
       second it takes 8 to 21 ms every time.
     - **Open:** the key of a saved impostor holds one fingerprint for all of
       a specimen's textures, in no order. If two of them trade settings
       under their own names, the old impostor is still found.
- **Known limit:** layers with different cell widths sample the patches from
  blocks of different widths, so they can disagree about which region owns
  a sliver far narrower than a millimetre. Each layer stays the same for
  every request, and footprints alone decide overlaps.
- **Gates:** S1.

### Where the tracks meet

#### B1: Biome with Ecotopes

- **2026-12-15:** Studio edits `.biome.yml` recipes and previews one
  complete region with continuous zoom. Solid layers use full-density
  world tiles after an initial sample. Plant cover remains sampled.
  Coverage and landform views share the same camera. Pine glade and Rock garden exercise
  overlapping rules, terrain flags and negotiated landform transitions.
  `Biome::place` samples a world-aligned field, multiplies rule weights
  by the caller's mask and merges all layers for footprint exclusion.
  Authored edge noise and shapes remain open. Cross-region cover is W1.

- **Covers:** the rest of TODO "Biome crate" on top of B0 (Ecotope rules on
  labels, border noise and shapes, recipes with cover) and TODO "Ecotope
  border protocol" (offers, a symmetric agreement, one merged priority
  order), used first between Ecotopes inside one Biome. The Biome as a
  studio kind.
- **Needs:** B0, C3, G2, G4.
- **Done when:** one Biome over one bounded Terrain shows forest thinning
  into meadow along a slope or a river, with masks chained across the blend.

#### W1: World with cover

- **Covers:** the rest of TODO "World crate" on top of W0: seed
  derivation down to Ecotopes, layers and entries, and the second step of the
  Biome border negotiation (the Ecotope protocol across Biome borders).
  The rest of TODO "Specimen budget": a per-pool `N` (at most 256) with
  World overrides by path, rendezvous slot choice and stand subsets.
  Regions already share the specimens of a rule, layer and entry with the
  same keys; pools shared by settings alone are left.
  Seeds chained through the region's Biome down to each layer and entry; the
  Ecotope protocol's merged order as a sort by `priority`. The studio's
  World kind gains cover (TODO "Studio").
- **Needs:** W0, B1, D3 (slot choice).
- **Done when:** a world of several Biomes, built chunk by chunk in two
  different orders, gives the same copies with the same ids and the same
  specimens.

#### S1: Streaming

- **Covers:** TODOs "Streaming" (the shared chunk grid, a loader merging
  requests, a build queue with a per-frame budget and cancellation),
  "Per-layer ranges", "Region plans ahead of view" (with a disk cache),
  "Thinning at a distance" and "Far forest tint". The old open question
  9 (far copies on coarse terrain) is settled by the architecture: a
  drawn copy re-rests on the TIN drawn under it, in the same publication
  step as the terrain change. S1 builds that.
- **Needs:** W1, G6 (chunk grid and terrain streaming), R2 (renderer), I2
  (impostors prepared per Ecotope ahead of view), GP (placement and masks
  on the GPU, chunk by chunk).
- **Can start earlier:** streaming one Biome over one Terrain needs only
  B1, G6, R2 and I2. World-wide region planning lands once W1 does.
  Placement runs on the GPU only, so there is no CPU placement to start on.
- **Done when:** these twelve user stories pass, as tests where they can
  be:
  1. **Far mountain.** "I see impostor trees on a ridge 2 km away, and
     none of the grass, mushrooms or sticks I couldn't make out anyway."
  2. **Same tree up close.** "When I reach the ridge, every tree is the
     one I saw from afar, standing in the same spot."
  3. **No trees in boulders.** "A far tree never stands where a boulder
     appears once I get close."
  4. **Beyond impostors.** "Past the last impostor, forest is still
     there, as a far cover tint over the terrain."
  5. **Teleport or fast flight.** "Coarse things appear first. Nothing
     hitches, and builds for places I've already left are dropped."
  6. **Edits hold at every distance.** "A tree I felled is gone from up
     close, from afar, and after its chunk unloads and loads again."
  7. **Promotion and unloading.** "A tree I promoted turns back into a
     copy when its chunk unloads, and keeps its state."
  8. **No camera.** "My server loads the area around each player for
     gameplay queries, and draws nothing."
  9. **Several viewers.** "Split screen, or several players: what each
     one needs is merged."
  10. **Editor and export.** "Load this rectangle at full detail,
      wherever the camera is."
  11. **Zoom.** "Binoculars pull detail in further away."
  12. **Low-end machines.** "The quality setting shrinks every range
      together."

### Extensibility

#### X1: Edits, interaction, core queries, hooks and mesh entries

- **Covers:** TODOs "Edits", "Shared edits and interaction" (plant's
  brushes and trampling grow into the shared edits and an interactor
  contract; tree reads interactors), "Core queries", "Hook traits per
  level" and mesh entries in Ecotope layers. It also decides where a promoted copy's game state lives once its
  chunk unloads: a new edit kind, or the game's own save data keyed by
  copy address (old open question 10; a part edit such as a harvest
  hides one attached copy for one host copy only). From D3:
  edits stored as integer addresses with `kind` and cell-size checks,
  orphans kept and reported by salt; part paths pinned to `SpecimenId`s,
  with each asset that has parts offering `part()` (tree first, then
  fruit and the mushroom ring); batched `World::resolve_all`.
- **Needs:** C2 (stable ids), R4 (promotion), B1 (labels and coverage
  to query). Hooks for the World level wait for W1.
- **Hooks** follow ARCHITECTURE "Hooks and custom generators": replacing
  a lower-level component, supplying extra inputs, and filtering or
  transforming outputs. Custom cover enters as an Ecotope entry (a mesh
  or a custom generator), never as a replacement placement algorithm;
  `points` and `cover` stay closed.
- **Can split:** edits, interaction and layer-level queries can start
  right after C2 and R4; Biome and World hooks follow their levels.
- **Done when:** these user stories pass:
  1. **World:** "I draw the region map and pick each region's Biome."
     Replace the region graph and the Biome choice.
  2. **Terrain:** "I flatten ground for a village." A height stamp on a
     point of interest.
  3. **Biome:** "Ferns grow only within 5 m of a river." An Ecotope rule
     in code over `Measures::water_distance`.
  4. **Ecotope:** "My fence posts sit at priority 450 and are masked like
     the others." A `mesh:` entry in a `points` layer of its own, under
     its own key.
  5. **Custom asset:** "My hand-made bush is placed, kept out from under
     trees, and can be promoted." A `mesh:` entry with your glTF.
  6. **Gameplay query:** "Click any tree, stone or log to harvest it;
     tell the AI what ground an NPC stands on." A ray cast across the
     placed copies; a point query.
  7. **Placement query:** "Find a flat clearing in forest, at least 10 m
     across and away from roads, and reserve it." A spot search, then a
     reserve edit.
  8. **Persistence:** "A tree I cut down stays cut after a reload." A
     remove edit, saved with the game.
- **Demo slice, later (the user, 2026-11-25, demo request R7):** for the
  demo's chopping, which is deferred, a slice of R4 and X1: promoting the
  tree under the axe, plus Remove and Replace edits for tree copies in
  one Ecotope, kept in session memory. It is approved for when chopping
  comes, not scheduled yet.

### Ground paint

**Removed 2026-11-26 by the user:** "Remove paint entirely. Ground paint
will be decided at the biome layer using labels / segmentation data.
Ground paint at the biome layer will happen independently from placement
and will only depend on label / segmentation." GM0–GM5 (the material
catalogue, ground layers and stacks, chunk weights, ground textures,
Ecotope and Biome ground layers, far tints) and GPU2 are gone from the
code. The terrain, the studio's terrain view and an Ecotope's ground
patch draw flat grey. The design record is
[docs/decisions/ground-materials.md](docs/decisions/ground-materials.md),
now superseded. Far vegetation tints belong to cover rendering (A11).

#### BP: Biome ground paint from labels and segmentation

- **Covers:** what the ground is made of, decided at the Biome layer from
  the terrain's labels and segmentation only, independent of placement
  (the user, 2026-11-26). No dense raster:
  - **Vertex attributes:** each TIN vertex carries soft landform class
    weights only, evaluated from the same label definition placement uses
    (see CT-T stage 2). The wet places (riverbed, pondbed, riverbank,
    shore) are already classes, so there is no wetness attribute. Raw
    continuous shape (convexity, curvature) is a maybe: built without
    it, and added only if Biome rules turn out to need it (the user).
  - **Fragment shader:** adds per-pixel slope from the interpolated
    normal, height bands, aspect and world-space noise breakup, and
    blends the textures.
  - **A coarse class raster (4–8 m)** only for patterns that follow
    neither geometry nor simple fields.
- **Kept for it:** the studio's disconnected "Ground Layers (not drawn
  yet)" Ecotope editor and its data-only model
  (`procgena/src/ecotope/ground_layers.rs`), `terrain/textures.yml` and
  the ground texture assets, and the `procgena_terrain://` texture source
  with the texture download machinery.
- **Not part of it:** far vegetation tints, canopy layers and grouped
  impostors. They are cover rendering products (FF); a renderer may blend
  their colour over the drawn terrain, but they never change the Biome's
  material definition, material queries or placement, and a vegetation
  edit invalidates them, not the paint (A11).
- **Open:** choose the camera-independent scales for shared Biome and
  Ecotope coverage. Appearance evaluates the drawn level. TG's context
  grids are construction and query inputs, separate from paint storage.
- **Needs:** TG's shared rules and CT-T stage 2 (TIN vertex attributes).
- **Status:** unscheduled; to be designed.

### Terrain editing track

Planned with the user 2026-11-24 in
[terrain/edit_cache_plan.md](terrain/edit_cache_plan.md) (all nine
recommendations accepted).

- **Studio update, 2026-12-15.** The GPU terrain preview now shows a
  region from the world graph. **Self** applies live edits across all
  neighbours. A named recipe holds the surrounding land at its saved settings.
  Swells, hills and mountains accept signed heights. Negative swells and
  hills reverse the relief. Negative mountains cut trenches. The optional
  sea-level overlay draws a translucent plane at 0 m, with colour and
  opacity varying by depth. It clips to the shoreline of the current
  surface and includes isolated depressions. Picking and export use the
  underlying terrain.
  The camera, map view and region outlines reuse the resident mesh.
  The [Tags overlay](procgena/README.md#edit-terrain) works in both
  views. Filter changes and hover reuse the resident classifications.
  The inspector edits the active recipe. While dragging and in thumbnails,
  Studio draws the GPU height grid directly. The grid stays visible
  through the base build. New edits cancel unfinished work and reuse
  the region outlines when the seed and extent stay the same.
  Studio selects visible tiles by projected spacing with hysteresis.
  Generation, draw priority and look-ahead start at the viewport centre.
  Clicking the live grid or mesh sets the orbit pivot. The marker follows
  the selected ground point as its tile refines. Fit clears it.
  Moving the camera reorders pending work and lets the active batch
  finish, including when zooming out expands the extent.
  The 200,000 triangle budget includes cross-level joins. Coarsest
  coverage can exceed it. Validated sibling groups replace their
  parent together. Look-ahead uses spare GPU slices and a 256 MiB
  resident mesh cache. The status bar and tile overlay distinguish
  drawn and cached spacing. Export uses the full validated base extent.
  The earlier timings below describe the CPU world streamer.

- **The problem:** today an edit in the studio's Terrain view rebuilds
  the whole world. A cold build of the opening view is about 33 s of CPU
  in release: 23 region plans, 9 region builds, roads in 2 regions and
  86 chunks.
- **The order:** stop wasted work first, then show a provisional
  preview, then a content-keyed stage cache, and a faster road search
  (TE5). Border negotiation per tier (TE4a and TE4b) is parked.
- **The GPU:** it takes the per-point drawing work (the preview), never
  the plans.
- **Worlds no longer need TE1 to TE3.** Since 2026-12-22 `WorldTerrain`
  plans and builds no regions on the CPU
  ([IB](#ib-implicit-region-blending)). What they say about cancelling and
  caching region builds applies only if roads and rivers bring regional
  plans back.
- **Names:** TE (terrain edits), to keep clear of S1 (Streaming).

#### TE1: Stop wasted work

- **Covers:**
  - `WorldTerrain` takes a cancellation flag, checked between region
    stages and chunk rows. A cancelled build is never cached. This meets
    S1's story 5.
  - The stream sets the flag on reset.
  - The studio sends debug changes to materials without making a new
    world.
- **Needs:** G6 (merged).
- **Done when:**
  - after an edit, no thread works on the old world beyond one chunk row;
  - a cancelled world caches nothing and rebuilds bit-identically;
  - a debug-only edit starts no region build.

#### TE2: First picture fast

- **Covers:**
  - A provisional relief-only preview tier (each region's own relief plus
    E, no borders or features), drawn right after an edit and never
    queried.
  - Nearest regions first.
  - While editing, the centre region at full quality and the rest at the
    preview tier.
  - Studio only; the game never shows provisional land near the player.
- **Needs:** TE1.
- **Done when:**
  - a `base.*` edit shows new land in under 1 s in release on an idle
    machine;
  - the centre region reaches full quality waiting on about 7 plans, not
    23.

#### TE3: Content-keyed stage cache

- **Covers:**
  - `ContentHash` for `TerrainOptions`, `ElevationOptions`,
    `RegionGraphOptions` and `Convergence`. The world seed goes into the
    key explicitly, since F2 leaves seeds out.
  - Every `WorldTerrain` cache keyed by what its stage reads, and
    `WorldTerrain::with_source` so the studio keeps the caches across
    edits.
  - Chunk keys in the stream.
  - Only the last one or two versions kept per stage.
- **Needs:** TE2, F2 (done).
- **Done when:**
  - undo and drag-back rebuild nothing, and a ground edit rebuilds
    nothing;
  - a per-field change test shows each stage's key changes whenever its
    output does;
  - cached and cold results are bit-identical;
  - memory per cached entry is measured.

#### TE3b: Chunk reuse by feature footprint

- **Covers:** a chunk key from the relief and agreements it reads plus a
  hash of the features within reach, so only chunks whose ground moved
  are read again.
- **Needs:** TE3.
- **Done when:**
  - a river-width edit re-reads only the chunks along the rivers;
  - for every setting in the plan's probe, the kept chunks are
    bit-identical to fresh reads.
- **Note:** GPU3 (full heights on the GPU, later) would make this
  unnecessary for drawing.

#### TE4a: Relief bands

**Parked (user, 2026-11-25), with TE4b:** a performance improvement, built
only if it turns out to be needed. Until then borders are negotiated
once. Design: [terrain/edit_cache_plan.md](terrain/edit_cache_plan.md),
"Border negotiation per tier". TE4 would be built as two steps; this is
the first. If it is ever unparked, "tier" now means chunk level: CT-T
replaces feature tiers with a highest level per feature type.

- **Covers:**
  - Each relief layer in the recipes gets a band cut: low-band octaves,
    then detail octaves. The cut is a landscape length, so it scales
    with D5.
  - Low-band and detail evaluation paths.
  - A test that detail octaves never change the low band. `fbm`'s
    erosion and `ridged`'s weights already flow only from low octaves to
    high.
  - The rough tier draws the low band.
  - Recipes retuned where their look moves.
- **Needs:** TE3.
- **Done when:**
  - on hills and mountains, rough-tier heights equal the fine relief's
    low-band octaves bit for bit;
  - far chunks read the low band only;
  - the change in each recipe's look is reported.

#### TE4b: Per-tier border negotiation

**Parked (user, 2026-11-25).** See TE4a.

- **Covers:**
  - Rough offers for every planned region: low band and E, plus the river
    and road crossings, which are fixed at rough.
  - Detail offers and agreements for the near regions and their ring
    only. They are negotiated linearly on detail-band samples and pinned
    to zero at corners.
  - Mixed-tier borders get a skirt or a detail fade.
  - River routes stay rough and graph-wide; only carving moves to mid and
    fine.
  - The rough and detail parts of the plan are cached on their own
    (TE3's keys), with the Rough tier keyed on the rough agreement.
  - The tier-independent road-edit savings that were filed here are now
    "Cheaper road edits", under "Later in the track" of the canonical
    ground and roads track.
  - This changes the seam protocol, as the user agreed.
- **Needs:**
  - TE4a;
  - the user's answer to question 10 of the plan (exact low-pass for the
    relief, bounded for carving).
- **Done when:**
  - a region drawn fine beside a rough neighbour, then beside a fine
    one, gives bit-identical heights (load independence);
  - upgrading a region never moves its rough-tier heights;
  - far regions build no detail offers;
  - a `roads.width` edit keeps every rough plan, and a `rivers.width`
    edit keeps the convergence;
  - the seam, crack and feature suites hold at both tiers.

#### TE5: Road planning revamp

**Status (2026-11-25): landed; the user accepted the new road look.**
Measured with `--example road_cost`:

- **Measurements:**
  - Roads took a median of about 1.1 s per region in release, and up to
    2.1 s.
  - About 80% of that was reading heights and grades on the 8 m grid.
    Most of each read is the border blending.
  - The search, its reruns and `level_on_roads` were about 10%.
- **The change:** roads are first outlined on a 16 m grid
  (`road::coarse_routes`). They are then planned at 8 m only within 48 m of
  that outline (`road::refined_routes`).
- **Result:** about 3× faster. At the same machine load the median fell
  from 1210 ms to 384 ms and the maximum from 2809 ms to 1431 ms. The
  seam, feature and shipped suites pass.
- **Left over:**
  - The outline is the coarse route TE7's middle tier draws.
  - The road builder redesign (RB0 onwards, in "Canonical ground and
    roads track") takes over from here, measured against this result.

#### Border-pull cost (unscheduled)

Superseded by [TB](#tb-cheap-borders), which replaced the convergence
fade's pulls and the border pulls with one cheap border field.

#### TE6: River speed

**Status (2026-11-26): done.** Asked for by the user 2026-11-25. Profiled
with `--example river_cost` (stage times, fingerprints of the rivers and
of a block of chunks, and a per-point split) and the macOS Time Profiler.

- **Where river time goes** (mountains, seed 1, release, one thread: a
  cold build of the region at the origin and its 5 neighbours, 20 plans,
  then a 4 × 4 block of chunks read every metre round a river), as shares
  of all CPU time:
  - **The river trace** (`own_rivers`), 18.5%. 95% of it is reading the
    faded relief on the 25 m grid. The downhill walk and the hollow
    escapes are about 0.1%. Each plan is built once and cached, so no
    region is traced more than once.
  - **Hydrology**, 3.6%. Nearly all of it is bent-height reads on the
    25 m grid, plus fitting the valleys.
  - **Carving**, 5.9%, and more than half of that is roads. In the chunks
    read round the river, carving is 9.5% of the read. The border fade
    and pulls are 88%.
  - **Valleys cover little ground.** Only 6% of a hills region's points
    lie within a river's valley reach, and 3.4% on mountains.
- **No river bake.** Decided by the coordinator with the advisor while
  the user was away, 2026-11-26. `H*` stays the analytic carve. A
  per-region grid of height changes would:
  - save at most about a tenth of the chunk reads along rivers;
  - cost a base read per grid point over every valley up front;
  - break exact seams, since each region would read its own grid across
    the border;
  - and leak relief below the grid spacing into river beds.
- **Landed, with bitwise-identical results.** The fingerprints of every
  region's rivers and ponds, and of the chunk block, are unchanged.
  - The trace reads the faded relief once per cell, not twice: once
    for the heights and again for the source ranks.
- **Result**, on one thread, measured with `/usr/bin/time -l` over the
  same run, which holds even under load:
  - mountains: 147.9 G instructions became 132.8 G (−10%), and cycles
    fell 13%;
  - hills: 71.8 G became 66.5 G (−7%), and cycles fell 8%.
  - Wall times were too noisy to report: the load average was about 100.
- **The real per-point cost** was the border fade and pulls, in every
  height read, the trace included; [TB](#tb-cheap-borders) replaced them.

#### TE7: Intermediate terrain detail levels

**Partly superseded by CT-T (the user, 2026-11-26):** the level
selection by size on screen stays as the draw selection, but each drawn
level becomes that level's canonical TIN, and the Rough and Mid feature
tiers give way to a highest level per feature type
([terrain/terrain_lod.md](terrain/terrain_lod.md)).

Asked for by the user 2026-11-25: in the viewer, near ground shows large
triangles, and far ground shown up close looks blurry. More intermediate
coarseness is wanted. The terrain is a function that can be sampled at
any spacing, so any level of detail can be generated; the costs are in
features and paint.

- **Status (2026-11-25):** levels now switch by size on screen
  (`ChunkDetail`, the same rule as IX): level `L` takes over at
  128 m × 2^L, so a cell is at most about 7 px of a 720 px screen (14 of
  1440), at a cost of about 4× the triangles. Measured with the viewer's
  `--measure` (720p, load average about 20): 64 chunks, 0.56 M triangles
  and about 7 ms a frame before; 252 chunks, 2.2 M triangles and 10–13 ms
  after. `--cell-pixels` tries other targets (5 px: 3.9 M triangles;
  4 px: 6 M). Since then: the stream swaps area by area as chunks are
  read (`ChunkSelection::blend`), splitting coarse drawn chunks into
  stand-ins (`ChunkSamples::stand_in`) beside finer ones (60 m/s, 30 m up:
  coarse ground underfoot 55% → 0%); `TerrainPlugin::detailed` makes the
  levels follow the narrowest viewer's field of view; the studio reads 8
  chunks at once; and a `Mid` feature tier draws roads on TE5's coarse
  outline (studio: fine to 512 m, mid to 2 km, rough beyond). Paint
  resolution per level turned out to follow the mesh already (two texels
  per cell). **Left:** faster flight than about 120 m/s (at 200 m/s
  coarse ground is still underfoot about 30% of the time: main-thread
  swap work and reads), measured mid-tier build costs (the progress
  weights are estimates), and geomorphing. Geomorphing is wanted but
  deferred by the user
  (2026-11-25). The plan: each vertex carries its height and normal on the
  next coarser level, and the vertex shader blends the two by distance.
  The blend must finish inside the level's hysteresis band, so a swap
  shows no change, and must be worked out in world space, so
  neighbouring chunks agree.
- **Before** (read from the code): chunk level `L` has 1 m × 2^L cells
  and starts at 64 m × 2^L (`chunk_lod`, now `chunk_levels`), so every
  level starts with a cell about 1/64 of the view distance across,
  roughly 30 px on a 1440 px
  screen at 45°, shrinking to about 15 px before the next level. Features
  have only two tiers: `Rough` (no roads, from `ROUGH_FROM` = level 3,
  about 512 m in the studio) and `Fine`. Ground paint (weights) is a
  fixed number of texels per chunk.
- **To investigate:**
  - switch chunk levels by size on screen, as IX does for assets, aiming
    for a few pixels per cell; measure triangle count and frame time,
    since moving the switches out multiplies the chunks at the finer
    levels;
  - geomorphing between levels so switches don't pop;
  - an intermediate feature tier between `Rough` and `Fine` (for example
    roads on a coarse route, rivers without gully detail), so mid-range
    ground isn't missing features or waiting for the fine build;
  - progressive refinement while loading: coarse, then intermediate,
    then fine, so a far chunk shown up close sharpens in steps.
- **Needs:** TE2 (first picture fast) overlaps on progressive loading;
  TE5 and TE6 make the fine tier cheaper, which reduces how long coarse
  ground is seen up close.
- **Done when:** near and mid-range ground shows no large triangles and
  no blurry close-up ground once loaded, frame time is measured against
  today, and the switches between levels don't pop.

#### TS: Terrain on one worker thread

Decided by the user 2026-11-26: "Rayon come out of the terrain crate
only. No parallelism, but yes a single worker thread. If we cant make
this fast enough on a single worker thread we're not hitting our design
goals."

- **Covers:**
  - `procgena_terrain` has no Rayon and starts no threads: every
    sample, plan and build runs on the calling thread. The `rayon`
    feature and `batch.rs` are gone. (`procgena_stone` keeps Rayon.)
  - `WorldTerrain` keeps the settings of the regions used last, asked of
    its source on the thread that needs them first.
  - `procgena_terrain_bevy` reads every stream's chunks on its one
    `terrain-worker` thread, one read at a time. `TerrainPlugin::with_max_reads`, the viewer's and
    `load_timeline`'s `--reads`, and the studio's 8 reads are gone.
- **Done when:** a cold load is fast enough on that one thread. Until it
  is, speed work targets single-thread cost (TE5, TE6, "Border-pull
  cost"), not parallelism.
- **Status (2026-11-26): built; not yet fast enough.** On one thread, a
  cold `load_timeline` of the default viewer world took 5–7 minutes to
  its first picture before this change (rivers and roads on or off), and
  had not settled after 15.

#### TO: Disabled features cost nothing

Speed-up option 1 in [docs/decisions/terrain-speedup-options.md](docs/decisions/terrain-speedup-options.md),
assigned 2026-11-26 while the user was away.

- **Covers:**
  - Plans skip the river trace grid and hydrology when no river can
    flow, and Mid skips its road grid when no road can start.
  - Crossing samples are taken only when a crossing is wished on that
    edge.
  - Edge profiles built in planning are reused in the build.
  - Plans are lazy: a neighbour builds only the offer for the edge it
    shares.
- **Needs:** TS.
- **Done when:** output is bitwise identical to the featureless recipes
  and the fixtures suites still pass, and the single-thread cost of
  plans before the first picture is measured before and after.
- **Status (2026-11-26):** done. Fingerprints of every built region's
  rivers, ponds, roads, and ground and water every 16 m are bitwise
  identical, with features off and with them switched back on
  (`--example river_cost`, `--features-on`). The terrain suites pass.
  Cold build of the origin region and its 5 neighbours, one thread, whole
  run's instructions:
  - features off: plains 39.3 G → 12.5 G, hills 40.1 G → 12.8 G,
    mountains 85.1 G → 30.1 G (−65 to −68%); the build itself went from
    8–15 s to 0.8–1.2 s, and plans from about 300–500 ms to under 1 ms
    each;
  - features on: −17 to −19%.
  - Mid's `RouteStats` now has zero counts where no road starts.
  - With features off, Mid and Fine add about 0.1 ms per region over
    Rough (the Time Profiler finds `with_tier` in 1 sample of 8,494), so
    the tiers above Rough cost about nothing; nothing more to cut there.

#### TQ: Query path costs

Assigned 2026-11-26 while the user was away, after TB: speed-up option 4
in [docs/decisions/terrain-speedup-options.md](docs/decisions/terrain-speedup-options.md), then the
per-point search for a point's region. Every step keeps the output
bitwise identical.

- **Measured with:** `--example river_cost --chunks 16`, 256 chunks of
  65 × 65 points each read on their own at the fine tier, one thread,
  rivers and roads off. Instructions are for the whole run
  (plains / hills / mountains); fingerprints are unchanged at every step,
  with rivers and roads off and on.
- **Profile after TB:** a chunk read is about 1 µs a point. Noise is
  42–54% of it and E another 10–12%. Finding each point's region is
  38–49%, half of that a sort of 25 nearby sites per point.
- **Status (2026-11-26):**
  - Shared noise work (option 4): octave rotations are worked out once;
    octaves without erosion, ridges and E's height read values only,
    without gradients. 12.10 / 12.41 / 14.89 G → 10.91 / 11.10 /
    12.64 G instructions. The gradient and Hessian are not shared yet;
    the normalisation costs a few multiplies a call and was left.
  - Region search without a sort: the 25 nearby regions are tried
    nearest first, picked one at a time, so most points never order the
    rest. Same order and ties. → 8.60 / 8.81 / 10.34 G.
  - Interior batches skip the region search: when a batch's bounding box
    lies at least 1 cm inside one region's outline (an exact check that no
    side of the outline meets the box), each point takes that region
    wherever it is among the point's candidates. → 4.42 / 4.61 / 6.15 G,
    about −60% in all from TB.
- **Paused (user, 2026-11-26):** the query path may move to the TIN and
  the GPU, so it is to be revamped; the gradient and Hessian sharing was
  not started.

#### TB: Cheap borders

Decided by the user 2026-11-26. The design is in
[terrain/cheap_borders.md](terrain/cheap_borders.md).

- **Covers:**
  - Borders between regions with the same relief do no border work.
  - Every other edge gets one shared height profile, with a cheap
    polynomial blend in a bounded strip. Height is exact on the edge;
    slope may crease.
  - Each sampling tile is classified against borders once, so interior
    tiles skip all border maths.
- **Needs:** TS and TO.
- **Superseded by [IB](#ib-implicit-region-blending) (user,
  2026-12-17).** The A14 direction (conditional edge warp, stitching
  elided between equivalent terrain, Ecotope negotiation per edge) and
  its open equivalence test are replaced: borders come from the region
  sites, every border is warped, and cover blends per point. TB's border
  field stays in the code until IB removes it.
- **Done when:** borders are exact in height, the suites pass with moved
  figures reported, and the cold-load speed-up is measured.
- **Status (2026-11-26):** done.
  - **Built:** one border field per region (`border.rs`) replaces the
    three pull systems. Each active edge has one profile, built in the
    plan from the settings of the regions around it; plans read
    neighbours' settings, never their plans. Same-relief edges do no
    border work. The field's index cells are the tile classification:
    a point in an empty cell reads its own relief after one lookup.
    Rivers are traced on the final ground. Crossing cross-slopes are
    sampled only where a crossing is wished. With it, E's noise went to
    f64 (it stepped by up to about 2 mm every few millimetres).
  - **Measured on one thread** (master 3e8d192 against TB, same
    commands, `load_timeline --rough-from 0`, a setting since refused:
    level 0 always reads every feature): mixed world 2.67 T →
    0.284 T instructions (9.4×), first picture 452.8 → 41.3 s, settled
    662.0 → 79.7 s; mountains 5.50 T without settling in 900 s →
    0.394 T, settled at 110.9 s. Rough per region about 165 → 7.7 ms,
    plans 0.9 → 3.0 ms. `ground_cost`: hills 0.80 → 0.086 T, mountains
    2.25 → 0.120 T.
  - **Moved tests:** slope continuity across borders became exact height
    plus no step 1 cm off the border (`seams`, `world`, `shipped`), as
    the user's crease decision allows; the measures curvature limit at
    borders went 0.01 → 0.02 (0.011 measured), a direct consequence of
    allowed creases; the grove slope test samples every 3 cm (a road
    bank edge 6 cm wide fell between 8 cm samples); the `blend = 1`
    convergence tests became exact terrain-height tests; one ports test
    narrows a side's strip; the mountain-rivers crossing test moved from
    seed 217 to hand-made land (seed 26). TIN `GOLDEN_PLANE` and the
    labels figures are unchanged.
  - **Removed since:** `Convergence::blend`, `blend_weights` and
    `EdgeOptions::roughness`, which had no effect after TB, with their
    `.meta.yml` entries; `BorderTarget::blend` became `regions`. The test
    configurations lost their four blend-only variants.
  - **Smoothed since:** the faint star-shaped slope creases at sharp
    border bends and corners. Each segment's target is now read where
    its line meets the point's perpendicular, carried on past the
    segment's ends, so neighbouring segments agree. Heights on the edge
    and beyond the strip are unchanged (shipped seed 1: nothing above
    1 mm from 20 m past the strip). Costs about 8% more per chunk read
    near borders (29.0 → 31.3 M instructions over 144 chunks of the
    shipped world, 57.1 → 62.5 M at two sharp bends). Close-up, TB then
    now at two bends:
    [terrain/spike/tb_creases_smoothed.png](terrain/spike/tb_creases_smoothed.png).
  - **Follow-up:** much fainter, smaller star creases remain inside the
    fade, from the layer scales, which are still read at each segment's
    nearest point. Reading them at the same place as the targets moves
    `H*` beyond the strip by up to 3 m at sharp bends (shipped seed 1),
    so it needs its own decision. IB removes the segment field, and these
    creases with it.

#### IB: Implicit region blending

Decided by the user 2026-12-17. The design is in
[docs/implicit-region-blending.md](docs/implicit-region-blending.md).
Replaces [TB](#tb-cheap-borders)'s border field on the GPU.

- **Covers:**
  - The World's region lookup from sites alone: owner and border
    distances per point, after a domain warp of the point, with no
    polylines, profiles or corner pins.
  - Height blending per point, with each Terrain recipe's blend width
    (capped at half the lattice spacing). Each distinct recipe is
    evaluated once and the heights are averaged by weight.
  - Every Terrain seed from the World seed; Studio previews in a fixed
    preview World seed.
  - Ecotope cover shared out per point in patches, along borders of its
    own that keep every region in one piece, with each Biome recipe's
    reach and patch size, replacing per-edge cover offers.
  - Removal of the polyline warp, edge profiles, corner agreements,
    selective edge warp and per-edge cover offers.
- **Needs:** nothing new; GPU only.
- **Done when:** heights are continuous across every border and
  junction, with no creases and no flat spot on a border; every region's
  cover follows one connected piece of land; two
  regions have half each on their border wherever no third has a share;
  the fast path is exact for equal neighbours; border
  sampling cost no longer grows with border shape (measured); and the
  old border code is gone.
- **Open:**
  - inclusions, and the cover questions listed under "Still open" in the
    design;
  - plants under water: placement on the blended ground has no water
    rule. To be solved in placement (user, 2026-12-22);
  - cover that climbs mountains: near a border, a lowland Biome's cover
    can grow on its neighbour's steep ground;
  - faster placement: merging the GPU passes of a tile, and preparing
    tiles on the CPU while the GPU works on earlier ones;
  - on an RTX 3050 the rotations of a rock garden's copies differ in
    their last bits from one run to the next. The cause isn't known;
  - a Mac and an RTX 3050 place slightly different copies near borders:
    their counts differ in 3 of 12 rock garden squares, by up to 26
    copies of about 23,400. D6a promises the same result only on one
    platform, so this matters once a World is shared between machines.
- **Decided by the user 2026-12-22,** for generated Worlds:
  - Terrains keep blending by their heights, as built: no contrast
    correction, and no merging of terrains that share a wavelength. The
    design has what was measured (section 4). The ground's borders and
    the 300 m blend stay as they are.
  - Cover has winding borders of its own, which keep every region in one
    piece (section 8 of the design).
  - Rivers and roads are parked. A World draws natural ground, whatever
    its recipes say about them, and their code stays in place, unused by
    Worlds, until [TF](#tf-terrain-features-as-proper-features) takes
    them up. A lone Terrain keeps its rivers and roads.
  - Weighted Worlds move their region sites a little off the lattice, by
    less than would change any region's six neighbours. Pins given as a
    point follow the ground's borders.
  - The CPU height of a World goes with its stored borders, ahead of the
    rest of [TR](#tr-retire-the-cpu-terrain-height).
  - Left out: lists for cells finer than a sample block, since the usual
    chunk levels stop at 6 and levels up to 9 can be sampled; and reading
    region owners back from the GPU, since the host works them out with
    the same formula. Drawing further than that ([FF](#ff-the-far-field-drawn-to-the-horizon-later))
    would need the finer lists.
- **Status (2026-12-22):** design revised (weights as products over
  pairs of sites, candidate sites built per block on the host). The
  terrain stream (`procgena_terrain_bevy`) draws generated Worlds from the
  blended ground, and every region lookup of a World (`region_at`,
  `biome_at`, pins, `large_world`) reads the same borders. Studio's World
  map and its clicks show the regions of the cover. `WorldTerrain` builds no land on the CPU; it
  gives the regions, their outlines and their settings. Stored borders
  remain only for terrains joined by hand (`StitchedWorld`), which carry
  the tests of the parked rivers and roads. Built and tested:
  - the engine-free lookup (`procgena_terrain::lookup`): the regions
    that can matter in an area, their weights at a point, and the warp;
  - a terrain recipe's blend width, `edges.blend`;
  - the blended natural ground on the GPU
    (`Generator::sample_blended`, `sample_blended_area`), one
    evaluation per distinct terrain with weight at a sample;
  - meshes of that ground (`Generator::sample_ground`, `capture`), the
    same bits at chunk levels 0 to 6 whatever order they are built in;
  - `WorldTerrain` as a source for it, and the `blended_world` example,
    which writes shaded images of the default world's blended ground;
  - a search for each block's regions that reaches only as far as the warp
    moves that block, so a stronger warp costs little more, with a setting
    for how fine the wiggles get (`regions.warp.octaves`) and the largest
    shift limited to the length of the wiggles;
  - Studio's Terrain editor, which shows a region and its neighbours on
    the blended ground. It traces borders on the ground itself, separate
    patches included, and `--warp` tries a warp in the Terrain and Biome
    editors;
  - uneven regions in weighted Worlds: a site jitter of at most 0.25
    (`MAX_LATTICE_JITTER`; the limit for six neighbours is 0.268), with
    Biomes still chosen at the unjittered lattice;
  - the cover map (`procgena_terrain::cover_map`), and one winning region
    per spot from it on the GPU (`Generator::sample_cover_area`,
    `sample_cover_points`), used by
    [GP](#gp-gpu-placement-and-masks) stage 2 and Studio's Biome preview.
    That preview shows no rivers or roads until the blended ground has
    them. Placement drops the candidates on other regions' cover before
    it samples the ground (`claim_points`), and its tiles share working
    buffers and region lookups. Letting terrain measures shift the
    borders is not built.
- **What the images showed, and show now:** the first weights had a
  flat shoulder at 50/50, which read as a terraced ribbon along every
  border between regions at very different heights. The weights were
  rebuilt without it (section 3 of the design): such a border is now one
  smooth scarp.
- **Measured 2026-12-22.** The
  [`blended_borders` timing](terrain/crates/procgena_terrain_gpu/tests/performance.rs)
  on Apple M1 Max Metal, optimized test profile: median wall time in ms
  over seven warm runs after two warm-ups, for the ground of 8 × 8
  chunks of the default world with the built-in recipes, seed 1. Host
  is encoding and packing; GPU is submission to completion. The stored
  path, which a World no longer has, also carved and wrote water context,
  of which these recipes have none. Mesh building is outside both.

  | Chunks around a point | Borders wander by | Stored host | Stored GPU | Blended host | Blended GPU |
  |---|---:|---:|---:|---:|---:|
  | Level 0, inside a region | 0 m | 2.3 | 6.8 | 3.3 | 3.3 |
  | | 50 m | 2.2 | 6.2 | 3.1 | 1.6 |
  | | 200 m | 2.1 | 3.6 | 4.2 | 1.6 |
  | Level 0, on a border | 0 m | 1.7 | 2.3 | 4.5 | 1.8 |
  | | 50 m | 1.8 | 5.9 | 5.5 | 1.9 |
  | | 200 m | 1.8 | 3.2 | 5.4 | 2.6 |
  | Level 0, at a junction | 0 m | 2.0 | 3.0 | 3.1 | 1.3 |
  | | 50 m | 2.1 | 7.2 | 3.4 | 1.4 |
  | | 200 m | 2.1 | 4.0 | 4.6 | 1.7 |
  | Level 4, inside a region | 0 m | 33.6 | 27.2 | 8.2 | 3.2 |
  | | 50 m | 33.3 | 63.5 | 8.7 | 3.0 |
  | | 200 m | 33.6 | 35.6 | 10.3 | 3.9 |
  | Level 4, on a border | 0 m | 33.2 | 26.3 | 8.8 | 3.3 |
  | | 50 m | 32.6 | 61.7 | 10.0 | 2.8 |
  | | 200 m | 32.3 | 34.8 | 10.2 | 3.2 |
  | Level 4, at a junction | 0 m | 33.5 | 26.8 | 8.1 | 3.2 |
  | | 50 m | 32.7 | 62.5 | 10.0 | 2.7 |
  | | 200 m | 33.0 | 35.3 | 10.1 | 3.0 |

  The wiggles are 400 m long at 0 and 50 m, and 1,600 m at 200 m. The
  stored GPU times jump about by a factor of two for no known reason, so
  read them loosely. A level 4 batch is 8 km wide, so it takes in borders
  and junctions wherever it stands.

  Host and GPU together, the blend is 5 to 8 times faster at level 4,
  where a batch spans some twenty regions and the stored path samples its
  lattice once for each. At level 0 it runs from 1.6 times slower, on a
  border, to 1.9 times faster. Borders that wander 200 m rather
  than 0 cost the blend up to 1.4 times as much, most of it on the host,
  which searched further for each block's regions; nothing there is
  cached or shared between blocks yet.

  The search has since been narrowed to where the warp sends each block.
  Host and GPU together, median ms (and range) over seven rounds that
  alternate the warps, each the median of seven warm runs, 64 chunks on a
  border:

  | Level | 50 m over 400 m | 1,600 m over 2,400 m | 2,400 m over 2,400 m |
  |---|---:|---:|---:|
  | 0 | 6.9 (6.4–7.6) | 6.5 (6.3–7.4) | 6.7 (6.5–6.8) |
  | 4 | 14.1 (13.0–15.9) | 19.1 (18.0–20.8) | 23.7 (21.0–24.4) |
  | 6 | 17.2 (16.7–19.1) | 52.3 (51.0–53.8) | 74.3 (72.8–76.2) |

  The first has two octaves and the others four. A block at level 6 is
  512 m across, so the strong warps list many more regions there; the 64
  chunks cover a square 32 km wide.

  A whole cold view of the default world (4 km, 528 chunks,
  `load_timeline` in release, median of three after a warm-up) settles
  in 9.1 s, against 9.3 s with stored borders, so sampling is not what
  holds it up: each chunk is meshed and read back on its own. The first
  picture comes at 9.1 s, against 8.6 s.
- **Smoothness, measured 2026-12-21** on 4 km squares of the default
  world, seeds 1 to 4, sampled every 4 m, by a one-off program that was
  not kept, the built-in recipes with their
  noise layers off so that mostly the borders show. At the default blend
  of 300 m the steepest slope is 1.4, against 10.4 with stored borders;
  0.76% of the land is steeper than 45°, against 0.87%; and the slope
  changes by at most 0.05 from one sample to the next, against 5.6. With
  the noise on, 1.9% is steeper than 45°, against 1.2%. The stored path
  widens its strip where two regions' heights lie far apart, and the
  blend does not.
- **Limits of what is built:** a block of samples may list at most 96
  regions, so samples more than 512 m apart (chunk levels above 9, for
  regions 2 km wide) are refused; a blend is at least 1 m wide; a warp
  whose amplitude is more than about half its wavelength can leave patches
  of a region inside its neighbours, and `lookup::outline` traces such a
  region's main border only.
- **Next:** remove the stored borders and the settings only they read. A
  World already ignores `convergence.meeting`, `edges.stiffness`,
  `edges.margin` and `regions.min_edge`.

#### TR: Retire the CPU terrain height

Decided by the user 2026-12-17: the CPU terrain height evaluation is
deprecated and will be removed. The GPU WESL evaluation is the only
`H*`.

- **Covers:** removing the CPU height path in `procgena_terrain` (relief,
  border field, convergence, carving as height, and the `Terrain` height
  and query paths built on them), and moving the tests that rely on it to
  the GPU or retiring them.
- **Meanwhile:** no new terrain work targets the CPU height or is checked
  against it. [IB](#ib-implicit-region-blending) is GPU only.
- **The goal is all terrain work on the GPU** (user, 2026-12-17): height,
  classification, features, river tracing and hydrology, road routing
  and region planning. Their CPU versions are removed as each moves, and
  no CPU reference is kept. The CPU keeps only settings validation,
  orchestration and scheduling, and reads results back for queries.
- **Order:** the height goes first, here. Road and river routing and
  region planning read the GPU field once they move; until then they
  stay off by default ([TF](#tf-terrain-features-as-proper-features)) and
  get their own milestones when that work is scheduled.
- **Status (2026-12-22):** the CPU height of a whole World is gone, as
  part of [IB](#ib-implicit-region-blending). A lone Terrain and
  `StitchedWorld` still have theirs; removing those is not started.

#### GPU1: Relief preview on the GPU

- **Covers:**
  - TE2's preview tier as a compute shader: relief noise, the integer
    hash and E.
  - TE2's CPU path is its twin.
  - Since 2026-11-26 the relief shader is the first piece of CT6's GPU
    `H*`: write it with CT6's split `i32` lattice addressing, so the
    preview folds into the GPU TIN pipeline.
  - Parity: heights within a few millimetres, discrete decisions
    quantised, seams exact within one path, skirts between paths.
- **Needs:** TE2.
- **Done when:**
  - CPU/GPU parity tests pass;
  - a `base.*` edit previews the whole view in milliseconds (measured).

#### GPU2: Ground weights on the GPU

**Removed 2026-11-26 by the user,** with the rest of ground paint (see
"Ground paint"). Paint returns as BP, from TIN vertex attributes and the
fragment shader. When it does, take normals from the TIN's own faces
(averaged at vertices) rather than reading `H*` four more times per
vertex.

### Canonical ground and roads track

Asked for by the user 2026-11-25: implement
[docs/procgena-road-builder-redesign.md](docs/procgena-road-builder-redesign.md)
(RB) and
[docs/procgena-canonical-tin-design.md](docs/procgena-canonical-tin-design.md)
(CT). Both were reviewed against the code the same day. Each ends with
a review section: the road plan's is section 17, the TIN plan's is
section 21. ARCHITECTURE.md describes the design ("Terrain: from
procedural target to canonical ground"), and
[docs/procgena-mopmesh-terrain-plan.md](docs/procgena-mopmesh-terrain-plan.md)
the GPU construction with Pecania and its proposed work packages.

- **The goal.** Roads about 10× faster end to end than TE5's result
  (about 384 ms median per 2 km region, release), at comparable quality.
  Then a canonical, feature-constrained ground mesh in place of regular
  height chunks.
- **The order.** First the road wins that need no new representation
  (RB0–RB3). These are not gated, and they replace TE5's "left over".
  Then gate D6. Then the numeric profile and canonical mesh (CT0 onwards)
  and the canonical road network (RB4 onwards). They meet at CT4 (roads
  in the ground). GPU `H*` and Pecania construction (CT6–CT8) run
  alongside from the start (2026-11-26); research such as RB7 comes last.
- **GPU-only terrain generation** (2026-12-15). The GPU evaluates
  `H*` and builds terrain meshes with Pecania. Since 2026-12-17 all
  terrain work is moving to the GPU, planning included, with no CPU test
  reference ([TR](#tr-retire-the-cpu-terrain-height)). An unsupported profile can use compatible
  committed data or report unavailable ground. CT9 gates canonical use.
- **Off the spine.** S1 (streaming) does not wait for CT. Whether S1's
  World-wide streaming should stream canonical TIN chunks instead of
  height chunks is a question for the user (see "For the user").

#### D6 (gate): Canonical ground decisions

Opened 2026-11-25 by the two plans' reviews and decided with the user
that day; D6a, D6b and D6d were amended by the user on 2026-11-26 with
the new architecture
([reconciliation](docs/coordination/architecture-reconciliation-2026-11-26.md)
A01–A07). The decisions now in force:

- **D6a, reproducibility (amended 2026-12-15).** Keep a deterministic
  CPU test reference, stable world and content identity, and
  canonical serialization. Same-platform deterministic identity is the
  baseline; cross-platform and CPU/GPU equivalence are not assumed. GPU
  `H*` and topology construction are first-class paths, under a
  qualified, versioned floating-point profile (source arithmetic,
  predicates, topology ordering, boundary bytes, failure policy). A
  wholesale fixed-point `H*` rewrite is not a prerequisite; exact
  arithmetic is used where one operation needs it. An unqualified
  backend never silently changes canonical content.
- **D6b, canonical hierarchical ground (amended 2026-11-26).** The TIN
  is the realized ground at every chunk level; `H*` is only the target
  its construction samples. A placement layer reads its fixed canonical
  placement level; visual copies re-rest on the TIN currently drawn;
  physics uses level 0. Each finer level is built from its prescribed
  committed parent by progressive refinement; scheduling and the camera
  cannot change content, and an unfinished mesh never decides
  placement. Feature semantics and keep-off vectors come from their own
  plans.
- **D6c, constraints (kept).** Chunk borders at each level are
  constraints; region borders are not required edges. Feature breaklines
  are constraints where their edge level requires them. Same-level edge
  contracts are exact; parent and child need not nest.
- **D6d, units and coordinates (superseded 2026-11-26).** Metres
  throughout. Canonical vertices are chunk-local `f32`, with
  deterministic origins and vertical anchors where needed; CPU world
  positions are `f64`; chunk keys and other discrete identities are
  integers. Shader noise uses signed `i32` lattice cells plus `f32`
  fractions within a validated extent. The new encoding is versioned.
  This supersedes the integer centimetres (`Cm`, `CmHeight`,
  `SamePlatformV2`) chosen earlier on 2026-11-26, which had superseded
  millimetres; CT0–CT2 and CT-A were built on centimetres and stay as
  the legacy CPU reference until the float profile replaces them.

History: on 2026-11-25 D6b put spots, masks, slope and labels on `H*`
and only collision and near rest heights on the TIN, and D6d chose
integer millimetres. CT0 uses spade 2.15 as the triangulator and the
core `ContentHasher` for hashes, in a `tin` module of
`procgena_terrain`.

#### RB0: Road baseline and benchmark corpus

- **Covers:** road plan Stage 0. Extend `--example road_cost` into a
  repeatable baseline: time per stage (grades, field, search, retries,
  alignment), expanded states, peak memory, and the road quality measures
  of section 14 under one evaluator, over a fixed corpus (flat, hills,
  mountains, passes, rivers, crowded switchbacks). It covers every World
  scale class.
- **Needs:** nothing (TE5 landed).
- **Done when:** two runs on a quiet machine give the same quality
  numbers and timings within a stated noise band, and the corpus is
  checked in.
- **Status: done 2026-11-25.** `road_cost --corpus --scale --stats`,
  `RouteStats` (`Terrain::road_stats`) and `road_quality`; the corpus is
  the shipped recipes × seeds 1–3 × 3 regions, recorded in
  [terrain/roads_baseline.md](terrain/roads_baseline.md). It found that
  route searches are about 6% of the fine tier at 2 km: ground sampling
  and carving dominate. The larger classes are not in the recorded
  corpus yet (`--scale` runs them).

#### RB1: Cheap search wins

- **Covers:** road plan Stage 2: cached step costs, turn successor lists,
  search buffers reused across retries (generation stamps instead of
  fresh 17-heading arrays), and join levels cached per network cell in
  place of `level_on_roads`' linear scan.
- **Needs:** RB0.
- **Done when:** RB0's corpus shows the gain, routes change only where
  ties are broken differently (each such test reported), and the seam,
  feature and shipped suites pass.
- **Status: done 2026-11-25, re-aimed by RB0.** Parallel ground and
  grade sampling (grid, grades, levels, banks, tier difference), compact
  generation-stamped search state, the turn table built once, and join
  levels looked up once per start. Corpus: fine tier median 360 → 72 ms,
  max 963 → 145 ms, peak search memory 44.6 → 6.4 MB, routes identical.
  Cached step costs were left out: the search is no longer the
  bottleneck.

#### RB2: Shared reverse cost field

- **Covers:** road plan Stages 3–4. An incremental reverse multi-source
  field per region over the same step costs (turn-free, every network cell
  a source, entering steps discounted) replaces `network_distance`. It is
  updated by decreases as roads commit. Candidate extraction straight from
  the field, heading-aware A* with the field as heuristic only when the
  candidate fails, a Weighted A* sweep, and the `Mid` tier's outline from
  the extracted candidates.
- **Needs:** RB1.
- **Done when:** the incremental field equals a full recompute on every
  corpus case, the cost and quality trade-off of each weight is reported,
  and failures are bounded and reported (no silent spin).
- **Status: deferred 2026-11-25** (user, after RB0). Searches take about
  14 ms of a 72 ms fine tier at 2 km. Revisit when `road_cost --scale
  large` or `real_life` shows the search dominating. RB4 no longer waits
  on it.

#### RB3: Linear-time vertical alignment

- **Covers:** road plan Stage 5: `grade_limited`'s 40-step bisection
  replaced by the closed-form tolerance (prefix and suffix extrema), then
  one band pass.
- **Needs:** nothing. It touches `grade_limited` only, so it can run
  beside RB1.
- **Done when:** randomized tests agree with the bisection within its
  last interval, and the existing level tests hold.
- **Status: done 2026-11-25.** `least_gap` in `road/level.rs`; agrees
  with bisection on more than 8,000 random roads (levels within 0.1 mm).

#### CT0: Numeric profile and canonical mesh types

- **Covers:** TIN milestone 1, and road plan Stage 1's shared encoding:
  the numeric profile from D6a and D6d, canonical vertex, triangle and
  constraint types, planar predicates (`robust` or the chosen
  triangulator's), canonical serialization and stage hashes, and
  deterministic sampling of `H*` on canonical probe addresses.
- **Needs:** D6. New dependencies (a CDT crate, a hash such as BLAKE3,
  maybe `libm`) go through the coordinator, with options and download
  counts for the user.
- **Done when:** exact plane tests pass, golden hashes are fixed, and
  probe samples hash the same across thread counts (and across platforms
  if D6a chose cross-platform).

#### CT1: Chunk edge contracts and chunk triangulation

- **Covers:** TIN milestone 2: chunk edge and corner contracts on lattice
  addresses, one shared intersection resolver, and constrained
  triangulation of a level-0 chunk against its locked contracts (plus
  region patches if D6c keeps them).
- **Needs:** CT0.
- **Done when:** adjacent chunks built alone, in any order, share their
  edges exactly, and randomized request orders give identical hashes.

#### CT2: Adaptive refinement

- **Covers:** TIN milestone 3: error-driven insertion with a stable
  priority order, budgets and reported unmet tolerances, and the
  tolerance profiles of section 7.
- **Needs:** CT1.
- **Done when:** height and gradient error and the triangle counts per
  terrain class are measured against today's regular chunks at equal
  error, and topology is stable under reordered probes.
- **Status (CT0–CT2): done 2026-11-25**, in `procgena_terrain::tin`
  (spade 2.15 as the triangulator; hashes from the core
  `ContentHasher`). Each chunk samples its ground on the 1 m lattice
  (since CT-A only where the ground needs it; CT2 read every point). It
  then splits the worst triangle at its worst sample (Garland–Heckbert
  over the samples, exact integer tests), so there are no per-probe
  samples to reorder. Edge contracts are pure functions of
  the edge and `H*`, and chunks built alone in any order share their
  edges (`tests/tin.rs`). A plane chunk's hash is pinned.
  `--example tin_cost` (seed 1, 16 chunks, 0.5 m tolerance), against the
  regular mesh's 8,192 triangles, as built in CT2 (for today's figures
  see CT-A):

  | Recipe | Triangles | Error between samples, p95 / max | Build per chunk |
  |---|---|---|---|
  | plains | 27 | 0.10 / 0.31 m | 2.4 ms |
  | rolling hills | 66 | 0.33 / 0.54 m | 2.5 ms |
  | mountains | 657 | 0.38 / 0.79 m (grid 1.04 m) | 6.1 ms |

  Gradient error, per-domain tolerance profiles and
  `ChunkSource::lines_within` were built in CT3; the contract cache in
  CT-A.

#### CT3: Rivers, ponds and stamps in the ground

- **Covers:** TIN milestone 4: river thalwegs, beds, banks and shores,
  pond shores and terrain stamps as constraints, and the composed surface
  `H*`'s feature evaluators.
- **Needs:** CT2. It shares the river and carve files with TE6, so they
  agree on order.
- **Done when:** every mandatory constraint is present as edges, the
  feature suites' river checks pass on the TIN, and intersections are
  resolved by the shared resolver.
- **Status: done 2026-11-25.**
  - **Banks (decided by the user, 2026-11-25):** a tolerance band, not a
    bank-top line. The ground has no crease at a bank top, so banks are
    the ground within `TinTolerance::water_band` (5 m) of the water's
    edge, which follows the water tolerance.
  - **Lines:** `ChunkSource::lines_within` (a Terrain lists a crossing
    piece once). Rivers' lowest lines, water's edges (the
    outline of all water together: capsule edges, arcs at bends and
    ends, sampled to a 5 cm chord) and pond shores are kept edges
    (`src/tin/water.rs`).
  - **Resolver:** one resolver in exact `i128` centimetres
    (`src/tin/resolve.rs`). It cuts lines at chunk edges (edge
    contracts carry the crossings), and where they cross each other.
    A kept line is also sampled every metre along its length and split
    where it misses the ground.
  - **Tolerance:** `TinTolerance` has `general` and `water` domain
    tolerances (`water` is 0.10 m, slope 0.03, 4 m edges, 5 m beyond
    the water), with slope error in refinement.
  - **Stamps:** none exist in the terrain yet, so there are none in the
    mesh.
  - **Tests:** with no features, meshes are bit-identical to CT2's.
    `tests/tin.rs` covers a line through a chunk corner, a line along an
    edge, lines crossing on an edge, tributaries ending 1 cm from their
    trunk, a crossing 1 cm from an edge sample (1 mm before the cm
    change), and a river ending in a
    pond on a corner, each built in shuffled orders. On a world it
    checks that the bed stays below the water.
  - **`tin_cost --along-river`** (seed 1, 16 chunks; error between
    samples near water, p95 / max, against the 1 m grid):

    | Recipe | Triangles | Near water | Grid near water |
    |---|---|---|---|
    | plains | 408 | 50 / 187 mm | 51 / 172 mm |
    | rolling hills | 447 | 67 / 239 mm | 91 / 271 mm |
    | mountains | 1,405 | 84 / 377 mm | 122 / 485 mm |

  - **Open-land slope (decided by the user, 2026-11-25): off.**
    `GENERAL` checks slope only within the water band. Checking open
    land at §7's 0.05 (`tin_cost --gradient 0.05`) takes rolling hills
    from 66 to 2,923 triangles per chunk and mountains from 657 to
    6,569. Placement, labels and shading read the exact ground, so they
    don't need it.

#### CT-A: Adaptive TIN sampling

- **Covers:** building canonical chunks from far fewer `H*` reads, so TIN
  chunks are cheap enough to build widely (one day out to placement
  range, D6b option a); the allowed error as a setting, for low-poly
  terrain.
- **Needs:** CT3.
- **Status: built 2026-11-26** (`src/tin/sampling.rs`). A chunk's inside
  is sampled coarse to fine on the 1 m lattice: 32 m cells are cut in
  four while they bend more than 0.2 of the open-land tolerance (or the
  cell they came from bent more than 4× that), down to 2 m cells; every
  metre within reach of water (band + 1 m) and roads (half width +
  40 m). Edge contracts still read every metre, unchanged, and hand their
  samples to the inside. Samples standing for coarse cells are held 0.4
  of the tolerance tighter. Not a proven bound: `H*` has creases a few
  metres long that hide 5–17× what smooth ground would
  (`--example tin_detail`), so a little more can slip between samples.
- **The setting:** `TinTolerance` gains `sampling` (`Adaptive` or
  `EveryMetre`) and named levels. One tolerance serves a whole world, so
  edges match: `WorldTerrainOptions::tin`, which a World gives as
  `BlendSource::mesh_tolerance()` and a Terrain as
  `ChunkSource::tin_tolerance()` (so physics and non-Bevy users build with
  it too), set in a World recipe as `ground_mesh` (a `level` and an
  optional open-land `error`, in `world.meta.yml`). The river and pond
  band keeps 0.10 m at every level. **Default `GENERAL`, chosen by the
  coordinator 2026-11-26 while the user was away, for the user's
  review.** The viewer takes `--tin-level <name>` and `--tin-error <m>`.
- **The curve** (`tin_cost`, 4 seeds × 8 × 8 chunks of the shipped
  recipes and the fixtures; reads per chunk; open-land error on
  independent half-metre probes, p95 / max in mm; "over" counts 1 m
  lattice points beyond the level's own tolerance, worst excess in mm).
  Dense reads were 4,485 before CT-A; edges handing on their samples
  gives 4,229.

  | Level (open land, max edge) | Recipe | Reads | Triangles | p95 / max | Over (worst) |
  |---|---|---|---|---|---|
  | `DENSE` (0.5 m, 32 m, every metre) | plains | 4,229 | 25 | 109 / 359 | 0 |
  | | rolling hills | 4,229 | 65 | 326 / 644 | 0 |
  | | mountains | 4,229 | 673 | 383 / 1,124 | 0 |
  | `GENERAL` (0.5 m, 32 m) | plains | 354 | 24 | 112 / 359 | 0 |
  | | rolling hills | 2,393 | 102 | 243 / 644 | 1 (19) |
  | | rolling hills (fixture) | 1,762 | 81 | 243 / 612 | 17 (131) |
  | | mountains | 3,945 | 678 | 381 / 1,124 | 2 (37) |
  | `LOW_POLY` (1 m, 64 m) | plains | 310 | 6 | 245 / 772 | 0 |
  | | rolling hills | 1,082 | 45 | 440 / 1,375 | 95 (271) |
  | | mountains | 3,606 | 296 | 696 / 1,594 | 19 (148) |
  | `VERY_LOW_POLY` (3 m, 64 m) | plains | 309 | 6 | 245 / 773 | 0 |
  | | rolling hills | 399 | 8 | 1,268 / 2,996 | 0 |
  | | mountains | 2,310 | 99 | 1,521 / 3,854 | 16 (474) |

  Along rivers (fixtures, 4 × 4 chunks) every level keeps the water
  band's error as `DENSE` has it (p95 77–80 mm), and `GENERAL` reads
  1,449 (plains) to 3,478 (mountains). Roads (`--along-road`) read near
  dense around the road, with no lattice point over. Chunk build time,
  fastest of 5 under a load average of 40–100, so only indicative:
  plains 23 ms dense against 7 ms `GENERAL`; rolling hills 12 against
  11 ms; mountains 42 against 69 ms (noise). Four edge contracts (260
  reads) take 0.4 ms, about 1.5 µs a read, so outside plains the build's
  other work (lines, triangulation, scoring) weighs as much as the reads.
- **Contract cache:** `ContractCache` with `build_chunk_with` builds each
  edge contract once for the chunks either side (a plain map behind a
  mutex; two tasks asking for one new edge may both build it). Over an
  8 × 8 block of the shipped recipes (seed 1) reads per chunk fall from
  356 to 242 (plains), 2,334 to 2,220 (rolling hills) and 3,634 to 3,520
  (mountains). The tolerance's hash is part of each chunk's hash.
- **Streaming:** the stream shares one `ContractCache` (cleared when it
  starts over, trimmed to the drawn chunks' edges), and a TIN chunk reads
  the regular 65 × 65 samples for its water only where a river or pond
  reaches it. Fixed on the way: the stream's sources passed to the TIN
  didn't list their feature lines, so streamed TIN chunks had no river
  lines.
- **Left:** shading normals still read `H*` four times a vertex; the
  bend limit scales with the level, so low-poly mountains still read
  most of the lattice; quiet-machine timing.

#### RB4: Canonical road network and alignments

- **Covers:** road plan Stage 6: `RoadNetwork` with stable seed-derived
  ids, line-and-arc horizontal alignments with minimum radius per class,
  vertical profiles from RB3, explicit junction events, river crossings
  as linked node pairs (see below), and canonical hashing.
- **Bridges are not road work** (decided by the user 2026-11-25). Where a
  road crosses a river, the road network ends in two linked nodes, one
  on each bank, like a pair of points of interest: position, height,
  heading, width and road class at each end. The road's alignment and
  profile stop at the nodes. A later pass fills the gap (a bridge, or
  anything else); the road builder plans no deck, span or structure.
- **Needs:** RB1, RB3, D6 (encodings). (RB2 was a need until it was
  deferred on 2026-11-25.)
- **Done when:** network hashes are stable across runs and thread counts,
  and grade and curvature limits hold on the fitted alignment.
- **Status: done 2026-11-25.** `Terrain::road_network()` (`src/road/`
  `network.rs`, `align.rs`, `assemble.rs`); minimum radius
  `RoadOptions::min_radius` (12 m); bends that can't reach it are kept
  and recorded as `PoiKind::SharpBend`; roads stop 6 m from rivers and
  ponds at linked `RiverBank` nodes; the ground is carved from the
  fitted network. Network hashes match on 1, 3 and 8 threads and without
  `rayon`. Corpus (load average about 10, so times are not comparable to
  the quiet baseline): 117/117 ports, 22 sharp bends, 11 crossings,
  routing median 84 ms. **Left as shortcuts:** a crossing whose gap
  would reach a road's end is skipped and the road fills the river (one
  case in the corpus, mountains 3/2); no clearance above the water; the
  fitted line may stray up to 4 m from the routed cells, which can bring
  it slightly inside the border clearance; the route search doesn't see
  ponds (only the gap finder does). **Still to do:** rerun the corpus
  timing on a quiet machine before comparing it with
  `terrain/roads_baseline.md`; handle a gap at a road's end by moving
  the end (or the hub) instead of filling the river; a close look by the
  user at arc radii and bank gaps, and at seed 1's junction right at a
  river bend.

#### RB5: Cross-sections and earthworks

- **Covers:** road plan Stage 7: cross-sections with daylight lines,
  cut and fill volumes, and junction footprints. Earthworks end at a
  crossing's nodes; no bridge structures (see RB4).
- **Needs:** RB4.
- **Done when:** swept footprints are valid on the corpus, and between a
  crossing's two nodes the river channel and banks are left untouched.
- **Status: done 2026-11-26.** Decided with the user: the ground is carved
  from the cross-sections; new `RoadOptions` `shoulder` (1 m), `crossfall`
  (2.5%), `cut_slope` (1:1) and `fill_slope` (1:1.5); crown only, no
  banking on curves; a slope that can't meet the ground within reach ends
  in a retaining wall (tagged and counted). `Terrain::road_earthworks()`
  gives each station's section and daylight, cut and fill volumes, junction
  footprints and breaklines (centre, carriageway and shoulder edges, wall
  starts, crests, toes) for CT4; `Terrain::height_before_roads()` the
  ground they meet. Corpus (`road_cost --corpus --stats`): 311 segments,
  no self-crossing footprints or breaklines, 66 junctions, 1,261 walled
  station sides (about 1%). Between crossing banks the crossing road
  changes nothing; another road's gully fade moves 5 of 275 samples by at
  most 0.04 mm. **Shortcuts:** junction footprints are convex hulls, and
  overlapping roads compose by "first planned wins" rather than one
  designed junction surface; road levels are still planned against the
  ground before rivers; shoulders don't widen the routing corridor's
  clearance. Details in
  [docs/coordination/rb5-plan.md](docs/coordination/rb5-plan.md).

#### CT4: Roads in the ground

- **Covers:** TIN milestone 5 and road plan Stage 8: road breaklines in
  the chunk contracts and triangulation, junction perimeters, and
  validation of the realized surface.
- **Needs:** CT3, RB5.
- **Done when:** independently realized chunks are watertight across
  roads, grade, crossfall and width hold on the final mesh, and feature
  hashes do not depend on chunk order.

#### CT5: Products and streaming

- **Covers:** TIN milestone 6: the chunk spatial index and `GroundSurface`
  queries per D6b, render meshes and LODs, collision and height textures,
  and `procgena_terrain_bevy` streaming TIN chunks (stand-ins and
  provisional Rough and Mid tiers kept). Ground paint keeps its
  chunk-space textures. **Partly superseded by CT-T (the user,
  2026-11-26):** canonical TIN at every chunk level replaces level-0-only
  TIN chunks with regular far levels and provisional tiers; the products
  carry over per level.
- **Needs:** CT4.
- **Done when:** mixed-level seams have no cracks, query throughput is
  measured against today's analytic reads, and camera and LOD never
  change a canonical hash.
- **Status (CT5a, 2026-11-25): products and opt-in streaming built on
  today's TIN chunks**, ahead of CT3 and CT4; nothing assumes vertices on
  the 1 m lattice. In `procgena_terrain::tin`:
  - **Queries:** `TinIndex` (an 8 × 8 bin grid per chunk; exact
    centimetre tests; a point on a shared edge goes to the first triangle
    in canonical order), and `GroundSurface` with a batched form on
    `ResidentTins`, which answers only from loaded chunks and never reads
    `H*`.
  - **Render mesh:** `TinChunk::render_mesh` in `ChunkMesh`'s frame, so
    `TerrainMaterial` is unchanged. Shading normals come
    from `H*` 1 m either side of each vertex, as regular chunks take
    theirs.
  - **Seams:** sides that meet a regular chunk get a vertex every metre,
    and `fit_neighbour` puts the regular chunk's border on the TIN's edge,
    so mixed seams share every vertex exactly. Skirts stay only as a
    provisional cover.
  - **Collision:** `TinCollider`, the canonical triangles in the chunk's
    frame, ready for one trimesh collider per chunk (R8).
  - **Streaming:** `TerrainStream::tin` (off by default; the viewer's
    `--tin`; the tolerance is the world's since CT-A) draws Fine level-0
    chunks from their TIN; Rough and Mid stay
    regular with stand-ins. The stream's `CanonicalGround` holds the
    loaded chunks for queries. The viewer also gained a wireframe (`T`,
    `--wireframe`).
  - **Tests:** `tests/tin_products.rs` and the stream tests in
    `procgena_terrain_bevy` (hashes unchanged by camera, levels and
    quality; exact shared vertices on every TIN seam).
  - **Measured** (load average 25–90, so times are rough):
    - **Queries** (`--example tin_query`, 4 × 4 chunks): a TIN lookup
      takes 40–250 ns on one thread. `H*` takes 2.3–10 µs a point, or
      0.4–2 µs batched on every thread.
    - **Viewer** (`--measure`, rolling hills, 600 m view): level 0 drops
      from 557,056 to 11,832 triangles (64 chunks, skirts and split sides
      included), and the whole view from 1.19 M to 0.64 M. Frame times,
      12 ms regular against 21 ms TIN, came from separate runs under that
      load and say nothing yet.

  **Left:**
  - water from CT3's shores (TIN chunks take their water from a second
    regular sampling for now, only where a river or pond reaches them);
  - cheaper shading normals: done (interior vertices in `34e10a7`,
    border normals carried in the edge contracts by CT-T stage 5);
  - **follow-up for when features come back, TIN on the first read:** a
    finest chunk read at an earlier tier could build its TIN at once where
    the fine tier changes nothing. A settings-only fact, "this region's
    later tiers add nothing" (no road, no river source of its own, and no
    river flowing in from a neighbour), would answer that before any tier
    is built;
  - hard normals on breaklines once CT3 or CT4 add breakline kinds;
  - TIN LODs and height textures;
  - canonical chunks prefetched for a gameplay radius (today they follow
    the camera);
  - frame times on a quiet machine;
  - deciding whether TIN streaming becomes the default (not before CT3,
    CT4 and a measure of mixed tiers).
- Expose one terrain collision product per chunk to game clients.

#### CT-T: Every chunk level is a canonical TIN level

Decided by the user, 2026-11-26: "this is fantastic and is the new
design." The TIN is the ground and `H*` is only the generator the TINs
sample; this revises D6b. The design is in
[terrain/terrain_lod.md](terrain/terrain_lod.md). It supersedes the
tentative CT-T of earlier the same day (one canonical level 0 out to the
largest place range).

- **Covers, in stages:**
  1. **Canonical TIN at every chunk level.** Level `L` (64 m × 2^L,
     levels 5, 6, 7 and on as needed) samples 1 m × 2^L within the
     world's base tolerance × 2^L, with edge contracts per level. Each
     feature type declares an edge level (the highest keeping its lines
     as TIN edges) and a carve level (the highest sampling its effect on
     the ground), through TF. These replace the Rough, Mid and Fine
     feature tiers, and promotion goes: every drawn chunk is its own
     TIN (decided by the user 2026-11-26). Defaults: roads edges to level 1, carving to 2;
     rivers and ponds edges to 2, carving at all levels. Measured on
     real level builds (`--example tin_levels`): cost per chunk stays
     about flat, 0.3–4.7 ms at level 0 and 0.5–8.4 ms at levels 4–6
     (plains to mountains, one thread).
     **Status:** built for feature-free ground (`3cb431d`; step 0,
     `ChunkSource` by `FeatureLevel`, in `69e9067`). Every level up to
     `MAX_CHUNK_LEVEL` builds canonically, level 0 bit-identical; above
     level 0 no feature line is kept and no water band applies (waits
     for TF). Each level is built on its own from its own probes today.
     **Target (the user, 2026-11-26; A03):** each committed coarser level
     is the prescribed baseline for the next finer one. The child
     inherits the parent's geometry, samples and error information,
     takes its own edge contracts and newly active feature constraints,
     resamples what changed, and refines. The parent stays immutable.
     A child requested directly follows the same prescribed ancestry. The
     child need not keep every parent edge, so this is not nesting and
     not the parent-for-child draw substitution ruled out below. Still to
     decide: the finite root and ancestor policy, clipping, and sample
     reuse keyed by source and feature revision. Today's per-level CPU
     builder stays as the reference and the benchmark baseline.
  2. **Progressive classification (TG).** Use one scale-aware rule
     definition with qualified discrete thresholds. Publish multiple
     tags per face, evaluate at the placement point for eligibility and
     at vertices for Biome paint (BP). Export selected tags and measures
     to finer feature planners. Intermediate construction fields stay
     private to generation.

     For paint (decided by the user 2026-11-26), there is no dense
     segmentation raster. Each TIN vertex carries only the canonical soft
     landform class weights as vertex attributes. The wet places (riverbed,
     pondbed, riverbank, shore) are already classes, so there is no
     wetness attribute (dropped by the user, 2026-11-26). Raw shape
     (convexity, curvature), for gradient effects such as moss in hollows,
     is kept as a maybe: build without it, and add it only if Biome rules
     turn out to need it.
     The fragment shader adds per-pixel
     slope (from the interpolated normal), height bands, aspect and
     world-space noise breakup, and blends the textures. Paint matches
     placement exactly at the vertices; between vertices only the
     interpolation differs. A coarse per-chunk class raster (4–8 m) is
     added only for patterns that follow neither geometry nor simple
     fields. Rules distinguish inherited cliff context from the
     local slope at the requested level.
  3. **Placement per level.** Each Ecotope layer places on one fixed,
     camera-independent placement level. The layer's `placement_level`
     applies to every entry, including mixed points, and defaults to 0.
     Suggested levels are 0 for grass, mushrooms, undergrowth, small stones
     and sticks, 1 for boulders and dead wood, 2 for bushes and small trees,
     and 3 for big trees. Spots,
     eligibility and slope come from that level's TIN at every distance.
     A drawn copy takes its visual rest height from the TIN drawn under
     it and re-rests when the drawn level changes; physics uses level 0.
     Each level is built canonically out to its build radius around the
     camera, apart from the draw selection, and a layer's place range is
     clamped to it: level 0 to
     150 m (also colliders), 1 to 500 m, 2 to 1.5 km, 3 to 4 km (the tree
     cap, with FF's forest tint beyond). Levels 4 and up have no placement
     radius but can supply required ancestors and TG context. The
     radii scale with quality, as draw distances do (decided by the user
     2026-11-26). That
     is about 365 chunks: about 0.15 s cold on plains, 1.6–2.8 s on
     mountains. Keep-off rules such as "no trees on roads" read the
     feature lines, not the TIN.
  4. **Drawing per level.** TE7 still picks levels by size on screen, and
     draws each level's canonical TIN. Seams between drawn levels are a
     drawing matter only (skirts or transitions).
     **Status:** built (`b38bef9`): the stream builds the draw selection
     and the build radii (`BuildRadii`, scaled by quality) and draws only
     canonical TINs, with skirts sized from the neighbours drawn now. The
     default view builds 528 chunks and draws 252 in 16–17 k triangles
     (2.2 M before). **Known regression with features on:** every level
     samples `FeatureLevel::FINEST`, so even the coarsest chunks wait for
     road planning, and level 0 first draws at about 9.3 s (0.4 s with
     features off). Features are off by default, and TF gives each
     feature type its levels, so it is left until then.
  5. **Shading normals come purely from the TIN.** Border normals are
     carried in the edge contract, so seams stay exact without `H*`
     (since `34e10a7` interior vertices already use the TIN's own faces).
     **Status:** built (`9f3f9d4`): `shading_normals_with` reads no
     ground at shading time (the contracts read 4 heights per contract
     vertex, once per edge), and the stream uses it (`14a10d1`). A cold
     default view reads 601 k heights from `H*` with features off (776 k
     before), 662 k with roads and rivers on (837 k).
  6. **GPU `H*` and GPU TIN construction with Pecania** (the user,
     2026-11-26, superseding "only if TIN building is still too slow"
     and its fixed-point `H*` prerequisite). Core production work,
     whatever the CPU cost: a WESL `H*` sampler with split `i32` lattice
     cells and `f32` fractions, and progressive refinement on the GPU,
     under a qualified float profile (D6a, D6d). See CT6–CT9.
- **Defaults:** the build radii, tree cap, placement levels and feature
  levels above are the coordinator's defaults, chosen on the user's
  instruction (2026-11-26) for performance, for the user to review.
- **Open:** choose fixed scales for shared Biome and Ecotope coverage,
  the ancestry policy of stage 1's target and GP placement on level TINs
  (all in [terrain/terrain_lod.md](terrain/terrain_lod.md)). Settled:
  parent and child edges need not nest (D6c).
- **Supersedes:** TE7's provisional Rough and Mid feature tiers and their
  regular far chunks (the draw selection stays); CT5's "level-0 only"
  canonical chunks and regular far levels; D6b's split where `H*`
  decided placement and the TIN only collision.
- **Needs:** CT-A (done) and CT5. Its feature edge and carve levels
  need TF, which is deferred during the GPU port. CT-T is built for
  feature-free ground, with roads and rivers off by default.
- **Done when:** the stages land, and a copy placed on any level stands
  in the same spot at every distance.

#### GPU terrain performance

[Ranked opportunities and estimates](docs/terrain-performance.md#priorities-and-estimated-gains) ·
[Investigation sequence](docs/terrain-performance.md#investigation-sequence) ·
[Classification](#tg-progressive-terrain-classification)

- **Measured 2026-12-15.** The preview seeds every mandatory anchor,
  legalizes with sparse corner claims and groups up to 16 interior
  insertions and internal edge splits per round from 160 faces onward.
  Packing the edge slot with the probe ID reduces the face error cache
  from 6 to 4 MiB across 32 slots. The profile keeps the original sample
  lattice, edge contracts and publication checks.
- **Method.** The [stage test](terrain/crates/procgena_terrain_gpu/tests/performance.rs)
  ran on Apple M1 Max Metal in the optimized test profile. Median build
  wall time in ms over seven warm runs after one warm-up, including
  encoding, submission and completion. Each patch covers 4 × 4 chunks
  at X/Z keys −2 through 1, seed 1, with 48 rounds per slice and early
  publication. Sampling, classification, verification readbacks,
  external neighbours, ancestry and drawing are outside build time.
  The baseline already uses bounded arithmetic, a candidate bitset,
  grouped interior insertions and batched classification.

  | Build for 16 chunks | L0 (1 m) | L1 (2 m) | L4 (16 m) |
  |---|---:|---:|---:|
  | Plains, baseline → selected | 8.133 → 4.125 | 10.507 → 4.190 | 7.784 → 4.278 |
  | Rolling hills, baseline → selected | 19.214 → 12.744 | 20.757 → 13.905 | 23.331 → 16.679 |
  | Mountains, baseline | 89.019 | 137.138 | 217.465 |
  | + 5 × 5 seed | 73.351 | 122.662 | 197.179 |
  | + sparse legalization | 58.818 | 91.181 | 145.639 |
  | + parallel splits in separate rounds | 41.265 | 55.908 | 76.416 |
  | + mixed rounds, packed cache, 192 faces | 38.199 | 48.918 | 70.152 |
  | **Selected mixed rounds, 160 faces** | **38.933** | **48.706** | **63.933** |
  | **Mountain speedup** | **2.29×** | **2.82×** | **3.40×** |

- **Quality.** Compare the selected builder with the baseline at 4,096
  fixed cell centres per patch. The probe residual compares each mesh
  with the original sampled target at those same sites. Mask comparisons
  exclude 496 pending perimeter sites. These are local observations on
  changed geometry, separate from TG3 inheritance error. All sampled
  heights and supported masks on plains and rolling hills matched.
  Mountain results follow.

  | Mountain measure | L0 | L1 | L4 |
  |---|---:|---:|---:|
  | Faces before → after | 11,666 → 11,824 | 15,989 → 16,067 | 25,763 → 25,977 |
  | Mean absolute height change (m) | 0.0646 | 0.1385 | 0.8673 |
  | P95 / max absolute change (m) | 0.2815 / 0.8100 | 0.6606 / 1.4807 | 5.4410 / 14.3463 |
  | Mean absolute probe residual (m) | 0.1563 → 0.1560 | 0.2845 → 0.2842 | 2.1014 → 2.0461 |
  | Changed masks out of 3,600 | 315 (8.75%) | 317 (8.81%) | 221 (6.14%) |
  | Gully sites before / lost / gained | 200 / 29 / 24 | 234 / 34 / 32 | Ineligible |
  | Valley lost / gained | 63 / 68 | 75 / 63 | 38 / 53 |
  | Basin lost / gained | 27 / 25 | 29 / 33 | 18 / 17 |
  | Ridge lost / gained | 43 / 49 | 46 / 34 | 46 / 47 |
  | Peak lost / gained | 12 / 9 | 8 / 15 | 14 / 14 |
  | Cliff lost / gained | 3 / 4 | 6 / 6 | 0 / 1 |
  | Steep cliff lost / gained | 5 / 4 | 8 / 7 | 1 / 1 |
  | Bluff lost / gained | 11 / 18 | 10 / 10 | 0 / 0 |
  | Hillside lost / gained | 14 / 6 | 10 / 9 | 22 / 17 |

- **Decision.** Starting mixed rounds at 128 faces cut L0 mountains
  to 34.003 ms but changed 370 masks (10.28%). Separate rounds from
  96 faces changed 407 (11.31%). The 160-face cutoff preserved all
  hill sites here and improved coarse throughput over 192. The latter
  changed fewer L0 masks (275) but lost more L1 gully sites (43).
  Repeated builds agreed on live mesh and face tag fingerprints.
  Independent audits cover anchor presence, uniqueness, Delaunay ties,
  residuals and seams, including L0/L1 mixed borders at seed 2718.
- **Alongside TG.** Investigate the roughly 14.5% turnover of existing
  fine gully sites over more seeds and labelled incisions. Compare
  against independently labelled features before using tags to choose
  carves. Measure time to usable tags on cold zoom and pan including
  the support ring and ancestors. Isolate capture versus projection.
  Batched classification took 1.47–1.76 ms per patch, above 5% of
  build wall time on simple terrain. Measure incremental GPU cost
  directly before deciding whether TG meets its performance gate.
- **Independent of TG.** Compare approximate ranking with bounded repair,
  profile caching and conservative border indexing. Keep hierarchical
  subdivision separate. Evaluate changes to the target against TG4
  feature decisions.
- **Acceptance.** Keep exact shared seams, full geometry checks and
  repeatable results for a fixed device, build and profile. Track time
  to first visible detail and total throughput separately. Qualify
  cross-device math later under CT9. See the
  [acceptance criteria](docs/terrain-performance.md#acceptance-and-determinism).

#### TF: Terrain features as proper features

Asked for by the user 2026-11-26: each feature declares the level it runs
at, "part of turning roads and rivers into proper features, instead of
the embedded things they are now". **Deferred during the GPU terrain
work.** Roads and rivers need their own redesign. CT-T's feature edge
and carve levels wait on it.

- **Covers:** roads and rivers stop being special cases embedded in the
  terrain plan and carve, and become features behind one interface:
  - their lines;
  - a carve function (the feature's effect on the ground);
  - an edge level and a carve level (see CT-T);
  - a planning stage, optional earlier tag and measure inputs, stable
    feature keys and emitted provenance (TG4), independent of whether
    a finer level would select the same site again;
  - keep-off vectors for placement masks, read at every placement level
    even where the level's TIN keeps no feature edge;
  - crossings and ports between regions.

  So further kinds (gullies, stamps, paths, and later cliffs and lakes)
  are added the same way.
- **Until then:** roads and rivers are parked (user, 2026-12-22). They
  stay embedded, and off by default in the built-in recipes. Generated
  Worlds draw none even where a recipe asks for them, because the
  [blended ground](#ib-implicit-region-blending) has none. Bringing them
  back to Worlds means planning them, and their crossings between
  regions, on the blended ground.
- **Needs:** the initial interface can reorganize `plan.rs`, `carve.rs`,
  `river.rs` and `road/` independently. Classification-driven generators
  need TG inputs.
- **Done when:** roads and rivers are features behind the interface, with
  results unchanged at level 0, and a new feature kind needs no change
  outside its own module.
- **Known issue (open question for the user):** another road's gully
  fade reaches into a river crossing's span, so the ground between the
  banks is not strictly untouched.
  - **Reproduction:** `hills_into_plains(15, WARPED[1])` (the `tests`
    fixtures), region 1. The crossing's banks are (-697.19, -240.09) and
    (-710.16, -224.96). At (-700.76, -235.93), `height` is 0.9447594 and
    `height_before_roads` is 0.944755: about 4 µm, against the exact
    equality in `road_earthworks_are_valid_and_leave_crossings_untouched`.
  - **Cause:** road line 3 (to the junction at (-724, -216)) has a gap
    of 23.8 m there. The gully fade `smootherstep((gap − 10) / 30)` is
    then about 0.44, so it partly suppresses the valley wall's gully
    grooves. The crossing road itself does not: past its river-bank ends
    the open-end stretch already puts it 51.7 m away. RB5 measured the
    same effect (5 of 275 samples, at most 0.04 mm).
  - **Open:** must "untouched" hold strictly against other roads' gully
    fade? The test fixtures avoid seed 15 meanwhile (`RIVER_SEEDS`).
- **To consider:** no road cut or fill below a few centimetres deep
  (blended out), so roads never leave banks narrower than a sample
  spacing. A road cutting 2 cm deep leaves a 1:1 bank 2.5 cm wide
  (`hills_into_plains(173, DEFAULT)`, terrain 1, near (-122.02, 15.20)).
  The ground tests now find such banks between their samples, so this is
  about the look and the meshes, not the tests.

#### SF: SDF terrain features

Proposed 2026-12-17, from a design session with the user. The design is
in [docs/sdf-terrain-features.md](docs/sdf-terrain-features.md). Starts
the feature track with local landforms instead of roads and rivers,
which stay in [TF](#tf-terrain-features-as-proper-features).

- **Covers:**
  - Landforms as signed-distance shapes in the ground field: a 2-D
    footprint with a height profile for heightfield features, full 3-D
    only for arches and overhangs (later, in volume patches).
  - Four stages per feature type: suitability, placement, shape, and how
    the shape meets the ground.
  - A fixed world placement grid, separate from chunks and regions, with
    a 3 × 3 lookup.
  - A preliminary classification on the base field, and feature tags
    that override it with the shape's falloff.
- **Needs:** [IB](#ib-implicit-region-blending), so features read one
  blended field with no border cost.
- **Done when:** the placement grid, one mesa and its tags (shown in
  Studio) are built, order-independent and checked against the doc's
  tests.
- **Open:** outcrops and cliff faces as field SDFs or as the terrain's
  own meshes (the terrain-features review chose meshes); the first
  feature; placement grid sizes; whether the TIN classifier is still
  needed; the overlap rule.
- **Status (2026-12-17):** proposed, not started.

#### Later in the track

- **Cheaper road edits, revisit after RB4** (kept by the user
  2026-11-25; moved out of the parked TE4b, since none needs tiers).
  [terrain/edit_cache_plan.md](terrain/edit_cache_plan.md) estimated
  about 65% less work per road edit from the three together:
  - **The Fine tier takes its own road settings,** not those inside the
    Rough terrain it clones. Once TE3 keeps results across edits, a road
    edit could otherwise build fine roads from stale settings.
  - **Port wishes out of the plan:** where roads and rivers want to cross
    a border is negotiated apart from the rest of the region plan, so a
    road-width edit keeps the plan.
  - **The plan cached in stages,** each rebuilt only when its own inputs
    change.

  RB4 rewrites road planning, so check whether each still applies when
  it lands.
- **GPU construction (CT6–CT9, CT-T stage 6) — in progress.** Studio's
  Terrain view builds the chunks covering a whole region or its ring
  with one recipe for all neighbours. [Profile 1](terrain/crates/procgena_terrain_gpu/README.md)
  is for preview only. The World streamer (`procgena_terrain_bevy`) builds
  its chunks with it too, and nothing it builds is saved. Roads and
  rivers stay out of this pass.
  See [GPU terrain performance](#gpu-terrain-performance) for optimization
  priorities and the investigations shared with classification.
  - **CT6, GPU `H*` sampling.** Nibe provides gradient interpolation
    and PCG3D. Procgena preserves its signed corner fold, separate seeds,
    coverage, ridges, erosion, elevation, tilt and bumps. GPU profiles
    handle an open divider between two recipes. Whole regions and their
    neighbours are [blended](#ib-implicit-region-blending) per sample,
    each with its own settings. Adaptive probes and TF carving remain
    open.
  - **CT7, GPU-resident products.** Studio draws validated buffers and
    queries read the same triangles. Asynchronous tile reports drive
    Studio's draw selection. Add a spatial index for the linear face search,
    stream these products, and derive rest, collision and TG classification
    from them. TG2 can use the audit without waiting for the query index.
  - **CT8, Pecania refinement.** Each preview chunk starts with its
    ordered perimeter and nine interior anchors. Up to 32 chunks refine
    in parallel in a Pecania arena. Dense chunks batch edge splits and
    interior insertions. Legalization retests edges incident to dirty
    faces and claims only the affected vertices. The final audit checks
    all lattice probes before publication. Studio schedules bounded GPU
    slices independently of display frames and tracks each slot
    asynchronously. Failed and stale builds preserve the previous mesh.
    Next, partition an immutable parent into four children, restore each
    child's contracts and reuse compatible probes. Verify direct and
    progressive requests agree before choosing the root policy. Compare
    compaction and display transitions with the [batched edit timings](#gpu-terrain-performance).
  - **CT9, conformance and activation.** On M1 Max Metal, 489,301
    single-region comparisons against the Rust reference stayed within
    4.80 mm. The warped 2 × 2 fixture stayed within 0.86 mm. Three
    4 × 4 blended fixtures stayed within 0.1 mm of their recipes' own
    GPU ground, mixed in the shares the CPU lookup gives. Shared
    vertices and normals matched bitwise. Reversed builds and a cold
    isolated rebuild reproduced the mesh bytes. These are fixture
    results. Qualify arithmetic on the renderer, including Metal math,
    run the TIN §14.9 matrix and benchmark against `tin_cost` and
    `tin_levels` before using this profile for persistent ground.
    See also [the benchmark plan](docs/procgena-mopmesh-terrain-plan.md).
- **RBG, GPU road cost field** (road Stage 9 and TIN milestone 9): integer
  delta-stepping with exact parity to RB2's field, after RB2 and CT0.
- **RB7, portal graphs and motion primitives** (road Stage 10 and TIN
  milestone 7): research, adopted only on measured benefit.
- **Maybe: roads over gullies** (asked about by the user 2026-11-25, not
  scheduled). Gullies (`gully.rs`) are a pattern evaluated per point, not
  lines, and today a road fades them out within 10 m (plus 30 m), so it
  fills every gully it passes over. Two options, after RB4:
  - **Mark only** (about half a day): walk each road's stations, find
    where a gully floor deep enough to matter would pass under the road
    (its depth without the road's fade), and record a gully crossing (or
    culvert) point of interest there. The ground is unchanged; a later
    pass decides culvert or bridge.
  - **Open gaps like rivers** (about 2–3 days): treat gully floors deeper
    than a threshold as crossings in RB4's gap finder, so the road stops on
    both sides with linked nodes and the gully stays open. This needs a
    depth threshold (gullies are a few tens of metres apart on every valley
    wall, so without one roads get many tiny gaps), gaps longer than the
    gully's road clearance or a shorter fade inside gaps, optionally a
    gully cost in the route search, and moves the labels and measures
    figures.

### Game integration

#### EP: Placed Ecotope copies for games

- **Covers**
  `procgena_biome_bevy` gives games read access to a placed Ecotope's
  copies once placing finishes: the engine-free `EcotopePlacement`, with
  each copy's position, scale, specimen bounds and kind. Games build
  trunk colliders, leaf emitters and sound spots from it, without placing
  the Ecotope twice.
- **Needs:** C3a.
- **Done when:** a game system gets every copy of a placed Ecotope after
  placing finishes and again after each edit, with a test.
- **Done.** `EcotopeCopies` sits beside each placed Ecotope whose
  `EcotopeParams::read_copies` is on. The copies are read back from the GPU,
  so they can arrive a few frames after the Ecotope is drawn.

### Studio track

**Desktop update, 2026-12-15.** The [current editor](procgena/README.md)
focuses on individual GPU specimens. The historical milestones below
still give the design context. The new shell, metadata and inspector
(ST0–1) use bevy_egui. Project recipes (ST2) have named copies, updates,
undo, reload, per-setting resets and a comparison with their saved parent.
The searchable library, GPU thumbnails and part picks (ST3–5) share the
active draft. The
viewport includes dimensions, triangle counts, inspection modes, a
turntable and mesh export (parts of ST7–8). The seed browser and
hold-to-compare controls bring two ST9 experiments forward.

Terrain shares the library, inspector, project saves, seed browser and
mesh export. Sixteen settings cover elevation, erosion, relief layers
and border blending. The viewport can use any saved terrain recipe for
all neighbours or extend the active draft. Roads and rivers remain
outside the GPU preview and inspector.

**Still open.** Persistent overrides of individual instances, the full
chain preview, texture authoring, command palette and scripted capture
remain separate work. The World map is described under W0. Scenes, Ecotopes and World cover
remain outside the editor.

Planned with the user 2026-11-24 in
[procgena/studio_plan.md](procgena/studio_plan.md): one window with a
Library, an Outline, a view frame and one Inspector replaces the tabs;
settings metadata lives in `<kind>.meta.yml` beside each crate's
recipes; user recipes live in a project folder over the built-in
catalogues. Each milestone's needs and done-when are in the plan; the
summary below is for ordering.

| Milestone | Covers | Needs |
|---|---|---|
| **ST0** Studio shell | Kind registry replacing the per-kind enumerations, documents, the new layout, environment and detail on the view frame, headless `type`/`hover`/`select`/`command` | I1b's Fruit and Flower kinds merged; runs alone in `procgena/src/` (churn window) |
| **ST1** Metadata | `procgena_core::meta`, a `<kind>.meta.yml` and drift test per crate, the generated Inspector with parts and tooltips. **Status (2026-11-24): mostly built.** Core module, metadata for tree, tree layer, stone, clump, mushroom, dead wood, fruit, flower, terrain and World; the generated Inspector for every kind but plant, plant layer and Ecotope (later, with their metadata) | Core module, then per-crate workers beside ST0; studio half after ST0 |
| **ST2** Saving recipes | Runtime recipe library (user bases, references resolved through it), project folder, Save as new and Update (whole-file rewrite, lossy for comments for now), namespaced keys (`builtin:` or the project/bundle id), undo, unsaved state, reset to base, used by. **Status (2026-11-25): built** (see the plan's "ST2 as built"): the recipe library, the project folder, documents with undo, redo and unsaved state, Save, Save as new with a key dialog, Reset to base, the Library and the Ecotope's and tree layer's recipe pickers listing project recipes, and saved recipes picked in an Ecotope still resolving after reopening. **Left:** the per-setting "differs from base" mark and reset in the Inspector (ST1's Inspector), renaming an existing recipe with its references, autosave, reloading open documents after outside edits, the Biome's Terrain reference; plant and plant layer are in the recipe library and save (2026-11-25), but plant files read through it lay a file over its base with the shared merge, not plant's own reader (the F3 follow-up "Plant: implement core's `Recipe` trait, and replace its `levels` list whole in files" is otherwise still open), and the Plant layer's plant pickers list built-in plants only (waits for `.biome.yml`). **Follow-ups:** comment-keeping saves (long-term goal, plan decision 5); the full GPU suite is slow on a loaded machine (headless `settle` timeouts at load averages near 235) | The recipe library beside ST0; studio half after ST0; new dependency through the coordinator |
| **ST3** Library and Outline | Search, filters, shared selection, editing a referenced recipe in context | ST1, ST2 |
| **ST4** Capture and thumbnails | `procgena_core_bevy::capture`, the impostor bake on it, cached thumbnails | ST0; `procgena_impostor_bevy` agreed with fruit D2 and IX; studio half after ST3 |
| **ST5a** Picking by tags | CPU ray picks to parts, hover, highlight | ST3; R4 for layers other than trees |
| **ST5b** Picking by part paths | D3 part paths for single parts | X1's `part()`, fruit AC1 |
| **ST6** Texture library | One `TextureCatalogue` for every crate's texture list, import to BC7 KTX2 with `ctt`. Leaf and twig cards are already listed apart, in `assets/textures/cards.json`, which the library reads (`Library::cards`) and Studio downloads from; the catalogue shows them beside the surface textures | ST2, ST3, ST4 |
| **ST7a** Problems, overlays, stats | Problems panel, debug overlays, live stats, one Detail and Quality control | ST0, ST1 |
| **ST7b** Chain preview | IX's chain preview on the view frame: pretend a distance in metres, force the lower mesh or the impostor, and read back the size on screen, the next threshold and the step drawn. The studio shows each recipe's `game_level`, and Flora at full resolution | IX Step 4's chain preview |
| **ST8** Export and commands | One Export, screenshot, turntable, command palette, shortcuts | ST0; turntable after ST4 |
| **ST9** Later | A/B compare, seed browser, node diagram, preview contexts, Biome editing and World cover | B1, W1 for their kinds |
| Far future | The studio as an extension of the Bevy editor (decided by the user 2026-11-24: not planned until Bevy offers editor extensions; research in the plan's "Bevy editor") | Bevy editor extensions |

- **IX gains a studio requirement:** a per-view LOD distance override and
  level forcing honoured by every renderer, with a read-back of the level
  drawn (see the plan's "Viewing distance"). It can be pulled forward on
  its own for ST7b.
- **ST6's texture catalogue** lives in `procgena_core` (decided
  2026-11-24), over every crate's `textures.yml`, the terrain's ground
  list (kept for BP) included.
- **In parallel:** after ST0, each milestone adds its own folder under
  `procgena/src/studio/`, so up to three lanes run at once; the plan's
  "Running them in parallel" gives the waves.

### Asset library track

Built-in recipes live as files in one `assets/` folder, which a library
(`procgena_core::library`) scans into memory for lookup, search and
loading. The design is in ARCHITECTURE §12 and
[assets/README.md](assets/README.md).

| Milestone | Covers | Needs |
|---|---|---|
| **AL1** Core library | `assets/`, `tags` and `aliases` in recipe files, `procgena_core::library` in place of `recipe::Registry`, linked references, search. **Status: built (2026-12-16).** All 1,693 built-in recipes written out as files load in 187 ms in a release build. Churn window | None |
| **AL2** No global lookups | Biomes, Ecotopes, Worlds, textures and the Bevy plugins take recipes from a library that is passed in. **Status: built (2026-12-17).** | AL1; step 1 of the impostor overhaul |
| **AL3** Move the recipes | Each kind's built-ins become files, compared with the code versions before those are deleted. **Status: built (2026-12-18).** Every library reads the assets folder, and every kind's built-ins are files only. | AL2 |
| **AL4** Delete the old path | `catalogue!`, the code catalogues and the Studio collection. Churn window. **Status: built (2026-12-18).** Built-in recipes are files only: the library has no fallback to code, `Recipe::all` and `Recipe::named` are gone, and the macro that implements `Recipe` is `recipe_type!`. The 18 Studio variations are built-ins in the group `Studio`. The libraries are `procgena_gpu::asset_library()`, Studio's `builtin_library()` and `Project::library()`. No recipe file is carried in a program with `include_str!` except by plant's web example, which a test keeps in step with the folder. Still open: Studio's sedge got a seed head width of 0.012 m in place of 1.2 m, a guess to check by eye | AL3 |
| **AL5** Studio search | Studio lists and searches the library, and opens a draft only when needed. **Status: built (2026-12-18).** Studio keeps the library's entries and opens a draft only for the recipe shown, its parent and its neighbouring Terrain; reading the library at startup fell from 470 ms to 152 ms in release, while the first frame still takes about 6 s, mostly outside the library and not yet profiled. The search box ranks with `Library::search`, with Group and Tag filters; aliases and tags show in the list, the hover card and the inspectors. Thumbnails are drawn only for recipes on screen, at most 256 kept. Reload works without a project and re-reads every open draft. The Ecotope and Biome pickers store a reference to the recipe picked, never a copy of its settings. Also open: an `AssetLibrary` reads the whole assets folder when an app starts, about 65 ms per app in release, most of it the 1463 flora files, and every app with the plant plugin pays it | AL4 |
| **AL6** Cards | Leaf and twig card images in `assets/textures/` **Status: built (2026-12-18).** `assets/textures/cards.json` lists the 26 tree cards with their URLs and checksums; the files download into `assets/textures/leaves/`, which Git ignores. The library lists the cards (`Library::cards`), and Studio downloads each card it draws into that folder and reads it from there afterwards, also offline. The Bevy plugins' `card_root` defaults to `textures`, and the viewers read the workspace's `assets/`. The cards stay at `tree/leaves/` in the bucket, so nothing was uploaded again. Clump's twig and moss stalk images stay in `clump/assets/textures/` | AL1 |
| **AL7** Derived files | Previews, impostors and generated textures in `assets/derived/`, and the build command. **Status: built (2026-12-18); the done-when checks by eye are open below.** The store (`procgena_core::derived`: keys, `assets/derived/` and a project's `.cache/derived/`, listing and pruning). Studio saves its 256-pixel library pictures in `previews/` and reads them back; `procgena assets build` draws all 1,703 built-in pictures without Studio in about 2 minutes in release, and `check` and `prune` know them. Built-in textures painted by `procgena_texture_bevy` are saved as BC7 in `textures/` and loaded on later runs (about 5× faster than painting); the encoder is `procgena_core::ktx2`. The viewers keep impostors in `impostors/`, whose keys are the settings and the build seed plus the generator's shaders and a per-crate code revision; `procgena_biome_bevy`'s `bake_impostors` example bakes every built-in stone, dead wood and mushroom recipe at its own seed. Still open: stone has two generation paths, one rock alone and the GPU pool (`procgena_stone_bevy::pool`), whose variants add a per-pool stretch jitter outside the recipe; the same recipe and seed should give one rock and one impostor, so the jitter belongs in the recipe and the two paths should share one mesher; Flora in the bake example (Flora's trees bake their own impostors in memory and save none, so this waits for a tree bake the user accepts on the shared baker; then `FloraBatch` must take the build seed, with Flora's six-digit seed cut in one place, and a flag for the TreeGen catalogue); checking by eye that a second Studio launch draws its library without generating, and that editing one shader redraws only what depends on it. **Follow-up:** save generated normal maps as BC5 instead of BC7: the same size, with more precision in the two channels a normal needs, but every shader that samples them must then rebuild the third channel | AL4 |
| **AL8** Final sweep | Remaining document echoes; the plan is deleted. **Status: built (2026-12-18).** | AL5, AL6, AL7 |
| **AL9** Live edits | Asked for by the user 2026-12-18. An unsaved edit to a recipe shows at once everywhere it is used: an Ecotope that references an edited plant, a Biome that references an edited Ecotope, and so on, so the user always sees the current state, saved or not. Needs an in-memory layer over the project's recipes that tracks open edits and what uses each recipe, and resolves references through it. Design not started | AL5 |

Still open beyond AL9, none of them started:

- **Downloading the folder.** `assets_dir()` also looks in an app
  directory, and Studio downloads and unpacks a pack with `derived/`
  already filled. The bundle format caps a file at 2 GiB and 10,000
  entries, one reason to limit which impostors are baked.
- **Redrawing Bevy scenes when a recipe changes.** The Bevy crates read the
  library when they need an asset; what is drawn keeps its look, and the
  texture and specimen caches go by name. Redrawing needs caches that go by
  content (Studio has its own renderer).
- **Writing built-ins from Studio.** Today a built-in is added by putting a
  file in `assets/recipes/` and pressing Reload; Studio won't open
  `assets/` as a project.
- **Choosing textures by tag.** The allowed texture lists of stone, dead
  wood and mushroom are still in code; read from the library, adding a
  texture file would be enough to offer it.

### Documentation

#### DS: Documentation clean-up (high priority)

Asked for by the user 2026-11-25. The sweep in
[docs/coordination/doc-sweep-2026-11-25.md](docs/coordination/doc-sweep-2026-11-25.md)
(taken at `5a061d9`) found about 200 places where documents contradict
each other, keep superseded decisions, or report stale status. Every
document is treated by its class:

- **Evergreen** (ARCHITECTURE.md, ROADMAP.md, CLAUDE.md, READMEs, and
  reference docs such as `plant/docs/`):
  corrected in place, so they describe only the current design and
  current status, with no history.
- **Obsolete plans** for finished work (for example
  `tree/PLAN-tree-grove.md`, `tree/fruit_flower_plan.md`, and the port
  plans): deleted. Anything still relevant (open follow-ups,
  measurements, unbuilt items) moves first to ROADMAP or to the crate's
  evergreen doc. Git keeps the history.
- **Decision records** (`docs/decisions/`): kept as the record of why.
  Each gets a status banner at the top (decided, or superseded by a
  named milestone or decision) and its open-question lists marked as
  answered. The bodies are not rewritten.
- **Live plans** (`terrain/plan.md`, `terrain/edit_cache_plan.md`,
  `procgena/studio_plan.md`, `fruit/plan.md`): the current design is kept
  and corrected. Dated build logs and the sketches their "As built"
  sections replaced are cut down or deleted.
- **Coordination notes** (`docs/coordination/`): deleted once acted on,
  with leftovers moved to ROADMAP. That includes `terrain-review.md` and,
  at the end, the sweep report itself.

- **Covers:**
  - the user's answers to the sweep's "needs your decision" items
    first, since many fixes depend on them;
  - then the evergreen fixes, the deletions, banners and plan trims;
  - two rules added to CLAUDE.md, so drift doesn't come back. First,
    status lives only in ROADMAP, and other documents link to it rather
    than restating it. Second, a decision that supersedes another
    updates or bans every echo of the earlier one in the same change;
  - one list of milestone and step IDs in ROADMAP, with local step
    names prefixed so they no longer collide (for example world_plan's
    W1–W6, and fruit's B1, D1 and D2).
- **Needs:** nothing. It edits ARCHITECTURE.md, ROADMAP.md and
  CLAUDE.md, so one agent at a time, and the agent re-checks the sweep's
  line numbers against current master before editing.
- **Done when:**
  - the sweep's decision items are answered;
  - every finding is fixed, or marked as intentionally kept;
  - a link check over every `.md` file passes;
  - a grep for the retired names (`procgena_mesh`, `GeneratedObject`,
    `TreeGrove`, `PlantField`, `.grove.json`, `.field.ron`) finds them
    only in decision records and the changelog;
  - the sweep report is deleted.

### Later

- TODO "Base seed" (decided by the user 2026-12-18; not built): every
  seed comes from one base seed, the number a user sets.
  - **World seed:** value `i` of the base seed's World stream,
    `pcg2(seed_for(B, "core.world.seed"), i)`, with `i` = 0 unless a base
    seed makes several Worlds.
  - **Specimen seeds:** slot `k` of every recipe is seeded with
    `pcg2(seed_for(B, "core.specimen.seed"), k)`, the same sequence for
    every recipe and every World of that base seed. A specimen is its
    recipe's content plus that seed, so an edit to a recipe keeps its
    variants' seeds, and impostors and previews baked once serve every
    World of the base seed. Outside a World, the recipe's `default_seed`
    stands in for the base seed. Copies choose a slot by rendezvous
    hashing (`procgena_core::slot`) from their copy address; placement's
    shader still uses a modulo, which goes. One budget per pool.
  - **Sprig seeds:** sprig `s` of a tree's set of sprigs is seeded with
    `pcg2(seed_for(B, "core.sprig.seed"), s)`, straight from the base seed
    and never from the tree's own specimen seed. Every variant of a recipe
    then uses the same sprigs, byte for byte, so a set is grown, stored
    and baked once and shared by all of them. A set is identified by the
    settings that shape its sprigs plus the base seed, so recipes that
    agree on those settings share one set too. The tree's specimen seed
    still decides which sprig each shoot gets, and its turn, size and
    tint. Today fixed numbers in the sprig shaders and the leaf painter
    stand in for the base seed: sprigs don't vary with it, and each tree grows its own copy
    of the set.
  - **Location draws** (terrain noise, Biome selection, placement
    jitter, rank, entry, scale and yaw): a hash of the World seed, a role
    key and the World cell or region id, with no seed chain. Placement
    keys hold the offering region, the Ecotope key and the layer key (the
    entry key after an entry is chosen), so neighbouring regions with an
    Ecotope of the same name don't place on the same spots.
  - Replaces ARCHITECTURE §8.1's seed chain (region Biome seed, Ecotope,
    layer and entry child seeds) and §8.2's specimen seed from World seed,
    pool and slot; rewrite both when it is built. Today placed specimens
    are seeded from their Ecotope entry's seed (`variant_seed` in
    `procgena_biome/src/ecotope/placement.rs`), so each Ecotope and entry
    grows its own variants and bakes its own impostors. Regions with the
    same Ecotope already share them.
  - Done when, among the rest, a test grows trees of one recipe with
    different specimen seeds and finds their sprig vertices byte-identical,
    and finds different ones under another base seed.
  - Open: fruit chosen per host copy can't be baked exactly into one tree
    impostor (draw fruit apart from the tree, or bake representative
    fruit for distance); Flora cuts seeds to six digits, so two seeds can
    give one shape. Comes after the impostor keys become recipe content
    plus seed.
- TODO "Modifiers pushed down" (a Biome's snow line, an Ecotope's
  wetness), after B1.
- TODO "`MushroomGrowth` and `PlantGrowth`", after C1 moves mushrooms off
  their hosts, and after R3 for plants.
- Leftovers named in the old architecture's TODO list, with no milestone
  of their own yet:
  - stone's draw range still uses a fixed stand-in instead of its
    size-scaled cull distance (TODO "Per-layer ranges", with C3);
  - impostor view coverage is declared in each asset's `BakeSettings`,
    not yet in its recipe files;
  - plant and clumps don't share the one wind yet (rule 9; tree reads
    the per-copy phase since R2);
  - proposed, not decided: local terrain features sit on World cells
    wherever they can, so a change of region size can't move them (with
    TF).
- TODO "More draws on core's `Rng`": add `jitter(amount)` (a value in
  `1 ± amount`) and `chance(p)` to `procgena_core::Rng`, and drop
  deadwood's local `RngExt`. Check tree's and mushroom's random numbers
  for the same draws first.
- TODO "Seeds from outside", the rest: the terrain switches from its own
  private copies of the hash (`procgena_terrain/src/hash.rs`) to core's
  functions. Check against CT6 first: the GPU `H*` port must keep the
  terrain hash's bits.
- Investigation: may an Ecotope layer read the copies placed before it
  as attractors? (asked by the user 2026-11-25; outside the architecture's
  placement contract until it ends in a recommendation). [EL](#el-ecotope-layers) already
  defines placement in layers, but a lower layer still sees the
  copies above it only as footprints that exclude it. Attractors would
  let it gather around them too: a tuft of mushrooms around each stone,
  ferns along fallen logs, litter under a crown. The gain the user is
  after is fine control over the feel of an Ecotope: how its pieces
  gather and relate, not only where each kind may go. Weigh that
  against:
  - placement order, chunk independence and border negotiation when one
    layer reads another's copies across a chunk edge;
  - GPU everywhere: a layer waits only for the layers it reads. The user
    suggests building the dependency graph of the layers, so independent
    branches still run concurrently on the GPU and only real chains run
    in sequence. ED's profiling found placing a whole Ecotope takes under
    20 ms on the CPU, and building specimens (stones above all) is the
    cost. Specimen pools don't depend on placement, so a chain delays
    only the cheap placement step;
  - overlap with `MushroomGrowth` and `PlantGrowth`.
  Ends in a recommendation for the user, and an ARCHITECTURE change if
  accepted.
- Five flowering tree recipes: cherry blossom, magnolia, laburnum,
  oceanspray and grape vine (kept by the user 2026-11-26). The fruit
  crate already has the cluster kinds they need (umbel, raceme,
  panicle). Grape vine needs a new tree shape type, a Vine, to grow
  along its trellis. Magnolia flowers before its leaves come out, so it
  wants few leaves or none. Each recipe is tuned in the viewer and its
  triangle count checked. Fruit ideas not planned yet: falling petals
  or fruit, seasonal blending from flower to fruit, and several fruit
  kinds on one tree.
- Terrain follow-ups already listed in its plan: hub placement, river
  crossing cost for roads, clearings at points of interest (which become
  terrain stamps, X1), GPU road routing.

## Running the work in parallel

Suggested waves, each starting when the one before it lands. Arrows inside
a cell run in order within the wave.

| Wave | Run together | Notes |
|------|--------------|-------|
| 1–7 | Landed | Every milestone in them is done except R3 (plant P1–P3 only), C3, R4, B1, I2 and X1, which carry over to wave 8; D4 is settled by RS. |
| 8 | C3; R4; B1; I2; X1 (layer part); ED; R3a → R3's remaining asset parts (deadwood → mushroom → tree); GP (after C3 and plant P4; D2's owed timing runs any time); W1; S1 (single Biome; see GP's question); ST1; ST2; ST4; ST7a; ST8; IX Step 4 and Step 5; I3 (step 5 after the asset library's AL2) | Each studio milestone works in its own folder under `procgena/src/studio/`, so up to three run at once. ST1's per-crate metadata workers wait for the crate's other writers. ST4 touches `procgena_impostor_bevy` and agrees it with IX. R3a works in `stone/` plus one studio feature flag. |
| 9 | S1 (World-wide); X1 (Biome and World hooks); ST3; ST5a; ST6; ST7b (after IX's chain preview); IX2 and FF (after IX's experiment); Later | ST5b follows X1's `part()`; ST9 follows B1 and W1. |
| Terrain results (any wave with no other terrain work in flight) | G7 → RS; LK; TE7 | Each changes terrain results everywhere, so each runs in a wave of its own. LK and CT3 share the river, plan and carve files, so they run one at a time. (TE6 is done and left the results bitwise identical.) |
| TE (from wave 8) | TE1 → TE2 → TE3 → TE3b; GPU1 (after TE2); TE4a → TE4b parked, only if needed | The terrain editing track, decided 2026-11-24. TE1–TE3 all edit `world.rs`, `procgena_terrain_bevy`'s stream and the studio's terrain scene, so they run one at a time. |

| CR (from now) | RB0 → RB1, with RB3 beside RB1 (done); D6 (decided); CT0 → CT1 → CT2 (done) → CT3, and RB4 → RB5, meeting at CT4 → CT5; RB2 deferred | The canonical ground and roads track (2026-11-25). CT0–CT2 live in new modules, or a new crate if CT0 decides so (added to the workspace members only after its files exist). CT3 shares the river and carve files with TE6, and CT5 shares the Bevy stream with TE1–TE3, so those pairs run one at a time. |

Workers follow the scoped-check rules in [CLAUDE.md](CLAUDE.md); the
coordinator runs the full suite once per wave.

## For the user

These need a decision before the milestone named. They are surfaced here,
not resolved.

1. ~~**WorldTerrain's scope.**~~ Decided 2026-11-23: the terrain crate
   owns geometry and height (region graph, E, height bumps) and takes a
   terrain source; the World owns the Biome choice (selector fields,
   rules, pins); bare land is a World of empty Biomes, with no terrain-type
   table in the terrain crate. Recorded in ARCHITECTURE.md and
   [terrain/world_plan.md](terrain/world_plan.md).
2. ~~**Where the impostor crates live.**~~ Decided 2026-11-23: they stay
   utility crates, and their work is part of the shared LOD model. Their
   units move from the tree and the grove to the specimen and the Ecotope
   (I1 and I2). Recorded in ARCHITECTURE.md.
3. ~~**Plant consumers outside this repository.**~~ Settled 2026-11-23:
   zeapp, named in plant's old field plan (now removed), no longer exists, so the plant split and the cover migration stay
   inside this repository.
4. ~~**Terrain review** (in M0).~~ Signed off by the user 2026-11-23:
   "Terrains look good."

Still open, most urgent first. Each says what is being decided, the
options with what they change, the recommendation where there is one, and
where the details are.

### Blocking a milestone

5. ~~**Region size and shape (D4).**~~ Settled by milestone RS (the user,
   2026-11-25).
6. ~~**Fruit cluster cards versus the fruit crate.**~~ Decided by the user
   2026-11-24. The cluster cards (built in wave 5 under I1b's earlier
   scope, set by `LodDetail::cluster_cards`, off by default) are removed
   in the fruit crate's first step, and fruit's own levels and impostor
   replace them. In the studio, fruit and flowers each get their own tab,
   and the tree panels pick a fruit recipe and a flower recipe by key.
   See the "I1b" milestone above.
22. **World and Biome scale (D5): what is still open.**
    - *Decided by the user 2026-11-24:*
      - Game scales first; real-life is a stretch goal.
      - A World scale pair `{ horizontal, vertical }` with World recipes
        per class.
      - No landscape length fixed in metres: fades, margins, ramps and
        clearances derive from scale and local size, which will lower
        the region floor.
      - Huge Biomes come from many same-type regions.
      - Real-life limits are recorded.
    - *Still open:*
      - The class numbers (pair, region size, Biome extent and E per
        class), tuned with W0's image examples. Scale 1 is the
        medium-small (Valheim) class since 2026-11-24 (the user).
      - Whether the 40 m bank reach scales with the World (in G7). The
        rest of the region floor question is settled by RS.
      - A World-level, analytic river-size field, so rivers widen
        downstream across regions. Opened by the user.
      - Whether Ecotope geometry scales.
      - E's slope bound under unequal pairs.
      - When large-world coordinates are needed (S1's choice, per D1).
    - *Details:* [docs/decisions/D5.md](docs/decisions/D5.md), "Decisions",
      "Scale classes" and "Open questions".

23. **Ground materials.** *Retired 2026-11-26:* ground paint was removed
    (see "Ground paint"); BP will raise its own questions.
24. **Studio revamp: what is still open.**
    - *Decided by the user 2026-11-24:* Library, Outline, view frame and
      one Inspector replace the tabs; an outliner first, a diagram later;
      metadata in `<kind>.meta.yml` beside each crate's recipes; a
      project folder; updates rewrite the whole file and lose comments for
      now (keeping them is a long-term goal); namespaced keys
      (`builtin` or the project/bundle id, bare when unambiguous;
      `builtin` reserved);
      thumbnails cached, not committed (built-in ones too, rendered on
      first use); textures converted on import
      with `ctt` (BC7); one texture catalogue in `procgena_core`;
      viewing distance a requirement on IX; editing in context edits the
      referenced recipe; which extras come early.
    - *Proposed, not decided:* the kind registry, document and selection
      model, the runtime recipe library and the `Recipe` change, the
      capture service's home, and the "what is saved where" table.
    - *Open:* whether a reference written in a built-in file always
      means `builtin:` (see item 30), enum
      coverage in the metadata drift test, where the capture module lives, Biome climate
      on the view frame, and the tree's Fruit chip.
    - *Needed by:* ST0 for the registry and layout, ST2 for key clashes,
      ST4 for thumbnails and capture.
    - *Details:* [procgena/studio_plan.md](procgena/studio_plan.md),
      "Proposed, not decided" and "Open questions".
32. **Canonical ground (D6).** **Decided 2026-11-25:** same-platform
    first, `H*` plus TIN split, chunk borders only, integer centimetres
    (decided by the user 2026-11-26: cm, superseding mm). The `H*` plus
    TIN split was revised by the user 2026-11-26: the TIN is the ground
    at every chunk level, and `H*` is only its generator (CT-T).
    Amended the same day with the new architecture: a qualified float
    profile with GPU `H*`, no fixed-point prerequisite, and chunk-local
    `f32` metres in place of centimetres (see "D6 (gate)").
    Only the S1 streaming question below stays open. The options were:
    - *D6a, deterministic profile:* cross-platform bitwise (pinned maths
      such as `libm` on every authoritative path, with a speed cost) or
      same-platform first.
    - *D6b, ground at a distance:* the TIN everywhere (every chunk in a
      2 km place range realized), `H*` everywhere (the TIN only a
      physical and render mesh), or `H*` for spots, masks, slope and labels
      with the TIN for collision and near rest heights. The review
      recommends the last.
    - *D6c, region borders:* constrain chunk borders only (the review's
      proposal, since terrains already meet in height there; since
      [IB](#ib-implicit-region-blending) the ground is one function
      across region borders), or
      every region border too.
    - *D6d, units:* integer units in `i64`, with 32-bit chunk-local
      offsets (now centimetres).
    - *Also:* should S1's World-wide streaming wait for CT5 and stream TIN
      chunks, or stream height chunks first and switch later?
    - *Details:* TIN plan section 21, road plan section 17, gate D6b.

### From wave 6 (W0, ground materials, fruit B2)

25. **Do hand-placed height bumps stretch with the World's scale? (W0)**
    A World can add a hand-placed bump or dip to the large-scale
    elevation E, for example to put a mountain range where a story needs
    one. W0 stretches each bump with the scale pair, like the rest of E:
    on a World scaled ×4 horizontally, a bump 10 km across becomes 40 km.
    **Stretch (as built)** keeps a hand-made layout looking the same
    at every scale class. **Fixed metres** keeps a bump a known real
    size, but its place in the landscape changes with scale.
    **Decided by the user (2026-11-24): bumps stay in real metres.**
    Built in W0 (5ad5388).
26. **How World pins name a region (W0).** A pin forces a region to one
    Biome ("this region is a mountain"). W0 names the region by its
    id number, which is exact but means nothing to someone writing the
    file by hand. The alternatives are a lattice cell (`[12, -3]`) or a
    world point (the region containing `x, z`). A point is easiest to
    write and survives region-size changes best, but two pins may land in
    the same region. **Decided by the user (2026-11-24): a pin takes
    either a point or a region id.** Built in W0 (5ad5388).
27. **Making fruit cheap to draw (fruit B2 measured).** 1,007 willows, the
    camera plus four shadow cascades, on an M1 Max: catkins add about
    32 ms a frame near the grove and 10 ms in the middle distance, while
    the GPU cull costs only 1.2–1.7 ms. Drawing, not culling, is the
    cost. The worker's proposals, in order of payoff:
    1. only fruit level 0 casts shadows, and catkins thin out at the
       tree's middle levels (changes the look: needs your eye);
    2. the per-row cull runs only over trees its first stage keeps,
       which removes most of the far camera's 1.5 ms (no look change);
    3. smaller cull entries, saving memory more than time.

    **Decided by the user (2026-11-24):** all three wait for the
    impostor and LOD sweep (IX), so nobody picks them up early.
    Details: [fruit/plan.md](fruit/plan.md), "Measured".
28. **Ground look choices.** *Retired 2026-11-26:* ground paint was
    removed (see "Ground paint").

29. **Saved-file format (recipe bundles).** The proposal is a zipped
    project folder with every entry stored uncompressed, named
    `.procgena`, and mounted in Bevy as `procgena://<bundle>/<path>`.
    **Decided by the user (2026-11-24):**
    - the folder is the working form, and export writes a chosen subset
      with its dependencies;
    - Open and Import are separate actions;
    - stored zip with a strict profile, named `.procgena`;
    - namespaced keys: `builtin:` or the project/bundle id, bare when
      unambiguous, `builtin` reserved;
    - game loading, wasm, and the zip library are deferred to the build.

    The last three questions are also decided: Open unpacks into a new
    project folder, Import renames an item on a key conflict, and the
    reader rejects compressed (Finder/Explorer) zips. Details:
    [docs/decisions/saved-file-format.md](docs/decisions/saved-file-format.md),
    "Questions for the user".

30. **What a name inside a built-in recipe means (ST2).** A project saves
    its own `pine_small`. The built-in `pine_forest_floor` Ecotope says
    `tree: pine_small`, meaning the built-in tree. A project Ecotope based
    on `pine_forest_floor` inherits that line, and the bare name could mean
    either. **Decided by the user (2026-11-24):** a name resolves first in
    the namespace of the file it was written in, so names in built-in
    files always mean `builtin:`, and project files see their own recipes
    first. The library holds a built-in file's references as
    `builtin:key`.
31. **Relief height for ground rules.** *Retired 2026-11-26:* ground
    paint was removed (see "Ground paint"); BP may raise it again.

### Looks of work already built (wave 5)

7. **Plant goldens.** None of the 48 golden images has a baseline for this
   machine (there is no
   `plant/crates/procgena_plant_bevy/tests/golden/apple-m1-max/` folder), so
   `cargo run --example golden` fails in every full suite. Only the user
   blesses goldens: run `cargo run --example golden -- --bless` from
   `plant/crates/procgena_plant_bevy/` once the look in `target/golden/`
   is accepted.
8. **Stone placement on one lattice (C2).** Every stone class (boulders,
   rocks, pebbles) now shares one World lattice of small cells, and each
   cell picks its class, so that each stone has one stable address (D3).
   Spacing now thins rocks more than before, so stone scenes look
   different, though the density test still passes. Accept the look, or
   ask for per-class lattices back (which needs a different address
   scheme). Details: [docs/decisions/C2-plan.md](docs/decisions/C2-plan.md).
9. ~~**Tree species keys in files (C2).**~~ Decided by the user
   2026-11-26: species become keyed entries of an Ecotope layer, with no
   fallback to the recipe's key (milestone EL).
10. ~~**Shared renderer (R2).**~~ Decided by the user 2026-11-24:
    - *Shadows:* keep one undithered level per copy in shadow maps.
      Shadows are expensive, and the switch is unlikely to be noticed.
    - *Small differences:* accepted (at most 0.2% of pixels, at shadow
      edges).
    - *Wind:* trees sway by world position **plus a small per-tree offset**
      from the copy's wind phase, keeping travelling gusts with some
      individuality. **Built (2026-11-24):** each tree is shifted by up to
      0.15 of a sway cycle (`WIND_PHASE_SPREAD` in `tree_wind.wesl`);
      promoted trees and single trees' fruit keep their grove copy's phase.
11. **Terrain base elevation (W4).** Each Terrain recipe keeps its own
    signed `base.elevation` in metres. This contributes to local relief
    and blends at borders. The World elevation field and sea level stay
    independent. World suitability can use elevation to select a Biome.

### Terrain choices (G1, G3)

12. **River depth from water flow.** G1 measured each river's drainage
    area and the profile stream-power erosion would carve. Wiring that in
    would set river levels, widths and types from how much water flows
    along them, which is more natural, but it only ever deepens cuts: up
    to 176 m deeper in mountains. The user decided earlier to leave deep
    cuts until lakes exist (milestone LK), so nothing changed. **Waiting, by the
    user's choice (2026-11-24).** The user's guiding concern: terrain stays
    analytic and fast. Drainage and erosion can easily grow into
    simulation (iterated flow, erosion passes, global solves), and any
    version of this must stay closed-form or per-region bounded work, not
    a simulation. Details: [terrain/plan.md](terrain/plan.md), "As built
    in G1".
13. **Exact slope in border negotiation.** Neighbouring regions agree on
    their shared border from each side's slope. G2 added an exact slope,
    but the border offers still use the old estimate from nearby heights,
    which averages across sharp ridge tops (one crest jumps from 1.97 to
    −1.0). **Decided and done (2026-11-24): switched.** The offers read
    the exact slope and the old estimate is gone. Agreed borders moved by
    at most 3.3 cm in the test worlds; every test, seed and probe figure
    stayed the same. Details: terrain/plan.md, G2 notes.
14. ~~**Macro cells.**~~ Dropped by the user (2026-11-25): with regions of
    about 1 km (RS), coarse 1 km cells inside a region are moot, and RB0's
    road corpus replaced the benchmark rerun.

### Shared settings and release (earlier waves)

15. **Quality, far forms and file defaults (R1).**
    - ~~*A fifth `Competitive` quality level:*~~ **no** (the user,
      2026-11-24). Rather than cutting detail harder, the project leans
      heavily into impostors (see the "IX" experiment). Plant keeps its own
      tier for now.
    - ~~*Far form names:*~~ **add both** (the user, 2026-11-24): a
      `FarForm` variant for mushroom's "flat cap plus ribbon" and one for
      plant's "far ground material". **Built (2026-11-24):**
      `FarForm::FlatCapRibbon` and `FarForm::GroundMaterial`. Under IX,
      `FlatCapRibbon` is gone with the other ribbon forms; only
      `GroundMaterial` is left, unused for now.
    - ~~*In files, every detail level must spell out `form` and
      `casts_shadows`.*~~ Moot under IX: recipes no longer hold detail
      levels.
16. ~~**Tree sizes for detail distances.**~~ Decided by the user
    2026-11-24: **by each tree's actual height**, the shared rule every
    other asset follows (distances written for a reference size, scaled by
    the copy's size). Today every tree counts as 10 m tall, so a 4 m
    dogwood keeps full detail as far out as a 30 m pine. This moves tree
    level distances (visible). It also replaces C2's fixed 2000 m tree
    draw range with one from the tree's cull distance. **Built
    (2026-11-24):** each tree's size is its height as built (the top of
    its nearest level) times its scale. Trees gained a cull distance,
    `LOD_CULL_DISTANCE`, 1500 m for a 10 m tree (accepted by the user
    with the before/after shots and the 0.15-cycle wind spread,
    2026-11-24), and a tree layer's draw range is that distance for
    its tallest possible tree (`TreeOptions::height_bound` times the
    largest scale). The recipe trees are 1.3 to 10 m tall, so every one
    now switches detail sooner than before.

#### Decided, to build

Done (2026-11-24): items 10, 15 and 16 above.
17. **Releasing plant and core.** `procgena_plant` is marked
    `publish = false` because it now depends on `procgena_core`, which is
    not on crates.io. Before the next plant release: publish
    `procgena_core` too, or move the shared recipe code it uses back into
    plant.
18. **Test machines and performance budgets.** The D2 GPU spike passed on
    an M1 Max, but its timing run on a low-end integrated GPU and on a
    discrete GPU is still owed (is either machine available?). The terrain
    features review's Conflict 6 asks the same: which machines count for
    streaming and far-view budgets, and what the budgets are. Details:
    [docs/decisions/terrain-features-review.md](docs/decisions/terrain-features-review.md),
    Conflict 6.
19. **Large features across region borders (later).** An escarpment or
    geological field spanning regions must look the same from both sides.
    It can enter through the natural height field before the border
    offers, or through a shared field both sides sample. Nothing needs it
    until the first such feature. Details: terrain-features-review.md,
    Conflict 5.

### Housekeeping that needs the user

20. **Disk.** The main `target/` is about 295 GB and the disk had under
    20 GB free during wave 5; agents may not delete under `target/`.
    Clearing it (or parts of it, such as `target/wave5/`, a leftover
    shared build folder nothing uses now) is the user's call.
21. **Comment rewrites.** Codex no longer rewrites comments. The
    backlog of comments waiting for a rewrite is kept for later (the
    user, 2026-11-26), with every package's list in
    [docs/coordination/codex-comment-backlog.md](docs/coordination/codex-comment-backlog.md).
    How and when it is worked off is the user's call.

### Follow-ups noted, no decision needed

- **High priority: documentation clean-up (milestone DS).** Work through
  [docs/coordination/doc-sweep-2026-11-25.md](docs/coordination/doc-sweep-2026-11-25.md),
  starting with its decision items.
- **High priority: A/B test plant P3** (the user, 2026-11-25). P3 (grass
  blades on a World-fixed grid, chosen by seed alone) merged to master
  at `2180527`; the last commit before it is `2180527^1`. Compare the
  two with `tools/plant/bench_ab.py` on a quiet machine, and the look
  side by side. Not yet done for P3: the bench run (the user sets the
  speed bar), golden blessing (no goldens for this Mac; the stored
  NVIDIA, llvmpipe and WARP goldens are now stale), and the comment
  pass (item 21; list in the P3 worker's report).
- **The full workspace suite** (CLAUDE.md, "The full suite") has not
  run since wave 5. Run it on a quiet machine: under load, two studio
  GPU tests that reopen a project (`ecotopes_save_and_load` and the
  detail-picker test) time out in a batch but pass alone.
- Plant: bring back the `rapier` and `avian` features of
  `procgena_plant_bevy` once `bevy_rapier3d` and `avian3d` support the
  Bevy that the workspace uses. Git has the code: see the files removed
  under `src/physics/` and `examples/`.
- Go back to released Bevy, wgpu and `bevy_egui` once a Bevy release uses
  wgpu 31.
- Plant: replace the `levels` list as a whole in files (F3).
- Tree shaders still call the per-copy input `GROVE` instead of the shared
  renderer's shader functions (R2).
- Merge the two `ScaledGround` types (tree_bevy, deadwood_bevy); rename
  `ObjectTags` to `SpecimenTags` in clump_bevy; a shared candidate-loop
  helper for layers (C2).
- `tree/tests/export_images.rs` needs `required-features`.
- Segmentation overlay (ST7a; see `procgena/studio_plan.md`):
  - move the chunk Levels and Borders toggles from the terrain
    Inspector onto the view frame's overlays;
  - sample the Ecotope overlay at its patch weights' own size (0.5 m)
    instead of 33² texels;
  - draw region ids (and later Biome types) in the view, not only in the
    hover readout;
  - check by eye that the overlay lines up with drawn roads on terrain
    chunks (the start camera has none in reach, and fog hides far views);
  - take a Landform shot and record its cost per chunk;
  - the comment pass (item 21; the item list is in the overlay
    worker's report, `seg-overlay-report.md`).
- Long term: keep comments and layout when the studio updates a recipe
  file. Decided by the user on 2026-11-24: for now, writing a recipe is
  lossy for comments (a full rewrite through serde). The ST2 spike
  compared `yamlpatch` + `yamlpath` (about 11 new crates, including C
  builds through tree-sitter), `yaml-edit` (reported to misplace
  comments), and our own patcher on `granit-parser` (no new crates).
  The table is in `procgena/studio_plan.md`.
- Long term, a possible optimisation: work on a `.procgena` bundle entirely
  inside the zip, with no unpacking to disk. Open would read through the
  mount source, and saves would rewrite the archive. A simpler middle step
  the user suggested: Open unpacks into a temporary folder the user never
  sees, the studio works there as usual, and Save packs it back into the
  `.procgena` file. The final goal is a copy-on-write layer over both:
  reads come from the zip, only edited files are written to the
  temporary folder, and Save merges the two into a new archive. Editing
  one small thing in a large project then never copies the whole
  project. Today Open unpacks into a folder the user picks
  (saved-file format, question 1). Details:
  [docs/decisions/saved-file-format.md](docs/decisions/saved-file-format.md).
- One studio GPU test logs that plant's shared shader module isn't found
  (the test passes).
- Two timing-sensitive tree Bevy spawn tests each failed once in about a
  dozen runs.
- Changing the quality setting doesn't rebuild trees already built, and
  tree's per-level `casts_shadows` is passed through but unused (R1).
- Asset follow-ups carried over from their finished plans (deleted
  2026-11-26; git keeps them):
  - **Stone:** a README overview of the CPU, GPU and pool paths, and a
    comparison with the Unity original (what matches, what changed on
    purpose). `StonePool`: skip empty draws with
    `multi_draw_indexed_indirect_count`, honour camera `RenderLayers`,
    re-upload only changed rocks, motion vectors for moving rocks,
    `invert_culling` and negative scale, shadow views choosing levels
    from the first camera (split screen), the multi-batch split run on a
    GPU, less mesh room reserved per variant, the viewer waiting for
    generation before a pool screenshot. Pooled rocks ignore SSAO in
    forward rendering. Optional height-blend sharpness and
    ambient-occlusion strength. A Rapier collider example for a pooled
    rock.
  - **Tree:** `TreeOptions::validate` doesn't check
    `BarkOptions::texture_scale` (zero, NaN or infinite values give
    infinite texture coordinates). A feature map against ez-tree in the
    README, and `jiggle` in its "Customize the shape" section. Possible:
    an optional per-level `LodDetail::max_leaf_growth` for large-leaf
    recipes; a shared overall size factor and leaf tint variation in
    `jiggle`; trellis wires and a per-copy colour tint in tree layers;
    alpha coverage of leaf mips at distance; BC5 normal maps; a
    `basis-universal` feature for the UASTC set.
  - **Deadwood:** upload its converted bark, end-grain and leaf-card
    textures to `gs://ze_textures/deadwood/` (check first: the plan said
    not yet); fern and fungus cards (no CC0 bracket-fungus cutouts, so
    generated); twist, a raised bark edge on peeled patches, the rot
    cavity; the `FallenTree` stretch goal; tests for the centre of mass
    over the supports, a class-4 log touching the ground along its
    length, and a real clump build on a log.
  - **Mushroom:** exports leave out the cap texture; segment counts are
    fixed per detail (no target-edge-length helper); a lace ring.
- Stale text: ROADMAP's "Where things stand (2026-11-23)", "review
  pending" in terrain/plan.md, and D2 decision 4 (mask resolutions) still
  marked unsettled.
