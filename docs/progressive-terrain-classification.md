# Progressive terrain classification

> **Since 2026-12-17** (the user): the CPU terrain height is deprecated and
> will be removed ([TR](../ROADMAP.md#tr-retire-the-cpu-terrain-height)),
> so `procgena_terrain` keeps no CPU classification reference. Feature
> placement is proposed to read a classification of the base field
> instead ([SDF terrain features](sdf-terrain-features.md)).

Classification is part of terrain generation. A coarse slope can tell a finer
generator **where to cut a gully**. After carving, the finer surface can tell
placement **where a gully actually exists**. The first decision must survive
refinement. The second must reflect the resulting ground.

[Architecture §5](../ARCHITECTURE.md#5-terrain-from-procedural-target-to-canonical-ground)
defines ground authority. [Roadmap TG](../ROADMAP.md#tg-progressive-terrain-classification)
tracks delivery and qualification. Buffer sizes, levels, thresholds and the
rule syntax below are starting points for experiments. A World pins the
accepted choices in its generation profile.

The [GPU terrain performance plan](terrain-performance.md#what-to-investigate-together)
identifies the decisions shared with construction. Investigate height
capture and early publication with TG2, ancestor lookup with TG3 and
changes to feature eligibility with TG4. The classifier can start on
fixed meshes before any refinement optimization lands.

## Fixed classification profile

**No user settings for classification.** Keep thresholds and source policies
in a versioned internal profile. Studio can inspect the result without
changing the rules. Terrain recipes on opposite sides of a region boundary
must share a vocabulary. If tuning becomes necessary, resolve a single
World profile into the same internal parameters. Preserve the distinction
between measuring shape, assigning bits and choosing which tags a consumer
accepts. The worked rules below are design examples, not a recipe format.

Profile 1 reads the committed triangle surface at the 16 × 16 cell centres
of each chunk. The inner and outer stencil steps are four and eight probe
intervals respectively, in metres after level scaling. A two-cell margin
comes from same-level neighbours. The angular threshold for significant
bending is the reference bend per metre times its reference step.

- **Valley or basin.** Require significant concavity across the feature.
  A basin also needs significant concavity along it, at least one third
  as strong. Otherwise an elongated hollow stays a valley. Use the same
  ratio for peak versus ridge. On the GPU grid, also require both diagonal
  second differences to have the expected sign and meet the same ratio.
  This keeps a narrow diagonal trench with a flat floor along its length
  from masquerading as a bowl. At a saddle each axis may qualify separately.
  A geometric basin says nothing about drainage, carving or water.
- **Context and detail.** Export broad forms from each measured level.
  Address each ancestor's original grid directly. Re-evaluate inclination
  bands, rounded bluffs, benches and narrow channels at the local scale.
  A face can carry a local valley and inherited basin together. Keep the
  two masks distinguishable. Never treat unavailable context as a negative
  observation.
- **Execution.** Capture cell-centre heights while validating geometry,
  stage them until publication succeeds, and retain a separate projection
  path for comparison. Classify only changed dependencies. Share the
  measured cells between face, vertex and XZ queries. The Studio preview
  uses its base extent as its explicit root. A persistent World needs the
  prescribed CT8 root independently of the camera.

This profile covers geometric observations. Authored features, provenance
from carving and hydrology are separate TF and LK work.

### Profile 1 rule and storage contract

Let `s` be four probe intervals in metres. Apply the outer stencil at
`2s` and the inner stencil at `s`. A significant bend has magnitude at
least `0.144 / stencil_step`. Nibe returns the height Hessian in its
mathematical convention. Negate its ascending eigenvalues to get
Procgena's convex-positive bends, largest first.

| Bit | Observation | Source and eligibility |
|---|---|---|
| 0–3 | Valley, basin, ridge, peak | Outer bends and the aspect test above. Export all four. |
| 4 | Cliff | Outer grade at least 55°. Require a monotone rise or fall greater than `s` metres on **each** side along X or Z. Export cliff context. |
| 5–6 | Steep cliff, sheer cliff | Local or inherited cliff plus inner inclination of 55–75° or at least 75° respectively. |
| 7 | Bluff | Local cliff with significant convex bending along the contour tangent at both steps. |
| 8 | Gully | L0 or L1. Inner valley, banks on opposite sides at least `s / 8` above the centre and concavity over 1.4 times the positive part of outer concavity. Test axial and diagonal banks. |
| 9 | Ledge | Local cliff with inner inclination below 15°. |
| 10 | Hillside | Inner inclination at least 20°. Can coexist with cliff and shape tags. |
| 15 | Pending | The level lacks committed support. Propagate uncertainty separately for local and inherited bits. |

The GPU stores a local word in bits 0–15 and an OR of exported ancestor
bits in 16–31. The source of each observation remains inspectable in
the ordered context grids. A cell's candidate bits need cliff context
before becoming tags. If a steep or sheer candidate has no confirmed
cliff and ancestor support is incomplete, mark the local decision pending
as well. A tile summary includes these candidates so it is
safe for negative pruning. An 8 × 8 workgroup loads one 12 × 12 patch,
including margins, and uses it for both steps. Only eligible lanes need
the inner Hessian. The centre grid samples at 2, 6, …, 62 along each
axis. This is an approximation for features narrower than four intervals.
Use the geometric normal from a triangle query for exact footing.

The preview captures heights during the final residual audit in the
slot's own retired face-error storage. The tile descriptor is uniform
so the audit and publication each fit eight storage bindings. A successful
publication copies the 256 heights, counts and revision to the chunk.
The comparison path projects independently from its committed vertices
and indices. Early publication releases a slot's result to ordered GPU
consumers. Studio still changes visible coverage in complete sibling
groups and exports the complete base level.

For the Tags view, request the eight same-level neighbours of every
visible chunk and each ancestor. Give visible geometry priority over
missing margins, and margins priority over speculative refinement.
Keep just the captured heights and metadata for support-only chunks.
Invalidate affected stencils and their descendants when support changes.
Process levels from coarse to fine, staging copies before the compute
pass for each level.

### Inspecting a face in Studio

Keep the tag filter, scope and opacity independent of the base shading.
Tint only matching faces and draw contour and wire lines above the tint.
Resolve the overview to one colour per face. Use the complete local and
inherited words for the hover readout, even under a single-tag filter.

Picking uses a one-pixel depth pass at the resting pointer, with the same
projection and face indices as the preview. Read elevation at the hit and
the selected measurement at the face's classification cell. A display
join masks terrain behind it and supplies no tag. Read back 16 bytes
asynchronously. Replace the result slot when the pointer, scene, camera
or drawn mesh changes. A late callback can only fill its original slot.
An unchanged view and pointer reuse the result without GPU work.

## One level at a time

Level 0 is finest. A level `L` chunk spans `64 × 2^L` metres. The normal path
classifies each required level once, after its geometry passes validation.
That result also supplies construction inputs for finer levels.

```mermaid
flowchart TD
    A[Committed ancestor tags and measures] --> P[Plan eligible features for level L]
    R[Region plans, feature agreements and edits] --> P
    B[Optional earlier construction field at L] --> P
    P --> S[Resolve intersections, edge contracts and target heights]
    S --> M[Refine and validate the TIN at L]
    M --> H[Commit geometry and retain sampled triangle heights]
    H --> T[Classify with same-level height margins]
    A --> T
    S -->|Surviving feature contributions| T
    T --> F[Publish face tags and query data]
    T --> C[Supply context for finer generators]
    F --> E[Ecotope eligibility and Biome paint]
```

1. **Resolve inputs.** Work back from a requested product through the
   prescribed ancestor chain and spatial margins. At the root, start with
   regional inputs and base relief. A required source above the root is an
   invalid profile. A tag that cannot yet be resolved is unknown.
2. **Plan once.** A generator declares its planning level and stage, input
   tags and measures, output features, footprint, influence distance and
   overlap rules. Test candidate sites in world space. Record stable feature
   identities and parameters, including any crest, toe or centreline.
3. **Realize the feature.** Carry the plan into every level where its carve
   or explicit edges apply. Resolve crossings, edits and shared constraints
   before construction. Evaluate the combined target `H*` once per needed
   probe. Refining a parent that already contains a cut must not subtract
   that cut again.
4. **Classify the result.** Read geometry at this level, surviving feature
   contributions and the declared coarser context. Emit a compact context
   grid, selected measures and a tag set for each committed face. A finer
   level may add local observations without erasing the surrounding landscape.
5. **Consume.** Later generators, placement, queries and paint can reuse the
   result. A tag used only for display can be requested separately. Never
   make the existence of a terrain feature depend on a paint or cover request.

### When an extra pass is justified

A rule may only read an earlier, immutable stage. Validate the dependency
graph when resolving the recipe. Reject cycles, same-stage reads, absent
required sources and unbounded searches. A finer level cannot decide whether
a coarser feature exists. A generator planned from a finer surface cannot
retroactively add a carve or edge to a coarser one.

If a feature needs relief that first appears at its own level, declare an
explicit **construction classification** of the pre-feature height lattice.
Compute only the inputs the generator requests, freeze them, then apply the
feature. This is also an option for root features. Reuse existing samples
where the pre-feature surface is available. Account for any extra sampling,
storage and dispatches. Run each declared stage once per revision.

Construction classifications may read intermediate `H*` and never answer
runtime ground queries. **Realized classifications** read the committed
triangulated irregular network (TIN) and feature semantics. Both share the
same measurement functions and rule definitions. Record the input stage in
the product key. A provisional mesh or a failed build cannot supply either
a published result or an implicit input to a child.

Existing upstream planning stays acyclic. World fields select Biomes.
Hydrology and road routing read their declared pre-construction inputs.
A gully that depends on a river valley cannot steer that same river. If
an engineer wants a road to avoid gullies, choose an earlier gully plan
or a pre-road susceptibility measure and resolve later road cuts explicitly.

## What a tag means

A point can be in a valley, on a bluff and on a locally flat ledge. Keep
the following facts distinguishable even when a consumer asks for their union.

| Input | Example | Lifetime |
|---|---|---|
| Landscape context | `valley`, `ridge`, `cliff` | Read from the declared coarser source at the same XZ |
| Local shape | `sheer_cliff`, `ledge`, `gully` | Measure again at the requested level and scale |
| Feature provenance | `carved_gully`, `road_cut`, `riverbed` | Follow the resolved feature contribution and its identity |
| Continuous measures | slope, relief, incision, bend | Keep the scale and units, retain only requested channels |

A rule declares which observations it exports to descendants. An inherited
`cliff` says a location is part of a cliff. It cannot force a child's local
`sheer_cliff` bit or determine its footing. A carved channel can be too
shallow to qualify as a geometric gully. A natural incision can qualify
without a carve. Keep the feature plan for identity even if a stamp or
road removes the exposed contribution. For example, capture the winning
lowering after the road fade and competing river cuts in
[the gully carve](../terrain/crates/procgena_terrain/src/carve.rs#L1151)
and account for subsequent overrides. The raw groove noise alone is
insufficient.

### Example progression

| Source | Probe spacing | Example measurements and outputs | Possible downstream use |
|---|---:|---|---|
| L4 | 16 m | Broad relief and relative elevation for `mountain`, `basin`, `plateau` | Select an escarpment region |
| L3 | 8 m | Broad bends for `ridge`, `valley`, `hillside` | Plan bluff or valley features |
| L2 | 4 m | Sustained relief, `valley_wall`, `cliff`, `bluff` | Select gully candidates |
| L1 | 2 m | Incision, `gully`, `steep_cliff`, `sheer_cliff` | Plan erosion detail or talus |
| L0 | 1 m | Local benches, `ledge`, `hollow`, `outcrop` | Place vegetation and rocks |

Each rule names a source level **and** a measurement distance in metres.
Probe spacing, stencil step and output cell width have separate meanings.
For example, a 16 × 16 grid on L2 has 16 m cells. A 12 m stencil step there
is three probe intervals. Use landscape scaling for broad morphology and
physical metres for footing or clearance. Pin any rounding to probe intervals
and the resulting thresholds in the profile.

### A worked example

The following illustrates a rule, independent of the final serialized schema.

```yaml
features:
  wall_gullies:
    generator: gully
    plan_level: 1
    carve_level: 1
    context:
      level: 2
      any_of: [valley_wall, hillside]
      none_of: [plateau]
    measures:
      level: 2
      slope_min_degrees: 25
      step_m: 12
    max_depth_m: 4
    emits: [carved_gully]
```

An L1 request reads the L2 classification over the candidate area plus the
feature's declared reach. A passing site gets a keyed candidate, with
direction from the earlier gradient, depth from relief and a bounded path.
Use a stable world cell, generator key, candidate index and seed. A feature
crossing a chunk boundary has one owner. Adjacent chunks enumerate the same
overlapping plans and apply the same ordering. Keep road clearance and
crossings on the original semantic vectors.

At L1, measure the resulting incision. At L0, keep the path and resample
the cut as part of the combined target even if the finer slope no longer
passes 25°. An Ecotope can now request a geometric `gully`, a deliberately
`carved_gully`, or both. Another rule could request inherited `cliff`,
local `ledge` and a local smoothed slope below 20°.

## Fast classification

### Reuse the triangle heights

The [GPU audit](../terrain/crates/procgena_terrain_gpu/shaders/publish.wesl#L37)
visits lattice probes inside each final triangle. It calculates the height
difference from corner A by barycentric interpolation. Capture **A's height
plus that difference** in temporary storage. The field used to check the
residual contains the source height, which can differ from the triangle
height. Smooth shading normals from that field also have different semantics.

- Keep the full residual check. The inclusive audit can see a probe from
  multiple faces. Assign one writer for the extra output using an oriented
  half-open edge rule, including an explicit convention for outer edges and
  corners. Shared chunk edges use their agreed samples. Never depend on the
  last writer, even when the heights are mathematically equal.
- Compare packing scratch into the existing allocation with a separate
  batched projection pass over committed buffers. The
  [audit bindings](../terrain/crates/procgena_terrain_gpu/src/mesh.rs#L413)
  already use the eight storage slots in the [preview profile](../terrain/crates/procgena_terrain_gpu/README.md).
  A separate pass can limit projection to required sites and parallelize
  across faces. Avoid a per-probe linear scan of every triangle.
- Retain scratch only through its last reader. For a sparse probe profile,
  explicitly reconstruct the requested sample locations from the TIN.
  An absent audit sample never means zero height.

### Extract several measures from one stencil

For equal axis step `s`, load a centre height `c`, the east, west, north
and south heights and the four diagonals. Here north means positive Z.
Use height differences relative to the centre to limit cancellation.

```text
g       = (E - W, N - S) / (2s)
xx      = ((E - c) + (W - c)) / s²
zz      = ((N - c) + (S - c)) / s²
xz      = ((NE - NW) - (SE - SW)) / (4s²)
mean    = (xx + zz) / 2
spread  = sqrt(((xx - zz) / 2)² + xz²)
bends   = (-mean + spread, -mean - spread)
position = c - mean_height_of_eight_neighbours
relief   = max_of_nine - min_of_nine
```

The bends are the negated eigenvalues of the height Hessian, in inverse
metres, following [principal_bends](../terrain/crates/procgena_terrain/src/label.rs#L358).
A convex ridge has a positive dominant bend. These are scale-dependent
height differences, not intrinsic surface curvatures. For profile and
cross-slope bend use `-dᵀ H d` along the normalized gradient and its
perpendicular. On nearly flat ground use the principal bends and mark the
slope direction unavailable. Compare squared gradient magnitude to squared
tangent thresholds for steepness. Preserve the public sine convention in
[Measures](../terrain/crates/procgena_terrain/src/measure.rs).

| Rule | First detector to test | Guard against |
|---|---|---|
| Ridge / valley | One strong convex / concave bend, with relative elevation at a broad step | Classifying a planar incline as a ridge |
| Peak / basin | Significant same-sign bends with weaker magnitude at least one third of stronger | Turning long ridges into chains of peaks |
| Cliff | Large relief and sustained steep gradient over a profile | A steep triangle on a tiny bump |
| Steep / sheer cliff | Within cliff terrain, try local slope bands [55°, 75°) and [75°, 90°) | Marking a flat shelf as sheer |
| Bluff | Cliff with convex bending across its frontage over a broad step, supported by a second sample or scale | Confusing a sharp straight crest with a rounded projection |
| Gully | Narrow, elongated concavity with depth below both flanks | Labelling the entire valley floor |
| Ledge | Low local slope, cliff context and steeper ground above and below | A level plateau far from a cliff |

Run the cheap tests first. Only load a wider ring or directional profile
when needed. A saddle can satisfy more than one rule. Keep physical face
inclination available from the upward geometric normal. Ecological slope
uses the declared metric neighbourhood and respects hard breaklines.
For each rule declare how to treat a breakline, for example measuring
across a cliff crest for shape or using only the support side for footing.
A missing required side makes the measure unavailable.

### Skip work before fetching neighbours

Compile authored names into stable, versioned bits and group rules by
input level, step and required samples. Reject unknown names, incompatible
units and exhausted bit budgets. A first profile uses one `u32` per set.
Do not allocate a bit per feature instance.

```text
matches(bits, all, any, none) =
    (bits & all) == all
    and (any == 0 or (bits & any) != 0)
    and (bits & none) == 0
```

Evaluate only when the requested inputs are available. Compile separate
tests for context, local shape and provenance when the rule distinguishes
them. Keep the meanings of `any_of` and `none_of` consistent with
[TagFilter](../specimen/crates/procgena_specimen/src/tag.rs#L185) without a
terrain dependency on the specimen crate.

- **Required filter.** A missing required bit in a valid input excludes
  the site by definition. This approximation is part of World content.
- **Work avoidance.** OR the input masks over each work tile or chunk,
  including any search margin. Skip the whole group if a required bit is
  absent throughout, or if none of the alternatives occur. A union cannot
  prove that a forbidden bit covers every site or that two required bits
  occur together. Check remaining sites individually.
- **Nearby candidates.** For a rule such as talus below cliffs, expand
  the candidate mask by the declared distance, then test direction and
  height locally. Expansion alone cannot prove that a coarse mesh captures
  all small cliffs. A geometric detector for all gullies must still cover
  gullies outside valley walls. Treat heuristic pruning as an explicit
  content choice and measure its misses against an ungated run.

Prefer uniform early exits over divergent per-lane work. Batch chunks and
use indirect dispatch for sparse expensive generators only when compaction
pays for itself. Do not read a chunk summary back to the CPU to decide the
next dispatch.

## Inheritance without face ancestry

For broad tags, evaluate a regular grid of cell centres in the source
chunk's XZ frame. With 64 probe intervals, widths 16 and 32 place centres
on integer probes. One source word holds all exported bits from that
level. Sample this grid directly at any descendant's face centroid, query
point or feature candidate. A child that clips, flips, removes or inserts
triangles automatically gets the appropriate context. No tag maintenance
runs inside Pecania's refinement loop.

For a descendant at level `L`, source level `S ≥ L` and grid width `N`,

```text
k            = 2^(S - L)
source_key   = floor_div(child_key.xz, k)
quadrant     = euclidean_mod(child_key.xz, k)
uv           = (quadrant + local_xz / child_width) / k
cell         = floor(N * uv)
word         = source_words[base + cell.z * N + cell.x]
```

Compute the integer key on the host. The GPU can use its low bits for
the quadrant because the divisor is a power of two. Keep local coordinates
small. Use half-open ownership on both axes. Route a point at a high edge
to its owner before indexing. For example, an L0 chunk at X index −1
belongs to L2 index −1, quadrant 3. Its midpoint maps to column 14 of 16.
Pin cell-boundary rounding under the numeric profile, using integer
centroid sums where the vertices lie on a discrete lattice.

One lookup fetches all exported tags **per distinct source grid**. Group
rules by source, bound the number of sources and retain or reconstruct only
the grids actually read. Do not repeatedly rasterize inherited bits into
each descendant by default. Measure an immediate-parent cache if many
sources make direct reads expensive.

### Face and query products

- Emit one packed face word per committed triangle in index order. Combine
  inherited context, local tags and exposed provenance at its centroid.
  A different mesh revision invalidates every face index. Keep the source
  grids and rule masks addressable for queries that need the separate
  contributions. Allocate separate face words only if a consumer needs
  those distinctions at face rate.
- Resolve the local shape at a declared sampling density. Use a finer
  temporary grid or on-demand stencil for narrow features, and the actual
  face normal for local inclination. Broad grids alone can miss narrow
  ledges and channels. Never use an approximate mask for exact road
  clearance, a feature crossing or collision.
- A point query evaluates at the point, so it can differ from the face
  summary on a large triangle. At a vertex, placement and paint use the
  same measurements and ramps for a given level and profile. Paint retains
  only requested soft class weights. Thresholds produce the corresponding
  hard tags. The context grid is independent of the paint representation.
- Keep `Landform` as a dominant view for maps and compatibility. Retain
  `Flags` and `Measures` for existing consumers. Add an explicit level and
  revision to World classification requests and results. The standalone
  [analytic annotation path](../terrain/crates/procgena_terrain/src/terrain.rs#L1045)
  serves as a comparison for migration. Do not let the dominant label
  suppress other tags.

## Streaming, seams and edits

Geometry and classification have separate readiness. A chunk can supply
geometry to its neighbours before its own classification finishes. This
avoids a cycle in which two neighbours each wait for the other's labels.

1. Expand the request by the actual stencil offsets, candidate influence
   and any mask expansion. Compose reaches through dependent stages.
   Fetch same-level triangle heights across chunk and region boundaries,
   including diagonal corners. The source field's one-probe normal halo
   cannot supply a wide realized stencil. A shared coordinate has a
   single owner. No clamping, wraparound or substitution of a visible LOD
   for point queries. Closed preview vertex buffers use the last interior
   cell on a high edge. Seamless paint must resolve duplicate vertices
   through the canonical owner before deriving appearance weights.
2. Acquire only earlier classifications and same-stage **geometry**.
   Build interiors while boundary inputs are pending. Missing input means
   pending or unavailable, including for negative filters. Validate that
   the root, number of stages and every search radius bound the total work.
3. Publish a classification only when its geometry revision, neighbours,
   feature inputs and ancestor keys match. Failed, incomplete or stale
   work cannot clear live tags. Consumers bind matching products together,
   retain a previous coherent set or wait. Eviction changes cost only.
4. Key the result by chunk and level, numeric and classification profiles,
   rule and bit layout versions, measurement scales, source grid layouts,
   feature revisions and every geometry or context dependency. A feature
   plan includes the classification inputs it read. Edits invalidate the
   affected margins and dependent finer plans, meshes and classifications.
   A display-only colour edit invalidates none of them.

A change to a classification threshold used by a generator **can change
terrain geometry**. Version it with world generation. A rule only used for
Ecotope selection invalidates coverage and placement, leaving the terrain
alone. A camera change cannot change either decision.

## Library boundaries

| Owner | Responsibilities |
|---|---|
| `procgena_terrain` | Rule schema, scales, feature staging, stable keys, validation, CPU reference and query semantics |
| `procgena_terrain_gpu` | Scratch, dispatches, ownership, classification masks, sampled heights, revision checks and publication |
| Pecania | Triangle geometry, topology and reusable projected sampling primitives |
| Nibe | Generic numerical stencils, vector operations, collective reductions and scans |
| Biome and Ecotope | Interpret terrain observations for materials, coverage and placement |
| Studio | Visualize each stage, inspect a site and report time, memory and missed features |

### Pecania

Use `geometry::triangle` for centroids and normals and
`workgroup::query::face_corners` for validated connectivity. For the
integer probe profile, use `pecania::geometry::lattice` inside the
audit or a separate projection pass.

1. Call `lattice_triangle(a, b, c, vec2i(64))` once per face in local
   probe units. Require `LATTICE_READY` and keep the audit's own winding
   check. The sampler accepts both windings. Its inclusive extent is
   1 to 32767 per axis. Do not round off-grid feature vertices into it.
2. Traverse the inclusive `lo` to `hi` box. Call `lattice_sample` at each
   probe. Use `covered` for residual checks and `owned` for unique writes
   within the tiled rectangle, including edges and corners.
3. Use the integer weights and area with the audit's arithmetic, or
   `lattice_interpolate` for a scalar in corner order. Qualify any change
   in rounding before changing the audit. Procgena supplies the face ID,
   checks output capacity and resolves ownership between chunks.
4. When several continuous attributes share a probe, compute
   `lattice_weights` once and reuse the result for barycentric interpolation.
   Keep tag masks discrete. For the planar face slope, compute
   `lattice_gradient` once per triangle and divide each component by its
   probe spacing in metres. Use the neighbourhood gradient for rules
   that ask for a slope at a wider scale.

For exceptional queries Pecania offers prepared ray and box queries in
`workgroup::spatial`, curvature in `workgroup::curvature` and barrier-based
face regions in `workgroup::regions`. Consider signed dihedral angles and
region reductions for sharp crests or connected patches if fixtures show
a need. Keep neighbourhood walks, BVH construction, exact mesh overlap
and attribute propagation through edits out of the normal path.

### Nibe

Use `nibe_gpu::diff::stencil::{central_gradient_2d, central_laplacian_2d}`
on loaded XZ samples with positive spacing in metres. Negate the
Laplacian for convex-positive bend. If computing the full Hessian, reuse
its trace. Use `collectives::reduce::reduce_or_u32` for mask summaries
and `collectives::scan::exclusive_scan_sum_u32` for ordered workgroup
compaction when warranted. All lanes participate with neutral inputs for
inactive sites. Reserve the collective's scratch and reject exhaustion.
Reduce multiple workgroups in a subsequent ordered pass or OR into
cleared per-attempt words before a dependent dispatch.

For shape, pass the three rows in increasing Z, with each row in
increasing X. The packed Hessian is `(xx, xz, zz)`. Nibe returns
eigenvalues in ascending order. Negating the pair gives Procgena's
convex-positive order, most convex first.

```wesl
import nibe_gpu::diff::stencil::central_hessian_2d;
import nibe_gpu::linalg::matrix::symmetric_eigenvalues_2x2;

fn bends(south: vec3f, centre: vec3f, north: vec3f, step_m: f32) -> vec2f {
    let h = central_hessian_2d(south, centre, north, vec2f(step_m));
    return -symmetric_eigenvalues_2x2(h);
}
```

For example, two triangles representing `min(x, z)` over [0, 2]² with
the diagonal from (0, 0) to (2, 2) give bends (1.5, 0.5) at (1, 1)
with a one-metre step. Keep World scale, thresholds and tags in Procgena.

#### Bend and curvature conventions

Use the same four axial neighbours for the gradient `g` and the
Hessian `h`. Choose the least expensive operation that answers the rule.
The following expressions use Nibe's `linalg::matrix` and
`geom::heightfield` functions. Procgena owns the signs and units.

| Requested measure | Procgena expression | Interpretation |
|---|---|---|
| Profile or cross-slope bend | `-symmetric_quadratic_form_2x2(h, d)` | Inverse metres along a known unit XZ direction. Skip the eigensolve. |
| Ordered bends and axes | `e = symmetric_eigen_2x2(h)` | Use `-e.values` and keep the corresponding columns of `e.vectors` in place. |
| Convex-positive mean surface curvature | `-heightfield_mean_curvature(g, h)` | Inverse metres. Nibe uses an upward normal with a positive bowl. Procgena assigns a positive value to a dome. |
| Gaussian surface curvature | `heightfield_gaussian_curvature(g, h)` | Inverse square metres. Keep the sign. A saddle is negative under either normal. |

For an elongated ridge or gully, the axis with smaller absolute bend
runs along the feature. Treat it as an unoriented line. Skip orientation
when the two eigenvalues are too close to distinguish reliably. Use the
values-only function if the rule does not need directions.

Keep surface curvature separate from height bends on slopes. Two
fixtures pin down the conversion with all lengths in metres.

- At the top of a radius-2 sphere, `g = (0, 0)` and `h = (-0.5, 0, -0.5)`.
  Procgena's bends are `(0.5, 0.5)`, mean curvature is `0.5` and Gaussian
  curvature is `0.25`.
- On the upper half of a radius-5 cylinder parallel to Z at
  `(x, y) = (-4, 3)`, `g = (4/3, 0)` and `h = (-25/27, 0, 0)`.
  The convex height bend is `25/27`. The surface has mean curvature
  `0.1` in Procgena and zero Gaussian curvature.

## Cost and acceptance

Budget the whole request, including off-screen ancestors and neighbours.
The starting performance goal is **under 5% extra GPU terrain build time**
for classification and transfer on a representative workload with the
same geometry and feature plans. This is a proposed target. Also report
end-to-end time with generated features enabled so that extra geometry,
planning and streaming costs remain visible.

| Per chunk or active build slot | Payload, before margins and alignment |
|---|---:|
| 16 × 16 context, 32 tags | 1 KiB per source chunk |
| 32 × 32 context, 32 tags | 4 KiB per source chunk |
| 65 × 65 triangle heights, temporary `f32` | 16,900 bytes per active slot |
| One 3 × 3 stencil at 16 × 16 centres | 2,304 logical height reads before reuse |
| Packed face tags | 4 bytes per face |
| Optional retained measure | 4 bytes per cell for each `f32` channel |

Start with 16 × 16 broad context. Prefer the fastest representation that
keeps the intended terrain. Roughly **10% disagreement in approximate
inheritance** is acceptable for a substantial speed gain. Measure the
fraction of uniformly sampled XZ points whose inherited bit disagrees
with the original tagged footprint. Report false positives and the
fraction of originally tagged area lost **per tag**. Losing every narrow
gully could pass a whole-map percentage. Inspect rare features separately.
This allowance never applies to determinism, seams at identical coordinates,
hard constraints or CPU/GPU agreement under the qualified profile.

An exploratory transfer comparison used 20 synthetic Delaunay meshes,
one sinuous band of tagged faces, three rounds of added vertices and
retriangulation, and 256 × 256 independent test points per mesh. For
each final face its centroid selected the source tag. Grid variants
sampled the original face mask at cell centres.

To reproduce this baseline, use NumPy's `default_rng` seeds 0–19 in a
unit square. At each resolution `n = 10, 20, 40, 80`, retain all vertices
and add one point per cell in row-major order, jittered independently by
a uniform ±0.43 cell widths from the centre in X and Z. Include all edge
points at multiples of `1/n` and triangulate with SciPy Delaunay. Tag
initial faces whose centroids satisfy `abs(x - 0.5 - 0.2 sin(7z)) < 0.12`.
Compare the final masks at test cell centres to the original tagged faces
at those same locations, then average the per-seed fractions.

| Transfer | Mean domain disagreement | Tagged area lost |
|---|---:|---:|
| Direct original triangle | 0.82% | 1.73% |
| Through each parent triangle | 2.95% | 6.09% |
| 8 × 8 source grid | 10.63% | 22.46% |
| 16 × 16 source grid | 5.12% | 10.84% |
| 32 × 32 source grid | 2.76% | 5.96% |
| 64 × 64 source grid | 1.56% | 3.16% |

These figures isolate transfer of an existing mask. They do not predict
GPU time, shape detection accuracy, gate recall or results on Procgena
meshes. Replace assumptions with the following comparisons before
selecting the World profile.

- **Time.** Compare untagged builds, projection alone, stencil and
  summaries, face assignment, then feature planning with and without
  pruning. Compare audit capture against separate projection. Record
  adapter, backend, profile, batch size, GPU timestamps where supported,
  CPU submission time, cold and warm p50/p95, chunks per second, peak
  resident and scratch bytes, dispatches and extra requested chunks.
  Include empty, dense, border and fast traversal cases. No synchronous
  readback or repeated work per frame for an unchanged chunk.
- **Quality.** Sweep grid width and stencil distance separately. Compare
  direct source lookup with chained transfer, source-field classification
  with realized classification, and gated with exhaustive detection.
  Report skipped work, lost candidates and downstream changes to generated
  geometry. Measure area, not triangle count. Review overlays on the
  medium fixtures and shipped recipes with deliberate examples of cliffs,
  road cuts, valley floors and gullies.
- **Correctness.** Use independent analytic fixtures. A tilted plane has
  zero bend. A rotated parabolic trench has one negative bend. A convex
  cylinder beside a straight wall distinguishes a bluff. A shelf retains
  cliff context and fails the local sheer test. Include masks straddling
  a source cell, a missing diagonal neighbour, a stamp over a planned
  gully and a road exclusion narrower than one cell.
- **Repeatability.** Compare cold direct requests with progressive,
  reordered, evicted and rebuilt requests, including negative coordinates,
  corners and rebasing. Flip a diagonal and check a known XZ footprint.
  Fail a build and complete an old revision late. Require identical
  discrete decisions on the same inputs and preservation of the last
  coherent product. Test invalid rule cycles and unavailable inputs.

Studio should let a developer select one tag, switch between construction
and realized classifications, overlay source cells and final faces, and
inspect a site's source level, measurements, matched rules, provenance and
revision. A difference view against an ungated detector makes an overly
aggressive filter visible.

## Prior art

- [Weiss, Topographic Position and Landforms Analysis](https://www.jennessent.com/downloads/TPI-poster-TNC_18x22.pdf)
  combines relative elevation at two scales with slope. Keep the separate
  observations so a ridge inside a valley remains expressible.
- [GRASS r.param.scale](https://grass.osgeo.org/grass-stable/manuals/r.param.scale.html)
  fits a local quadratic over a chosen window. Compare with this richer
  estimator if the nine-sample detector is too sensitive to triangulation.
- [GRASS r.geomorphon](https://grass.osgeo.org/grass-stable/manuals/r.geomorphon.html)
  uses directional visibility with a search and skip distance. Test it
  on ambiguous ridges and hollows before paying for longer searches.
- [Houdini heightfield masks](https://www.sidefx.com/docs/houdini/heightfields/masking.html)
  and [O3DE surface tags](https://docs.o3de.org/docs/user-guide/gems/reference/environment/surface-data/)
  illustrate how to expose composable measurements and surface filters.
- [Jiao and Heath, common refinement](https://onlinelibrary.wiley.com/doi/10.1002/nme.1147/abstract)
  describes conservative transfer between nonmatching meshes. Approximate
  XZ inheritance trades that precision for bounded lookup cost. It applies
  to single-valued ground. Bridges, caves and overhangs need a surface
  identity and a separate transfer policy.
