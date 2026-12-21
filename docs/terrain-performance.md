# GPU terrain performance and classification

**Start classification on validated meshes from the existing builder.**
Investigate height capture and publication with TG2, and ancestor lookup
with TG3. Keep the choice of triangulation algorithm independent. A
classifier that needs the builder's edit history would couple every
performance experiment to a second implementation of terrain tags.

[Roadmap and status](../ROADMAP.md#gpu-terrain-performance) ·
[Classification milestones](../ROADMAP.md#tg-progressive-terrain-classification) ·
[Classification design](progressive-terrain-classification.md) ·
[GPU construction plan](procgena-mopmesh-terrain-plan.md)

This plan covers GPU construction and Studio's progressive preview.
CPU terrain supplies independent reference cases. Timings for the CPU
streamer do not estimate the GPU costs.

## What to investigate together

Of the [ten ranked ideas](#priorities-and-estimated-gains), **7 and 8**
share design decisions with classification. **6 and 9** need joint
quality checks if they change the sampled terrain. **1–5 and 10** can
proceed independently, provided they expose validated triangles and
preserve the distinction between tentative and committed results.

| Decision | Work alongside classification | Work that can proceed independently |
|---|---|---|
| TG1, comparable results | Define fixed world-space test sites and physical stencil distances. Include two triangulations of the same surface and a slightly perturbed surface. | Change predicates, seeding, legalization, candidate ranking and edit batches (1–5). Use the fixtures when comparing outputs. |
| TG2, obtaining triangle heights | Compare capturing the accepted triangle height in the final audit with a separate GPU projection. Include the cost of scratch, neighbouring samples and any repair pass. | Optimize the search for candidates (2, 5). Keep a way to project a mesh even if construction skips probes or uses a different representation (10). |
| TG2, when data can be consumed | Define per-chunk geometry and classification readiness, revision checks and scratch lifetime with early publication (7). | Tune submission sizes, queue depth, arena reuse and prefetch. None may select different terrain. |
| TG3, inheritance | Specify the source level, world-space addresses, ownership, invalidation and required margins with CT8 (8). Test a direct request after eviction. | Partition parent triangles, reuse topology and optimize border lookup (6, 8). Test transfer on independently retriangulated meshes first. |
| TG4, changes to the target | Evaluate octave filtering (9) and any approximate border field (6) against the feature rules they can change. Include narrow gullies and plans selected by a coarse tag. | Implement conservative border culling and profile caching. Explore approximate targets in a separate preview profile. |
| TG5, queries and qualification | Check that arbitrary XZ queries select the right revision, level and local or inherited observations. | Accelerate face lookup in CT7. TG2 and TG3 need no per-probe search through the query service. |

**The first useful comparison** uses one fixed set of meshes and feature
plans. Run classification off, then with separate projection, then with
audit capture. Keep the stencil and rules identical. Use separate projection
as the reference because it can also consume an already committed chunk.
Start with a 16 × 16 context grid. Vary stencil spacing separately from
grid resolution. Keep the 65 × 65 validation probes independent of both.
Repeat the comparison after the builder gets faster. A fixed classification
cost can become a much larger share of a shorter build.

### Height capture and repair

The [audit](../terrain/crates/procgena_terrain_gpu/shaders/publish.wesl#L71)
already computes the triangle interpolant relative to corner A. Store
`A.height + delta` for the unique owner at each requested site. Keep
inclusive coverage for the residual check. The procedural target `H*`,
the triangle interpolant and a smoothed shading normal answer different
questions. Only the interpolant supplies the realized height stencil.

- Count the extra write, storage binding pressure and lifetime of the
  65 × 65 temporary field (16,900 bytes per slot before margins). Compare
  this with projecting only required sites on a separate dispatch.
- A failed audit, repair, cancellation or superseding edit discards that
  attempt's captured heights. Classify once the geometry commits. If a
  site is absent, reconstruct it from the committed faces or wait.
- Keep a separate projection path for cache hits, sparse builders and
  off-grid constraints. The integer lattice sampler requires integer
  projected vertices. Rounding a road shoulder to fit would move it.

### Early publication and ancestry

Let a committed chunk supply geometry for neighbouring stencils immediately.
Tag interiors while waiting for same-level margins, including diagonal
corners. A missing neighbour leaves affected results pending. Waiting for
neighbouring **tags** at the same stage would introduce a cycle.

Keep the geometry revision, classification profile, source revisions and
feature inputs together. Scratch may be recycled after the last reader
finishes or after copying the required heights to separately owned storage.
A draw split can wait for all four siblings while another consumer already
uses one sibling's committed geometry. An old job must never publish into
a reused slot. Test this by delaying one sibling, cancelling a second
attempt and reusing its slot while the first sibling's tags are pending.

For inheritance, sample the declared source grid directly at child XZ.
Do not repeatedly transfer a mask through intervening meshes. A changed
triangle can still be in a valley while its local slope has changed.
Recompute local measures. A child generator may use an earlier immutable
classification to plan a cut. The resulting child tags cannot select that
same cut. Preserve the [explicit pre-feature exception](progressive-terrain-classification.md#when-an-extra-pass-is-justified).

## Priorities and estimated gains

These are **unmeasured estimates for individual stages**. They indicate
which experiments are worth pursuing. They overlap, especially 1, 3, 4,
5 and 8. Do not multiply them or treat them as whole-frame predictions.
The order ranks opportunities. The [investigation sequence](#investigation-sequence)
puts inexpensive, result-preserving changes first.

| Rank | Idea | Potential improvement and scope | Effort | Main tradeoff |
|---:|---|---|---|---|
| 1 | Insert many vertices per round | 4–15× dense refinement | High | Extra vertices, different topology and conflict handling |
| 2 | Bound arithmetic to the probe grid | 3–10× predicate evaluation | Medium | Specialized paths need proven input ranges |
| 3 | Localize legalization and selection | 1.5–3× refinement | Medium | Stale candidates and scratch bookkeeping |
| 4 | Seed a better triangulation | 1.5–5× construction where startup dominates | Medium | Extra initial faces and boundary stitching |
| 5 | Approximate candidate ranking | 1.5–4× refinement | Medium | Extra repair rounds and different vertex choices |
| 6 | Index borders and cache profiles | 2–10× border evaluation on complex boundaries | Medium | Index memory and invalidation |
| 7 | Schedule and publish smaller independent units | 1.5–4× faster to first useful detail in mixed batches | Medium | More in-flight memory and synchronization |
| 8 | Reuse parent construction | 1.3–3× finer-level construction with a useful parent | High | Ancestry cost, invalidation and inherited density |
| 9 | Filter high-frequency octaves | 1.3–2.5× field evaluation at coarse levels | Low to medium | Changes the target, transitions and feature selection |
| 10 | Hierarchical triangle subdivision | 5–30× construction in favourable cases, highest uncertainty | High | More triangles, awkward arbitrary constraints |

### 1. Insert many vertices per round

[Selection and commit](../terrain/crates/procgena_terrain_gpu/shaders/refine.wesl#L273)
use the greedy winner below 160 faces or with room for fewer than 16
edits. Otherwise consider one winner per face ID modulo 16 with at
least half the best error. Both a strict interior insertion and an
internal edge split add one vertex, three edges and two faces.

The global winner has first choice. A split claims its endpoints and
both opposite vertices with a unique priority. Only a split that wins
all four claims can proceed. This also handles duplicate offers from
either side. A winning split reserves both incident faces, excluding
competing interior insertions. Remaining insertions can share edges
because they write opposite directed incidence slots. Boundary splits
fail the build.

Assign new rows in bin order. Initialize fresh rows, synchronize, then
commit. Legalize to convergence and rescore affected faces before
choosing again. This fixes the new vertex IDs independently of dirty
list order. A change to the seed or batching policy can change face IDs
and subsequent point choices. Compare heights and masks at fixed world
sites and report losses and gains for narrow features separately.

### 2. Bound arithmetic to the probe grid

Specialize generic Nibe predicates and Pecania error comparisons for
[integer probes](../terrain/crates/procgena_terrain_gpu/shaders/tile.wesl)
in `[0, 64]²`. The bound applies in probe coordinates at every level.
Orientation and barycentric numerators fit in signed 32 bits. In the
translated in-circle expansion, each lift and each cross product is at
most 8,192 in magnitude. Even the sum of three absolute products is at
most 201,326,592. Keep winding and cocircular ties unchanged.

For covered points the nonnegative weights sum to at most 4,096. With
heights bounded by ±2 billion centimetres, a weighted error numerator
is bounded by `4,096 × 4 billion`. Comparing ratios adds a factor of
at most 4,096, or 8,192 when testing half the best error. Even that
product is below 2⁵⁷. [Probe arithmetic](../terrain/crates/procgena_terrain_gpu/shaders/probe_math.wesl)
forms wide products **before** subtracting heights. Two words suffice
where native 64-bit arithmetic is unavailable. Keep the general predicates for larger domains and other
coordinate encodings. Verify boundary cases against the wide reference.

### 3. Localize legalization and selection

The [dirty-face walk](../terrain/crates/procgena_terrain_gpu/shaders/refine.wesl#L68)
tests each edge of the affected region once per pass. Store only
requested flips and clear just their corner claims. Use one round of
Pecania's unique edge bids, then flip quads winning all four corners.
The largest bid always wins. Retain dirty faces through convergence so
losers compete again. Invalid offers abort the attempt.

This shortcut requires an embedded planar triangulation and strictly
convex quads. An existing opposite diagonal would cross the current
edge, so the general check for an existing edge around a vertex can be
omitted. Keep the topology validation, winding, boundary, area, edge
length and residual checks before publication.

The [candidate scan](../terrain/crates/procgena_terrain_gpu/shaders/refine.wesl#L234)
uses a 1 KiB bitset per slot. Each lane skips 32 inactive faces per
empty word. Clear the set at seeding and refresh bits when dirty faces
are scored. Greedy and grouped selection share the same ordering and
16-byte face cache. Each entry stores a two-word numerator, denominator
and a packed probe index and edge slot.

### 4. Seed a better triangulation

The [seed grid](../terrain/crates/procgena_terrain_gpu/shaders/seed.wesl#L87)
includes all 5 × 5 mandatory anchors at 16-cell intervals. Emit the
locked perimeter in contract order, then nine interior vertices. Eight
triangles fill the central square. Walk the two rings in the same
direction, adding a triangle per outer segment and another per inner
segment. With `n` perimeter vertices the seed has `n + 9` vertices and
`n + 16` faces. Legalize the entire seed before scoring errors.

For denser seeds, compare midpoint residuals or coarse bend on the
already sampled target. Cap density on smooth terrain. These estimates
guide construction only. A seed's temporary shape must never become a
realized tag or a reason to carve a feature.

### 5. Approximate candidate ranking

In [face evaluation](../terrain/crates/procgena_terrain_gpu/shaders/refine.wesl#L181),
reject outside probes with exact small-grid edge tests before reading
heights or invoking wide arithmetic. For an equivalent prefilter, prove
an error bound including large height offsets and recompute uncertain
cases exactly. Always consider mandatory anchors.

For a faster approximate variant, rank by local floating-point residuals
or quantized buckets with stable ties. Try every other probe early, then
exhaustive checks near convergence. Return missed violations from the
full audit to a bounded repair pass. On exhaustion keep the previous
committed mesh. Preserve the full probe tolerance, edge length, topology
and seam checks. Input probes skipped during search still need a target
height for that audit. TG2 must see only the successful revision.

### 6. Index borders and cache profiles

[Implicit region blending](implicit-region-blending.md) takes this idea's
place: it lists each block's regions on the host and stores no borders or
profiles. Its measured timings are under
[IB](../ROADMAP.md#ib-implicit-region-blending). The rest of this item
applies only to the stored-border path, for as long as that lasts.

For [border blending](../terrain/crates/procgena_terrain_gpu/shaders/field.wesl) (`joined`),
classify each world-anchored 8 × 8 block conservatively. Encode one known
owner beyond all influence, a single relevant segment, a compact ordered
list, or the full path at ambiguous crossings and corners. Include halo
samples and the full blend reach. Preserve the carve pass's ownership ray
test where the owner is uncertain. A distance shortlist alone cannot
decide parity.

Reuse [edge profiles](../terrain/crates/procgena_terrain_gpu/src/field/regions.rs)
across requests with identical world-space geometry, seeds, transforms,
relief settings, corner inputs and numeric profile. For sparse detail
requests, compare splitting a rectangle with holes against sampling it
whole. [Request grouping](../procgena/src/preview/terrain/selection.rs#L33)
already bounds the rectangle. Extra submissions and duplicate margins can
outweigh saved probes. An interpolated border influence field is a separate
approximation. Keep exact ownership and shared edge contracts and qualify
the changed interior heights alongside item 9.

### 7. Schedule and publish smaller independent units

The [worker](../procgena/src/preview/terrain/refinement.rs#L31) submits
bounded slices. [Per-slot publication](../terrain/crates/procgena_terrain_gpu/src/mesh.rs)
lets easy chunks validate and publish before the slowest mountain chunk.
Compare this with waiting for the complete batch. Keep visibility and
export coverage coherent when consuming early results. Refill slots after
safe release. Compare multiple
arenas under a memory cap with a larger arena sized to device limits.
Recycle scratch, tile uniforms and bind groups when their inputs match.

Tune slice sizes separately for visible and speculative work. Time may
control how many rounds to submit, never which edits win or when a mesh
counts as complete. Track first visible detail, time to full coverage,
frame stalls, cancelled work and peak bytes separately. Faster first
detail can coexist with unchanged total throughput.

### 8. Reuse parent construction

Follow [CT8's parent partition](procgena-mopmesh-terrain-plan.md#82-parent-to-child-construction).
First reuse compatible samples, then parent vertices as seeds. Compare
that with carrying connectivity and local error history through clipping.
Child edge contracts take precedence. Recompute heights and errors where
the target, active features, frequency policy or tolerance invalidates
them. Avoid evaluating an inherited carve twice. Allow redundant vertices
to be removed.

Use the prescribed root and ancestry even for a cold direct request.
Measure the cost of missing parents as well as the warm case. TG3 can
test inherited context before any topology reuse is available.

### 9. Filter high-frequency octaves

In [field evaluation](../terrain/crates/procgena_terrain_gpu/shaders/field.wesl#L63),
fade out octaves based on physical sample spacing, wavelength and the
remaining displacement relative to tolerance. Try independent additive
bands first. A ridge's previous weight and accumulated erosion slope
couple octaves. Check those separately, including normalization.

Pin the policy to the level and generation profile. Apply it identically
on shared edges. Compare against the unfiltered target at fixed sites,
including off-lattice points. The audit against a newly filtered target
cannot detect lost ridges, shifted cliff thresholds or missing gully sites
relative to the old target.

### 10. Hierarchical triangle subdivision

Compare a binary triangle hierarchy (RTIN-style) against batched adaptive
refinement. Compute midpoint errors, propagate maxima to ancestors, select
splits, enforce matching split dependencies, then count, scan and emit.
Start on feature-free integer grids. Measure triangle count and residuals
between probes as well as construction time.

Prefer a hybrid experiment first. Use the hierarchy for seeding and
Pecania for locked boundaries, arbitrary feature lines, residual repair
and local legalization. Reject any variant that requires independent
changes to a neighbour's contract. Use the same projection and tag
fixtures for both paths. A replacement for canonical construction would
need a separate architecture decision.

## Investigation sequence

1. **In parallel with TG1–TG2**, try the exact paths in 2, 3 and 5.
   Keep a greedy reference. Compare mesh bytes, shared samples and normals,
   including negative coordinates, ties and extreme heights.
2. **For dense construction**, compare 4 and 1 separately and together.
   Then try approximate ranking in 5. Use the same stored input fields.
   Compare changed surfaces at fixed XZ sites and inspect tags on both
   meshes. A different face count changes the meaning of a per-face average.
3. **For latency**, pursue 6 and 7 independently of rule tuning. Share
   the early publication contract with TG2. With TG3, compare warm and
   cold ancestry in 8 and test eviction, reversed build order and repairs.
4. **For changes to the target**, compare 9 and approximate borders with
   TG4 once the selection rules have a reference. Explore 10 independently
   if triangulation still dominates. Keep the separate projection path.

## Acceptance and determinism

For **soft determinism**, require repeatable decisions on the same device,
backend, build and profile with the same inputs. Vary request order,
batch composition, slice boundaries, eviction and camera movement. Keep
integer addresses, hashes, shared edge ownership, stable priorities and
allocation order. Use ordinary GPU floats for field evaluation and
approximate ranking. No winner may depend on which lane arrives first.
Check coherent revisions, exact same-level seams and failure recovery.

For **hard determinism later**, qualify numeric profiles across devices
and backends under [the canonical contract](../ARCHITECTURE.md#84-canonical-numeric-contracts).
Investigate controlled contraction, disabling fast math where supported,
custom WESL math for sensitive operations and exact fallbacks near decision
boundaries. Keep this work separate from preview optimization. Persistent
use still requires CT9 qualification.

Use the [classification acceptance criteria](progressive-terrain-classification.md#cost-and-acceptance)
and [construction matrix](procgena-mopmesh-terrain-plan.md#111-benchmark-matrix).
Keep three sources of disagreement separate.

- **Geometry or target change.** Compare heights and slopes at identical
  world sites, tag coverage and resulting feature paths before and after.
  Include plains, mountains, mixed borders, narrow gullies and ledges.
- **Detection and pruning.** On fixed geometry compare exhaustive and
  gated detection. Report missed eligible sites, including rare features.
- **Inheritance.** On a fixed source mask compare the original footprint
  with direct grid transfer. The roughly 10% allowance applies only here
  for a substantial speed gain. Report lost area per tag. Hard exclusions
  remain exact.

Track total time, GPU time by stage, peak memory, vertices, rounds,
repair and rejection rates. Report classification both in absolute time
and against the same builder with tags disabled. Aim for under 5% extra
GPU time on fixed geometry and plans. Also compare complete generation
with feature planning enabled, including extra ancestors and neighbours.
