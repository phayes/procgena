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

- **Cost that no longer depends on a border's shape.** No segment loops,
  no point-in-polygon. A sample near a border pays for a few pair
  distances and one relief per recipe meeting there, however long or
  wiggly the border is. How much faster that is than today is still to
  be measured.
- **Seamless by construction.** The ground is one function everywhere, so
  chunks, levels and regions can't disagree.
- **More natural borders.** A noise warp of the sample point makes every
  border irregular, and may fold regions into each other. Where two
  recipes share a noise wavelength, mountains keep sharp ridges through
  the blend, because we blend the recipes' settings, not finished
  heights.
- **Biomes flow into each other.** Plant cover blends over its own, wider
  distance, in patches that follow the land, so crossing into another
  Biome doesn't show a line.
- **Clear ownership.** The World owns region geometry and hands out
  distances to nearby borders. Terrain recipes set how far their ground
  blends; Biome recipes set how far their cover blends. Regions hold no
  settings.
- **Less code.** The polyline warp, edge profiles, corner agreements,
  per-recipe seeds and the edge-based cover offers are removed.

Decided by the user, 2026-12-17, in a design conversation: those
decisions are listed under "Decisions" at the end. Choices made since,
while building, are listed apart under "Decided while building" and
await the user. Progress is in
[IB](../ROADMAP.md#ib-implicit-region-blending). It replaces the border
field described in
[cheap borders](../terrain/cheap_borders.md) (TB) for the GPU field. The
CPU terrain is being retired, so this is GPU only: no CPU port, no parity
tests against the CPU border field.

Paths below are relative to the repository root.

## Terms

- **Region:** one patch of the World: the cell around one site of the
  region graph's hexagonal lattice, warped. It is only geometry: a site,
  an id, and where its borders fall. The World owns it. It holds no
  settings of its own.
- **Terrain recipe:** the shape of the ground (plains, hills, mountains).
  Each region's Biome brings one. It sets the height blend width.
- **Biome:** what lives on the ground (desert, forest, tundra), through
  its Ecotopes and their cover. The World picks one per region. Its
  recipe sets the cover blend width and patchiness.
- **Placement grid:** the fixed world grid that terrain features are
  placed on (see [SDF terrain features](sdf-terrain-features.md)). It is unrelated to regions.

## Design in brief

- **Region borders become a function of the region sites, not stored
  geometry.** For any point, take the few region sites near it, and turn
  its distances to the lines halfway between them into smooth blend
  weights. No edge polylines, no per-edge profiles, no corner pins, no
  point-in-polygon test, no loop over border segments.
- **The warp moves the query point, not the border.** Warp the sample
  point with one low-frequency noise before looking up sites. Borders come
  out irregular, and both sides agree by construction because there is
  only one function.
- **Blend settings, not finished heights, wherever the noise is shared.**
  Recipes with the same wavelength on a band read the same World-seeded
  noise there, so a blend of their layer amounts, erosion and mountain
  thresholds is one noise evaluation, not one per recipe. That also
  avoids the "sagging ridge" where two blended heights lose relief in
  the middle. Recipes with different wavelengths are evaluated once each
  (section 4).
- **Recipes set their softness, not regions.** Terrain and Biome recipes
  each set a blend width, so the ground and the plant cover blend over their own
  distances from the same borders. Cover blends in patches, not as an
  even band, so walking into another Biome feels natural.
- **Cost is flat.** Inside a region it is the current noise stack and
  nothing else: the host has already found that only one region reaches
  the block. In a blend strip it adds the warp, a few pair distances and
  one relief evaluation per distinct recipe there. It no longer grows
  with how wiggly or long a border is.
- **Continuity is free.** There are no seams to agree on: every chunk,
  level and region evaluates the same function at the same point.

## Why change

Today's GPU field (`terrain/crates/procgena_terrain_gpu/shaders/field.wesl`)
spends its border work in three places:

- `owner(p)`: a ray-cast point-in-polygon test over every edge segment of
  every zone whose box contains `p`.
- `joined(block, p)`: two passes over every segment of every edge of the
  owning zone (distance to each, then the `(d/reach)^-16` weighted mix
  of profile targets and layer scales).
- `profile_at`, `edge_profile` and `corner_pins`: per-edge 1-D height
  profiles and corner agreements built before sampling, then searched per
  sample.

The interior of a region is cheap (about 15 to 20 gradient-noise octaves,
on the order of a thousand ALU ops). Near borders the cost scales with
segment count, which the warp drives up, and it is multiplied again by the
13-probe stencil. `docs/terrain-performance.md` (idea 6) estimates that
indexing the borders alone would make border evaluation 2 to 10 times
faster on complex boundaries. Feature placement and
classification, which sample the field many times per site, would
inherit that cost everywhere near a border.

The border shapes are not authored. They come from the region graph
(`terrain/crates/procgena_terrain/src/graph.rs`, a jittered staggered-hex
Voronoi) and the polyline warp (`warp.rs`). Nothing needs those exact
polylines, so the polylines can go.

## Design

### 1. Candidate sites

The region graph already gives every region a site, worked out from
position alone (`RegionGraph::site`, `RegionKey`), on an exact grid of
millimetres. The shader never recomputes sites. The field is already
evaluated in world-anchored blocks of 8 × 8 samples, each with its own
octave table built on the host in `f64`, and the host builds each
block's list of candidate sites the same way:

1. Take the disc that holds every warped point `q` (section 2) the block
   can ask about: its samples, plus the survey stencil's reach, plus the
   largest warp displacement. Call its centre `c` and its radius `ρ`.
2. Gather the sites within `D + 2ρ + 2·W_max` of `c`, where `D` is the
   distance from `c` to its nearest site and `W_max` the largest blend
   width in use. No other site can change a weight in the disc (see
   "Why the radius is enough").
3. Keep site `i` if no single neighbour rules it out over the whole
   disc: for every other gathered site `j`, `t_ij(c) + ρ > −W_i`
   (section 3 defines `t_ij` and the weights). Call these possibly live.
   The test errs on the safe side: a site that passes may still have no
   weight anywhere in the disc.
4. Also keep any site `k` that can be nearer than a possibly live site
   `i` somewhere in the disc, `t_ik(c) − ρ < 0`. It lowers `i`'s weight
   even where its own weight is zero. A site kept only for this is not
   possibly live: the shader uses it in other sites' weights and never
   works out its own.
5. Put the list in an order that depends on the block's regions alone,
   and upload it with the bisector of each pair (section 5). The shader
   adds and multiplies in list order, so an order that depended on what
   else a request sampled would change the last bits of a shared point.

Both tests are made in `f64` and leave a small margin, so that rounding
in the shader's `f32` can never make a rejected site matter.

A block with one possibly live site is inside a region. Its samples skip
the warp and the blend entirely.

The nearest site at the warped point is the owner. Ownership is what
Biome selection, labels and anything that needs "which region is this"
read. It uses the same warped point as the height, so the visible border
and the owner agree. The exact owner is only ever worked out on the GPU,
with the sample. The host asks a looser question, "which regions can
reach this area", which the candidate lists answer, and reads owners
back with the samples that need them.

**Why the radius is enough.** For two sites at distances `d_i ≥ d_j`
from `q`, `−t_ij ≥ (d_i − d_j) / 2`, because the sites are at most
`d_i + d_j` apart. So a site at `d_i ≥ d_min + 2·W_i` has no weight at
`q`: its factor against the owner is already zero, and the owner is
always gathered. A site nearer than that can have weight, and every site
that lowers its weight is nearer still. Moving from `q` to `c` changes
each distance by at most `ρ`.

Step 4 keeps every gathered site that can be nearer than a possibly live
one, so the shader's weight for a possibly live site is exact at every
point of the disc, including the points where it is zero.

Check the lists against a brute-force search of a wide neighbourhood, at
random blocks and the largest jitter, width and warp.

**Coarse levels.** A block spans 8 samples, so at a coarse enough level
it covers several regions and its list grows with it. The work per
sample is then the list length times the number of possibly live sites.
Today a coarse chunk evaluates its whole lattice once per region it
touches, so this should still be less, but it has not been measured.
The pairs of a list grow with the square of its length, so the first
build refuses samples so far apart that a block of them could list more
than 96 sites anywhere in the World. The rule reads the graph's
settings, the warp, the widest blend and the spacing, never the place,
so a spacing is served everywhere or nowhere: with regions 2 km wide,
up to 256 m (chunk level 8). Lists for cells finer than a block are
what coarse levels need next.

**The two graph layouts.** `RegionGraph::new` jitters each site inside
its lattice cell. `RegionGraph::lattice`, which a World with weighted
Biome selection uses, keeps every site on the lattice and makes its
regions irregular another way: it drifts their corners and merges short
edges. The lookup reads sites alone. So the first layout keeps its
irregular cells, and the second becomes regular hexagons whose only
irregularity is the warp: its corner drift, `min_edge` and `jitter` no
longer change the ground. In return, lattice regions touch exactly their
six lattice neighbours at any warp strength, which is what Biome
selection assumes. What the lattice layout should become is under
"Still open".

### 2. Domain warp instead of border warp

`q = p + A · warp(p / λ)`, where `warp` is a 2-D low-frequency noise (two
octaves of the existing gradient noise is enough to start).

- **Only the region lookup reads `q`.** The relief noise is still
  evaluated at `p`. The warp moves where regions are, and never stretches
  or folds the terrain's own noise.
- **The warp widens the host's search.** A block's disc grows by the
  largest displacement the warp can make (`A` times the noise's bound).
  A stronger warp therefore lengthens the candidate lists near borders,
  and leaves fewer blocks with a single site and nothing to blend.
- **The warp's octaves sit in the block's octave table** with the
  bands', so `q` is worked out in block-local coordinates to the same
  precision as the relief noise.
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
- **Topology.** At `s < 1` the map `p → q` is one-to-one, so every
  region stays one piece. At `s ≥ 1` the warp can fold, and a region can
  break into islands. A fold cannot make two regions touch whose cells
  do not touch: the warp is continuous, so regions meet on the ground
  only where their cells meet.

Nothing in the height field needs `s < 1`. Heights stay continuous at any
strength, because they are a continuous function of `p`. The limit only
matters to the things that read region adjacency (below), and to strip
width. Make `s` a validated World setting, not a fixed rule.

#### What reads region adjacency today

Looked up 2026-12-17:

- **Biome selection** (`procgena_world`, `selection/relaxation.rs`) uses
  `RegionKey::lattice_neighbours`, the six lattice neighbours. That is the
  unwarped lattice, so a warp of any strength does not touch it. Whether
  a neighbour preference ("no desert beside glacier") holds on the
  ground depends on the graph's layout (see "The two graph layouts"):
  with sites on the lattice, regions touch exactly those six at any warp
  strength; with jittered sites, cells also touch regions beyond the
  six, with or without a warp.
- **Ecotope cover between regions** (`procgena_biome`, `coverage.rs`, and
  `gpu/coverage.rs` and `gpu/placement.rs`) reads each region's warped
  boundary polygon and its edge list, and collects cover offers per
  neighbouring edge. This is the one real dependency. The per-point
  blend gives weight to regions with no edge between them (near a short
  edge, and in the islands a fold makes), and there is no edge to
  negotiate their cover on.
- **`RegionGraph::region_at`** assumes a warped border moves only between
  the two regions on it, and checks only the straight owner's
  neighbours. Nothing replaces it on the CPU: section 1's candidate
  lists answer what the host needs, and the owner comes back from the
  GPU.
- **The terrain border field, `stitch.rs` and the seam tests**, all of
  which this design removes.
- **Studio's World map**, which draws the outlines.

#### Relaxing the topology rule

To allow `s ≥ 1` (folds and islands), the cover system has to stop
depending on edges and polygons. It reads the same per-point blend
instead: at each point, the regions with nonzero weight are the ones
whose cover meets there, and their weights are the cover mix. That is
the same idea as the height blend, and it removes the polygon and edge
inputs from `procgena_biome` entirely. With that change a strong warp
costs two things: narrower strips, which `W` can offset, and longer
candidate lists, because the warp moves points further (section 1).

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

For two sites `i` and `j`, let `t_ij(q)` be the signed distance in
metres from `q` to the line halfway between them (their bisector),
positive on `i`'s side:

`t_ij = (q − (s_i + s_j) / 2) · (s_i − s_j) / |s_i − s_j|`

It is linear in `q`, and `t_ji = −t_ij`. A site loses weight only to the
sites nearer than it:

- `g_ij = smootherstep(1 + t_ij / W_i)`, with its argument clamped to
  [0, 1]. It is 1 on `i`'s own side of the bisector and falls to 0 at
  `W_i` past it.
- `w_i = Π g_ij` over every other candidate `j`, and `ŵ_i = w_i / Σ w`.

What follows from this form:

- **Smooth everywhere.** Every factor is a twice-differentiable function
  of a linear function of `q`, so the weights are C2 across borders, at
  junctions of any number of regions, and where the owner changes.
  Nothing refers to "the nearest site", so nothing can jump when it
  changes.
- **The sum never vanishes.** The nearest site has every factor at 1, so
  its `w` is exactly 1.
- **Borders are 50/50.** Sites tied for nearest all have `w = 1`,
  whatever their widths and whatever else is near. At a junction that
  means equal shares of what the other regions leave.
- **Interiors are pure.** Where the owner is at least `W_k` inside its
  bisector with every other site `k`, its weight is exactly 1 and every
  other weight exactly 0. That is what makes the fast path exact
  (section 4).
- **No special cases.** Junctions of three or more regions go through
  the same product. So do regions that are not graph neighbours: near a
  short edge, a region two steps away can carry weight, so candidates
  are never limited to neighbours.

Where no third site is near enough to lower either weight, two regions
meet like this: `x` metres into A's side of their border,
`ŵ_B = r / (1 + r)` with `r = smootherstep(1 − x / W_B)`.

Measure against each pair's own bisector, in metres. Two shortcuts fail:

- **Not against the nearest site** (`d_i² − d_min²`). Its slope jumps
  where the owner changes, which leaves a crease along each border out
  of every junction, about as long as the third region's width.
  Measured with two equal regions beside one 300 m higher, widths 300 m:
  the ground slopes at +0.26 on one side of their border and −0.26 on
  the other.
- **Not scaled by the lattice spacing** in place of the gap between the
  two sites. In a jittered graph two sites can sit a fifteenth of a
  spacing apart, which would stretch that strip fifteen times.

**Width (decided).** The width belongs to the recipe, never to the
region: a region is only geometry and doesn't know whether it holds dunes
or mountains. For height, `W_i` is the blend width of the terrain recipe
in region `i`. For cover, it is the Biome recipe's cover width (section
8). Two regions with different widths make a lopsided strip that is
still 50/50 on the border itself. The old amplitude fade `F` (up to about
450 m for mountains beside plains) and strip `W` from `cheap_borders.md`
collapse into these widths.

- **What a width means:** `W_i` is how far the recipe in region `i`
  reaches past that region's borders into its neighbours, measured
  square to each border. A wide region (dunes) spreads a long tail into
  its neighbour. A narrow one (mountains) stays crisp. A recipe author
  sets "how softly I spread". Around a corner the reach is a little
  longer, about 1.15 `W` at a regular junction, where two borders'
  strips meet.
- **The curve:** smootherstep, with zero slope and zero curvature at
  both ends. The flat end at the border is required, not a choice: a
  factor that met the border at a slope would crease along the
  continuation of each bisector past its junction (measured). Zero slope
  there also makes the blend's slope match on both sides whatever the
  two widths. The cost is a shoulder on the border: the mix stays within
  two points of 50/50 for about a fifth of each width either side.
- **If the shoulder shows:** the alternative is a product, over every
  pair, of a sigmoid that is ½ on the bisector and crosses it at a
  matched slope: a quintic on each side with slope
  `15 / (16·max(W_i, W_j))` at the border, which is exactly smootherstep
  across the whole strip when the two widths are equal. It is C2 and has
  no shoulder. Its costs: a region with no weight at a point can still
  shift the balance between two others near a junction (35/65 on their
  border in one measured layout), so it breaks decision 1's "50/50 on
  the border" and that decision would have to be reopened. It also
  needs more candidates: sites out to `D + 2ρ + 4·W_max`, and step 4 of
  section 1 keeping every `k` with `t_ik(c) − ρ < W_k`. Decide from
  screenshots.
- **Cap (decided):** each width is clamped to half the lattice spacing
  `S`. That bounds the host's search for candidates (section 1). A
  wider request is cut silently when the World looks its regions up
  (the recipe does not know the World's spacing), and the setting says
  so. The jittered, warped borders hide the cap.
- **Floor:** a width is at least 1 m, and validation refuses less. A
  narrower blend is a cliff, and thinner than the shader's `f32` can
  place a bisector from a site kilometres away: rounding could then
  leave every site at a junction with no weight at all.

### 4. What gets blended

Each region resolves to a `Relief`: an offset, erosion, a mountain
threshold, and four bands of noise (swells, hills, the mountain mask and
the ridges). A band's noise is fixed by its seed and its wavelength.

**Seeds (decided):** every seed comes down from the World seed. Terrain
recipes never have a seed of their own when a World is built: drop
`TerrainOptions::default_seed` as a generation input. For stable editing,
Studio previews a recipe in a fixed preview World seed, so the preview
runs exactly the path a real World runs.

A sample's candidates are first grouped by resolved `Relief`, and each
group's weights summed, so neighbours that share a recipe count as one:

- **One group, the fast path:** if every candidate with weight resolves
  to the same `Relief` (the same recipe, or equal resolved settings),
  evaluate it once and skip the blend. This replaces the equivalence
  test (`same_relief`) and the "plain region" path from TB, per sample
  and with no bookkeeping. It is exact: no weight touches the result, so
  a sample inside one terrain gets the same bits whether or not its
  block lists other terrains.
- **Several groups:** evaluate each group's relief once and blend the
  results by the group weights. This is continuous for any recipes, and
  it is what gets built first.

Every built-in terrain recipe has its own wavelength on every band it
uses (swells 650 to 1900 m, hills 70 to 380 m, mountains 205 to 930 m).
So between different recipes each band really is a different noise
field, and has to be evaluated once per recipe. Two refinements follow,
each within one band. A recipe with a band switched off (its resolved
amount is 0, as the mountains of plains are) adds nothing to that band
and never forces a second evaluation of it: plains beside mountains
evaluate the mountain band once.

**Recipes that share the band's wavelength** read the same World-seeded
noise there, and are merged into one evaluation:

- A band without erosion is a weighted sum of octaves, so it blends
  exactly. Give each octave the coefficient
  `Σ ŵ_i · amount_i · weight_ik / norm_i`, where an octave that recipe
  `i` lacks has weight 0. That covers the band's `amount`, `roughness`
  and octave count in one step. Swells are always such a band.
- Hills with erosion are not a plain sum: each octave is damped by the
  slope built up so far. Blending the coefficients and the `erosion`
  gives one evaluation of a field in between. That approximates the
  blend; it is not equal to it.
- The ridges are not a plain sum either: the band is normalised before
  the ridge height scales it, and the mask and a clamp come in between.
  Blend each octave's `weight_ik / norm_i` by the shares
  `ŵ_i |A_i| / Σ ŵ |A|`, where `A_i` is recipe `i`'s ridge height, and
  scale the result by the blended height `Σ ŵ_i A_i`.
- The mountain `threshold` and `erosion` are blended as
  `P = Σ ŵ_i |A_i| P_i / Σ ŵ_i |A_i|`, where `A_i` is the resolved
  amount of the layer in recipe `i`: the ridge height for the threshold,
  the hills' height for erosion. Heights can be negative (a negative
  ridge height cuts trenches), so the size is what counts. A recipe with
  the layer switched off then does not pull the setting towards a value
  it never uses, and where the sum below the line is 0 no recipe has the
  layer and it is skipped. This is what keeps a ridge from sagging where
  two mountain regions with different settings meet: one ridged field at
  full contrast, not the average of two at reduced contrast.

Never blend the wavelength itself. An interpolated wavelength slides the
noise's phase and smears features across the strip.

**Recipes with different wavelengths** lose contrast in the middle of a
linear blend, because two unrelated noises partly cancel:

- For the zero-mean part of swells and hills, blend with
  `Σ ŵ_g n_g / sqrt(Σ ŵ_g²)`, and blend the mean linearly. Where the
  noises are unrelated, this keeps the strip's contrast between the two
  recipes' own, where a plain blend dips below both. There is one term
  per distinct noise. For recipes merged because they share a
  wavelength, `ŵ_g` is the sum of their weights and `n_g` their merged
  noise divided by that sum. Squaring each recipe's weight separately
  would count their shared noise twice, and the strip would bulge.
- Mountains are neither zero-mean nor bell-shaped, so they stay linear:
  one range fades out as the other fades in, and contrast does dip
  between two different ranges.

### 5. Region data on the GPU

Replace the `Zone`, `Edge`, `Segment`, profile and `scales` buffers with:

- per block, where its candidate sites and their pairs start, and how
  many there are;
- per site in a list: its region's id, its region's `Relief` index, its
  blend width (one for the ground and one for cover, where a list serves
  both), and whether it is possibly live in the block (section 1).
  The id is what an owner read back from the GPU names, and it breaks an
  exact tie between two sites for the owner;
- per pair in a list: the bisector as a unit normal `n_ij` and an offset
  `b_ij`, worked out on the host in `f64` from the block's origin. The
  shader's `t_ij = n_ij · q + b_ij` then has no large numbers to cancel
  and no square root;
- the resolved `Relief` table, deduplicated, for the regions in the
  lists.

The octave table stays per block, for precision. It gains the warp's
octaves, and holds each distinct `Relief`'s bands.

A block whose possibly live sites all hold one `Relief` lists that
`Relief` alone. Every sample still goes through the same code, whether
its block lists one terrain or several, so that a terrain's ground is
worked out by one piece of compiled code and comes out the same in both.

Sites that hold one `Relief` sit together in a list, so the shader reads
each terrain once. The groups are ordered by the smallest region id in
each, and sites within a group by region id. Two regions hold one
`Relief` when their ground is the same, however their settings are
written: a setting of a layer that is switched off does not count.

### 6. Gradients

Nothing reads an analytic gradient of the field today: surveys take
their slopes from the probe stencil. If one is wanted, it is simple,
because each `t_ij` has a constant gradient, `n_ij`, before the warp:

- `∇g_ij = smootherstep′(1 + t_ij / W_i) · n_ij / W_i`, through `∇q`
  from the warp's Jacobian.
- `∇w_i` by the product rule, and `∇ŵ` by the quotient rule.
- A linearly blended setting has gradient `Σ ∇ŵ_i · setting_i`. One
  blended as `P = Σ ŵ_i |A_i| P_i / Σ ŵ_i |A_i|` (section 4) has
  gradient `Σ |A_i| (P_i − P) ∇ŵ_i / Σ ŵ_i |A_i|`. A nonlinear setting's effect on
  the height then needs the band's derivative with respect to that
  setting. Where that is awkward (the mountain threshold mask), the
  noise's own gradient is still available, and the result can be
  compared against central differences in tests.

### 7. Region owner, labels and features

- The owner is the nearest site at the warped point. Expose it with the
  weights, so classification and features can read "how much of this
  point is region X" without a second lookup.
- Region-scoped decisions (Biome per region, per-region seeds) keep using
  the owner id. Nothing about the World's region identity changes.
- Terrain features placed on their own world grid (see the terrain
  features notes) read the blended field like any other sample. They no
  longer pay for a border's shape.

### 8. Cover between Biomes (Biome level)

Decided: crossing between Biomes should feel natural, with no visible
line, and the Ecotope cover does most of the work of hiding where one
region ends.

- **Its own widths.** Each Biome recipe sets a cover blend width, usually
  wider than its terrain width, so the ground can change fairly quickly
  while the plants fade over a longer stretch. The weights are section
  3's, from the same distances `t_ij`, with the cover width in place of
  the terrain width and the same cap at half the lattice spacing.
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
| **World** | Region geometry: sites, the domain warp, inclusions, the candidate sites of an area, and per point the owner id and the distance `t_ij` to the border between each pair of candidates | World seed, region graph settings |
| **Terrain** (WorldTerrain) | Height blending: terrain widths `W_i`, the settings blend, the variance-preserving fallback | The World's `t_ij`, resolved terrain recipes |
| **Biome** | Cover blending: cover widths, the patch threshold, terrain-driven shifts | The World's `t_ij`, Biome recipes, terrain measures |

The shared primitive is the World's lookup, and it hands out distances,
not weights. Terrain and Biome each turn distances into weights with
their own widths. Both start from the same sites and warp, so cover and
ground always line up, while each keeps its own softness. A candidate
list serves both when it is built with the larger of each site's two
widths.

The World owns region geometry, but its code lives beside `graph.rs` in
`procgena_terrain`. `procgena_world` sits above the Biome and GPU
terrain crates, and both of those read the lookup, so the World's own
crate cannot hold it. If the graph moves to a crate of its own later,
the lookup moves with it.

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
- `EdgeOptions::stiffness` and `EdgeOptions::margin`, which the recipe's
  blend width (a new setting, `EdgeOptions::blend`) replaces.
- `TerrainOptions::default_seed` as a generation input.

World and Biome:

- Selective edge warp (`EdgePolicy`, `RegionGraph::warps`) and the warped
  boundary polygons built in `RegionGraph::region`, once nothing reads
  them.
- The per-edge cover offers and polygon inputs in `procgena_biome`
  (`coverage.rs`, `gpu/coverage.rs`, `gpu/placement.rs`).

No compatibility with the old borders: the ground near every border
changes, and every fixture that pins heights near a border moves. Report
each moved test and keep its intent.

## What stays

- The region graph and its ids (`graph.rs`), and the World's selection on
  the unwarped graph.
- Road and river crossing negotiation (`seam.rs`, `ports.rs`). Crossings
  are about semantic connection, not height continuity, and roads and
  rivers are deferred anyway. When they return, a crossing reads the
  blended field, so it needs no agreed height profile. Re-check the
  crossing rules against the domain warp then.

## Checks

- **No missed sites:** each block's candidate list against a brute-force
  search of a wide neighbourhood, at random blocks and the worst-case
  jitter, width and warp: weights worked out from the list equal weights
  worked out from every site.
- **Warp bounds:** the measured largest warp slope stays under the
  setting `s`, over a dense sample. At `s < 1`, every region is one
  piece. At any strength, a region touches only regions whose cells
  touch its own, and heights and cover stay continuous through folds.
- **Continuity:** along lines that cross strips, junctions and changes
  of owner, the height step between neighbouring samples shrinks in
  proportion as the spacing is halved. A fixed limit, such as 1 mm
  between points 1 cm apart, would fail on any ordinary slope above 10%.
- **No creases:** the slopes measured on either side of a border agree,
  including within a third region's reach of a junction, and the change
  of slope between neighbouring samples shrinks with the spacing too.
- **Borders are 50/50:** on the border between two regions their weights
  are equal, whatever their widths and whatever else is near.
- **Fast path is exact:** wherever one region alone has weight, the
  blended ground is the ground of a World holding that region's terrain
  everywhere, bit for bit. Against the old single-terrain kernel a World
  of one recipe agrees only to the last binary place or two: two
  separately compiled programs may round the same sum differently.
- **No sag:** two mountain regions with equal settings meet with no drop
  in ridge contrast. Once the refinements of section 4 are in: two
  mountain recipes that share a wavelength keep full ridge contrast
  through the strip, and the measured variance of swells and hills
  between two different recipes stays between the two recipes' own (a
  test on the measured variance, plus a screenshot).
- **Gradients**, if analytic ones are added: they match central
  differences in strips and at junctions.
- **Chunks agree:** the same world point sampled at the same spacing
  from neighbouring chunks, or from different batches, gives the same
  height, bit for bit. Chunks at different levels are not bit-identical
  and are joined as they are today; this design changes nothing there.
- **Speed:** GPU timings for field sampling near borders before and after,
  on warped worlds, with the 13-probe stencil on. Record them in
  `docs/terrain-performance.md`.

## Order of work

1. Candidate lists on the host, and the weights with the domain warp on
   the GPU, behind a new field path. Candidate and weight tests first.
2. The height blend: the fast path, then one evaluation per distinct
   recipe. After that, the two refinements of section 4: merging recipes
   that share a wavelength, and the variance-preserving form.
3. Switch Studio and the chunk sources to the new path. Take before and
   after timings and screenshots, and settle the blend curve from them.
4. Analytic gradients, only if something needs them by then.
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

## Decided while building (2026-12-21, for the user to confirm)

Taken with Codex as a second opinion while the user was away. Each can
be changed without undoing the rest.

7. **Weights are a product over pairs**, each site losing weight only to
   the sites nearer than it (section 3). The first form measured every
   site against the nearest one, which creased the ground at every
   junction of three regions.
8. **The host builds each block's candidate sites** (section 1). The
   shader does not search the lattice or recompute sites.
9. **The lookup lives beside `graph.rs`** in `procgena_terrain` (see
   "Ownership").
10. **A terrain recipe's blend width is a new setting, `edges.blend`**,
    in metres.
11. **Wavelengths stay recipe settings**, not World settings, so
    different recipes are evaluated once each in a strip (section 4).
    This is the answer least likely to stand: see "Still open".

## Still open

- **The blend curve:** smootherstep with its shoulder on the border, or
  the matched-slope product with none but a looser hold on borders near
  junctions (section 3). Decide from screenshots once the ground is
  drawn through the new path.
- **Wavelengths per World:** fixing each band's wavelength for a whole
  World would let every blend evaluate each band once. It would also
  take away what most sets the built-in terrains apart (dunes' hills are
  70 m long, deep ocean's 380 m). Decision 11 keeps them per recipe
  until the user says otherwise.
- **The lattice layout** (see "The two graph layouts" in section 1): a
  World with weighted Biome selection has its sites on the lattice, so
  the lookup gives it regular hexagons under the warp. Three ways out:
  leave them and lean on a stronger warp; jitter the sites a little in
  place of drifting the corners (a small enough jitter keeps the same
  six neighbours, and the bound needs working out); or jitter every
  World's sites fully and accept neighbours beyond the six. Corner
  drift and `min_edge` merging go in every case.
- **Inclusions** are named in "Relaxing the topology rule" and in the
  ownership table, but nothing here says how they enter the weights.
  They are not part of the first build.
- **Cover (section 8):**
  - which Biome takes a spot where three or more have weight;
  - how spacing and exclusion work between two Biomes' copies, now that
    their patches interleave along a much longer line than an edge;
  - what becomes of `EcotopeRule::blend_metres`, a width per rule that
    exists today and accepts zero, beside one width per Biome;
  - between steps 3 and 5 of the order of work, the ground follows the
    new borders while cover still follows the old polygons.
