# Procgena: GPU-resident canonical adaptive terrain with MopMesh

> **Biome paint superseded 2026-12-29** (the user): each Ecotope owns its
> ground texture, placed by its coverage. "Biome paint" and §10.3 below no
> longer apply
> ([Architecture §9](../ARCHITECTURE.md#9-ground-materials-and-surface-appearance)).
>
> **Region borders superseded 2026-12-17** (the user): the TB border field
> (shared 1-D profiles, relative edges, corner targets, equivalent-relief
> fast path) that this plan ports to the GPU is replaced by
> [implicit region blending](implicit-region-blending.md)
> ([IB](../ROADMAP.md#ib-implicit-region-blending)).
>
> **CPU terrain deprecated 2026-12-17** (the user): the goal is all
> terrain work on the GPU, planning included, with no CPU reference or
> fallback. "Keep CPU planning" and "CPU reference and fallback" below no
> longer apply ([TR](../ROADMAP.md#tr-retire-the-cpu-terrain-height)).
>
> **Amended 2026-12-15.** Pecania is the current name of MopMesh.
> [Architecture §5](../ARCHITECTURE.md#5-terrain-from-procedural-target-to-canonical-ground)
> supersedes proposals for a runtime CPU terrain fallback. Production
> generation requires a compatible GPU. Keep CPU planning and the test
> reference. See [CT6–CT9](../ROADMAP.md) for implementation status.
> The [GPU terrain performance plan](terrain-performance.md) ranks
> construction alternatives and identifies which decisions to investigate
> alongside [progressive classification](progressive-terrain-classification.md).

**Implementation plan — 2026-11-26, revision 3 (GPU-native progressive canonical terrain)**  
**Status:** Target architecture approved in discussion; implementation sequence and qualification details proposed. Milestone status lives in [ROADMAP.md](../ROADMAP.md).  
**Companions:** [ARCHITECTURE.md](../ARCHITECTURE.md) (the architecture) and [the architecture reconciliation](coordination/architecture-reconciliation-2026-11-26.md) (decision and repository migration register, A01–A16). Repository baseline: [05aad13](https://github.com/phayes/procgena/commit/05aad13fb892b6cee788655dbce67a045f9f3564). This revision replaces revisions 1 and 2 of this plan; section 12 maps superseded repository decisions. It does not mark any GPU work as implemented.

## 1. Executive summary

The canonical constrained adaptive triangulated irregular network (TIN) is Procgena's only realized ground. H* is the deterministic construction target; it is not a competing runtime surface. Every chunk level is canonical. A layer of an Ecotope chooses a fixed placement level, independent of the camera. Rendering selects its own canonical draw level; displayed copies rest on that surface and re-rest when it changes. Fine gameplay and collision use level 0. Semantic feature plans retain their own authority.

GPU H* evaluation and GPU TIN construction with MopMesh, a WESL/WGPU port of the dynamic RXMesh approach, are central production capabilities, not optional accelerators gated on a CPU bottleneck. Keep CPU Spade-based construction as a reference and fallback. Both need a qualified, versioned numerical contract. A wholesale fixed-point H* rewrite is not a prerequisite.

The canonical hierarchy is constructed coarse to fine: each committed parent supplies the deterministic baseline for its children. Partition or clip the parent mesh, inherit eligible samples and topology, install the finer level's boundaries and newly active constraints, resample changed source domains and refine with batched GPU topology operations. A parent remains immutable while children build. Within each level, safely published partial meshes allow progressive work across passes; they never become authoritative before validation. A direct fine request follows the same prescribed ancestry as a progressive request.

Regions remain the unit of geographic and feature planning; chunks at every level are the canonical mesh/cache/query unit. GPU patches and allocation batches are implementation units. Canonical vertices use chunk-local f32 metres, CPU global coordinates f64 metres, chunk addresses i64 and GPU noise lattice addresses signed i32. Keep shared boundary data deterministic and robust geometric predicates; use exact arithmetic selectively. Prepare an optional big_space adapter at the Bevy boundary, not in core terrain or MopMesh.

The implementation also accommodates keyed Ecotope layers (`points` and `cover`), level-aware features, classification derived from canonical TINs, independent Biome paint and far-cover rendering. Regional geometry, height continuity and ecological continuity have separate policies. The classification-level policy, bounded ancestry root, numeric qualification, selector parameters and point-pin ownership remain implementation decisions, not silently settled here.

## 2. Repository baseline

The baseline is the latest repository examined in the architecture reconciliation, commit `05aad13` on 2026-11-26. Preserve historical completed milestones and measurements; distinguish the current code from the new direction.

| Area | Baseline at that revision | Implication for this plan |
|---|---|---|
| Spatial grid | `ChunkKey` has signed i64 x/z, level; width 64 m × 2^L. Regions use staggered, jittered Voronoi sites. | Retain chunk and region identities. |
| CT0–CT2 / CT-A | CPU Spade CDT, shared edge contracts, adaptive source sampling. Current D6d uses integer centimetres (`Cm`, `CmHeight`, `SamePlatformV2`), superseding the original mm encoding. | Preserve as reference; introduce a versioned float-metre profile. |
| CT-T stages 0/1/4/5 | Canonical TINs at all levels for feature-free ground, draw/build-radius union, parent stand-ins, skirts, and TIN-derived shading with shared edge-normal data. | Keep these semantics; change the construction algorithm to deterministic parent-to-child inheritance. |
| CT-T stage 6 | GPU H* and TIN construction conditional on CPU speed and fixed-point H*. | Superseded: GPU construction is central; floating-point profile qualification replaces the mandatory fixed-point prerequisite. |
| CT-A / `tin_levels` | Adaptive CPU sampling and measured per-level costs; finite-lattice/off-lattice errors can exceed nominal tolerance. | Use the existing corpus and report measured versus certified error separately. |
| TF / CT3 / CT4 | Rivers, roads, feature constraints and levels; TF awaits MopMesh. Features-on streaming regression documented; roads/rivers off by default in built-in recipes. | Keep semantic planning and roadmap history; implement level-aware constraints and carving. |
| TB / TS | Shared 1-D border profiles, equivalent-relief fast path, caller-thread terrain routines (no internal Rayon). | Port the current border field, not the superseded three-pull convergence implementation. Host schedules CPU work. |
| EL | Ecotope layers and keyed entries approved; no standalone Scatter recipe or public custom Scatter slot. | Placement consumes a canonical level per layer. |
| BP | Old terrain/ground painting and GPU2 retired. Biome paint uses labels/segmentation independently of placement. | Build resident class-weight and query products, not the retired material pipeline. |
| World generation | Revision 3 proposes bounded field-conditioned selection and homogeneous-boundary elision. | Integrate descriptor/border policy without prematurely fixing pin or selector details. |

The older code review established the noise/hash implementation: f64 transformed coordinates, i64 lattice cells, f32 fractional arithmetic, PCG3D, rotated octaves, analytic gradients/Hessians and derivative damping. Maximum octaves 12 and lacunarity 2.03; positive wavelength validation alone does not bound the i32 lattice envelope. Recheck the actual source when porting; the hash, source and descriptor contracts in section 5 are requirements, not a claim that the GPU port exists.

The workspace manifests reviewed previously target Bevy 0.20.1, glam 0.33 and wgpu 30.0.2. The terrain Bevy integration narrows chunk origins to Vec3 and reads world queries through f32 transforms. Fix the precision boundary through F4. MopMesh's actual implementation was unavailable in the previous review (inferred GitHub repository returned 404); the current roadmap names `/opt/mopmesh`. All MopMesh operations in this document are required capabilities or candidate designs, not verified API names. No build or benchmark was performed for this revision.

## 3. Authority, lifecycle and dependencies

### 3.1 One realized ground hierarchy

| Representation | Authority / consumer |
|---|---|
| World fields and semantic plans | Region/Biome identity, roads, rivers, water, feature IDs, exclusions and edits. Upstream of final terrain. |
| Preliminary planning ground | H* or a preliminary mesh used to plan roads/hydrology; not final collision or placement terrain. |
| Level-specific H* | Procedural construction target with that level's active carve effects. Sampled for TIN construction and validation, not a runtime substitute. |
| Committed canonical level L TIN | Authoritative for queries explicitly bound to L. Immutable until relevant content/profile changes. |
| Placement level | Fixed per Ecotope layer; positions, eligibility, footing and slope read this level. |
| Draw level | A committed canonical level (or temporary stand-in); display rest height follows the drawn TIN. |
| Level 0 | Fine gameplay and collision; independent of draw selection. |
| Incomplete refinement snapshot | Render-only if safe; never authoritative for placement, physics or persistent edits. |

Placement identity and horizontal position do not change when the camera approaches. Visual rest height is presentation data, updated with a draw transition. Ground-derived masks and labels read canonical geometry at an explicit level; semantic keep-off rules can also read feature vectors even when that level does not retain the feature edge. Biome selection remains upstream and reads World fields, not its own realized terrain. Missing required ground causes a realization request or explicit unavailability; never silently use H*, another level or an unfinished mesh.

### 3.2 Lifecycle

```mermaid
flowchart TD
    W[World fields, seed, edits] --> R[Regional planning and feature descriptors]
    R --> H[Level-specific GPU H*]
    R --> E[Shared edge and feature contracts]
    H --> P[Canonical root or committed parent]
    P --> C[Partition and seed child]
    E --> C
    H --> F[GPU error probes and refinement]
    C --> F
    F --> V{Level criteria satisfied?}
    V -->|No| F
    V -->|Yes| T[Validate and commit canonical level]
    T -->|Finer demand| C
    T --> Q[Level-bound queries and labels]
    Q --> A[Ecotope placement and Biome paint]
    T --> D[Draw selection and coordinated rest heights]
    T --> K[Level 0 collision]
```

A chunk progresses through requested → dependencies ready → seeded → refining → validating → committed, or failed/unmet. Parent and edge-contract versions are recorded dependencies. Work budgets and camera priorities decide when work runs, not which topology wins or when canonical criteria are relaxed. Partial snapshots are separately versioned; coherent publication protects query and render readers. A stale job from a previous edit or source/profile revision cannot publish. The CPU fallback follows the same selected canonical policy, or an explicit compatibility policy; see section 9.

## 4. Spatial ownership and coordinate system

| Unit | Responsibility |
|---|---|
| World | Seed, fields, settings, global addresses, biome selection |
| Region | Bounded relief and feature plans, border descriptors and ports |
| Chunk at level L | Canonical TIN, edge contracts, source/parent dependencies, queries, cache and invalidation |
| Placement layer | Fixed canonical level, bounded placement dependencies and masks |
| MopMesh patch | Local connectivity and topology conflict domain |
| GPU arena / batch | Physical allocation, queues and dispatch across chunks |

A level L chunk covers 64 × 2^L metres on each side. Regions are not mesh tiles; a chunk may contain several regional contributions. Only chunk borders and actual required feature constraints must be mesh edges (D6c). Region ownership is resolved from the region graph, not triangle membership.

### Regional descriptors and continuity

Keep World selection and unwarped topology upstream of final boundary geometry. The proposed bounded synchronous field-conditioned selector runs without building Terrain or Ecotopes. Conditional edge warp follows final assignments; stable region IDs, site jitter and adjacency stay intact. Same-Biome/equivalent-Terrain boundaries may remain unwarped; equivalent relief elides redundant geometric blending wherever continuity is established. For heterogeneous relief, prepare TB shared 1-D border profiles and corner targets from resolved settings, not neighbours' completed plans. Height continuity is required; cross-slope creases are allowed. Preserve mixed-corner fallbacks, feature crossings and independent Ecotope negotiation even on homogeneous boundaries.

The terrain descriptor carries resolved region settings, border profile/relative-edge data, feature indexes and conservative influence halos. The World supplies boundary policy without introducing a Biome dependency into `WorldTerrain` or MopMesh. Exact effective-terrain equivalence, point-pin ownership and selector/version migration are open; follow the World generation plan rather than inventing a second selector in terrain code.

### 4.1 Canonical geometry in metres (revised D6d)

| Quantity | Representation |
|---|---|
| Global CPU point / chunk origin | DVec2 / DVec3, f64 metres; derive horizontal origin from ChunkKey |
| Chunk address | Existing signed i64 indices and level |
| Canonical vertices | Chunk-local `[f32; 3]`, metres, Y up |
| Elevation anchor | Stable f64 metres per chunk where needed; include in canonical metadata |
| Noise lattice | i32 cell address + f32 fraction; distinct from world/chunk address |
| Mesh indices | u32 |
| Probe / edge identities | Stable discrete IDs, dyadic addresses or canonical feature keys; not rounded world-space floats |
| Render and physics transforms | Origin-relative f32 metres; never authoritative world coordinates |

Keep the existing minimum-corner horizontal chunk origin for compatibility with chunk UVs and addressing (0–64 m at level 0). A centred frame is also possible but must not change the canonical convention by camera or backend. At 64 m the f32 ULP is about 0.0076 mm; at 32 m it is 0.0038 mm. Both are far finer than the 1 cm experimental tolerance. Use a deterministic vertical anchor if absolute heights or within-chunk height range threaten the error budget. Store local coordinates directly, not converted from a render mesh. Perform global-to-local subtraction before narrowing to f32. Do not reconstruct large global f32 coordinates for H*, querying or rendering.

The former `Mm` / `MmHeight` and current `Cm` / `CmHeight` encodings remain legacy CPU references until the new profile is qualified. Version the canonical format, hashes and probe identity policy; rebuild derived terrain caches under the new profile rather than silently interpreting old bytes. Existing saved worlds that pin the old profile need a documented compatibility or explicit migration policy. Stable feature and specimen identities are independent of mesh encoding wherever their semantics permit. Keep operation-specific exact/fixed-point representations only if their need is demonstrated; do not mandate a binary quantization grid for every vertex.

Ordinary f32 accuracy is not a guarantee of geometric predicate correctness. Use verified filtered orientation/incircle predicates with an exact fallback for the represented floats (or an explicitly validated bounded integer construction where appropriate). Define cocircular/collinear tie rules, duplicates, finite-value and signed-zero normalization and total ordering. The current 1 m lattice remains a useful first test domain. Robust predicates do not by themselves make feature intersections or independently rounded boundary coordinates identical.

### 4.2 Align the Bevy coordinate boundary with big_space

**Direction:** make big_space the preferred optional large-world Bevy integration when a compatible release and end-to-end tests are available. Do not add it to `procgena_core`, `procgena_terrain`, MopMesh, WESL shader libraries or engine-free world generation. Do not introduce a second authoritative coordinate system or delay terrain construction on the dependency. A conventional Bevy scene remains supported without it.

The reviewed workspace targets Bevy 0.20.1. The preceding compatibility review found big_space's published support through Bevy 0.19, not 0.20. Recheck the [compatibility table](https://github.com/aevyrie/big_space) and [crate API](https://docs.rs/big_space/latest/big_space/) at adoption; no version pin or downgrade is authorized here. A future compatible release is preferred over a long-lived fork. Verify supported targets, enabled features, licensing, dependency duplication and minimum Rust version before adding the dependency.

Introduce a small shared coordinate bridge in `procgena_core_bevy` (names illustrative). It maps between authoritative Procgena world/chunk positions and a host scene's integer grid cell plus local transform, and supplies a render-frame anchor/revision for custom GPU buffers. Conventional Bevy and eventual big_space adapters implement that boundary. Do not clone big_space's transform propagation or take over the host application's floating-origin policy. The application owns grid roots, floating origin selection, camera and physics setup; Procgena attaches its generated entities to the configured scene/grid and requests positions in the appropriate frame. Initially support one terrain world/root and one render origin per scene; document any limits for multi-camera or nested-grid support rather than silently misplacing entities.

- Keep `ChunkKey` as the canonical identity; a big_space cell is an entity positioning unit, not a mesh ownership unit, biome, noise address or cache key.
- Test a 64 m grid cell size first, aligned to level-0 chunks. Also benchmark 256 m and 1,024 m cells to avoid unnecessary rebasing or grid overhead. Match the actual big_space grid origin, local-cell centring and parent-frame convention explicitly; a minimum-corner Procgena chunk need not have the same integer index as a centred big_space cell. Higher LOD chunks may cover many grid cells, but still have one canonical mesh origin and may be attached as one entity where bounds and precision permit.
- Convert using f64 or checked integer grid differences on the host, never large f32 subtraction. Use checked negative-coordinate floor/carry, vertical cells, and range validation. Retain i64 chunk keys; the chosen big_space integer precision is a host integration decision, not a change to canonical geometry. For nested/rotated grids convert through the configured root frame or reject unsupported arrangements explicitly.
- The existing `TerrainStream` viewer query must use reconstructed world positions, not `GlobalTransform.translation().as_dvec3()` as a world point. Chunk spawn/update must use the bridge rather than `mesh.translation().as_vec3()`. Terrain query inputs remain in the terrain root's coordinate frame. Update terrain, water, scene attachments and bounds consistently.
- CPU placement, labels, query indices, H* octave origins, canonical mesh buffers, semantic IDs, cache keys and revisions do not change during rebasing. Only scene transforms, view-relative uniforms and necessary render/physics proxy state change. Do not re-run terrain generation or move the noise origin.
- GPU instance data is not automatically rebased by big_space. Keep vegetation, rocks, Ecotopes, impostors and MopMesh geometry in chunk/cluster-local coordinates with an origin descriptor. Update origin-relative translations or view constants for culling, indirect draws, LOD, shadows, depth/prepass, picking and motion vectors together. Use the same frame revision in all relevant passes, including in-flight work; avoid rewriting every vertex or instance on every rebase.
- Integrate physics through an explicit adapter: colliders follow local scene coordinates, persistent physical state remains linked to stable world identities. Verify rebase timing with the physics engine, velocities, contacts, broad phase, raycasts and rest heights; big_space is not assumed to implement physics rebasing automatically. Headless physics/query paths remain usable independently of Bevy.

The separation is intentional: world identity and canonical geometry belong to Procgena; local topology belongs to MopMesh; origin-relative ECS transforms belong to Bevy/big_space. Render rebasing cannot become a canonical world edit.

## 5. H* on the GPU: split-coordinate WESL sampler

### 5.1 Preserve the existing noise field

For each noise layer/octave, the CPU computes the transformed origin in f64, using the existing wavelength, rotation and lacunarity. Let A be the octave's linear transform, O the chunk origin and p the local sample position. Then q = A(O+p) = AO + Ap. Split AO into integer cell and fractional remainder. Upload that origin and the local transform; compute only the local displacement on the GPU.

Illustrative WESL (layout and checked range handling to be finalized):

```wgsl
struct NoiseOctave {
    cell: vec2<i32>,
    fraction: vec2<f32>,
    transform_x: vec2<f32>,
    transform_z: vec2<f32>,
    seed: u32,
    amplitude: f32,
}

fn fold_cell(v: i32) -> u32 {
    // Sign-extend logically to reproduce the existing i64 fold.
    let hi = select(0u, 0xffffffffu, v < 0);
    return bitcast<u32>(v) ^ (hi * 0x9e3779b9u);
}

// Within a validated descriptor's numeric range:
let q = octave.fraction
      + octave.transform_x * local.x
      + octave.transform_z * local.y;
let offset = vec2<i32>(floor(q));
let cell = octave.cell + offset;
let fraction = fract(q);
// Evaluate the existing gradient noise using cell, fraction and seed.
```

The fold preserves the existing PCG3D input for every cell representable as signed i32, including negative coordinates. It does not alone guarantee identical terrain heights: f64 CPU transforms, f32 local arithmetic, FMA contraction, normalization and transcendentals can differ. Validate signed addition, conversion and +1 corner access before use. Handle rounded fractions reaching 1.0 by normalizing the cell/fraction pair; test negative coordinates and boundaries. Do not seed each chunk independently.

### 5.2 Explicit range and precision contracts

If the finest octave's effective spacing is s = wavelength / 2.03^(octaves−1), the lattice-axis extent is approximately (2^31−1) × s metres, before allowance for corner offsets, halos and feature warps. For 1 mm effective spacing the range is about ±2,147 km along a lattice axis; for 1 cm it is ±21,475 km; for 1 m it is ±2,147,484 km. With 150 m base wavelength and six octaves, finest spacing is about 4.31 m and lattice-axis range is roughly 9.3 million km. A square world of half-width R must check the rotated bounds (up to sqrt(2) × R), not just each unrotated axis.

Choose a supported world extent and minimum wavelength/maximum octave envelope. Validate every active layer and all descriptor corners plus halos in f64 on the CPU before uploading. Preserve unrestricted CPU addressing where useful; reject unsupported GPU configurations or route them to the CPU. No native shader f64/i64 or emulated 64-bit noise cell arithmetic is needed for the bounded profile. Canonical geometry, global chunk addresses and noise addresses are different domains: do not reduce global addressing to i32 merely because noise cells fit.

Also bound **local transformed displacement**: at very high octave frequencies or huge render chunks, Ap can itself become too large for f32 fractional precision even though the cell index fits i32. Use a smaller sampling-origin block, hierarchical descriptors or a finer split as needed. Test actual H* error, including accumulated gradient/height amplification, not just coordinate spacing. Large render tiles may sample multiple smaller origin blocks without changing their render ownership.

### 5.3 Port order and descriptors

1. PCG3D and seed derivation, gradient table, fade, value, gradient and Hessian; test exact hash outputs and toleranced floats.
2. Rotated fBm, derivative-damped erosion, ridged noise and octave parameters; host-generated transform descriptors.
3. World elevation (including tilt and bumps) and relief; GPU1 preview is a useful integration target.
4. TB border field: shared 1-D profiles, relative edges, corner targets and equivalent-relief fast path, using region agreements and local geometry. Preserve the same deterministic owner and profile on both sides of a warped or unwarped boundary.
5. Full feature carving, water/road semantics, stamp effects and gradients, evaluated at the requested canonical level using each feature’s carve level. Prepare region feature indexes and keep-off vectors on CPU and upload compact immutable data.

Expose H* as an independently testable WESL module with a height-only sampling entry point and optional derivative/feature queries. CPU planning stays analytic/bounded per region. Do not move every planning stage to GPU just to accelerate point evaluation. Batch many samples and reuse region descriptors; no GPU readback per sample or per refinement pass.

Shared canonical boundary heights must be evaluated once by a deterministic boundary owner or reference and reused by both chunks; independently computed split origins do not guarantee bitwise boundary agreement. For authoritative GPU construction, qualify a numeric profile before treating results as canonical (section 9).

## 6. MopMesh integration

MopMesh should be a reusable dynamic triangle-mesh engine, not a terrain generator. Procgena supplies planar coordinates, heights, constraints, probes, error priorities and boundary policy. MopMesh provides connectivity, face and edge queries, local insertion/splitting, constrained edge flips, cavity arbitration, allocation, patch maintenance and optional collapse/compaction. Keep H* and terrain error policy in Procgena WESL modules.

For the initial topology prototype, start with constrained seed meshes built on CPU (existing Spade CDT). Upload their vertices, triangles and locked edges. Production uses GPU-native seed construction and inherited child seeds; the CPU seed CDT is an incremental prototype and fallback, not the intended steady-state dependency. Interior insertion must distinguish a sample inside a face from a sample exactly on an edge; split the latter on both incident faces. Boundary/feature constraints must never be flipped or removed by general topology operators. Segment intersections and authorized feature subdivision use deterministic preprocessing or an explicitly coordinated contract update.

Use a persistent arena for many chunks, with per-chunk metadata, capacity, generation, active work queues and local handles. A chunk need not be a single MopMesh patch; small chunks may share dispatch batches without sharing mutable topology. Schedule work across chunks before relying on large amounts of parallelism within an initially tiny mesh. Measure whether patch bookkeeping is worthwhile for 64 m chunks; a simpler per-chunk arena is a valid competing baseline.

Portable WGPU/WGSL has no CUDA-style global barrier within a dispatch. Organize separate compute passes for candidate selection, deterministic conflict arbitration, cavity reservation, topology commit, edge legalization, dirty-face scoring and compaction. Use atomics only where their ordering cannot change authoritative results, or make conflict winners deterministic. Never expose incomplete topology to drawing. Publish validated snapshots using ordered compute/render passes, stable buffers or ping-pong buffers. Limit memory, insertion counts and passes; a frame budget controls rendering progress, not canonical outcomes.

## 7. Adaptive sampling and triangulation

### 7.1 Reference-compatible first prototype

Begin with the reference 65 × 65 lattice at level 0 (1 m spacing), scaled by 2^L at other levels, and shared edge samples. Retain CT-A adaptive CPU results as a separate baseline. Compare against `tin/refine.rs` and the existing `tin_cost` benchmark. This isolates topology speed and correctness from H* porting. Upload CPU-produced height lattices first; replace them with GPU H* output after parity testing. Include the costs of source sampling, upload, seed CDT, dispatch, synchronization, validation, query indexing and readback where applicable.

A parallel candidate batch may select more vertices than the serial greedy reference. Equal geometric tolerance does not imply equal canonical topology. Initially compare errors, constraints and triangle counts; do not silently replace canonical data under the existing numeric profile.

### 7.2 Replace exhaustive source sampling

Introduce a hierarchical cache of deterministic probe addresses (e.g. dyadic subdivision with stable discrete addresses and a specified conversion to local f32 metres). Probe triangle interiors and edge midpoints, evaluate H* once per address, and retain samples across refinement. Score height residuals, maximum edge length and feature-domain criteria. Reuse existing analytic gradient/Hessian and slope-bound machinery where appropriate. Insert the worst violating sample or a permitted quality point, legalize in X/Z rather than 3D, and invalidate all replaced or flipped faces. An unchanged face's cached residual remains valid if H* and its probe coverage have not changed.

Use conservative source bandwidth or verified residual bounds to decide where further probes are needed. A valid local Lipschitz bound L for H* gives `|H*(q) − H_T(q)| ≤ |H*(p) − H_T(p)| + (L + |∇H_T|) |q − p|`. A verified Hessian bound can tighten this on smooth domains. Existing noise bounds do not cover the entire composed surface; establish bounds for convergence, blending and carving or classify the result as empirical. Never use sparse midpoint tests as a proof of continuous accuracy. Narrow road/river features require explicit breaklines independent of sampling.

```text
request chunk and immutable feature/edge contracts
load prescribed committed parent or canonical root
partition seed and install this level's edge and feature constraints
reuse valid source samples; resample changed carve domains
while deterministic work budget remains:
    score dirty faces and expand unresolved probe regions
    select stable violating candidates
    choose non-conflicting cavities; reserve bounded resources
    insert or split; legalize unconstrained planar edges
    mark changed faces dirty and update query/render data
    if all required error/quality/coverage checks pass: break
    optionally publish a complete provisional snapshot
validate coverage, constraints, error and topology
commit canonical mesh only on success; otherwise report unmet criteria
```

### 7.3 Accuracy and termination

Use separate height, gradient/normal, maximum-edge and feature fidelity criteria. Height error is not triangle spacing: a 1 cm tolerance does not require 1 cm horizontal sample spacing on a planar surface. Equally, the present 1 m probe lattice cannot guarantee 1 cm error between samples. A dense 1 cm lattice over 64 m would require 40,972,801 probes per chunk; avoid that by using hierarchical sampling and domain-specific bounds.

Treat 1 cm as a benchmark target, not a mandated universal production default. Use fixed canonical profiles by domain/world version, independent of camera. Account for H* evaluation error, floating-point representation and arithmetic, interpolation and unobserved variation in the error budget. An illustrative allocation for a 10 mm target is 2 mm sampling/backend error, 1 mm numerical error and 7 mm certified approximation residual (revise after measurement). If continuous certification is not available, publish the tested probe spacing/error and unresolved status rather than claim a proof. Do not round residuals down when enforcing a strict upper bound.

Enforce finite probe depth, vertex/memory budget, minimum point separation and explicit failure states. Report unmet height, edge length, constraint and coverage checks separately, including cases where no legal insertion point remains. Final independent validation must catch stale candidates, unsplittable locked edges, slivers and gaps.

## 8. Progressive canonical hierarchy, features, seams and streaming

### 8.1 Level contract

Every level L has a canonical mesh. The repo's CT-T reference lattice spacing and tolerance scale by 2^L; adaptive probes can be denser where needed. The nominal level-0 tolerance is world content, not quality or a camera input. The following are current CT-T defaults for benchmarking, not newly mandated universal values.

| Level | Width | Reference probe step | GENERAL nominal height target | Example placement users | Default build radius |
|---:|---:|---:|---:|---|---:|
| 0 | 64 m | 1 m | 0.5 m | Grass, mushrooms, sticks, small stones; collision | 150 m |
| 1 | 128 m | 2 m | 1 m | Boulders, logs | 500 m |
| 2 | 256 m | 4 m | 2 m | Shrubs, small trees | 1.5 km |
| 3 | 512 m | 8 m | 4 m | Large trees | 4 km |
| 4+ | 1,024 m+ | 16 m+ | 8 m+ | Draw only by default | Draw demand |

Maximum edge length scales from the level-0 profile (GENERAL reference 32 m), with feature-specific limits. These are approximation targets, not proven continuous bounds. Tight feature bands can retain their own tolerance; 1 cm remains a benchmark experiment. Quality scales draw distances and build radii, not canonical content. Finer render levels are not decimations of a mandatory prebuilt level-0 world, and coarse TINs are not disposable approximations.

### 8.2 Parent-to-child construction

```mermaid
flowchart TD
    P[Committed level L parent] --> S[Partition to level L-1 child]
    S --> B[Resolve child edge contracts and feature intersections]
    B --> C[Activate finer carve and constraints]
    C --> V[Reuse compatible probes and resample changed domains]
    V --> E[Score dirty faces and unresolved probe regions]
    E --> O[Arbitrate nonconflicting cavities]
    O --> M[Split, insert, flip and repair]
    M --> T{Acceptance checks pass?}
    T -->|No| E
    T -->|Yes| K[Commit child without mutating parent]
```

1. The canonical profile defines a finite root/ancestor policy, including root extent and seed algorithm. A fine request resolves that same ancestry even without cached ancestors. A cache hit only skips identical work. Root policy is an open qualification decision; do not make the root whichever coarse chunk the camera happened to load first.
2. A committed parent supplies a read-only baseline. Identify intersecting faces, clip or retriangulate at new child edges, transform to child-local coordinates, and reserve independent child storage. Siblings may share immutable inherited data or use copy-on-write where tested. Do not mutate the canonical parent or let two children race on shared topology.
3. Install mandatory child edge/corner contracts and feature breaklines. Resolve intersections and degeneracies deterministically. Parent edges that do not belong to a required constraint need not be preserved; inherited topology is a seed, not a mandatory nesting invariant.
4. Reuse H* samples only if probe identity, source revision and active carve dependencies agree. Reevaluate inherited vertex heights where the child activates features absent in the parent; rescore affected faces and any altered interpolation. Reuse valid error history only if face geometry, target, probe coverage and acceptance criteria remain applicable.
5. Refine in bounded GPU passes (sections 6–7), selecting stable high-error candidates, reserving disjoint cavities, splitting faces/edges, legalizing unconstrained edges in X/Z, and updating adjacency and dirty scores. Remove redundant inherited vertices only when allowed by the deterministic policy and constraints; this is not a camera-driven edit to committed geometry.
6. Validate level-specific error, constraints, boundary conformity, coverage and query products before commitment. Time budgets only defer work. Keep explicit unmet/failure status. A committed child can in turn seed its own children.

Benchmark clipping versus constrained reseeding from parent vertices, retention versus compaction, reusable probe addressing and actual parent-dependent cost. A batch should exploit parallelism across chunks as well as within patches. Compare complete lineage cost, not just a warm child build with free parent work. Test direct-request vs progressive-request canonical hashes, ancestor eviction/reconstruction, and edits that affect only some descendants. Inheritance must reduce work in practice without sacrificing random access or deterministic identity.

### 8.3 Level-aware terrain features (TF)

Roads, rivers, ponds and future features expose stable identity, lines/breaklines, carve function, keep-off vectors, ports and crossings. Each declares an edge level (highest level retaining its explicit geometry) and carve level (highest level retaining its height effect). The repository defaults are roads edge 1/carve 2, rivers and ponds edge 2/carve all levels; keep these configurable and review with workloads. This replaces Rough/Mid/Fine entirely. A feature invisible in a coarse TIN can still exclude placement via vector rules.

When descending to a finer level, activate newly applicable carving before residual scoring and new breaklines before ordinary unconstrained refinement. Invalidate all source samples, inherited heights and cached residuals in changed influence domains. Constraints crossing a child boundary enter the shared contract. Keep feature IDs across clipping and across levels. Plan road and river semantics upstream; a river crossing produces linked nodes/POIs for a later bridge system, not a bridge from the road generator. Preserve sparse volumetric/mesh products for caves, overhangs and outcrops rather than forcing the entire terrain into a volumetric representation. TF needs the required MopMesh constraint interface; do not mark TF implemented merely because a GPU topology prototype works.

### 8.4 Shared edge contracts

Use level-qualified `ChunkEdgeKey` and canonical corners as stable identifiers. Both neighbours at a level consume the same ordered samples, positions, heights, feature intersections and agreed shading data. Evaluate in a shared stable frame using one canonical owner or a qualified equivalent computation. Convert into each local frame with a tested rule (perpendicular coordinate exactly 0 or chunk width; common or compatible vertical anchors). Do not require identical local vertex bytes in different frames; require matching reconstructed geometry and shared contract bytes. A local cavity cannot unilaterally split locked edges.

Build final edge contracts before interior refinement initially. Adaptive edge trees may reuse parent probes subject to the level-specific source and feature checks. Whether cross-level edges must nest geometrically is distinct from mandatory parent inheritance; it remains an open design choice. Do not require identical geometry between independently canonical levels with different carving or tolerance. Use visual skirts sized from the currently drawn neighbours for cross-level transitions; they are not physical terrain or a substitute for exact same-level boundaries. If later incremental edge upgrades are allowed, coordinate publication across neighbours. TIN-derived normals use shared edge data; preserve intentional hard feature edges and distinguish shading from ecological gradient semantics.

### 8.5 Streaming and publication

The demand set is the union of draw selection, quality-scaled build radii, placement/query/physics requests and required canonical ancestors. Build the top-level cover first, then coarse/near requests and finer descendants; prioritize query demand so it cannot starve behind display refinement. Retain canonical parents needed by their placement users or descendant jobs even if they are no longer drawn. Hysteresis controls demand eviction, not content identity.

Draw non-overlapping coverage. A parent is a temporary stand-in until all four child areas can draw, including recursively resolved descendants. Do not permanently substitute a parent for ready requested children. A safely published partial snapshot may provide visual progress but cannot satisfy authoritative queries. To keep visual rest heights coherent, publish the drawn surface and updated copy transforms together; if a partial snapshot is drawn under existing copies, define a coherent visual-only re-rest policy or suppress that snapshot there. Physical collision is always derived from committed level 0. On edits, publish coherent new coverage rather than adjoining incompatible source revisions. Cancellation and frame budgets affect latency only.

Keep separate dependencies and caches for plans, source descriptors, edge contracts, parent-derived meshes, queries/labels, Ecotope placement and render products. Changes to parent topology can invalidate descendants even when their local source settings are unchanged; refine the dependency granularity only with a demonstrated equivalence rule. Origin rebases do not invalidate any of these caches.

## 9. Determinism and numeric profile

Preserve D6a (same-platform bitwise first) and D6c (chunk boundaries only, plus actual feature constraints). D6b (authority) and D6d (coordinate representation) are amended by this proposal. Same-platform CPU determinism does not establish GPU parity or cross-device reproducibility; do not declare a WESL result canonical solely because heights agree within a few millimetres.

Specify a versioned canonical GPU algorithm/profile: H* arithmetic, float encoding and tie rules, exact/filtered planar predicates, stable candidate ordering, deterministic conflict winners, bounded work and canonical serialization. For overlapping cavities, select a deterministic independent set based on total priority, not atomic arrival. Define co-circular triangulation tie-breaks, edge/feature constraints, face IDs, allocation-independent output sorting and deterministic failure handling. Validate local float encoding, height error and robust orientation/incircle arithmetic against CPU references, including sub-centimetre feature geometry. Specify finite IEEE-754 f32 bit serialization, canonical signed zero, byte order and stable ordering; reject non-finite coordinates. Quantized decision scores or exact predicate intermediates may be used if justified, without imposing fixed-point storage. A CPU implementation of the same batch policy is valuable; matching the old serial greedy topology is not required if a new profile is explicitly selected and versioned.

The GPU backend is the intended production constructor; the CPU backend is the reference and fallback. During qualification, unqualified GPU snapshots may only be visual. Canonical activation has two possible compatibility paths, subject to explicit decision: (1) CPU and GPU produce identical canonical artifacts for the same profile, including supported fallback hardware, or (2) introduce a separately versioned canonical profile and ensure the world pins that profile, has a deterministic rebuild/fallback or persisted canonical artifacts, and never changes geometry silently when hardware changes. The second path is not automatic permission to relax existing reproducibility requirements. Cross-platform bitwise identity remains a later target unless explicitly promoted.

Test repeat builds under different request order, dispatch batch sizes, workgroup scheduling, cache state, camera paths and edits. Compare normalized mesh bytes/hashes for canonical profiles, plus shared edge bytes, feature identities and query results. For provisional display, numerical tolerances suffice. Record source revision, numeric profile, feature contract versions, world settings and canonical ancestor dependencies in cache keys. A whole-source fixed-point rewrite is not a prerequisite; use selective exact arithmetic or controlled floating-point evaluation where qualification shows it is needed.

## 10. Resident TIN queries, Ecotope placement and Biome appearance

### 10.1 Level-bound query service

Fast construction alone is insufficient. The previous 2 km level-0-only disk would need about 3,068 chunk-equivalent areas. CT-T's level-specific placement radii reduce that workload substantially (the documented default is roughly 365 chunk-equivalent builds for placement, excluding extra draw/ancestor demand). Measure the actual union, including temporary roots, ancestors, halos and cold regional plans; do not assume inherited refinement is free.

Build a point-location index per committed chunk. Compare compact spatial bins, a triangle BVH and coherent adjacency walks. Use half-open world ownership, stable ties on shared edges and barycentric height. GPU clients batch by level and chunk against resident mesh/index buffers; CPU collision, export and headless queries use compact asynchronous transfers or the qualified CPU backend. No per-point readback or silent fallback to H*. `Ground` retains f64 world X/Z inputs with height/gradient outputs; a provider binds an explicit level or query policy.

Physical queries use actual faces. Ecological slope and curvature use deterministic TIN-derived metric neighbourhoods or smoothed gradients, respecting feature breaklines. A query may need a committed halo; define availability and border stencil rules rather than guessing. Terrain classification uses one scale-aware definition: placement evaluates it at the fixed placement level, rendering at the drawn level. The exact camera-independent classification level/policy for Biome and Ecotope coverage remains open; do not make coverage follow draw LOD. Classification numerical thresholds need qualification even though canonical vertices are no longer stored as integer cm.

### 10.2 Ecotope integration (EL, GP)

An Ecotope owns explicit keyed layers and entries in its recipe. `points` supports mixed asset kinds, deterministic world-lattice ranks, exact disc exclusion, slope/footing and bounded K_d spacing; `cover` uses a density field drawn where placed and leaves no footprints. Layer priority/clearance and entry placement settings are defined in EL, not by MopMesh. Assets take options and seeds, not recipe keys; explicit layer/entry keys define their identities. Copy addresses use region, Ecotope, layer, cell and index; entry choice derives from the address. Do not introduce a public custom Scatter algorithm or standalone Scatter recipes. D2's integer placement/exclusion contract remains separate from the float geometry profile.

Each layer requests canonical terrain at its fixed placement level and declares its dependencies, including coverage/classification and masks from higher priorities. Keep-off rules use feature vectors, independent of feature visibility on that level. Cache placements and masks by stable content/level dependencies; camera movement changes demand and rest heights, not spots or eligibility. Preserve cross-region ecological negotiation and bounded dependency margins even when relief stitching is elided. Reconcile CPU query regeneration with the accepted canonical backend profile before assuming GPU placement can be reproduced without transfer. GPU mesh residency enables direct queries and placement without synchronous readbacks.

### 10.3 Biome paint and far cover (BP, FF)

The retired Terrain/Biome/Ecotope material stack and GPU2 dense painter are not revived. Terrain produces geometry, semantic features, measurements and classification. Biome owns ground material selection independent of placed copies. Carry soft landform class weights at canonical vertices; the shader uses interpolated attributes, slope/aspect, height and world-space noise to blend textures. Do not add a separate wetness channel by default (wet landforms already carry semantics), dense segmentation raster or raw curvature attributes unless justified. Coarse 4–8 m class rasters are optional for patterns not captured by geometry/simple fields. One label definition feeds both queries and paint, with scale-aware evaluation and interpolation differences documented.

Far vegetation is a separate cover rendering product: specimen and tile impostors, canopy layers and ultimately a cheap Ecotope-coverage-derived overlay. It is not an authoritative ground material or a dependency of Biome paint. Cover-only edits invalidate affected cover products, not terrain or independent paint. Ground edits affect TINs and dependent labels, paint and placement. Changing texture/material rules does not rebuild topology.

### 10.4 Activation and performance gate

GPU H* and MopMesh development proceed regardless of CPU performance. Activation as a canonical production backend requires topology, shared-edge, query, error and reproducibility qualification plus integrated workload measurements. The CPU reference/fallback remains available; a benchmark failure motivates optimization or a defined unsupported-profile policy, not a reversal to H* runtime authority. Include distant placement, multi-level draw/rest updates, feature-heavy terrain, region boundaries, cache eviction and headless use.

## 11. Revised implementation sequence and acceptance tests

These are proposed work packages, not newly completed roadmap milestones. Retain CT0–CT2, CT-A, CT-T CPU implementation status and measurements, and TB/TS work; GPU2 is retired. Develop GPU H* and MopMesh independently at first, then integrate. F4 remains a proposed foundation label.

| Package | Work | Dependencies / acceptance |
|---|---|---|
| F4a / D6d | Versioned float-metre numeric and coordinate contract | Legacy cm/mm reference, robust predicates, seam/serialization tests |
| F4b | Shared Bevy coordinate bridge and conventional adapter | Can run in parallel; origin-invariance tests |
| A / CT6a | Split-coordinate i32 noise, hash, GPU relief/elevation | Exact hash parity and measured errors across range/negative/boundary cases |
| B / CT8a | MopMesh topology integration on synthetic and pre-sampled data | Robust constraints, local edits, deterministic cavities, bounded allocation, CPU comparison |
| CT6b | Batched GPU lattice refinement, resident arenas and dirty scoring | B; benchmark against CT-A as well as original CPU lattice |
| CT8b / CT-T | Deterministic prescribed root/ancestor policy, partition and child refinement | A/B; compare direct and progressive builds, feature-free first; measure complete ancestry cost |
| CT6c | Full GPU H*: TB borders, level-aware source effects, descriptors | A; test owner lookup, edge profiles, edits and carve domains |
| TF / CT3 / CT4 | Proper level-aware features and robust constraints | MopMesh constraint interface; retain upstream RB dependencies; activate child features and test intersections |
| CT8c | Hierarchical probes and inherited cache reuse | CT6b/CT8b; validate off-lattice error, termination, dependency correctness |
| CT7 / CT5 | Resident query index, labels, collision products, canonical draw/stand-in/rest publication | CT-T semantics, bridge and feature tests; CPU/headless path |
| EL / GP / BP / S1 / FF | Fixed-level layer placement, independent paint, streaming demand and far cover | Committed query service; EL/BP contracts; no retired painter |
| CT9 | Numeric qualification, integrated performance and canonical backend activation | Full source/topology pipeline; explicit fallback/profile policy and repeatability tests |
| F4c | Optional big_space adapter | Compatible Bevy version and end-to-end tests; independent of GPU activation |

The dependency order makes GPU H* and MopMesh mandatory work, not a late research branch; CT8 alternatives such as specialized chunk-local CDT or bisection remain useful comparison baselines. CPU seed CDT and pre-sampled lattices are staging techniques. Introduce GPU-native root/child seeds as part of production construction. TF needs MopMesh first, but synthetic constraints and source/feature descriptors can be tested independently. Preserve CPU planning and avoid requiring final terrain to plan its own roads. F4a/F4b do not wait for big_space; F4c is optional and never a terrain dependency.

### 11.1 Benchmark matrix

Extend `terrain/crates/procgena_terrain/examples/tin_cost.rs` (existing off-lattice comparisons) and `tin_levels`, with a GPU-specific harness if necessary. Use analytic planes and paraboloids, shipped recipes, steep/eroded mountains, narrow channels and roads, warped region boundaries, negative/far coordinates, and large world classes. Include feature intersections, exact cocircular/collinear cases, boundary vertices and highly uneven workloads.

Compare (a) current CPU Spade TIN, (b) batched GPU sampling + CPU CDT, (c) GPU MopMesh with the same 1 m lattice, (d) MopMesh plus adaptive probes and GPU H*, and (e) regular or hierarchical grid/bisection baseline, and (f) independent GPU canonical levels versus inherited MopMesh refinement, including cold ancestor construction and warm reuse. Hold feature constraints and validated approximation criteria fixed. Test height targets 0.5 m, 0.05 m and 0.01 m and chunk batches 16/64/256/1024, plus real placement radii and levels 0–6 or higher where supported. Include direct fine requests, camera traversal, edit/rebuild, ancestor eviction, newly active feature constraints and full draw/build/ancestry union. Do not compare unlike error guarantees. Report hardware, backend, profile, cold/warm state and input distributions.

Metrics: source evaluations, probe cache hits and parent reuse (vertices, faces, probes, bytes), clipping/reseed cost, candidate rejection and retry rates, passes, topology and sampler GPU time, CPU preparation and transfer costs, time to first valid display and committed chunk, p50/p95/p99 frame/job latency, off-lattice error and certification status, triangle count, peak GPU/CPU memory, shared-edge equality, query throughput, placement completion time, and end-to-end cold/warm performance. Exercise GPU scheduling budgets of 1–4 ms as experiments, not guaranteed frame latency. Benchmark at least native Vulkan/Metal or available WGPU backends and headless CPU fallback. Set production thresholds using results; do not claim a speedup before measurement.

### 11.2 Large-world integration acceptance (F4)

- Add a feature-off build and tests for engine-free crates, conventional Bevy and the future optional adapter. Check `cargo tree` for duplicate incompatible Bevy/glam versions and verify native and WebGPU targets supported by the chosen versions.
- Round-trip world/chunk ↔ grid-cell/local transforms at positive and negative boundaries, vertical cell transitions, 64 m and larger cell sizes, and far coordinates (e.g. 100 km, 1,000 km and the declared supported extent). Compare against f64 reference points; test level-0 and higher LOD origins, terrain UVs and cross-chunk seams.
- Move a viewer across repeated cell/origin changes with stationary terrain, cover and colliders. Assert stable chunk selection in world space, identical canonical mesh hashes, placement IDs, H* outputs and cache keys; no rebuild, texture regeneration or mesh/instance upload solely because the render origin changed.
- Validate culling, shadows, depth/prepass, impostors, indirect draws, GPU picking, motion vectors and water across rebases; detect mixed frame revisions and visual jumps. Compare camera-relative render and collision positions within the measured accuracy budget.
- Check physics contact continuity, velocity and raycast agreement using the selected physics engine and scheduling; validate headless queries independently. Test multiple cameras in the supported common-origin policy and explicitly document unsupported cases.
- Benchmark frame-time distribution, origin update cost, moved/updated entities, buffer writes and GPU time for 64/256/1,024 m positioning cells. Record whether cell alignment actually helps; do not make exact 64 m cell matching a public invariant unless justified.

### 11.3 Failure cases and tests

- Hash sign extension at negative i32 cells, cell +1 bounds, rotations, fractional carry, transformed-local precision and invalid noise parameter envelopes.
- Probe identity and height agreement on independently requested chunk and region boundaries, feature intersections, exact constraints, and LOD transitions. Test equivalent relief, mixed corners, level-specific carve activation and independent ecological continuity.
- Canonical direct-versus-inherited builds, ancestor eviction/rebuild, parent immutability, deterministic clipping and feature reactivation; never reuse stale source samples across carve levels.
- Draw/build/ancestry demand union, four-child stand-in replacement, same-frame visual re-resting and stable placement spots/identities; no collision from skirts or provisional snapshots.
- EL layer queries at fixed levels, feature-vector keep-off at all levels, scale-aware classification and independent paint/cover invalidation.
- No holes, overlaps, inverted/zero-area faces, duplicate vertices, broken adjacency or missing constraints; topology edits cannot race with rendering or queries.
- Tolerance validation between fitted samples; missed narrow features, locked edge error, exhausted budgets and insufficient bandwidth bounds are reported.
- Canonical hashes and placement identities independent of camera, request order, cache, batch size and scheduling under the chosen profile.
- Cancellation/eviction/edit revisions, feature dependency invalidation, ground-only repaint without topology rebuild, and stale in-flight GPU results.
- Query agreement with committed geometry, deterministic seam ownership, physical vs ecological gradient semantics, distant placement, and CPU/headless fallback.

## 12. Supersession register: existing roadmap and documents

The detailed project-wide register lives in `procgena-architecture-reconciliation.md` (A01–A16). This terrain-specific index is the implementation companion, not a second competing decision history. Keep historical measurements and status; replace obsolete active rules. The current repository already records EL, CT-T canonical levels, TF and BP; this plan integrates rather than claims to originate them.

| Source / locator | Required amendment |
|---|---|
| `ROADMAP.md` D6 gate; `docs/coordination/tin-road-decisions.md` D6a–d | D6b canonical hierarchy with fixed placement levels, drawn rest heights, L0 physics; D6d supersedes cm (and earlier mm) with local f32 metres. Amend D6a for qualified float GPU profile; retain D6c. |
| `ROADMAP.md` CT-T stages 1–6; `terrain/terrain_lod.md` | Retain canonical levels and streaming rules; replace independent-only construction with prescribed parent inheritance. Remove conditional GPU/fixed-point prerequisite; distinguish inheritance from mandatory nested edges. Revise integer-cm label assumptions. |
| `docs/procgena-canonical-tin-design.md` §§1,3–7,10–17,20,21 | Float numeric/profile migration, hierarchy, level-bound authority, mandatory GPU source/topology, deterministic refinement, resident query/label products. Remove stale region mesh constraints and CPU-only canonical rule. |
| `ROADMAP.md` CT0–CT2, CT-A, CT5 | Preserve completed CPU work, historical encoding and measurements. Extend reference and query interface for versioned float profile and parent dependence. |
| `ROADMAP.md` CT6–CT9, GPU1/GPU2/GPU-T, TF, dependency graph | GPU H* and MopMesh early and central. GPU2 remains retired; no regular far-ground final pipeline. TF needs constraint integration. Preserve useful resident products, culling, normals, shadows and measured research baselines. |
| `docs/decisions/terrain-gpu.md` Bottom line, Resident ground, CPU/GPU division, TIN building, Parity, Open questions | Supersede CPU-only H*, mandatory fixed-point premise, packed cm buffers and regular far grids. Use all-level resident TINs and qualified WESL source. |
| `terrain/edit_cache_plan.md`, `terrain/plan.md`, `terrain/world_plan.md` | Remove active tier promotion and old convergence/GPU paint references. Add ancestry, level-specific descriptors, queries and separate invalidation. Keep CPU regional planning and cache history. |
| `terrain/cheap_borders.md`; `docs/procgena-world-generation-plan.md` revision 3 | Retain TB cheap border profiles and equivalent-relief logic. Integrate conditional-warp direction and bounded selector upstream. Open equivalence/pin/migration decisions remain open. |
| `docs/decisions/terrain-features.md`, `terrain-features-review.md`, TF, CT3/CT4 | Edge/carve levels replace Rough/Mid/Fine; feature vectors independent of TIN visibility. Install newly active constraints and invalidate inherited heights. |
| `docs/procgena-road-builder-redesign.md` §§4,10,11,17 | Keep upstream preliminary ground, road network and crossing nodes. Remove mandatory region-edge constraints; robust intersections and level-aware carve/edge realization. |
| `docs/decisions/ecotope-layers.md`, EL/C3/GP, D2/D3, C2 | Retain keyed layers and entries, closed algorithms, integer placement and bounded dependencies. Terrain interface binds fixed placement level; requalify CPU query regeneration against canonical backend. |
| `docs/decisions/ground-materials.md` (retired), BP/G4/FF | Independent Biome paint from TIN classification; no copy-dependent ground painting. Far-cover products remain separate. |
| `ARCHITECTURE.md` | Replace with Architecture v3, including hierarchy, level policy, GPU source/topology and coordinate integration. Reconcile remaining open items in supporting docs, not by silently choosing defaults. |
| `ROADMAP.md` F4 (new proposal), TE2/TE3/TE3b/TE7/TS/TB/S1 | Shared coordinate bridge, optional big_space; preserve caller-thread planning, cancellation, cache dependencies and draw selection. No permanent terrain parent promotion. |

### 12.1 Replacement decision text

> **D6a — reproducibility.** Retain same-platform deterministic identity as the baseline. Qualify a versioned floating-point CPU/GPU canonical contract, including source arithmetic, exact/filtered predicates, topology ordering, boundary bytes and fallback compatibility. Cross-platform equivalence is not assumed. A wholesale fixed-point H* rewrite is not a prerequisite.

> **D6b — canonical hierarchical ground.** Every terrain chunk level is canonical. H* is the construction target. Each finer level uses its prescribed committed parent as the baseline for deterministic refinement; placement uses a fixed canonical level, visual rest follows the drawn TIN, and fine physics uses level 0. Incomplete snapshots are not authoritative. Semantic feature plans retain authority for their own domain.

> **D6c — constraints.** Retain level-specific chunk borders and required feature constraints. Region borders are not compulsory mesh edges. Parent inheritance does not by itself require immutable or fully nested triangulations across levels.

> **D6d — coordinates.** Canonical geometry uses chunk-local f32 metres, deterministic origins and vertical anchors where necessary. CPU world positions use f64 metres; chunk keys and other discrete identities remain integer. Version the new encoding and retain legacy cm/mm references as needed. Exact arithmetic may be used selectively; mandatory decimal quantization is removed.

> **GPU / MopMesh.** GPU H* evaluation and dynamic GPU canonical TIN construction are central production architecture, with CPU reference and fallback. Signed i32 lattice cells plus fractional offsets use validated split-coordinate descriptors. Qualification gates canonical activation, not whether GPU development is undertaken.

> **F4 (proposed).** Establish the shared engine-independent coordinate contract and Bevy-side bridge; optionally adopt big_space once compatible and tested. Never couple generation identity to render origin.

## 13. Open decisions and risks

- Supported world extent and minimum source wavelength/octave envelope; do not conflate i32 noise range with world-coordinate range.
- Canonical per-domain error profile and whether/where continuous certification is necessary; 1 cm is a proposed experiment, not a global default.
- Deterministic GPU topology and source arithmetic profile, fallback strategy and compatibility with saved worlds; decide before canonical activation.
- Actual MopMesh API, maturity, patch sizes, capacity/allocator design and backend portability are unverified.
- Whether a general dynamic patch engine outperforms a specialized chunk-local CDT or hierarchical bisection for these small meshes.
- Cost of canonical off-camera realization, smoothing/label stencils, GPU query residency, CPU collision transfer and persistent cache memory.
- big_space release compatibility, host grid/cell sizing, supported nested-grid and multi-view configurations, and physics adapter behavior; no dependency is added before F4c.
- Float-metre format migration, local elevation-anchor policy and verified seam/predicate robustness.
- Prescribed finite ancestry/root policy, deterministic partition/reseed/compaction algorithm, exact parent dependency granularity, and whether cross-level edge geometry must nest.
- Feature-specific sampling/tolerances and edge contracts; correct invalidation when carve levels activate.
- Camera-independent Biome/Ecotope coverage classification level, metric stencils, GPU/CPU query compatibility, and the optional coarse paint raster.
- Effective relief equivalence and conditional-warp migration, point-pin ownership, selector parameters (World subsystem); retain independent ecological negotiation.
- Exact EL layer defaults and build-radius settings remain tunable; do not invent the fate of legacy asset-level Scatter APIs.

These are implementation and validation questions; they do not reopen canonical terrain at every level, prescribed progressive inheritance, mandatory GPU H* and MopMesh construction, local float metres, i32 noise addressing, CPU fallback or eventual optional big_space alignment.

## 14. References and review scope

Repository sources (architecture reconciliation pinned to `05aad13`, 2026-11-26; earlier source-level inspections preceded that snapshot):

- [Procgena repository](https://github.com/phayes/procgena)
- [Canonical TIN design, including §21 decisions](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/docs/procgena-canonical-tin-design.md), [Roadmap](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/ROADMAP.md), [Architecture](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/ARCHITECTURE.md)
- [Terrain GPU decision](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/docs/decisions/terrain-gpu.md), [terrain LOD](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/terrain/terrain_lod.md), [cheap borders](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/terrain/cheap_borders.md), [Ecotope layers](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/docs/decisions/ecotope-layers.md), [terrain features](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/docs/decisions/terrain-features.md), [World generation](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/docs/procgena-world-generation-plan.md)
- [Chunk](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/terrain/crates/procgena_terrain/src/chunk.rs), [Region graph](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/terrain/crates/procgena_terrain/src/graph.rs), [Noise](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/terrain/crates/procgena_terrain/src/noise.rs), [Hash](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/terrain/crates/procgena_terrain/src/hash.rs), [Options](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/terrain/crates/procgena_terrain/src/options.rs)
- [TIN source modules](https://github.com/phayes/procgena/tree/05aad13fb892b6cee788655dbce67a045f9f3564/terrain/crates/procgena_terrain/src/tin), [TIN benchmark](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/terrain/crates/procgena_terrain/examples/tin_cost.rs), [Bevy streaming](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/terrain/crates/procgena_terrain_bevy/src/stream.rs)

Large-world integration references (from preceding review; compatibility to be rechecked at adoption):

- [big_space repository and Bevy compatibility table](https://github.com/aevyrie/big_space), [big_space API documentation](https://docs.rs/big_space/latest/big_space/).
- [Procgena workspace manifest](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/Cargo.toml), [terrain Bevy manifest](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/terrain/crates/procgena_terrain_bevy/Cargo.toml), [terrain Bevy integration](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/terrain/crates/procgena_terrain_bevy/src/lib.rs), [engine-free core manifest](https://github.com/phayes/procgena/blob/05aad13fb892b6cee788655dbce67a045f9f3564/core/crates/procgena_core/Cargo.toml).

Research references for the proposed design (from preceding discussion):

- Mahmoud et al., [Dynamic Mesh Processing on the GPU](https://doi.org/10.1145/3731162), SIGGRAPH 2025; [RXMesh repository](https://github.com/owensgroup/RXMesh). Demonstrates dynamic GPU topology; does not demonstrate Procgena adaptive TIN throughput or portable WESL implementation.
- Garland and Heckbert, [Fast Polygonal Approximation of Terrains and Height Fields](https://www.mgarland.org/files/papers/scape.pdf), 1995. Error-driven terrain approximation baseline.
- [Mapbox Delatin](https://github.com/mapbox/delatin), reference greedy TIN implementation.
- [Watertight Incremental Heightfield Tessellation](https://doi.org/10.1109/TVCG.2022.3173081), complementary progressive terrain method.

No files in the GitHub repository were changed. No source was compiled and no new performance or determinism claims were experimentally verified. This document records the approved target direction and proposed implementation/qualification sequence, ready for incorporation into the repository.
