# GPU terrain

This crate records work into the host's wgpu command encoder and leaves
submission to the host. It works without Bevy or a window. Studio uses
the render device for both compute and drawing.
See [Architecture §5](../../../ARCHITECTURE.md#5-terrain-from-procedural-target-to-canonical-ground)
for ground authority and [CT6–CT9](../../../ROADMAP.md) for status.

## Using the buffers

1. Create a `Generator`. It reuses pipelines and has one temporary slot
   for single-submission builds. The device must
   support compute, eight storage bindings per stage, 64 lanes per
   workgroup and at least 16 MiB per storage buffer.
2. Supply a `Source` with validated, world-scaled terrain and elevation
   settings. `Source::new` sets both seeds. A separate `world_seed` drives
   elevation across all regions. Each terrain's `default_seed` drives
   relief. The CPU prepares octave transforms, seed keys and convergence
   parameters. Every height, including border profile knots, is sampled
   on the GPU.
3. Call `sample` once, or `sample_blended` for a World whose regions
   [blend](#blended-worlds), for a rectangular `Grid` of 1–8
   chunks per axis at one level. The `Field` owns a shared lattice, a one-sample
   halo for normals and one ordered contract per edge. Each chunk covers
   64 × 64 cells. Lattice spacing is 2^level metres.
4. Create a `Chunk` for each key, then call `build` with a positive,
   increasing revision. Drop the field once all needed builds are recorded.
   `Info::attempt` reports the last attempt. Only a validated build newer
   than the committed revision can replace `Info::committed`, the draw
   arguments and the live vertex and index prefixes. A failed first build
   draws zero triangles. A caller can use `build_bounded` to reduce the
   work limit.
5. Bind a compatible pipeline and call `Chunk::draw`, or pull the indexed
   corners directly as [Studio does](../../../procgena/src/preview/terrain.rs).
   Positions use chunk-local XZ and world Y in metres. Each vertex includes
   its row-major sample ID, halo-derived smooth normal and world elevation.
6. Call `query` with a storage buffer of local `[x, z]` pairs to look up
   the committed ground under many points at once. It returns a GPU buffer
   of heights, geometric normals, face indices and revisions. Revision zero
   means a miss. See [Looking up the ground](#looking-up-the-ground).

## Looking up the ground

A chunk's first `query` after a build sorts its triangles into a grid of
32 × 32 squares, on the GPU and in the same encoder. Each point is then
tested only against the triangles touching its square. `Hit::tested` says
how many that was. The grid takes 200 KB for each chunk you look up, and
nothing for the others. A mesh whose triangles crowd the grid gets fewer,
larger squares.

To look up points across many chunks at once, put the chunks in a
`ResidentChunks` and call `GroundLookup::world` with world positions. Each
point is answered by the chunk that owns it. Revision zero means that chunk
isn't there. `procgena_terrain_bevy` keeps such a set around everything
that collides with the ground, in `CollisionGround::chunks`.

There is one ground: lookups read the same triangles that are drawn, and
`capture` copies those triangles to the CPU unchanged. A point on an edge
shared by several triangles goes to the same one on the CPU and the GPU,
if it is at whole centimetres.

The CPU's copy rounds heights to whole centimetres, so its ray casts and
colliders can be up to 5 mm off the GPU's heights. Its lookups (`TinIndex`)
round the point to whole centimetres too, which adds up to 7 mm on a 45°
slope: about 12 mm in all there, and more on steeper ground. A point is
never rounded into another chunk.

## Classifying committed geometry

Call `Generator::classify` with the chunk, available same-level neighbours
(including diagonals) and the immediate parent's `Classification`. Pass
`None` at the chosen root. Commands may follow publication in the same
encoder. No readback is needed. `classify_projected` is an independent
projection for checking the audit capture. Both use the same fixed
[geometric rules](../../../docs/progressive-terrain-classification.md#profile-1-rule-and-storage-contract).

- Use `classify_batch` for independent chunks at one level. Pass a
  `ClassificationInput` per chunk. Supply neighbours as resident chunks
  or captured `HeightMargin` values. Record parent levels first, so all
  copies for a level can precede one shared compute pass.
- `faces()` holds one `TerrainTags` per committed index triple. The low
  and high halves carry local and inherited observations respectively.
  `matches(all, any, none)` returns `None` on incomplete support.
- `contexts()` contains one 1,084-byte `ContextGrid` per source level,
  starting with this chunk. Each includes the nine contributing revisions,
  live counts, four conservative tile summaries and 256 cell words.
  `measures()` holds 256 local `TagMeasures` in X-fast order.
- `tag_points` takes a storage array of local XZ pairs in metres. Route
  high edges to their owning chunk. `tag_vertices` uses the closed mesh's
  live vertex order and the interior cell at high edges. A point and a
  large face's centroid can occupy different cells.
- Treat a classification as an immutable snapshot. Reclassify after a
  successful geometry change, a neighbour arriving or leaving, or an
  ancestor change. Keep mesh and snapshot together. Studio invalidates
  the affected neighbourhood and its tagged descendants. Each chunk
  retains 1,036 bytes for capture. Requested classifications add 32 KiB
  for faces, 5 KiB for measures, 48 bytes for rules and the source grids.

## Interactive builds

For work spanning frames, call `Generator::begin_build` with 1–32 chunks
from the same field and a new revision. It gives each tile an independent
slot in one Pecania arena. Call `Refinement::step` with a positive batch
budget. Submit the encoder on `Advanced` and `Finished`. On `Waiting`, the
previous slice is still in flight and the call records nothing. Normal
queue submissions or device polling drive the callback. Dropping the job
before the final step discards partial work by default. Opt in with
`publish_as_ready()` to validate and publish terminal slots between
slices. `recorded_slots()` marks attempts included in recorded commands.
Submission and successful validation determine availability. Cancelling
leaves already published slots intact.

Studio shows the sampled grid immediately. After 120 ms without edits,
it starts a batch on the render device. A background worker submits
up to three groups of 16 rounds at a time, with one submission in flight.
Look-ahead uses smaller slices and yields between them. A 16-byte state
per slot is read asynchronously between slices. Each workgroup tests the
edges touching edited faces until the triangulation is legal again.
The GPU performs the same validation and publication as `build`.
Studio reads each tile's 32-byte report asynchronously to select visible
meshes and account for triangles. The base extent stays available for
export. Finer groups can be resident before the camera needs them.
See [Studio's terrain controls](../../../procgena/README.md#edit-terrain).

## Blended worlds

`sample_blended` gives the ground of a whole World over a `Grid`: every
region's terrain, mixed per sample where regions meet, with no border
geometry (see the [design](../../../docs/implicit-region-blending.md)).
`sample_blended_area` gives the same ground at a rectangle of points of
any spacing, as a buffer of height and elevation pairs, and
`read_blended_heights` reads those heights back to the CPU, waiting for
them, for tools and pictures. `sample_ground` takes a `Ground`, which is a
whole World or one `Terrain` with its rivers and roads. A World's blended
ground has neither.

- Meshes follow the ground to within the World's `mesh_tolerance`. Chunks
  of one level built on their own, in any order, meet exactly. Chunks of
  different levels can meet at a step, which a chunk's skirts cover.
- Supply a `procgena_terrain::lookup::BlendSource`: the World's region
  graph, seed and elevation, and the validated, world-scaled settings of
  the terrain in each region. Every terrain's noise comes from the
  World's seed. A `WorldTerrain` is one.
- Each terrain's `edges.blend` is how far, in metres, it reaches past its
  borders into its neighbours: at least 1 m, and a World cuts it to half
  the spacing of its regions. Borders wander by the graph's `warp`
  settings.
- Regions whose ground is the same share one terrain, however their
  settings are written. A sample inside one terrain takes that terrain's
  ground exactly, to the last bit. A sample in a blend evaluates each
  terrain with weight there once.
- The host works out, for each world-anchored 8 × 8 block of samples,
  the regions that can matter in it, in an order that depends on those
  regions alone. A point sampled at the same level by two requests
  therefore gets the same bits, whatever else each request covers. For
  `sample_blended_area` that holds when the two requests start a whole
  number of blocks (eight samples) apart, and their starts and spacing are
  multiples of 1/256 m, as chunks' always are, within ten billion
  kilometres of the origin. Other requests can differ in the last bits.
- A block may list at most 96 regions. Samples so far apart that a block
  of them could list more anywhere in the world are refused, by a rule
  that depends on the graph's settings, the warp, the widest blend and
  the spacing alone: with the default regions 2 km wide, samples up to
  512 m apart (chunk level 9) are served and coarser ones are not. A
  request that asks about more than 65,536 regions is refused too, and
  so is one past the regions the graph can name, some two thousand
  million region spacings from the origin.
- The result is natural ground only: no rivers, roads or labels. The
  field it returns builds chunks exactly as one from `sample` does.

`sample_cover_area` and `sample_cover_points` survey the same ground with
its slopes and landforms, and give each position's plants and stones to one
region. Supply a `CoverSource`, which adds a `CoverMap` and each region's
reach and patch size. If you don't need the landform at each point, survey
the points with `SurveyDetail::Slopes`, which samples 5 heights per point
instead of 13. `claim_points` finds the points one region's cover
takes without sampling the ground there, which is much cheaper.

To see it, write shaded relief images of the default world with the
built-in recipes, 4 km square, for seeds 1 and 2:

```sh
cargo run --release -p procgena_terrain_gpu --example blended_world -- target/blended_world
```

## Preview profile 1

The profile evaluates natural ground. Matching base settings and seeds
bypass the blend. Roads and rivers are excluded. Levels are independent
previews. Keep this profile out of persistent world identity.

- Swells, hills and mountains accept signed heights in metres. A negative
  height reverses that layer's contribution at every level. The world
  elevation and recipe offset stay unchanged. Border negotiation uses
  absolute amplitudes for spread and signed contributions for the mean
  height and the shared profile. The ground may pass below sea level (0 m).
- `sample` takes a single recipe or a west/east pair. For a pair, supply
  a strictly Z-monotone polyline in either direction spanning the grid
  and halo, with up to 1,024 segments and 65,536 m of arc length. Both
  endpoints must involve only those two regions.

- Chunk coordinates are signed 64-bit integers. The first key on each
  axis has magnitude below 2^45. The host transforms world-anchored
  8 × 8 sample blocks in double precision. Each active octave must fit
  signed 32-bit lattice addressing including the halo, local displacement,
  corner and carry. For transform `(a,b)` and block span `s`, require
  `s × (|a| + |b|) ≤ 4096` lattice cells. The highest active frequency
  therefore sets both the world extent and minimum usable wavelength.
- Procgena folds each signed corner separately into its original PCG3D
  input. Nibe supplies the hash, gradient directions, noise interpolation
  and derivative. workgroup supplies lane configuration. The shaders
  use the package set registered by Pecania.
- Pecania builds, edits, legalizes and validates the triangulation.
  Procgena ranks candidates with exact comparisons on centimetre heights
  and checks the final surface against the original floats at all 4,225
  samples. Maximum vertical residual is half the sample spacing and
  maximum horizontal edge length is 32 spacings. These limits apply at
  the probes. They give no continuous error guarantee.
- Grid orientation and in-circle tests use signed 32-bit arithmetic
  within the 65 × 65 lattice. Weighted residuals use two-word integers.
  Start from all 25 anchors plus any extra contracted edge vertices.
  Dense chunks can mix up to 16 interior insertions and internal edge
  splits in one round. Flips compete only on affected vertices.
  See the [selection rules](../../../docs/terrain-performance.md#1-insert-many-vertices-per-round).
- Each chunk reserves 4,096 vertices. The default refinement limit is
  1,024 batches of 16 rounds. A rejected or stale attempt leaves previous
  geometry intact. See [Report](src/mesh.rs) for status codes.

## Build and checks

See the [workspace setup](../../../README.md#procgena). The build
specializes each WESL entry point, lowers its pointers with Naga and emits
standalone WGSL. Naga and the runtime's wgpu both come from the workspace's
wgpu 31 fork. The runtime zero-initializes workgroup storage.

```sh
cargo test --locked -p procgena_terrain_gpu --lib
cargo test --locked -p procgena_terrain_gpu --lib --test gpu -- --include-ignored --test-threads=1
cargo test --locked -p procgena_terrain_gpu --test blended -- --include-ignored --test-threads=1
cargo test --locked -p procgena_terrain_gpu --test lookup -- --include-ignored --test-threads=1
```

All but the first need a compute adapter and read test
buffers back for independent comparison. The refinement shader adapts Pecania's
heightfield example. Include [its license](PECANIA-LICENSE) with
redistributions.

For manual stage timings and the fine plains diagnostic, run

```sh
cargo test --locked -p procgena_terrain_gpu --test performance -- --ignored --nocapture --test-threads=1
```

The stage test reports median wall time for sampling, building and
classifying 16 chunks per patch. It checks repeatability outside the
timed sections. Set `PROCGENA_TERRAIN_SNAPSHOT` to a new file path
to save little-endian height (`f32`) and tag mask (`u32`) pairs.
The order is L4, L1, L0 with plains, rolling hills and mountains at
each level. Each patch has 4 × 4 chunks with 16 × 16 sites each, X
varying fastest within both grids.

Set `PROCGENA_TERRAIN_REFERENCE` to a previous snapshot from the same
source settings to compare both meshes with the original probes and
each other. Tag comparisons omit the pending outer two rows and columns
on each side. See the [measurements](../../../ROADMAP.md#gpu-terrain-performance).

`blended_borders`, in the same file, times sampling 8 × 8 chunks of the
default world's blended ground, around a point inside a region, on a
border and at a junction, with host and GPU time apart. Its
measurements, and older ones of stored borders, are under
[IB](../../../ROADMAP.md#ib-implicit-region-blending).
