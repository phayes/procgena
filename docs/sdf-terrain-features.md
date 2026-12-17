# SDF terrain features

## BLUF

**We are adding landforms (mesas, terraces, outcrops, basins, and later
arches and overhangs) as signed-distance shapes inside the ground field,
not as meshes cut into the terrain.** Each feature becomes part of the
same height function that the TIN builder, classification and queries
already read. Roads and rivers are left for later: they need their own
redesign.

What that means:

- **Works everywhere for free.** Every chunk, level and query sees the
  same mesa with no extra work, and chunk edges agree by construction. No
  triangle Booleans.
- **Cheap for most shapes.** A mesa or terrace is a 2-D footprint distance
  with a height profile, smoothly blended into the ground. That is exact
  for ground with one top surface and stays analytic. Full 3-D shapes are
  kept for arches and overhangs, in small volume patches, later.
- **Four clear stages per feature type:** suitability (how good is each
  spot), placement (instances and their parameters), shape (the SDF), and
  how it meets the ground.
- **Deterministic placement.** Features sit on a fixed world grid,
  separate from chunks and regions. Each feature belongs to one cell and
  reaches at most one cell, so a point only checks the nine cells around
  it, and the result never depends on load order.
- **Features own their classification.** Placement reads a first
  classification of the plain heightfield, before any feature, so there is
  no loop. Where a feature stands, its tags (mesa top, cliff face, talus)
  replace the natural ones, fading out with the shape.
- **First steps:** the placement grid, then one mesa, then feature tags
  visible in Studio.

Status: proposed, 2026-12-17, from a design conversation with the user.
The open questions at the end go to the user before work starts.

This narrows [the terrain features proposal](decisions/terrain-features.md)
to one track: local landforms (mesas, terraces, outcrops, basins, and
later arches and overhangs) built as signed-distance shapes in the
ground field. Roads and rivers are out of scope. They need their own
redesign (ROADMAP TF), and the user judged them too ambitious to start
with. The CPU terrain is being retired, so this is GPU only.

It assumes [implicit region blending](implicit-region-blending.md): the
ground field is one function of position, with no border polylines.
Paths are relative to the repository root.

## Design in brief

- **Features live in the field, as math.** A feature adds to the
  function that the TIN builder, classification and queries already
  sample. It is never a Boolean operation on triangles. Every level, chunk
  and query then sees the same shape with no extra work, and chunk edges
  agree by construction.
- **Four stages per feature type:** suitability (how good is each spot),
  placement (turn that into instances with parameters), shape (the SDF),
  and how the shape meets the ground (blend and meshing).
- **Placement uses its own fixed world grid**, separate from chunks and
  regions. Each instance belongs to one cell and reaches no further than
  one cell, so any point checks only its own cell and the eight around
  it.
- **Features own their classification.** A preliminary classification
  runs on the base field before features. Features may read it for
  suitability. Where a feature stands, its tags override the natural
  ones, with a weight that fades out the same way its shape does.
- **Heightfield first, volume only where a shape folds over.** Most
  landforms have one top surface and become a height change. Only shapes
  with overhangs (arches, caves) need a local volume patch, which matches
  the decision already taken (terrain-features review, Conflict 1).

## 1. Why the field, not the mesh

The ground is already a function: height at (x, z). Written as an
implicit field, `F(x, y, z) = y − h(x, z)` is negative under the ground
and positive above it. A feature is another implicit shape combined with
that field.

Doing this on the mesh instead would mean triangle Booleans for every
chunk, at every level, with their seams kept in agreement. That is
fragile and repeats the same work at every level. In the field, it is
done once, as part of the function every consumer already reads.

## 2. Shapes: heightfield features and volume features

**Heightfield features** have one top surface at every (x, z): mesas,
plateaus, terraces, outcrops seen from above, basins, clearings. They are
the default, and the first ones built.

- Write each as a 2-D signed distance `d(x, z)` for its footprint (circle,
  ellipse, rounded polygon, capsule along a path), plus a vertical
  profile `t(d)` giving the feature's target height from that distance.
  A mesa is a flat top, a steep face and a toe; a terrace is a stepped
  profile; a basin is a negative profile.
- Combine with the ground on height, not with a 3-D SDF:
  - raise: `h' = smooth_max(h, t(d), k)`;
  - cut: `h' = smooth_min(h, t(d), k)`;
  - replace: `h' = mix(h, t(d), weight(d))`.

  For fields of the form `y − h`, a smooth union in y is exactly a smooth
  max of heights, so this is the SDF union restricted to the top surface.
  It needs no search along y, and stays analytic.
- `k` (blend radius) is the feature's integration zone. Larger values give
  a softer join to the ground; smaller values give a crisp edge.
- Every operator needs an analytic gradient. smooth_min and smooth_max
  have closed-form derivatives; `d` and `t` must supply theirs (gap 2 in
  the terrain-features review).

**Volume features** fold back over themselves: arches, overhangs, caves.
They are full 3-D SDFs combined with `F` by smooth union or subtraction.
`height(x, z)` stays the highest surface, as the architecture requires,
with separate surface and volume queries for what lies under an
overhang. They need a volume mesher in a bounded patch, with a tested
transition to the TIN. **Not in the first steps.** Each feature type
declares whether it can need volume, so the patch system knows where to
look.

A general 3-D SDF used as a heightfield feature would need a root search
along y for every sample. Don't do that: if a shape is meant to be a
heightfield feature, give it the 2-D form above.

## 3. The four stages

### 3.1 Suitability

A function per feature type, from inputs at a point to a score in
[0, 1]. Inputs:

- the preliminary classification (section 4) at a coarse scale: slope
  band, valley, ridge, cliff, basin;
- measures of the base field: height, slope, curvature, local relief at
  the feature's scale;
- the region blend: owner and weights, and region settings (for example
  mesas only where the region's recipe allows them);
- earlier-stage features only, never features of the same stage (see
  3.2).

Suitability reads the **base field**, before any feature, so no feature's
placement depends on its own output, and there is no loop.

### 3.2 Placement

Turns suitability into instances, each with a position and parameters.

- **A fixed placement grid per feature scale**, anchored in the world,
  independent of chunks, chunk levels and regions. Several scales may
  exist (tens of metres for small outcrops, hundreds for mesas,
  kilometres for plateaus). Cell size is part of the feature type.
- **Each cell is seeded from its coordinates** (a registered seed key per
  feature type, per D3) and generates a fixed number of candidates at
  jittered positions.
- **Each candidate is scored** by suitability at its position, using a
  fixed sample budget. It is kept if the score passes the type's
  threshold and it wins its spacing rule.
- **Spacing:** a candidate is dropped if a stronger candidate (higher
  score, ties broken by a hash) lies within the type's spacing, among the
  candidates in its own and neighbouring cells. This needs the
  neighbours' candidate scores, which is a bounded amount of work, since
  each cell has a fixed candidate count. The result never depends on
  which chunk asks first.
- **Parameters come from the spot:** radius may grow with suitability,
  orientation may follow the base slope (a cliff faces downhill and runs
  along the contour) or a seeded direction where the ground is flat,
  height may follow local relief. Each parameter is clamped so the
  feature's whole influence (shape plus blend `k`) fits within one cell
  of its anchor.
- **Lookup:** a point checks its own cell and the eight around it, and
  evaluates only instances whose bounds contain it.
- **Stable identity:** a feature's id is its type, cell coordinates and
  candidate index. Placement on world cells, not regions, keeps ids
  stable if regions change.
- **Stages:** feature types are ordered in stages. A stage may read the
  instances of earlier stages (talus below a cliff, a clearing that avoids
  a mesa), never its own. That keeps every lookup bounded.

Instances can be worked out per cell on the GPU and cached per cell. The
cache is an optimisation only: evicting and rebuilding a cell must give
the same instances.

### 3.3 Shape

The SDF of section 2, built from the instance's parameters. A feature
type is a small set of operators (footprint, profile, combine, optional
noise warp of `d` for irregular edges), compiled from its recipe when
the World is built, not interpreted per sample.

### 3.4 Meeting the ground

- **Heightfield features need no meshing work.** The TIN builder samples
  the field, sees the feature, and refines where it is sharp, within the
  level's tolerance. A small feature may fall below a coarse level's
  tolerance and vanish there, which is correct for that level.
- **Hard edges** (a mesa's rim) can need many TIN vertices. If refinement
  cost or the look demands it, a feature type can later declare its rim
  as breaklines, through the edge level from ROADMAP CT-T. Not needed
  first.
- **Volume features** need the bounded volume patch (section 2).

## 4. Classification

### 4.1 Preliminary classification on the base field

Today there are two classifiers: the GPU progressive classification,
which reads the committed TIN (`procgena_terrain_gpu`,
`classification.rs`, `classify.wesl`), and the CPU `annotate`
(`procgena_terrain`, `label.rs`), which reads the field and is retiring.

The preliminary classification reads the **base field** directly:

- **It doesn't change with LOD.** A coarse TIN smooths shapes, so tags
  measured on it change with level. Field tags stay the same at every
  level, which is what placement needs.
- **No loop.** It runs before features, so feature placement never reads
  its own result.
- **Cost:** away from region borders the field is around fifteen to
  twenty noise octaves per sample (about a thousand ALU ops), so
  recomputing it in place is fine; a buffer read is not a clear win.
  Wide tags (valley, ridge, basin) need a wide stencil, and the cost
  comes from the probe count. Run those at a coarse spacing and cache
  per cell.

### 4.2 Features own the final classification

Every feature type emits tags along with its shape: for example
`mesa_top`, `mesa_face` (a cliff), `mesa_toe`, `talus`, plus provenance
(the feature id).

- **Override with a weight.** Where a feature stands, its tags replace the
  natural ones. The weight is 1 in the feature's core and fades to 0
  across its blend zone, on the same falloff as its shape blend. In that
  fade, consumers see a mix of the feature's tags and the natural tags
  underneath, with weights. A hard cut would put a crisp tag line across
  ground that is visibly blending.
- **Overlap.** Where two features overlap, a fixed rule decides: by stage
  (later stages win), then by weight, then by id. It must be
  deterministic and independent of the order features are evaluated in.
- **Natural tags where no feature stands.** The final classification is
  the preliminary classification, overridden by features where they
  have weight. Only ground not covered by a feature still needs a
  geometric classifier on the final surface.
- **Keep-off.** Scatter and Ecotope placement read feature tags and
  provenance for exclusion ("no trees inside an outcrop"), not the mesh.

## 5. One pass for height and its measures

The mesher and the classifier both need height and gradient, and the
classifier also needs curvature. Where they sample the same points, one
pass should compute height, gradient and the needed measures together,
including feature contributions, rather than evaluating the field twice.
Where they sample different points, recompute in place; the interior field
is cheap enough. Measure before adding buffers for it.

## 6. Order of evaluation

```text
base field (relief, elevation, region blend)
  -> preliminary classification (base field, coarse, cached per cell)
  -> placement per stage (suitability, candidates, spacing, parameters)
  -> field with features (base field combined with each stage's shapes)
  -> TIN per level (samples the field with features)
  -> final classification (feature tags over natural tags, by weight)
  -> Ecotope and Scatter placement
```

## 7. First steps

1. **Placement grid and lookup**, generic over feature type: cell seeding,
   candidates, spacing, the 3 × 3 lookup and bounds checks. Tested with a
   placeholder feature type.
2. **One heightfield feature: the mesa** (circular or elliptical
   footprint, flat top, steep face, toe; smooth max with the ground;
   analytic gradient). Suitability from slope and local relief.
3. **Feature tags with weights**, overriding the preliminary
   classification, visible in Studio's face inspector.
4. **The preliminary classification on the base field**, replacing the
   TIN-based classifier's role in feature placement.
5. More heightfield types on the same operators (terrace, outcrop,
   basin), then the volume patch for arches and overhangs.

## Checks

- **Bounds:** outside its declared bounds, a feature changes no height,
  gradient or tag, at random points around many instances.
- **Order independence:** instances and heights are the same whichever
  chunks, levels or cells are requested first, after evicting and
  rebuilding caches, and under concurrent requests.
- **Cell reach:** no instance's influence reaches beyond one cell of its
  anchor, at the largest allowed parameters.
- **Chunks agree:** the same world point gives the same height and tags
  from neighbouring chunks and from different levels' sampling of the
  field.
- **Gradients:** analytic matches central differences across a feature's
  core, face and blend zone.
- **Tags:** in a feature's core, its tags win; at its outer bound, the
  natural tags return exactly; in between, the weights follow the shape's
  falloff.
- **Speed:** GPU field sampling with and without features at typical and
  worst-case feature density. Record figures in
  `docs/terrain-performance.md`.

## Relation to existing documents

- **terrain-features.md**: keeps its feature lifecycle, bounded influence,
  world-cell placement, stable ids and canonical-versus-display rules. It
  replaces its "direct parametric mesh" path for outcrops and cliff faces
  with SDF shapes in the field (open question 1).
- **ROADMAP TF and CT-T**: roads and rivers stay deferred. Edge levels
  are only needed if feature rims become breaklines.
- **progressive-terrain-classification.md**: the preliminary
  classification here moves feature placement onto the base field. The
  TIN-based classifier remains for ground no feature covers, if needed
  (open question 4).
- **`FeatureTier` in `procgena_terrain/src/feature.rs`** is out of date
  against CT-T and belongs to the road and river code. This work doesn't
  use it.

## Open questions for the user

1. **Outcrops and cliff faces:** the review decided on meshes built by
   the terrain itself (Conflict 2 (a)). This proposes SDF shapes in the
   field instead, with angular detail from the profile and a noise warp of
   the footprint. Adopt that, or keep parametric meshes for close-up rock?
2. **First feature:** recommended the mesa. Another landform instead?
3. **Placement grid sizes:** one grid per feature type, or a small fixed
   set of scales shared by all types?
4. **Natural classification on the final ground:** once features own their
   tags, is the TIN-based classifier still needed for ground no feature
   covers, or does the base-field classification serve everywhere?
5. **Overlap:** is "later stage wins, then weight, then id" the rule you
   want, or should feature types declare their own priority?
