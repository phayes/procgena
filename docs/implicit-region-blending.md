# Implicit region blending: borders from math, not polylines

## BLUF

**We are replacing how regions meet.** Today every border is a stored
polyline, and each height sample near a border loops over its segments,
agreed edge profiles and corner pins. That cost grows with how wiggly the
border is, and it is the expensive part of the GPU ground field. Instead,
a border becomes a formula: from any point, find the few nearest region
sites and blend by distance. Nothing about borders is stored or agreed
between regions.

What that means:

- **Faster and flat in cost.** No segment loops, no point-in-polygon. A
  sample near a border costs about the same as one inside a region, so
  classification and terrain features stop paying extra near borders.
- **Seamless by construction.** The ground is one function everywhere, so
  chunks, levels and regions can't disagree.
- **More natural borders.** A noise warp of the sample point makes every
  border irregular, and may fold regions into each other. Mountains keep
  sharp ridges through a blend, because we blend the recipes' settings,
  not finished heights.
- **Biomes flow into each other.** Plant cover blends over its own, wider
  distance, in patches that follow the land, so crossing into another
  Biome doesn't show a line.
- **Clear ownership.** The World owns region geometry and hands out
  distances to nearby borders. Terrain recipes set how far their ground
  blends; Biome recipes set how far their cover blends. Regions hold no
  settings.
- **Less code.** The polyline warp, edge profiles, corner agreements,
  per-recipe seeds and the edge-based cover offers are removed.

Status: decided by the user, 2026-12-17, in a design conversation. The
decisions are listed under "Decisions" at the end. It replaces the border field described in
[cheap borders](../terrain/cheap_borders.md) (TB) for the GPU field. The
CPU terrain is being retired, so this is GPU only: no CPU port, no parity
tests against the CPU border field.

Paths below are relative to the repository root.

## Terms

- **Region:** one patch of the World, a cell of the jittered hex Voronoi
  (warped). It is only geometry: a site, an id, and where its borders
  fall. The World owns it. It holds no settings of its own.
- **Terrain recipe:** the shape of the ground (plains, hills, mountains).
  Each region's Biome brings one. It sets the height blend width.
- **Biome:** what lives on the ground (desert, forest, tundra), through
  its Ecotopes and their cover. The World picks one per region. Its
  recipe sets the cover blend width and patchiness.
- **Placement grid:** the fixed world grid that terrain features are
  placed on (see [SDF terrain features](sdf-terrain-features.md)). It is unrelated to regions.

## Design in brief

- **Region borders become a function of the region sites, not stored
  geometry.** For any point, find the few nearest region sites, and
  turn their distances into smooth blend weights. No edge polylines, no
  per-edge profiles, no corner pins, no point-in-polygon test, no loop over
  border segments.
- **The warp moves the query point, not the border.** Warp the sample
  point with one low-frequency noise before looking up sites. Borders come
  out irregular, and both sides agree by construction because there is
  only one function.
- **Blend settings, not finished heights, wherever the noise is shared.**
  Regions read the same World-seeded noise lattice, so a blend of their
  layer amplitudes, offsets, erosion and mountain thresholds is one
  noise evaluation, not one per region. That also avoids the "sagging
  ridge" where two blended heights lose relief in the middle.
- **Recipes set their softness, not regions.** Terrain and Biome recipes
  each set a blend width, so the ground and the plant cover blend over their own
  distances from the same borders. Cover blends in patches, not as an
  even band, so walking into another Biome feels natural.
- **Cost is flat.** Inside a region it is one site lookup plus the
  current noise stack. In a blend strip it is the same plus a handful of
  weight evaluations. It no longer grows with how wiggly or long a
  border is.
- **Continuity is free.** There are no seams to agree on: every chunk,
  level and region evaluates the same function at the same point.

## Why change

Today's GPU field (`terrain/crates/procgena_terrain_gpu/shaders/field.wesl`)
spends its border work in three places:

- `owner(p)`: a ray-cast point-in-polygon test over every edge segment of
  every zone whose box contains `p`.
- `joined(block, p)`: two passes over every segment of every edge of the
  owning zone (distance to each, then the `(d/ρ)^-16` weighted mix of
  profile targets and layer scales).
- `profile_at`, `edge_profile` and `corner_pins`: per-edge 1-D height
  profiles and corner agreements built before sampling, then searched per
  sample.

The interior of a region is cheap (about 15 to 20 gradient-noise octaves,
on the order of a thousand ALU ops). Near borders the cost scales with
segment count, which the warp drives up, and it is multiplied again by the
13-probe stencil. `docs/terrain-performance.md` (idea 6) already
estimates 2 to 10 times on complex borders. Feature placement and
classification, which sample the field many times per site, would
inherit that cost everywhere near a border.

The border shapes are not authored. They come from the region graph
(`terrain/crates/procgena_terrain/src/graph.rs`, a jittered staggered-hex
Voronoi) and the polyline warp (`warp.rs`). Nothing needs those exact
polylines, so the polylines can go.

## Design

### 1. Site lookup

The region graph already gives every region a site, worked out from
position alone (`RegionGraph`, `RegionKey`). For a point `q` (already
warped, see 2):

1. Find the hex lattice cell of `q`.
2. Visit the fixed neighbourhood of cells that is guaranteed to hold every
   site that can carry weight at `q` (see "Search radius" below). Read each
   site from the same hash the region graph uses, so ids and positions
   match the World's.
3. Keep `d_min`, the distance to the nearest site, and the list of sites
   with nonzero weight (step 3).

The nearest site is the owner. Ownership is what Biome selection, labels
and anything that needs "which region is this" read. It must use the same
warped point as the height so the visible border and the owner agree.

**Search radius.** `graph.rs` documents that four cells either way hold
every site within about 3.5 spacings. The blend only needs sites with
`d_i² < d_min² + 2·S·W` (S = lattice spacing, W = blend width, see 3).
Derive the smallest fixed neighbourhood that covers this for the largest
allowed `W` and jitter, write it down as a constant with its proof in a
comment, and add a test that brute-forces a wide neighbourhood at random
points and checks nothing is missed.

### 2. Domain warp instead of border warp

`q = p + A · warp(p / λ)`, where `warp` is a 2-D low-frequency noise (two
octaves of the existing gradient noise is enough to start).

- **Only the region lookup reads `q`.** The relief noise is still
  evaluated at `p`. The warp moves where regions are, and never stretches
  or folds the terrain's own noise.
- **The search radius does not depend on the warp.** Sites are looked up
  around `q`, so a stronger warp costs nothing extra per sample.
- **Crossing constraints carry over as bounds.** `warp.rs` limits
  wavelength (`BorderWarp::wavelength` minimum) and steepness against the
  chord, for future river and road crossings. Keep the same intent as
  limits on `λ` and `A / λ`.
- The warp is part of the field, so `∇q` enters the gradient of the
  weights (see 6).

#### How strong the warp may be

The warp's strength is its largest slope, `s = A · max|∇warp| / λ`. It
decides two things:

- **Strip width.** A blend strip `W` wide in `q` is between `W / (1 + s)`
  and `W / (1 − s)` wide on the ground (for `s < 1`). A strong warp
  squeezes strips in places, so two very different regions can meet in a
  short, steep transition.
- **Topology.** At `s < 1` the map `p → q` is one-to-one: every region
  stays one piece and touches only its graph neighbours. At `s ≥ 1` the
  warp can fold. Then a region can break into islands, or a third region
  can poke through between two neighbours.

Nothing in the height field needs `s < 1`. Heights stay continuous at any
strength, because they are a continuous function of `p`. The limit only
matters to the things that read region adjacency (below), and to strip
width. Make `s` a validated World setting, not a fixed rule.

#### What reads region adjacency today

Looked up 2026-12-17:

- **Biome selection** (`procgena_world`, `selection/relaxation.rs`) uses
  `RegionKey::lattice_neighbours`, the six lattice neighbours. That is the
  unwarped lattice, so a warp of any strength does not touch it. The one
  effect of folding: two Biomes the selector never placed side by side
  could meet through a fold, so a neighbour preference ("no desert beside
  glacier") would not always hold on the ground.
- **Ecotope cover between regions** (`procgena_biome`, `coverage.rs`, and
  `gpu/coverage.rs` and `gpu/placement.rs`) reads each region's warped
  boundary polygon and its edge list, and collects cover offers per
  neighbouring edge. This is the one real dependency. If a fold lets a
  non-neighbour touch, there is no edge between them and no cover
  negotiation.
- **`RegionGraph::region_at`** assumes a warped border moves only between
  the two regions on it, and checks only the straight owner's
  neighbours. The implicit lookup in section 1 replaces it.
- **The terrain border field, `stitch.rs` and the seam tests**, all of
  which this design removes.
- **Studio's World map**, which draws the outlines.

#### Relaxing the topology rule

To allow `s ≥ 1` (folds, islands, regions poking through), the cover
system has to stop depending on edges and polygons. It reads the same
per-point blend instead: at each point, the regions with nonzero weight
are the ones whose cover meets there, and their weights are the cover
mix. That is the same idea as the height blend, and it removes the
polygon and edge inputs from `procgena_biome` entirely. With that change
the only cost of a strong warp is narrower strips, which `W` can offset.

Two ways to get organic shapes, which can be combined:

- **A stronger warp** (`s` near or above 1): long meanders, folds, and
  occasional fragments of one region inside another.
- **Inclusions**: a sparse second set of seeded points, each carrying a
  neighbouring region's settings over a small radius. These give patches
  and islands where wanted, with their size and frequency as settings,
  without squeezing strips everywhere else.

Decided: cover moves to the per-point blend as part of this work (section
8), so neither the height nor cover needs a topology rule. Then pick `s`
and inclusions by how they look.

**Warp (decided):** every border is warped, including borders between
regions of the same Biome recipe. The World's selective edge warp
(`EdgePolicy`, `RegionGraph::warps`) goes.

### 3. Blend weights

With `S` the lattice spacing and `d_i` the distance from `q` to site `i`:

- `b_i = (d_i² − d_min²) / (2S)`. This is close to the distance from `q`
  to the Voronoi bisector between site `i` and the owner, in metres (exact
  when the two sites are `S` apart). It is continuous everywhere, because
  `d_min` is. It is 0 for the owner and for any site tied with it.
- `w_i = r(b_i / W_i)` for `b_i < W_i`, else 0, with `r` and `W_i` as
  below. Normalise:
  `ŵ_i = w_i / Σ w`. The owner always has `w = 1`, so the sum never
  vanishes.
- A site entering or leaving the candidate list does so at `w = 0`, so
  heights stay continuous (C2 with smootherstep).
- Triple and higher junctions need no special case.

Do not use `d_i − d_min` directly. It is not a distance in metres and
makes the strip width vary along a border. Do not divide by the actual
distance between the two sites, `|s_i − s_owner|`: it changes when the
owner changes, and the weights jump there.

**Width (decided).** The width belongs to the recipe, never to the
region: a region is only geometry and doesn't know whether it holds dunes
or mountains. For height, `W_i` is the blend width of the terrain recipe
in region `i`. For cover, it is the Biome recipe's cover width (section
8). Two regions with different widths make a lopsided strip that is
still 50/50 on the border itself. The old amplitude fade `F` (up to about
450 m for mountains beside plains) and strip `W` from `cheap_borders.md`
collapse into these widths.

- **What a width means:** `W_i` is how far the recipe in region `i`
  reaches past that region's border into its neighbours: `w_i = r(b_i / W_i)`. A wide
  region (dunes) spreads a long tail into its neighbour. A narrow one
  (mountains) stays crisp. A recipe author sets "how softly I spread".
- **Why this form:** `b_i` is continuous everywhere and `W_i` belongs to
  the candidate, not to the current owner, so weights stay continuous
  through owner changes and at three-region junctions with no special
  case. A form where the fade on each side uses the owner's width jumps
  at junctions when a third region's weight is read against a different
  owner's width.
- **The curve, `r`:** `r(0) = 1`, `r(1) = 0`, with zero slope and zero
  curvature at both ends: `r(x) = 1 − smootherstep(x)` for `x` in
  [0, 1], 0 beyond. Zero slope at the border makes the blend's slope match
  on both sides whatever the two widths, so unequal widths leave no
  crease. The cost is a short shoulder near 50/50 at the border. If that
  shows, the alternative is a per-pair quintic with a matched nonzero
  slope at the border, which then needs its own proof of continuity at
  junctions. Prove which in tests and screenshots before choosing.
- **Cap (decided):** each width is clamped to half the lattice spacing
  `S`. That bounds the sites a sample checks (section 1). A request above
  the cap is clamped silently at validation, and documented on the
  setting. The jittered, warped borders hide the cap.

### 4. What gets blended

Each region resolves to a `Relief` (band amounts, offset, erosion,
mountain threshold, stiffness) over bands that share one noise lattice
per band.

**Seeds (decided):** every seed comes down from the World seed. Terrain
recipes never have a seed of their own when a World is built: drop
`TerrainOptions::default_seed` as a generation input. For stable editing,
Studio previews a recipe in a fixed preview World seed, so the preview
runs exactly the path a real World runs. The blend then works on
settings:

- **Linear settings** (`Band::amount`, `Relief::offset`, `base.elevation`):
  blend the numbers, `amount = Σ ŵ_i amount_i`, and evaluate the band once.
  This equals blending the finished heights, for one evaluation instead
  of several.
- **Nonlinear settings** (`erosion`, mountain `threshold`, ridge shaping):
  blend the setting, then evaluate once. This is what keeps a mountain
  ridge from sagging where two mountain regions meet: one ridged field at
  full contrast, instead of the average of two at reduced contrast.
- **Settings that change the lattice** (band wavelength, octave count):
  do not blend these. Interpolated wavelength slides the noise phase and
  smears features across the strip. If two regions in the candidate list
  differ here, evaluate each distinct band once and blend the outputs.
  For the zero-mean noise part, blend with the variance-preserving form
  `Σ ŵ_i n_i / sqrt(Σ ŵ_i²)`, and blend the mean linearly, so relief keeps
  its contrast through the strip. With seeds always from the World, this
  is the only case that evaluates a band more than once. If recipes in
  practice share wavelengths and octave counts per band, check with the
  user whether to fix those per World and remove this path too.
- **Fast path:** if every candidate resolves to the same `Relief` (same
  recipe, or equal resolved settings), skip the blend. This replaces the
  equivalence test (`same_relief`) and the "plain region" path from TB,
  per sample and with no bookkeeping.

Group candidate regions by resolved settings before evaluating, so
neighbours that share a recipe cost one evaluation.

### 5. Per-region data on the GPU

Replace the `Zone`, `Edge`, `Segment`, profile and `scales` buffers with:

- the region graph settings (spacing, jitter, seed) needed to recompute
  sites in the shader;
- a table from region id to resolved `Relief` index, for the regions
  around the requested area (the host already knows which regions a chunk
  can touch from the graph's coverage);
- the resolved `Relief` table itself, deduplicated.

The octave table stays as it is (per block, for precision), since bands
share their lattice.

### 6. Gradients

Everything is analytic:

- `∇b_i = (d_i ∇d_i − d_min ∇d_min) / S`, with `∇d_i = (q − s_i)/d_i`,
  through `∇q` from the warp's Jacobian.
- `∇w_i` from smootherstep's derivative, and `∇ŵ` by the quotient rule.
- Blended settings have gradients `Σ ∇ŵ_i · setting_i`. A nonlinear
  setting's effect on the height then needs the band's derivative with
  respect to that setting. Where that is awkward (the mountain threshold
  mask), the noise's own gradient is still available, and the result can
  be compared against central differences in tests.

### 7. Region owner, labels and features

- The owner is the nearest site at the warped point. Expose it with the
  weights, so classification and features can read "how much of this
  point is region X" without a second lookup.
- Region-scoped decisions (Biome per region, per-region seeds) keep using
  the owner id. Nothing about the World's region identity changes.
- Terrain features placed on their own world grid (see the terrain
  features notes) read the blended field like any other sample. They no
  longer pay border cost.

### 8. Cover between Biomes (Biome level)

Decided: crossing between Biomes should feel natural, with no visible
line, and the Ecotope cover does most of the work of hiding where one
region ends.

- **Its own widths.** Each Biome recipe sets a cover blend width, usually
  wider than its terrain width, so the ground can change fairly quickly
  while the plants fade over a longer stretch. Same `r(b_i / W_i)` form,
  same distances `b_i`, same cap at half the lattice spacing.
- **Per point, not per edge.** At any point the regions with cover weight
  there are the ones whose cover mixes. This replaces the edge and
  polygon offers in `procgena_biome` (`coverage.rs`, `gpu/coverage.rs`,
  `gpu/placement.rs`).
- **Patchy, not averaged.** A smooth 50/50 mix reads as an even muddy
  band, which still shows the border. Instead, compare each cover weight
  against a patch noise: a spot goes to Biome A where A's weight beats
  the noise. The result is clumps of A reaching into B and clearings of B
  inside A, as real ecotones look. The noise wavelength and contrast are
  Biome settings.
- **Following the land.** Let terrain measures (slope, wetness, valley
  tags) shift that threshold, so the transition follows the land: trees
  running down a gully, grass holding the dry ridge. Then it no longer
  reads as a cell boundary at all.
- **Deterministic.** The patch noise is seeded from the World seed and
  evaluated in world space, so cover is the same from any chunk and
  level, and independent of request order.

## Ownership

The architecture already splits continuity three ways (ARCHITECTURE
§4.2). This design keeps that split and gives each owner one clear job:

| Owner | Owns | Reads |
|---|---|---|
| **World** | Region geometry: sites, the domain warp, inclusions, and per point the owner id and each candidate's border distance `b_i` | World seed, region graph settings |
| **Terrain** (WorldTerrain) | Height blending: terrain widths `W_i`, the settings blend, the variance-preserving fallback | The World's `b_i`, resolved terrain recipes |
| **Biome** | Cover blending: cover widths, the patch threshold, terrain-driven shifts | The World's `b_i`, Biome recipes, terrain measures |

The shared primitive is the World's lookup, and it hands out distances,
not weights. Terrain and Biome each turn distances into weights with
their own widths and curves. Both start from the same sites and warp, so
cover and ground always line up, while each keeps its own softness.

`graph.rs` lives in `procgena_terrain` today, although the World owns
region geometry. Moving the lookup to the World's crate, or to a small
shared crate both read, is part of this work; ask the user which.

## What goes

GPU, in `procgena_terrain_gpu`:

- `owner`, `joined`, `foot`, `profile_at`, `edge_profile`, `corner_pins`,
  `pin`, `scale_at` and the `Zone`, `Edge`, `Segment` structs and buffers
  in `field.wesl`, and the host packing of those buffers.

Terrain crate (once the GPU no longer reads them; coordinate with the
CPU retirement, [TR](../ROADMAP.md#tr-retire-the-cpu-terrain-height)):

- The border field and its targets in `border.rs`, the convergence fade in
  `converge.rs`, the edge profile and corner pieces of `field.rs`
  (`edge_settings`, `border_reach`, `meeting`), and the polyline side warp
  in `warp.rs`.
- `TerrainOptions::default_seed` as a generation input.

World and Biome:

- Selective edge warp (`EdgePolicy`, `RegionGraph::warps`) and the warped
  boundary polygons built in `RegionGraph::region`, once nothing reads
  them.
- The per-edge cover offers and polygon inputs in `procgena_biome`
  (`coverage.rs`, `gpu/coverage.rs`, `gpu/placement.rs`).

No compatibility with the old borders: the ground near every border
changes, and every fixture that pins heights near a border moves. Report
each moved test and keep its intent (see AGENTS.md).

## What stays

- The region graph and its ids (`graph.rs`), and the World's selection on
  the unwarped graph.
- Road and river crossing negotiation (`seam.rs`, `ports.rs`). Crossings
  are about semantic connection, not height continuity, and roads and
  rivers are deferred anyway. When they return, a crossing reads the
  blended field, so it needs no agreed height profile. Re-check the
  crossing rules against the domain warp then.

## Checks

- **No missed sites:** the fixed neighbourhood against a brute-force
  search, at random points and the worst-case jitter and width.
- **Warp bounds:** the measured largest warp slope stays under the
  setting `s`, over a dense sample. At `s < 1`, ownership regions are
  connected and each region touches exactly its graph neighbours. Above
  1, check instead that heights and cover stay continuous through folds.
- **Continuity:** no jump above 1 mm between points 1 cm apart, along
  lines that cross strips, triple junctions and changes of owner.
- **Fast path is exact:** a world of one recipe gives the unblended relief
  at every point, bit for bit.
- **No sag:** two mountain regions with equal settings meet with no drop in
  ridge contrast, and two with different settings keep their relief
  variance through the strip (a test on the measured variance, plus a
  screenshot).
- **Gradients:** analytic matches central differences in strips and at
  junctions.
- **Chunks agree:** the same world point sampled from chunks of different
  levels and from neighbouring chunks gives the same height, bit for bit.
- **Speed:** GPU timings for field sampling near borders before and after,
  on warped worlds, with the 13-probe stencil on. Record them in
  `docs/terrain-performance.md`.

## Order of work

1. Site lookup, search radius and weights, with the domain warp, behind a
   new field path. Ownership tests first.
2. Settings blend for linear and nonlinear settings, the fast path, and the
   variance-preserving fallback for lattice-changing settings.
3. Gradients.
4. Switch Studio and the chunk sources to the new path. Take before and
   after timings and screenshots.
5. Move Ecotope cover between regions to the per-point blend in
   `procgena_biome` (section 8), then raise `s`.
6. Remove the old GPU border path, then the CPU border field as the CPU
   retirement allows.

## Decisions (user, 2026-12-17)

1. **Blend width per recipe, not per region.** Each terrain recipe sets
   its height width and each Biome recipe its cover width, and
   unequal widths give a lopsided strip that is 50/50 on the border
   (section 3). Terrain and Biome each set their own.
2. **Widths cap at half a region** (half the lattice spacing), clamped
   silently. A soft limit: jittered, warped borders hide it.
3. **Topology rule relaxed.** Ecotope cover moves to the per-point blend
   in this work (section 8), so a strong warp may fold regions.
4. **Warp every border**, with no selective edge warp.
5. **Every seed comes from the World seed.** No per-recipe seeds when a
   World is built. Studio previews recipes in a fixed preview World seed.
6. **Ownership:** the World owns region geometry and hands out border
   distances; the Terrain owns height blending; the Biome owns cover
   blending (see "Ownership").

## Still open

- Where the shared region lookup lives: the World's crate or a small
  shared crate (see "Ownership").
- The blend curve: `1 − smootherstep` (no crease, a short shoulder at
  50/50) or a per-pair matched-slope quintic (section 3). Decide from
  tests and screenshots.
- Whether band wavelengths and octave counts should be fixed per World,
  which would remove the last path that evaluates a band twice
  (section 4).
