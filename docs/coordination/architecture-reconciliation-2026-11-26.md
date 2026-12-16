# Procgena: architecture reconciliation and design changes

> **Amended 2026-12-15.** Pecania is the current name of MopMesh.
> [Architecture §5](../../ARCHITECTURE.md#5-terrain-from-procedural-target-to-canonical-ground)
> supersedes proposals for a runtime CPU terrain fallback. Production
> generation requires a compatible GPU. Keep CPU planning and the test
> reference. See [CT6–CT9](../../ROADMAP.md) for implementation status.

> **Dated coordination note (2026-11-26).** Applied the same day: the
> architecture it calls `ARCHITECTURE-v2.md` / `ARCHITECTURE-v3.md` is now
> [ARCHITECTURE.md](../../ARCHITECTURE.md); the MopMesh plan is
> [docs/procgena-mopmesh-terrain-plan.md](../procgena-mopmesh-terrain-plan.md);
> the old architecture's asset alignment rules and naming moved to
> [docs/asset-alignment.md](../asset-alignment.md), and its open TODOs and
> questions to ROADMAP. File paths and section numbers below refer to the
> pinned baseline; some files have since moved or been deleted
> (`terrain/roads_plan.md`, `tree/PLAN-tree-grove.md`). F4 and the §5 work
> order remain proposals, not accepted milestones.

**Date:** 2026-11-26  
**Repository baseline:** [`phayes/procgena@05aad13fb892b6cee788655dbce67a045f9f3564`](https://github.com/phayes/procgena/tree/05aad13fb892b6cee788655dbce67a045f9f3564)  
**Target:** `ARCHITECTURE-v2.md` (replacement for the repository's root `ARCHITECTURE.md`) 

## 1. Purpose and precedence

This is the companion change record for the new developer-facing architecture. It records the design decisions made in the architecture discussion of 26 November, identifies existing repository material that needs updating, and distinguishes those changes from decisions already present in the repository. It is an integration guide, not a second architecture document or a claim that the changes have been implemented.

Use the new architecture as the target description. Retain the repository's existing milestone status, implementation history, tests, measurements and decision rationale. Where an old decision conflicts with a confirmed new decision below, add a dated supersession note and replace the active guidance. Where a recommendation is marked **direction**, carry it into the subsystem design without treating its unresolved details as approved implementation requirements.

Sources for this reconciliation:

- The conversation on GPU adaptive TINs, MopMesh, local float-metre geometry, `big_space`, Ecotope layers, progressive canonical terrain levels, painting and regional boundaries.
- `ARCHITECTURE-v3.md`, checked directly, especially §§3–6, 8–10, 13–14 and 16–17.
- `procgena-mopmesh-terrain-plan-v2.md`, checked directly; its single-fine-level and older paint/feature-tier assumptions need a further revision.
- Repository architecture, roadmap and decision records at the commit above. File paths and section names in this document refer to that baseline; links use the pinned revision where useful.

**Status vocabulary:** **Confirmed** = explicitly agreed in the conversation; **already recorded** = the repo already contains the decision, although older documents may contradict it; **direction** = recommendation included in the new architecture at the user's request, with subsystem details still open; **implementation proposal** = suggested technical mechanism or sequencing, not a mandated API or demonstrated result.

## 2. Executive change register

| ID | Change | Status | Principal repo impact |
|---|---|---|---|
| A01 | Canonical TINs are authoritative for realized ground; H* is their construction target | Confirmed; already recorded in CT-T | D6b, CT5, CT-T, Ground and labels |
| A02 | Every chunk level is canonical, with fixed placement levels and drawn-surface rest height | Confirmed; already recorded | CT-T, TE7, terrain LOD, GP, S1 |
| A03 | Canonical coarse TINs are the prescribed baseline for finer descendants; use progressive MopMesh passes | Confirmed direction; new relative to repo | CT-T, CT6–CT9, terrain LOD, TIN design |
| A04 | GPU H* and GPU TIN construction are core production capabilities, not conditional research | Confirmed; directly reverses CT-T stage 6 | CT-T, CT6, CT8, terrain GPU plan |
| A05 | Canonical chunk-local `f32` metres replace mandatory integer centimetres/millimetres | Confirmed design direction; reverses D6d | D6d, CT0, TIN numeric profile, GPU buffers |
| A06 | Signed `i32` noise lattice addresses with split local coordinates | Confirmed direction; new design detail | H* shader port, noise/hash, range validation |
| A07 | Preserve deterministic CPU reference/fallback; no mandatory fixed-point H* prerequisite | Confirmed; qualification remains open | D6a, CT9, GPU parity, queries |
| A08 | Hierarchical adaptive probes, shared contracts, GPU-resident batches and spatial queries | Implementation proposal supporting confirmed direction | CT-A, CT6–CT9, TIN construction and products |
| A09 | Align coordinates for eventual optional `big_space` integration | Confirmed direction; new | Foundations, shared Bevy runtime, S1, physics |
| A10 | Scatters cease to be independent content types; Ecotopes own keyed layers and entries | Confirmed; already recorded in EL | C1/C2/C3, EL, D3, recipes, studio, hooks |
| A11 | Biome-owned ground painting is independent of placement; distant cover is a separate visual product | Already recorded BP; separation extension is direction | BP, GM0–GM5, FF, terrain GPU, materials |
| A12 | Scale-aware classification; placement and display classification may use different explicit levels | Direction; shared coverage level unresolved | CT-T stage 2, G4, B1/W1, BP, GP |
| A13 | Terrain features expose edge/carve levels and vector keep-off, not Rough/Mid/Fine tiers | Confirmed; already recorded TF | TF, CT3/CT4, RB, terrain plans |
| A14 | Elide homogeneous terrain seams and unnecessary warp; maintain separate ecological continuity | Direction; cheap borders already recorded | TB, W0/W1, D4, world selection and seam policy |
| A15 | Bounded probabilistic biome selection on unwarped topology | Direction; consistent with current proposal, not final selector spec | W0, World settings, Studio, D4/D5 |
| A16 | Host scheduling, immutable content identity, streaming and cache rules follow the new hierarchy | Confirmed consequences; partly already recorded | TS, TE2/TE3/TE7, CT5/CT7, S1, runtime |

The largest **actual reversals still needed in the active repo** are A03–A07 and A09: inherited progressive refinement, mandatory GPU construction, local float-metre geometry, split noise addressing and optional large-world positioning. A01/A02/A10/A11/A13 already have recent repo decisions; reconcile their older echoes rather than reopening them.

## 3. Detailed decision changes

### A01. Canonical ground authority (D6b)

**Before:** D6b on 25 November assigned spots, masks, slope and labels to H*, collision and nearby rest height to the TIN, and far copies to H*. The repository's newer CT-T decision already reverses that split. The earlier MopMesh plan in this conversation initially proposed one authoritative fine TIN everywhere.

**Replacement:** H* is the procedural source used to construct canonical terrain. A committed TIN at an explicitly designated chunk level is authoritative for realized elevation, slope, terrain-derived labels and placement eligibility. Physics uses level 0. Render rest heights follow the committed TIN currently drawn under the copy; horizontal placement and eligibility remain on the designated placement level. No runtime fallback to H* silently commits different placements. Feature semantics, vector exclusion and pre-construction planning inputs remain authoritative in their own domains; TIN authority does not mean road identity or a biome's climate must be inferred from triangles.

- `ROADMAP.md`: D6 table, D6 gate, CT5, CT-T stages 2–4, GP/B1/W1/S1 and older open questions. Preserve the 25 November decision as history only.
- `docs/procgena-canonical-tin-design.md`: §§3–5, 11–12, 14, 20, 21.2; replace split-authority and fine-only wording with level-specific authority.
- `docs/coordination/tin-road-decisions.md`: retain revised D6b; extend it with drawn-surface rest height and inherited refinement. `away-decisions-2026-11-26.md`: mark tentative/deferred authority entries as historical relative to CT-T.
- `terrain/plan.md`, `terrain/world_plan.md`, `plant/docs/terrain.md`: distinguish analytic source APIs from realized canonical Ground queries. Retain stand-alone terrain and preview utilities without treating them as the production world authority.

### A02. Canonical levels, placement and display

**Before:** the original TIN design and first MopMesh plan used only level 0 as canonical. The current `terrain/terrain_lod.md` already specifies a canonical TIN at each level and distinct build and draw selection.

**Replacement:** Level `L` has 64 × 2^L m side length, reference probe spacing 1 m × 2^L, and base tolerance and general max-edge length scaled by 2^L. These reference spacings do not preclude adaptive probes. Each layer places using an explicit, camera-independent level; exact schema granularity is to be reconciled with EL's mixed entries. Each level is a reproducible artifact even if not currently drawn. Quality scales draw distances and build radii, not the canonical tolerance or placement decisions. Level 0 remains the physical collision surface. Render rest is re-queried on draw-level change, in step with the terrain change.

| Level | Width | Existing coordinator defaults for placement | Build radius (default to review) |
|---|---:|---|---:|
| 0 | 64 m | grass, mushrooms, sticks, small stones, collision | 150 m |
| 1 | 128 m | boulders, logs | 500 m |
| 2 | 256 m | bushes, small trees | 1.5 km |
| 3 | 512 m | large trees | 4 km |
| 4+ | 1,024 m+ | display only under default configuration | draw requests |

Do not hard-code these placement and radius defaults as immutable architecture. They are tuning choices documented in CT-T. The previous 1 cm example was an accuracy/precision experiment, not a decision to make 1 cm the global tolerance. The existing World tolerance profiles, including GENERAL, remain content choices.

**Affected:** `terrain/terrain_lod.md` (model, defaults, draw stream, rest height), ROADMAP CT-T/CT5/TE7/GP/S1, TIN design §§7, 10–12, terrain chunk and query docs, original MopMesh plan §§3, 7–8, 10–12. Replace any assumption that every distant object requires fine level-0 terrain or that a render approximation is a source of persistent eligibility.

### A03. Progressive inheritance between canonical TIN levels

**Before:** CT-T constructs canonical levels independently from their own probes. `terrain/terrain_lod.md` says no cross-level refinement constraint by default. The current CPU stream builds parent stand-ins and children separately. CT8 treats hierarchical refinement and GPU CDT as research alternatives.

**Replacement:** Each committed coarser canonical TIN is automatically the construction baseline for the next finer level. The production algorithm is coarse-to-fine in both space and time: retain reusable parent geometry, source samples, connectivity and useful error information; partition/clip into child frames; install child edge contracts and active feature constraints; recompute affected residuals; refine through MopMesh/RXMesh-style cavity operations and commit. Each completed level becomes another valid baseline. A parent remains an immutable canonical product even while descendants are refined. Child topology need not contain every parent edge or vertex: inherit work, not an unbreakable triangulation. An independently requested child follows the same prescribed ancestry and construction policy as a streamed child.

There are two kinds of progressive pass:

1. **Inter-level:** committed parent → child seed → child canonical TIN at tighter tolerance and different feature detail.
2. **Intra-level:** incremental probe, select, edit and legalize passes until the level reaches its acceptance condition. Intermediate snapshots can assist rendering if safe, but do not become canonical placement inputs.

Implementation issues that must be resolved, rather than implied away:

- Define a finite deterministic root/ancestor policy. A cold level-0 query cannot require an unbounded hierarchy, and the highest level requested by a camera cannot choose its canonical ancestry.
- Clip parent triangles at child boundaries, reconcile new child contracts, preserve constrained feature edges as applicable, and handle degeneracies. Preserve parent data or use copy-on-write; do not mutate an already published level.
- A child may activate carving absent from its parent. Re-evaluate inherited heights and residuals for that child's H* definition. A clipped/interpolated parent vertex is not automatically an exact H* sample. Cache samples by coordinate **and source/feature revision**; reuse only equivalent source evaluations.
- Ensure deterministic topology and refinement ordering regardless of cache state, GPU conflict winners, workgroup order or frame budget. A sorted total order and reproducible conflict selection are candidate mechanisms, not proofs.
- Same-level contracts must agree exactly. Parent/child tessellation nesting is not required by default; cross-level skirts remain a rendering matter. Inheritance is not the prohibited permanent parent-for-child draw substitution in CT-T.
- Benchmark actual topology reuse against the current CPU per-level baseline and a GPU cold-build baseline. Measure clipping/constraint/patch costs, extra ancestor work, reused H* reads and time to canonical child, not only triangle editing speed.

**Affected:** ROADMAP CT-T stages 1, 4, 6; CT6–CT9; `terrain/terrain_lod.md` §§The model, The stream, No promotion, Open choices; `docs/procgena-canonical-tin-design.md` §§6–7, 10, 13.2–13.5, 14.4, 17, 20; `docs/decisions/terrain-gpu.md` TIN building; `terrain/edit_cache_plan.md` and TE3/TE3b. Add ancestry/version keys to canonical cache policy. Preserve existing CPU results as historical baselines, not guarantees of inherited GPU performance.

### A04. GPU construction is central, not conditional

**Before:** ROADMAP CT-T stage 6 says move H* sampling and TIN building to GPU only if still too slow, and requires integer fixed-point H*. `docs/decisions/terrain-gpu.md` parks GPU H* and fully GPU topology, preferring CPU canonical construction and GPU-only derived products. The TIN design §20 calls fully GPU CDT research.

**Replacement:** GPU H* evaluation and GPU-resident adaptive TIN construction with MopMesh are core production capabilities. MopMesh is the planned WESL port of RXMesh-style dynamic mesh processing. It owns generic mesh connectivity, topology editing, patch/arena management and conflict handling. Procgena owns geographic identity, H* and feature policy, refinement criteria, canonical validation, edge contracts and level scheduling. The CPU prepares regional plans and compact immutable source descriptors, schedules GPU work and provides a deterministic reference and fallback. GPU execution is not gated on first demonstrating that the CPU is too slow.

**Do not infer** an implemented MopMesh API or RXMesh performance in WESL from the CUDA paper. Actual MopMesh code was not accessible in this review; topology operations, constraints, capacity, conflict resolution, portability and small-chunk batching all need qualification. Feature work TF already waits on MopMesh in the repo; keep that relationship and specify the needed interface rather than inventing its API.

**Affected:** ROADMAP dependency graph, CT-T stage 6, CT6–CT9, TF, GPU1 and GPU-T proposals, and parallel-work notes; `docs/decisions/terrain-gpu.md` (Bottom line, What stays on CPU, TIN building, Parity, Proposed ROADMAP changes, Open questions); TIN design §§13–14, 17, 20, 21.5–21.6; `terrain/edit_cache_plan.md` GPU1–GPU3. GPU2 terrain painting is already retired; do not revive it from the older MopMesh plan. Replace bare-lattice GPU-T1 as the final far-ground design with canonical coarse TINs and preserve useful derived-product optimizations.

### A05. Float-metre geometry replaces D6d integer centimetres

**Before:** D6d first selected integer millimetres, then centimetres on 26 November; `Cm`, `CmHeight`, `NumericProfile::SamePlatformV2`, world i64 horizontal coordinates and i32 height are the current canonical contract. CPU Spade triangulates using local f64. Current GPU plan packs centimetre vertices.

**Replacement:** All geometric units are real metres, Y up. Canonical mesh positions are chunk-local `f32`, with deterministic origin and vertical anchor as needed. CPU world positions/origins remain `f64`; chunk keys remain signed integer addresses, and mesh indices `u32`. At 64 m a float step is about 7.6 micrometres (centred 32 m: about 3.8 micrometres); local float precision is sufficient to justify removing mandatory decimal quantization, but does not by itself establish robust topology or full-world accuracy. Discrete feature, edge, sample and copy identities are not raw approximate world floats. Fixed-point or wider arithmetic can still be used for a specific predicate or discrete placement rule when justified. D2's integer placement contract is unaffected by the geometry encoding decision.

Migration/qualification:

- Version the canonical numeric/serialization profile, hashes and cache keys; retain old CPU profile as reference/compatibility where required. Do not relabel integer-cm data as float-metre data. Rebuild or explicitly migrate artifacts.
- Specify finite values, rounding, normalization of signed zero, degeneracy, stable feature intersections, robust orientation/incircle, coordinate equivalence and shared edge construction. Float equality across different local frames requires a common contract; do not independently round both sides of a boundary.
- Audit level-dependent local extent, height anchor and CPU↔GPU conversion. Integer centimetres are no longer mandatory for geometric classification thresholds; classification/placement numerical parity still needs an explicit discrete rule.
- Rework packed GPU vertex assumptions; no claim is made that float vertices have the same bandwidth as an 8-byte packed legacy encoding. Measure.

**Affected:** ROADMAP D6d and CT0/CT1/CT2/CT-A/CT5/CT-T; TIN design §§5, 6, 14, 21.4; `docs/coordination/tin-road-decisions.md` D6d; `terrain/terrain_lod.md` model; `docs/decisions/terrain-gpu.md` resident buffers and integer scoring; terrain numeric/refine/contract/query code under `procgena_terrain/src/tin/` and tests. Audit road §10.6/§11 geometry intersections, without automatically changing road distance-cost encodings or semantic IDs. `D1.md` f64 world Ground inputs and f32 output conventions remain compatible.

### A06. GPU source sampling with signed i32 noise cells

**Before:** H* uses CPU f64 transformed world coordinates and i64 noise lattice coordinates; the early port discussion considered two u32 words per axis. The repository GPU plan defers a floating-point H* port.

**Replacement:** Prepare transformed octave origins on the CPU in f64, split into signed `i32` lattice address and `f32` fractional offset; evaluate the local displacement and carry into cells in WESL. Do not first cast a large world position to f32. With effective octave spacing `s`, the conservative radial address extent is roughly `(2^31−1) × s`, before margin; the highest frequency, rotation, local displacement and corner-neighbour lookup determine the safe envelope. For Procgena's 2.03 lacunarity and `n` octaves, `s = wavelength / 2.03^(n−1)` before applicable world scaling. There is no unrestricted i32 guarantee: existing option validation permits arbitrarily small positive wavelengths. Declare supported world extent, minimum effective wavelength, carry headroom and explicit unsupported configuration behavior. Use a CPU fallback or a separately designed wider addressing mode only where needed.

Preserve the old sign-extended hash fold inside the signed i32 domain (the existing i64 fold mixes low word with high word × `0x9e3779b9`). For a negative i32 the high word is `0xffffffff`, otherwise zero. Use wrapping u32 arithmetic. This preserves hash inputs, not automatic CPU/GPU floating-point parity.

**Affected:** H* WESL sampler specification; `terrain/plan.md` Coordinates and determinism, `terrain/edit_cache_plan.md` Terrain on GPU, `docs/decisions/terrain-gpu.md`, CT6, `noise.rs`, `hash.rs`, `relief.rs`, `elevation.rs`, `options.rs`, `scale.rs`. GPU descriptors must also cover border profiles, feature indexes and level-specific carving. Shared boundaries consume common samples or an equivalently qualified canonical rule. Retain CPU f64 global planning.

### A07. Reproducibility and CPU fallback without a fixed-point prerequisite

**Before:** D6a chose same-platform bitwise identity first; the current CT-T stage 6 adds a mandatory fixed-point H* port before canonical GPU construction. Old GPU parity text assumes GPU products never feed canonical placement.

**Replacement:** Retain deterministic content, stable addresses, canonical serialization, CPU reference/fallback and explicit numeric qualification. Float-based GPU H* and MopMesh are the target; a wholesale fixed-point H* rewrite is not a prerequisite. Fixed-point may be selected for a proven precision or reproducibility problem, rather than assumed necessary or prohibited. Same-platform deterministic identity remains the baseline goal; cross-device CPU/GPU and cross-platform equivalence are not automatically established by floats or quantization. Define exactly which backend/profile combinations can produce interchangeable canonical artifacts and which require a versioned policy or deterministic reference resolution. Do not mix unqualified canonical outputs within one world or across a shared edge. If topology differs, matching height tolerance alone may be insufficient for labels, spacing or persistent copies.

Qualification must cover the floating-point execution contract (including FMA, transcendental functions, reductions and comparisons), stable priorities, near-degenerate orientation/incircle, conflict resolution, source/error ties and serialization. CPU fallback must reproduce the accepted profile or follow an explicit compatibility policy; never quietly change a saved world's canonical result. Preserve the distinction between exact content identity and permitted render-only differences. GPU/CPU query transfer can be batched; do not assume the old D2 policy of regenerating CPU placement on demand is safe until the ground profile is compatible. No synchronous per-candidate GPU readback.

**Affected:** D6a, CT9, ROADMAP CT-T stage 6; TIN design §§14.1–14.10, 15–16, 21.4; GPU plan Parity and open question 1; D2/C2 CPU query cache, GP, headless/export/collision contracts. Road graph and integer routing reproducibility remain independent.

### A08. Adaptive probing, batching and query products

**Before:** the initial CPU refiner used a 65×65 reference lattice at level 0. CT-A already reduces H* reads adaptively; retain that work and its measured tolerance overshoots. Earlier proposals assumed fixed grids or serial refinement, and the first MopMesh plan treated hierarchical probes as a later optimization.

**Replacement direction:** persistent batches of chunks/patches; cached shared-boundary and interior probes; evaluate error only where geometry or source changed; select compatible high-error candidates; edit topology in separate GPU passes; repair/validate constraints and triangulation; stop at level acceptance or explicit unresolved/budget status. Reuse parent samples and error information under A03. Hierarchical probe density follows error and feature geometry rather than reading all possible fine lattice points. Do not call a finite probe test a guaranteed continuous height error bound; gradient/curvature bounds require a verified full-source bound or a separately defined certificate. Report off-lattice validation, error overshoot, missed narrow features and budget exhaustion.

TINs remain resident for draw, height/slope queries, classification, placement and collision derivation. A spatial index permits batched world queries; CPU clients request compact chunk/products when needed. Retain headless reference paths. GPU patch ownership, geographic chunk identity and allocation arenas are different units. No need to create a separate GPU dispatch/mesh allocator per 64 m chunk. Exact data structures and dispatch policy are implementation proposals, not selected MopMesh APIs.

**Affected:** ROADMAP CT-A (retain completed CPU measurements), CT6–CT9, CT5, GP, BP, S1, `docs/procgena-canonical-tin-design.md` §§7, 11–16, `terrain/terrain_lod.md`, `terrain/load_profile.md` benchmarks. Extend the existing `tin_cost`/`tin_levels` workload rather than replacing its history.

### A09. Large-world coordinates and eventual big_space

**Before:** Procgena's terrain uses world f64 but Bevy integration converts chunk origins and camera transforms to f32 too early. No repo-level big_space integration decision was found. Bevy convention is metre-scale f32 transforms/vertices.

**Replacement:** align an optional `big_space` integration at the Bevy boundary. Keep `procgena_core`, engine-free terrain/asset crates and MopMesh independent of Bevy positioning. The shared coordinate bridge in `procgena_core_bevy` reconstructs true World camera/query positions and maps stable chunk-local geometry into the current host scene. Ordinary Bevy remains supported. Choose big_space cell size independently (64 m alignment or a larger multiple are candidates), account for centring and vertical axes; a positioning cell is not automatically a `ChunkKey`. The game owns grid roots, physics integration and origin shifts. All custom GPU instance/indirect buffers, culling, shadows, picking, motion vectors and physics proxies must consume the same frame contract. Rebase only presentation/proxies; never procedural identities, sampling origins, canonical meshes or content hashes.

**Suggested foundation milestone F4** (not an existing repo commitment): F4a numeric/coordinate contract; F4b shared Bevy coordinate bridge; F4c optional big_space adapter after version compatibility and tests. The previous compatibility check found Procgena targeting Bevy 0.20.1 while published big_space support lagged; recheck at adoption, do not pin an unverified version or downgrade Bevy. No dependency is added now.

**Affected:** ROADMAP Foundations and dependencies, CT5/CT7/S1, `D1.md`, `terrain/plan.md` Bevy design, all runtime crate contracts; `procgena_terrain_bevy/src/lib.rs` and streaming; `procgena_core_bevy` shared instancing; `procgena_biome_bevy`, plant GPU buffers, impostors and game integration. `big_space` is not a noise grid or terrain storage dependency.

### A10. Ecotopes own placement layers and entries (EL)

**Before:** five compositional levels (World, Biome/Terrain, Ecotope, Scatter, Asset); separate `.<asset>_scatter.yml` recipes, per-asset Scatter adapters, user-defined Scatter trait as extension point, and placement options such as `TreeStand` on asset recipes. This changed independently in the repo's 26 November EL decision and was explicitly confirmed in this conversation.

**Replacement:** four compositional levels: World → Biome/Terrain → Ecotope → Asset. The Ecotope's `layers:` map contains keyed placement layers, each with one of the closed set of algorithms (`points`, `cover`). Its keyed `entries:` map associates assets with their placement options. A `points` layer may mix kinds, for example trees and boulders sharing spacing and exclusion. Candidate selection is order-independent, driven by entry-specific ranks and density margins under the EL contract. `cover` draws a density field (plants) and does not leave footprints. Layers own algorithm settings, priority and clearance; entries own asset references, density, spacing, slope and other placement settings. New placement algorithms are changes to Procgena, not user-supplied Scatter hooks. Users extend content through mesh entries or custom asset generators returning specimens from options and seed.

Identity chain: World → region/Biome → Ecotope key → layer key → entry key. Each named child is explicit; recipe references are values, not identities. Copy addresses use region, Ecotope, layer, world cell and index; the winning entry is derived from the address, not stored as another identity component. Preserve stable part paths and shared specimen pools. A recipe rename with references updated does not reseed placement; a child-key rename changes the named child's identity. Changing asset characteristics or placement settings can legitimately change survival/spacing/footprints; a recipe swap does not by itself reseed candidates, but is not a promise of identical realized placement if inputs differ.

Preserve D2's bounded dependency and discrete placement contract: world-anchored cells, rank-based candidate filtering, exact hard exclusion, bounded K_d spacing, mask reach and cross-region priority ordering. Move those rules inside the algorithms instead of erasing them. Mixed layers require an explicit level policy; do not silently let entries compete using camera-dependent ground. No general `Box<dyn Scatter>` slot remains in Ecotope. Legacy standalone Scatter APIs and old recipe migration remain undecided in EL; do not delete them merely from this architecture change. The exact settings structs, `cover` execution mechanism and attraction to higher layers remain subsystem decisions.

**Affected:**

- `ARCHITECTURE.md`: hierarchy, Scatter/Ecotope descriptions, interfaces, seeds, placement/loading, extensions, recipes, copy address terminology, examples, naming and architectural TODOs.
- `ROADMAP.md`: C1/C2/C3a status remains history; EL and C3 define the target; revise F3 Scatter recipe references, B1/W1/S1, GP and R3 interfaces, X1 hooks, studio editor milestones, and dependencies. Do not resurrect the `Scatter` extension hook in C3/P4 or GP. Preserve legacy asset API decision as open.
- `docs/decisions/ecotope-layers.md`: retain as the primary EL record; amend it only for placement-level policy and integration with the new TINs when those details are settled.
- `docs/decisions/D3.md`, `C2-plan.md`, `C1.md`, `D2.md`: note supersession of Scatter-as-type, identity fallback and extension API. Keep spacing, deterministic placement, seed salts, stable-address rationale, priorities and specimen budgets.
- `docs/decisions/saved-file-format.md`, `procgena/studio_plan.md`, recipe catalogue and metadata docs: remove standalone Scatter file kind from the target; represent layers/entries inside Ecotope YAML; import/rename does not rewrite keys to keep seeds. Preserve old bundle and file migration questions.
- `tree/docs/scatters.md`, `plant/docs/scatters.md`, `plant/alignment_plan.md`, asset crate plans and `procgena_biome/src/ecotope/`: distinguish legacy APIs from composition target. `TreeStand` moves into entry options. Reusable placement code stays useful. Custom mesh/generator extensions now use entries.
- `docs/decisions/ecotope-gpu.md`: update execution unit to Ecotope algorithms/layers and specimen generation, without discarding measurements or reopening the general GPU placement direction.

### A11. Independent Biome painting and far-cover rendering

**Before:** GM0–GM5 designed terrain material catalogue/default painting, Biome base ground, Ecotope material layers and placement-dependent ground paint; dense per-chunk weight textures were the default. The first architecture/MopMesh plans retained these ideas. BP now explicitly supersedes the old painter in the repo.

**Replacement:** the Biome determines what the ground is made of using terrain labels/segmentation and relevant terrain-derived attributes. Painting is independent of actual placed assets and their masks. TIN vertices carry canonical soft landform class weights; wet areas already have landform classes, not a duplicate wetness field. Interpolated normals, height, aspect and noise support fragment-level material blending. No dense per-chunk segmentation/weight raster by default. A coarse 4–8 m raster is an optional representation for a pattern not adequately represented by geometry or simple fields; raw curvature/convexity attributes are only added if material rules demonstrably need them.

The conversation adds an explicit separation: **far vegetation tints, canopy surfaces and grouped vegetation impostors are cover rendering products**, not authoritative ground-material layers. They may derive from realized copies where affordable, or deterministic Ecotope coverage for distant approximations, without generating individual objects beyond placement range. A renderer may composite the cover colour into the visible terrain, but this must not change the Biome material definition, material queries or placement. A vegetation edit can invalidate affected cover proxies, not Biome paint. The exact far-cover approximation and edit rebake policy remain open.

**Affected:** ROADMAP BP, FF, CT-T stage 2, GPU-T3, retired GM0–GM5/GPU2, demo far forest tint; `docs/decisions/ground-materials.md` (keep superseded header/history); `docs/decisions/terrain-gpu.md` painter inputs; `terrain/plan.md` terrain appearance; `docs/decisions/ecotope-layers.md`, `procgena/studio_plan.md` ground-layer editing bones and texture library; `docs/demo-lumberjack-plan.md`. Do not restore the old paint model just because disconnected studio editing or texture catalogues remain. Material ownership, far-cover rendering and texture infrastructure are separate concerns.

### A12. Classification at explicit spatial scales

**Before:** analytic source labels and slope, or one canonical segmentation assumed to serve all distances. Current CT-T says labels read per level, with the level for Biome/Ecotope rules unresolved; BP evaluates the same rules for placement points and material vertex weights.

**Replacement direction:** Terrain owns descriptive landform classes and measurements; Biome owns interpretation into materials and Ecotope coverage. Placement eligibility reads its fixed canonical placement level, display appearance reads the currently rendered level, with explicit physical measurement scales and shared class definitions. Do not interpret a fine-scale cliff and a coarse-scale cliff as interchangeable facts. Do not use raw discontinuous face gradients as the only ecological slope. The exact smoothing/stencil, scale selection, neighbourhood and edge policy need specification. The canonical classification level (or combination of scales) for shared Biome/Ecotope coverage is still open and must not depend on the camera. Otherwise layers could disagree about what Ecotope they occupy, or forest coverage could change when LOD changes. Upstream biome selection continues to use world fields rather than depending on final TIN classification.

**Affected:** CT-T stage 2 and open choices, G4, BP, GP, B1/W1; `terrain/terrain_lod.md`, `terrain/plan.md` Classification and labels, `docs/procgena-canonical-tin-design.md` §§11–12, `terrain/cheap_borders.md` label-stencil policy. Preserve the repo's current border stencil choice as a separate decision to revisit if canonical cross-border queries require it. Do not claim a resolved classification algorithm or new cross-region stencil requirement.

### A13. Proper terrain features with level-aware effects (TF)

**Before:** roads/rivers embedded in plan and carve, plus Rough/Mid/Fine feature tiers and Fine-only constraints. Older docs also demand region boundaries as triangulation constraints. Current TF and CT-T already supersede those structures; the user confirmed the update.

**Replacement:** planned, spatially bounded terrain features expose identity, lines and breaklines, carve/evaluation function, keep-off vectors, crossings and ports. Each declares an edge level (highest level retaining explicit feature edges) and a carve level (highest level sampling its ground effect). Defaults from the repo: roads edges through level 1/carve through 2; rivers/ponds edges through 2/carve at all levels. Defaults are not architectural absolutes. A finer child may activate new features; A03 requires resampling and constraint installation. Feature vectors remain valid for placement exclusion even when a coarse TIN does not retain their edges. Rivers and roads share the general interface without conflating their semantic planning rules. Sparse volume/mesh features remain possible for caves, overhangs and rock outcrops; do not require volumetric terrain everywhere.

Road/river semantics and pre-construction plans remain independent of final terrain realization. Roads crossing water produce linked crossing nodes/POIs; later systems fill bridges, not the road builder. Feature intersections and composition use robust, deterministic rules. Chunk borders at each level remain mandatory geometric constraints; smooth region boundaries are not (D6c retained). Preserve semantic feature IDs across clipping and levels. TF depends on MopMesh according to the latest roadmap; do not mark it implemented. Existing features-on CPU streaming regression and disabled-default status remain in the historical milestone record.

**Affected:** ROADMAP TF, CT3/CT4, CT-T, TE7, RB4/RB5; `docs/decisions/terrain-features.md` §§3, 6–9, 11; `terrain/plan.md`, `terrain/world_plan.md`, `terrain/edit_cache_plan.md` tier references; TIN design §§1, 6, 8–10, 21.3; road redesign §§10.1, 10.5–10.6, 11, 14, 17. Replace mandatory R∩C/region patch text; retain road alignment and cost model, shared ports and canonical constraints. `docs/coordination/tin-road-decisions.md` is already updated for TF and crossing nodes; do not overwrite them.

### A14. Independent geography, terrain continuity and Ecotope continuity

**Before:** region edges are broadly warped and negotiated with several expensive relief convergence mechanisms. Earlier architecture implied slope continuity and negotiation even where source relief is identical. TB introduces shared profiles and an equivalent-relief fast path; world-generation revision 3 proposes conditional edge warp. The user indicated this direction was promising but not settled, then requested the architecture update incorporating the recommendations.

**Replacement direction:** separate three policies. World owns geography and symmetric edge geometry; WorldTerrain owns geometric height continuity; Biome/Ecotope owns cover continuity. Region identities and the unwarped adjacency graph stay stable, even if boundaries are geometrically unwarped or terrain stitching is skipped. For equivalent effective relief, sample the same world-seeded field and elide redundant stitching wherever safe. For non-equivalent relief, use shared one-dimensional profiles and corner targets from resolved settings; height must agree but cross-slope creases are permitted. Preserve relative-edge/corner fallbacks and crossing agreements. Neighbour plans do not need one another's completed state.

| Adjacent regions | Edge warp direction | Relief stitching | Ecological negotiation |
|---|---|---|---|
| Same Biome recipe and equivalent Terrain | Elide | Elide where continuity is established | Retain |
| Different Biome recipes, equivalent Terrain | Retain where useful | Elide where continuity is established | Retain |
| Different effective Terrain | Retain where useful | Shared profiles and corner agreements | Retain |

Do not merge regions. Same Biome type does not mean same Biome instance or regional seed. The geometry policy does not disable feature ports or Ecotope spacing/exclusion. Effective terrain equivalence, corner fallback scope, migration/versioning and point-pin ownership require explicit decisions. In particular, TB's current relief equivalence `(default_seed, base)` is not automatically a sufficient test for skipping every kind of feature or geometric processing. Site jitter is separate from edge warp and stays.

**Affected:** `terrain/cheap_borders.md` (retain TB result and measurements; supplement policy), `docs/procgena-world-generation-plan.md` §§3, 6.1, 7, 9, 11, `terrain/world_plan.md`, `terrain/plan.md` seam protocol, D4/D5, ROADMAP TB/W0/W1/B1, `docs/coordination/away-decisions-2026-11-26.md`. Do not present conditional warp or the new selector as already built; their algorithm and versioning remain review items.

### A15. Bounded field-conditioned Biome selection

**Before:** W0 selects region Biomes using authored pins, ordered field rules and fallback. The current world-generation proposal introduces weighted suitability and bounded deterministic synchronous neighbourhood updates. It is not yet a replacement implemented by the existing selector.

**Replacement direction:** broad world-seeded fields (E, ruggedness, moisture and any explicitly configured climate selectors) feed suitability/prevalence and soft neighbour preferences. A fixed, finite number of synchronous updates produces regional assignments. Selection runs on the unwarped canonical region graph, before final warp/terrain construction; it is not a mutable global solver, hard WFC constraint or exploration frontier. Authored pins remain fixed, elevation bumps remain separate, and a region can be requested alone with a bounded dependency neighbourhood. Same-recipe neighbouring regions retain independent instances and seed chains. World owns the selection settings and production Studio preview; `WorldTerrain` gets resolved terrain and boundary policy without depending on Biome types.

The exact weighting, affinity table, number of iterations, compatibility/migration mode, and position-pin ownership are not settled in the conversation. The repo's proposal to resolve point pins on the unwarped graph is a sensible way to avoid cycles, but is not approved as the final semantics. Retain legacy rule mode until a versioned switch is defined. Do not infer that climate simulation is required.

**Affected:** `docs/procgena-world-generation-plan.md` (keep primary selector design), `terrain/world_plan.md` Choosing biomes, `ROADMAP.md` W0/B1/W1/D4, `docs/decisions/D4.md`, `D5.md`, `procgena/studio_plan.md`, WorldOptions/World recipes and regional preview. This is an integration of the proposal with the target architecture, not a new selection algorithm chosen here.

### A16. Scheduling, cache, streaming and publication rules

**Before:** one-chunk-at-a-time CPU TINs, regular far meshes, Rough/Mid/Fine promotions, separate Scatter loading, and potentially camera-specific source products. The repo already removes Rayon from the terrain crate (TS), defines draw/build union and parent stand-ins in CT-T, and uses content-keyed stage caching (TE3).

**Replacement:** preserve caller-thread CPU routines and host-owned scheduling. Batch work across GPU arenas and drive it through stable dependencies. Drawn set plus build-radius/placement/query requests and required canonical ancestors determine realization demand; no camera or frame budget enters content identity. A parent covers its child area until all four child areas are drawable; do not permanently draw a parent in place of requested ready children. Keep canonical parents needed for other requests, even if no longer drawn. On revision change publish coherent new coverage, rather than adjacent old/new revisions. Cross-level skirts depend on drawn neighbours; same-level boundary contracts stay exact. Re-rest displayed copies in the same transition. Asset promotion to a Bevy entity is a separate concept and remains valid (do not confuse it with terrain parent promotion).

Cache regional plans, source descriptors, edge contracts, canonical geometry per level and parent dependency, query/label products, placement-layer results, specimen pools, Biome paint inputs and far cover products separately. Invalidation follows content dependencies, not camera movement or rebasing. A child derived from a changed parent may need rebuilding even if its own region input appears unchanged; specify dependency granularity rather than assuming inheritance is free. Edits to ground or feature constraints propagate to affected levels/edges/descendants and downstream placement; cover-only edits do not rebuild TINs or Biome paint. Work budgets, bounded memory, cancellation, failure states and asynchronous bulk transfers govern latency and residency. Retain CPU reference, export and headless access.

**Affected:** ROADMAP TS (retain), TE2/TE3/TE3b/TE7, CT5/CT7/CT-T, GP/S1/FF, `terrain/edit_cache_plan.md`, `terrain/terrain_lod.md`, `terrain/load_profile.md`, `docs/decisions/terrain-gpu.md`, `docs/decisions/ecotope-gpu.md`, shared Bevy instancing and cache code. Preserve existing measured CPU speedups and regressions. Do not claim that GPU sampling automatically obsoletes footprint invalidation or CPU query caches.

## 4. Proposed replacement decision records

These concise blocks can be used to amend the roadmap gate and decision documents. They summarize the confirmed direction; implementation-specific parameters still need qualification.

### D6a — numeric reproducibility (amended)

> Retain a deterministic CPU reference and fallback, stable world/content identity, and canonical serialization. GPU H* and topology construction are first-class production paths. Qualify the floating-point source and topology numeric profiles, including the allowed cross-backend equivalence and compatibility rules. Do not make a full fixed-point H* rewrite a prerequisite; use exact/discrete arithmetic where a particular operation requires it. Same-platform reproducibility remains the initial baseline, with broader parity subject to conformance. Unsupported backends must not silently alter canonical content.

### D6b — authority and hierarchical realization (amended)

> The TIN is the authoritative realized ground at every canonical chunk level. H* is the source the TIN construction pipeline samples, not an alternative runtime ground. A placement layer uses its designated canonical level for stable location, slope and eligibility. Level 0 supplies physical collision; visual copies re-rest on the canonical TIN currently drawn. Feature semantics and vector keep-off are read from their independent plans. Every finer canonical level is constructed from the prescribed committed coarser baseline through progressive refinement; publication and camera scheduling cannot change content. An unfinished refinement does not determine persistent placement.

### D6c — constraints (retained, clarified)

> Chunk borders at each level are canonical geometric constraints; region boundaries are not required mesh edges. Actual feature breaklines are constraints where their edge level requires them. Shared same-level edge contracts are exact. Parent-to-child construction reuses work but does not require permanent nesting of every edge or vertex. Cross-level draw seams are presentation products.

### D6d — geometric units and coordinate representation (superseding cm)

> All geometric units are metres. Canonical vertices are chunk-local f32 positions, with deterministic origins and vertical anchors where necessary. CPU world coordinates use f64; chunk addresses and discrete identities use integers. Fixed-point arithmetic is available where required for exact decisions, not mandatory as vertex storage. Use signed i32 shader noise lattice addresses and f32 fractions within a validated extent/frequency envelope. Version and qualify the new canonical profile. This supersedes the previous mandatory mm and cm encodings without rewriting historical CPU results.

### GPU and MopMesh — production direction

> GPU H* evaluation and GPU-resident progressive adaptive TIN construction are core capabilities, regardless of the current CPU build cost. The CPU retains bounded region/feature planning, scheduling, reference construction and fallback. MopMesh supplies reusable topology operations; Procgena supplies terrain policy and canonical level semantics. Prioritize the GPU source and topology integration and validate it against the CPU reference. Do not defer the entire effort behind a fixed-point rewrite or a CPU-too-slow contingency.

### F4 — coordinate bridge and optional big_space (suggested milestone)

> Establish shared world/local/scene coordinate conversion in the engine-independent coordinate contract and Bevy integration. Support ordinary transforms and eventual optional big_space adoption after compatibility and integration qualification. Keep engine-free crates and MopMesh independent of big_space. Origin shifts affect scene/render/physics state only, not generation.

### EL, TF and BP — retain and cross-reference

EL already establishes Ecotope layers/entries; TF already establishes feature edge/carve levels and vector exclusions; BP already establishes independent Biome painting. Add cross-references to the canonical hierarchy, float profile and new GPU design. Extend BP/FF with the independent far-cover rendering contract; leave classification level and approximation details open. No need to create competing decision records for already agreed repo decisions.

## 5. Roadmap reconciliation and proposed work order

Do not reset completed CPU milestones. Record the new target and add dependencies, with a separate migration/qualification track. This is proposed sequencing, not a report of new completed work.

| Roadmap area | Required edit |
|---|---|
| Decision gates and overview | Replace active D6b/D6d; amend D6a and retain D6c; describe four compositional levels; add GPU production target and dependency on MopMesh. |
| F1–F3 | Keep foundations, hashes, seed keys and YAML history; F3 Scatter-file language becomes legacy/EL migration. |
| F4 (new, proposed) | Float-metre coordinate/numeric profile, shared scene bridge, optional big_space integration. First two stages do not depend on big_space availability. |
| CT0–CT2 / CT-A | Preserve existing completed CPU reference, adaptive sampling measurements, current cm profile; add versioned float-profile migration and compatible reference tests. |
| CT-T | Keep already approved canonical-per-level design, placement/build radii, draw rules and CPU status. Add prescribed parent-to-child inheritance; revise stage 2 numeric assumptions and stage 6 entirely. |
| CT3/CT4, TF, RB | Preserve semantic feature/road planning and constraints. TF waits on the required MopMesh interface; feature-level activation integrated in child refinement. Road builder does not depend on final carved ground. |
| CT6–CT9 | Move H* WESL sampling and MopMesh topology early, in parallel where independent; develop canonical GPU refinement, resident products, then profile/conformance activation. CT8 no longer merely optional GPU research. |
| GPU1/GPU2/GPU-T | Fold useful preview/derived-products work into GPU TIN pipeline. GPU2 retired with old paint. Replace bare regular far ground and packed cm assumptions; keep relevant shading/culling/shadow investigations. |
| TE2/TE3/TE3b/TE7, TS, TB | Preserve host CPU scheduling, cheap border improvements, content caching and draw selection. Remove obsolete tier promotion assumptions. Extend cache ancestry and coherent publication. |
| EL/C3/GP | Implement keyed layers/entries and built-in algorithms; no public custom Scatter slot. Add level-specific canonical query dependency and retain bounded exact exclusion. |
| G4/BP/B1/W1 | Share classification definition; separate placement-level queries from render-level attributes and Biome paint. Decide coverage-level policy. |
| W0/D4/D5 | Integrate bounded selector and conditional-warp direction after confirming pin/equivalence/migration details; preserve region/scale semantics. |
| S1, R2/R4, FF | Shared request graph, render-origin bridge, GPU-resident terrain/placement, stable copy re-resting and independent far-cover products. Keep asset identity, promotion and specimen chain. |
| Studio / saved-file formats | Ecotope map-key editing, World settings/preview, migrate legacy recipes explicitly, preserve texture/project infrastructure, distinguish view controls from content settings. |

Suggested dependency order:

```mermaid
flowchart TD
    F[Versioned float-metre coordinate contract] --> H[Split-coordinate GPU H*]
    F --> C[CPU reference profile and seam tests]
    F --> O[Shared Bevy coordinate bridge]
    O --> B[Optional big_space adapter]
    M[MopMesh topology and constraint integration] --> P[Progressive canonical TIN passes]
    H --> P
    C --> P
    P --> T[Parent-child canonical hierarchy]
    T --> Q[Resident terrain queries and labels]
    T --> R[Draw selection and rest-height publication]
    T --> TF[Level-aware terrain features]
    Q --> E[Ecotope layers and placement]
    Q --> BP[Independent Biome paint]
    E --> FF[Specimens and far-cover rendering]
    O --> R
    R --> V[Integrated conformance and performance]
    TF --> V
    FF --> V
    BP --> V
```

The graph is intentionally high level: GPU H* and MopMesh synthetic/pre-sampled topology can be developed independently; feature descriptors and basic constraints can be tested before the complete TF migration. Keep existing CPU per-level and CT-A builders as measurement baselines. No circular dependency between the final ground TIN and the upstream road/river plans.

## 6. Repository file-by-file update index

This index consolidates the affected active documentation. Use the IDs above for exact replacement guidance. Paths are relative to repository root and refer to existing files except where marked new. When amending a historical record, add a supersession note instead of rewriting the history of the earlier decision.

| File | Affected parts | Change IDs / action |
|---|---|---|
| `ARCHITECTURE.md` | Entire root onboarding document | Replace with `ARCHITECTURE-v3.md`; retain roadmap/history elsewhere. A01–A16. |
| `ROADMAP.md` | Gates, dependency graph, milestones, parallel-work table, old open questions | A01–A16; see §5. Keep completed status and known regressions. |
| `README.md`, `CLAUDE.md` | Workspace table, developer rules and file links | A04/A05/A09/A10/A11/A16; align with new hierarchy/coordinate/CPU/GPU ownership without claiming work done. |
| `docs/procgena-canonical-tin-design.md` | §§1–7, 8–16, 17, 20, 21 | A01–A08/A13/A16; major revision, especially D6, hierarchy, GPU production, coordinates and parity. |
| `docs/procgena-road-builder-redesign.md` | §§4, 10.1, 10.5–10.6, 11, 14, 17 | A01/A03/A05/A07/A13; preserve route planning; remove region patch constraints; apply level-aware features. |
| `docs/procgena-world-generation-plan.md` | §§3–7, 9–11 | A10/A12/A14/A15; integrate Ecotope terminology, preserve open selector decisions. |
| `docs/coordination/tin-road-decisions.md` | D6a/b/d, CT0–CT2 and features | A01–A07/A13; update decision summary, preserve cm implementation history. |
| `docs/coordination/away-decisions-2026-11-26.md` | Tentative TIN authority, GPU questions, terrain paint and level notes | A01–A07/A11–A14; annotate superseded questions and retain coordinator-default review status. |
| `docs/coordination/rb5-plan.md` | Constraint geometry and canonical integration | Audit A05/A13; don't change road semantics or unrelated encoding without evidence. |
| `docs/coordination/doc-sweep-2026-11-25.md` | Old path references and historical sweep | Link new architecture/decision record; preserve prior sweep as history. |
| `docs/decisions/README.md` | Decision index | Add this reconciliation and revised MopMesh design; mark old GPU/paint/Scatter sections superseded. |
| `docs/decisions/terrain-gpu.md` | Bottom line, steps, resident buffers, CPU/GPU split, scoring, parity, open questions | A03–A08/A11/A12/A16; major revision. |
| `docs/decisions/terrain-speedup-options.md` | CPU optimization proposals | Retain evidence; note A04 does not undo useful CPU reference work. |
| `docs/decisions/terrain-features.md`, `terrain-features-review.md` | Feature lifecycle, queries, tiers, cover terminology | A01/A10/A13; TF takes precedence. |
| `docs/decisions/ecotope-layers.md` | Primary EL decision | A10 retain; add A02/A12 integration and open placement-level schema question. |
| `docs/decisions/ecotope-gpu.md` | Pipeline and execution ownership | A04/A07/A08/A10/A16; preserve profile measurements. |
| `docs/decisions/D1.md` | World coordinate and shared crate rules | A05/A09; f64 world Ground contract remains. |
| `docs/decisions/D2.md`, `C1.md`, `C2-plan.md` | Placement primitives, Scatter trait, CPU queries | A02/A07/A10; retain algorithms and exact discrete rules, retire standalone abstraction as target. |
| `docs/decisions/D3.md` | Child keys, mix entries, identities, seed and specimen rules | A10; EL takes precedence over recipe-key fallback and Scatter terminology. |
| `docs/decisions/D4.md`, `D5.md` | Regions, shape, scale and selection | A14/A15; no new scale-class numbers or hard selector settings. |
| `docs/decisions/IX-plan.md` | Asset LOD and distant cover integration | A09/A10/A11/A16; retain game_level, specimen/LOD identity and bake chain. |
| `docs/decisions/ground-materials.md` | Historical GM model | A11; already superseded, retain its history; link BP and separate far cover. |
| `docs/decisions/saved-file-format.md` | File kinds, import/rename, identity | A10; keyed entries not recipe-derived identity, migration still open. |
| `terrain/terrain_lod.md` | Model, stream, rest height, open choices, migration | A01–A05/A08/A12/A13/A16; preserve default radii and existing CPU results, add inheritance. |
| `terrain/plan.md` | Coordinates, seams, labels, chunks, Bevy, phases | A01–A09/A11–A14/A16; source vs TIN, float profile, feature levels, new shader construction. |
| `terrain/world_plan.md` | World fields, region selection, seam and terrain-source API | A01/A10/A14/A15; keep WorldTerrain independent. |
| `terrain/cheap_borders.md` | Equivalent relief, profiles, corners and stencil policy | A12/A14; no unnecessary rewrite of TB. |
| `terrain/edit_cache_plan.md` | GPU, parity, previews, tiers, feature edits and cache | A03–A09/A11/A13/A16; retain content-keyed stages, remove obsolete GPU/paint/tier assumptions. |
| `terrain/load_profile.md`, `terrain/roads_baseline.md`, `terrain/roads_plan.md` | Existing performance data and planning/ground split | Keep measured history; audit A01/A04/A05/A13 and add new benchmark references. |
| `plant/docs/terrain.md`, `plant/alignment_plan.md`, `plant/docs/scatters.md`, `tree/docs/scatters.md` | Ground inputs, legacy Scatter APIs, placement/LOD and GPU coordinates | A02/A07/A09/A10/A12; document new layer integration without prematurely removing legacy APIs. |
| `tree/PLAN-tree-grove.md`, asset plans/READMEs, fruit/plant rendering docs | Standalone scattering, draw range, attachments and runtime integration | A09/A10/A11; audit examples and terminology, preserve asset-specific algorithms. |
| `procgena/studio_plan.md` | Editing, layer schema, paint and World preview | A09–A12/A15; keep project/bundle/texture infrastructure. |
| `docs/demo-lumberjack-plan.md` | Ground/placement and far forest tint | A01/A02/A10/A11; consume canonical terrain and independent cover appearance. |
| `docs/procgena-mopmesh-terrain-plan.md` (**new**) | Earlier conversation plan (not yet in repo) | Revise `procgena-mopmesh-terrain-plan-v2.md` before adding: replace single-fine-level authority, old tiers and GPU2/paint assumptions; add parent ancestry, EL, BP, TF, CT-T and new decision references. |
| `docs/coordination/architecture-reconciliation-2026-11-26.md` (**new**) | This change record | Retain as dated history and implementation handoff. |

Not every asset README or source comment was checked line by line; rows marked audit identify follow-through work, not verified contradictions at every location. Search for legacy terms in §7 rather than applying blanket replacements.

## 7. Code and documentation migration audit

The architecture change is not a request to implement everything in one commit. The following are concrete review targets and search terms for subsequent workers. Paths below describe areas of the existing workspace, not invented MopMesh modules.

| Area | Existing locations / search terms | Required audit |
|---|---|---|
| Canonical encoding | `terrain/crates/procgena_terrain/src/tin/`, `Cm`, `CmHeight`, `SamePlatformV2`, `Mm`, `MM_PER_M`, `centimetre` | New versioned float profile; keep legacy reference/tests; audit rounding, predicates and encoding. |
| Source sampling | `noise.rs`, `hash.rs`, `options.rs`, `scale.rs`, `relief.rs`, `elevation.rs`, `border.rs`, `converge.rs`, `carve.rs`, `world.rs` | Split coordinates, range envelope and level-specific immutable descriptors; no global-f32 cast. |
| Hierarchy and geometry | `chunk.rs`, `tin/refine.rs`, `tin/contract.rs`, `tin/cdt.rs`, `tin/product.rs`, `FeatureLevel`, `ChunkKey` | Prescribed ancestry, reuse validity, child boundary constraints, deterministic refinement and queries; no permanent parent substitution. |
| Terrain integration | `terrain/crates/procgena_terrain_bevy/src/lib.rs`, `stream.rs`, `GlobalTransform`, `.as_vec3()`, `BuildRadii`, `Transitions`, `stand_in` | Recover world camera, scene coordinate bridge, build union and ancestry, draw publication, origin-relative buffers and skirts. |
| Ecotope | `procgena_biome/src/ecotope/`, `ScatterKind`, `Box<dyn Scatter>`, `ScatterInput`, `TreeStand`, `MeshScatter`, `scatters:`, `entries:` | Move target composition to EL; keep reusable algorithms and explicitly migrate schema/API consumers. |
| Stable placement | `procgena_core::scatter`, `CopyAddress`, `AddressPrefix`, `ChildKey`, `SpecimenId`, `K_d` | Preserve seed/address/spacing contract, use layer identity; qualify canonical ground dependencies and CPU queries. |
| Labels and paint | `Landform`, `Flags`, `Measures`, `GroundSite`, `annotate`, `segmentation`, `ground_layers` | Explicit canonical query level and scale; BP vertex attributes, shader interpretation, no placement-dependent ground painting. |
| Runtime rendering | `procgena_core_bevy`, `procgena_biome_bevy`, plant Bevy shaders, `procgena_impostor` | Scene-frame consistency, resident TIN queries, re-rest, far cover; retain asset LOD/specimen identity. |
| Planning | `graph.rs`, `world.rs`, `procgena_world`, `RegionId`, `BiomeRules`, `ports`, `seam`, `FeatureLevel` | World selection before geometry, boundary policy, independent feature semantics, no neighbouring full-plan dependency. |
| Studio and content | `procgena/`, `.ecotope.yml`, `.<asset>_scatter.yml`, project/manifest and metadata | EL editing, explicit child keys, preview, migration and optional positioning integration. |

Search active docs for `H* decides`, `only Fine`, `Rough`, `Mid`, `integer centimetres`, `integer millimetres`, `fixed-point H*`, `GPU CDT research`, `R ∩ C`, `no cross-level refinement`, `Scatter recipe`, `your own Scatter`, `ground weights`, `GM0`, `GPU2`, `far forest tint`, `Rayon`, and `GlobalTransform`. Many hits describe valid historical work or retained discrete arithmetic. Review context; do not globally replace words such as Scatter, centimetres, promotion or analytic. Asset promotion, integer placement, pre-construction H*, old benchmark profiles and documented history remain valid.

## 8. Qualification and remaining decisions

The direction is agreed, but the following are not established implementations. Keep them in the appropriate subsystem design or milestone rather than prematurely declaring them solved in the root architecture.

| Topic | Decision / evidence needed |
|---|---|
| MopMesh capability | Inspect actual source/API, topology and constraint edits, patch conflict and allocation model, WESL/WGPU portability. Benchmark representative small chunks batched together. |
| Canonical ancestry | Finite root policy, deterministic child seed extraction, parent cache dependency and edit invalidation, copy-on-write vs rebuild. |
| Accuracy | Level-specific error policy, probe coverage, off-lattice validation, feature tolerance and explicit unresolved results. No universal 1 cm requirement or continuous guarantee inferred. |
| Numeric profile | Canonical float representation, vertical anchors, robust predicates, CPU/GPU backend interoperability and serialization migration. |
| Noise address limits | Supported world extent, minimum effective wavelength and maximum transformed displacement, i32 carry and neighbour headroom, fallback policy. |
| Same-level seams | Shared samples/edge contracts, corner and feature intersection agreement, consistent local-coordinate conversions and normals. |
| Classification | Exact physical scales, ecological slope estimator, shared Biome/Ecotope coverage level, labels at edges and mixed-entry layer placement-level schema. |
| Biome selection and seams | Effective terrain equivalence signature, mixed-corner fallback, weighted selector parameters, point-pin ownership, old-world migration/versioning. |
| Ecotope internals | Exact layer settings, old standalone APIs/recipe migration, attraction policy, `cover` execution and per-layer query products. |
| Far cover and materials | Cover proxy source, transition and edit rebake policy; whether BP needs raw shape or coarse raster; no placed-copy dependency for ground paint. |
| big_space | Compatible Bevy version, cell size, grid roots, origin and physics adapter, multi-view/custom GPU buffer integration. |
| Budgets | Real CPU/GPU time, memory, queue latency, off-camera build/query demand and frame budgets. Defaults are tuning, not measured MopMesh claims. |

Benchmark existing CPU `tin_cost` and `tin_levels` and proposed GPU versions on plains, hills, mountains, mixed-region boundaries and feature-heavy terrain. Compare cold/warm builds, ancestry reuse, H* sample count, topology work, off-grid error, triangle count, same-level seams, CPU/GPU parity, time to first visible/playable terrain, placement-level disc realization, re-rest transition and origin-shift correctness, memory and frame latency. Include reference and fallback tests, random request order, cancellation, eviction/reload, edits, boundary intersections, near-degenerate geometry and supported low-end/discrete GPUs. Keep measured results tied to the exact profile/settings and workload; do not claim the GPU port inherits published CUDA RXMesh speedups.

## 9. Acceptance checklist for the documentation change

- [ ] Root `ARCHITECTURE.md` is replaced with the onboarding-oriented v3 description, not the old chronological design log.
- [ ] D6a/b/c/d in roadmap and decision summaries match the revised authority, float-metre and GPU qualification direction.
- [ ] CT-T explicitly describes parent-to-child canonical refinement and retains fixed placement levels, draw union, rest height and no permanent parent substitution.
- [ ] H* GPU port and MopMesh are central planned work, not contingent on CPU speed or wholesale fixed-point H*.
- [ ] Old integer cm/mm CPU milestones and benchmark results remain accurate historical records; new numeric profile work is separately tracked.
- [ ] TF, EL and BP are retained and linked as primary records, with their superseded legacy assumptions annotated.
- [ ] Ecotopes have keyed layers/entries, not independent Scatter recipes or arbitrary Scatter extension slots. Legacy APIs are not prematurely deleted.
- [ ] Ground paint is Biome-owned and independent of placement; separate far-cover render products are documented.
- [ ] World/terrain/ecological continuity are distinct; proposed selector and warp details remain explicitly open where not settled.
- [ ] Optional big_space integration is isolated to the Bevy coordinate bridge; no dependency/version promise before qualification.
- [ ] Revised GPU terrain design replaces the earlier conversation's v2 plan before being added to the repo; links resolve to current filenames (e.g. `docs/decisions/terrain-features.md`, not the removed `terrain/features_plan.md`).
- [ ] Existing implementation status, failure modes, performance data, compatibility and user-review defaults are preserved. No new work is marked built on the strength of this architecture alone.

## 10. Review scope and primary sources

Repository review is pinned to commit `05aad13` as above. Primary references:

- [Roadmap](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/ROADMAP.md) — D6, CT-A, CT-T, TF, EL, BP, TS, TB, GPU and streaming.
- [Canonical TIN design](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/docs/procgena-canonical-tin-design.md) — numeric, constraint, refinement and GPU decisions.
- [Terrain levels](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/terrain/terrain_lod.md) — per-level canonical meshes, placement, build/draw union and rest height.
- [Terrain GPU plan](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/docs/decisions/terrain-gpu.md) — CPU/GPU division and fixed-point prerequisite now superseded.
- [Ecotope layers](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/docs/decisions/ecotope-layers.md) — layer/entry schema, algorithms and identity rules.
- [TIN and road decisions](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/docs/coordination/tin-road-decisions.md) — prior D6 profile, TF and linked crossing nodes.
- [Away decisions](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/docs/coordination/away-decisions-2026-11-26.md) — paint removal, tolerance defaults and earlier unresolved questions.
- [Cheap borders](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/terrain/cheap_borders.md) and [world-generation proposal](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/docs/procgena-world-generation-plan.md) — separate continuity, conditional warp and bounded selector.

The review used the actual v3 architecture and earlier MopMesh plan files and the current repository documents. The reconciliation does not claim exhaustive inspection of every source comment or every old document; the file index includes targeted follow-up audits. The actual MopMesh implementation was not available for inspection, and no code was compiled, tested, benchmarked, committed or modified in the repository. The big_space version compatibility must be rechecked when the optional dependency is introduced. The proposed F4 and work sequence are planning suggestions, not milestones already accepted in the repository.
