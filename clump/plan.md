# procgena_clump plan

## Bottom line

`procgena_clump` adds clumps of snow, moss, mud, clods and leaf litter on top of a
surface mesh you supply, or on a built-in flat ground patch. Clumps can also
have stalks (twigs, moss sporophytes, top leaves) sticking out of them. The
input is a plain triangle mesh. This plan doesn't cover integration with
procgena_stone, procgena_tree, Bevy or zeapp.

**Key architectural decisions (agreed 2026-11-21):**

- **Overlay shell, not a fused remesh.** Each generation pass returns its own
  clump mesh and never changes the input mesh. Clump edges taper to zero
  thickness and sink just below the input surface, so there is no visible edge
  and no z-fighting. Fusing only works on closed meshes. Input meshes such as
  trees, with overlapping tubes and leaf cards, aren't closed. A fused mode for
  closed inputs is listed under later work.
- **Triplanar texturing, like procgena_stone.** Clump shells have no UVs. Each recipe
  names a CC0 texture set (snow, moss, mud, soil, leaf litter), fetched with
  procgena_stone-style `tools/textures` scripts. The shell carries a per-vertex
  `fade` value (0 at the edge, 1 at full thickness) that a material can use to
  blend into the surface underneath. A leaf pile is a mound-shaped clump with a
  leaf-litter texture, not a separate system.
- **Stalks work like procgena_tree leaves.** Generation produces placement records
  (`ClumpStalk { clump, origin, orientation, size }`: +Y along the stalk, +Z
  facing) and meshes them as single or crossed alpha-textured cards with 0–1
  UVs (`Billboard::Single`/`Double`, as in procgena_tree's `mesh_leaf`). The records
  are public, so a renderer can instance them instead of using the baked
  cards. Stalk kinds (twig, sporophyte, leaf, grass) are texture kinds, like
  procgena_tree's `LEAF_KINDS`.
- **Levels of detail (LOD) work like procgena_stone's.** A `DetailLevel { resolution,
  distance, hysteresis, texture_size }` and a `ClumpDetail` set with `LOW`,
  `MEDIUM`, `HIGH` and `ULTRA` recipes (most detailed first, at least one
  level). Each LOD re-meshes the same clump with a longer target edge length
  and thins the stalks with a stride. Seeds and thickness are computed once,
  so clumps don't move between levels. The clump equivalent of `resolution`
  is `mesh.edge_length`.
- **Metres with a `scale` setting.** All lengths (radius, thickness,
  sink, stalk size, spacing) are in metres, like the input mesh (every
  procgena crate outputs metres). `ClumpOptions::scale` (default 1.0)
  multiplies them all, so you can make a recipe's clump bigger or smaller in
  one step.
- **No new dependencies.** We hand-roll the following in procgena_stone's style,
  without depending on procgena_stone:
  - a glam-native BVH;
  - area-weighted surface sampling with Yuksel sample elimination;
  - a seeded hash RNG and noise;
  - crack-free edge splitting, and the clump displacement.

  Dependencies are glam, serde, `procgena_core` and `procgena_specimen`,
  plus wgpu for the GPU twin.
- **A GPU twin behind the `gpu` feature.** See "GPU twin" below.
- **Same house pattern as the siblings.** A `crates/procgena_clump` workspace member
  with options, YAML recipes, `validate()` and `OptionsError`, and
  deterministic output for a given seed. OBJ and glTF export behind
  features is still to come (phase 5).

### Data flow

```
Surface (borrowed positions/normals/u32 indices, or SurfaceMesh::ground)
  + ClumpOptions (seed, up, scale, mask, seeding, shape, detail, stalks, material)
        │
        ▼
1. Prepare   BVH over the input triangles. Per-vertex ray-cast attributes:
             openness toward each direction's source (hemisphere rays, one
             set per direction) and cavity (short-range occlusion).
2. Mask      Summed over directions: strength × facing (n · toward source) ×
             openness. Within each, the recipe’s weighted product of facing, openness, cavity,
             height and noise, giving 0..1. It is evaluated at every vertex of
             the refined clump mesh (step 5). The ray-cast attributes are
             blended from the input vertices. Up-ness, falloff and noise use
             the refined vertex itself, so coarse input triangles don't show
             in clump outlines.
3. Seed      Single (one cap at the best or a given point) or Scatter (N clumps by
             mask-weighted sample elimination, with minimum spacing).
4. Thickness Weight w(p) = clamp(Σ clumps: falloff(dist/radius) · mask ·
             lumpiness noise, 0, 1). The top height is
             h = (thickness + sink)·w − sink, which is −sink (buried) at w = 0
             and full thickness at w = 1. fade = clamp(h / thickness, 0, 1).
             Clumps whose footprints overlap form one group and one sheet.
             `clump` holds the group id. The spike has a single clump.
5. Shell     Copy the input triangles the clump may cover, and split them
             until no edge is longer than mesh.edge_length. Edges are shared,
             so there are no cracks. Push each vertex out by its height h:
               - along normals blurred over about the thickness;
               - held under half the gap to any surface facing it;
               - lowered until no edge is steeper than shape.max_slope.
             The result is an open sheet whose edges sink below the surface.
             Triangles well below the surface are dropped. Repeat per detail
             level.
6. Stalks    Mask-weighted points on the shell's upper faces → ClumpStalk records
             → cards (thinned per detail level).
        │
        ▼
Clump { levels: Vec<ClumpMesh> }
ClumpMesh { positions, normals, fade, clump, indices,     // the sheet (spike: no clump ids)
            stalks: CardBuffers {positions, normals, uvs, tangents, indices} }
Clump::stalks() -> &[ClumpStalk]
```

Snow and moss on the same input are two passes with two recipes, giving two
`Clump` results. The input mesh must already be in its final orientation.
`directions` defaults to straight down (`[0, -1, 0]`, strength 1).

**Closed clumps (added 2026-11-21, on by default).** `MeshOptions::closed`
turns each clump into a watertight solid for physics, volume and voxelizing:
- **Underside:** the top sheet's triangles, reversed, with each vertex sunk
  `sink + thickness / 4` into the input. The depth is capped at half the
  input's thickness at that point, and every top is kept at least
  `thickness / 20` above its underside.
- **Sinking (rim and underside alike):**
  - Push directions are tilted at most 60° from the surface normal.
  - A vertex sinks against its push direction only if a ray that way really
    goes behind the surface: the first face it meets is crossed from behind.
    Otherwise it tries the surface normal, and failing that it stays on the
    surface.
  - On a closed input, a ray that meets nothing leads outside. On an open
    input, such as a ground patch, it means there is room to sink.
  - `Surface::is_closed` tells the two apart.
- **Side walls:** a strip of quads along the sheet's border.
- **Pinch vertices:** where the border touches itself at one vertex, each
  fan of triangles gets its own copy of the vertex, so every edge is shared
  by exactly two triangles.
- **Tests:** every directed edge is matched by its reverse, and a flat cap's
  volume matches the expected value.
- **On the 8 procgena_stone rocks:** no open edges and no edge shared by three or
  more triangles, at about twice the triangles of the open sheet.
- **Investigation (2026-11-22):** on the flat slab, 32–106 rim vertices
  ended up outside the rock, on sharp ridges and thin lips. The cause:
  sinking against a blurred push direction could leave through a nearby
  face, and the depth cap treated "the ray meets nothing" as plenty of room.
  A ray-parity inside test (`diagnostics::inside_closed`, three rays,
  majority vote) confirmed it. The spike's `out` column now reports it, and
  `buried_parts_stay_inside_sharp_edged_inputs` (a sharp 4 cm slab) fails
  without the fix.
- **Results:** 0 vertices outside on every closed input (8 procgena_stone
  rocks and the synthetic crevice rocks).
- **Known gaps:**
  - Branch-trunk junctions still show underside vertices 2.4 cm outside the
    trunk in the spike's open-tube fixture. With procgena_tree's closed bark
    (overlapping closed shells), check against the union of the shells.

**Welded closedness, fold removal and strict mode (added 2026-11-22).**
- **Welded closedness:** `Surface::is_closed` counts vertices at
  bitwise-equal positions as one, with −0.0 equal to +0.0. Closed tree bark,
  which repeats positions at texture seams and branch joins, then counts as
  closed.
- **Fold removal (always on):** after the slope limit, any top triangle
  turned over relative to its input triangle has its corners lowered halfway
  toward their floor, repeating up to 24 passes. The floor is the surface,
  or for a closed clump, the minimum solid thickness above the underside.
  - It costs 0.03–9 ms per build, under 2% of build time.
  - Folds dropped from 0.1–0.5% of top triangles to 0 everywhere, except 1–2
    triangles on the flat slab (0.01%). `BuildStats::folded` reports what
    remains.
- **Self-crossings are common without strict mode:** a default build on a
  procgena_stone rock has 300–3,400 triangles passing through another
  triangle of the same clump. The rock surfaces have creases sharper than
  the clump is thick.
- **`MeshOptions::strict` (off by default):** a full self-intersection check
  of the finished mesh.
  - The check tests each triangle against those with overlapping boxes, via
    a BVH, skipping pairs that share a corner position.
  - Up to 24 passes then lower the top or raise the underside around every
    crossing triangle.
  - After that, the top triangles behind any remaining crossings are cut
    out, and the solid is re-closed around the gap, until nothing crosses.
  - Result on all procgena_stone rocks: 0 crossings, still closed and
    edge-manifold. It removes about 20–40 top triangles per rock and costs
    2–5× the build time. `BuildStats::crossings` reports what remains, which
    is 0 in every test.
  - The crossing test ignores triangles lying in the same plane.

**Thin input, junctions and seams (added 2026-11-22).** These came from
snow on procgena_tree's OakSmall LOD0 bark (closed, 3,350 triangles, at
`scale` 10).

*Units note (2026-11-22):* these measurements predate procgena_tree's switch
to metres. They are in old tree units, where 1 unit is 0.1 m, so `scale` 10
then is `scale` 1 now, and a room of 0.12 units is 1.2 cm.
- **Thickness cap:** each input vertex gets a "room" value, the distance
  straight in along its normal to the input's far side. A clump is at most
  half the room thick. The closed underside and the minimum solid thickness
  are capped the same way, so twigs get a thin dusting.
- **`ShapeOptions::min_support`** (metres, × `scale`, default 0): where
  room is below it, the mask is 0. Triangles whose corners all fall below
  it are skipped before refinement.
- **Never covered:** room is 0, so no clump grows, at a vertex where:
  - a ray straight out first meets a surface from behind (the vertex is
    inside another part);
  - a ray straight in first meets another part's outside (parts overlap,
    as at a branch joining its trunk);
  - on a closed input, a ray straight in meets nothing.
- **Why the junction rule matters:** treating junction vertices as "at
  least that thick" instead put back about 340 oak vertices, raised the
  dropped folds from 143 to 1,347 and the crossing triangles from 9,000 to
  22,000.
- **Seams:** the clump now merges input vertices at the same position (the
  tree's texture seams and branch joins) into one clump vertex with an
  averaged normal, and skips input triangles that collapse when merged.
  Before this, the clump sheet split along every seam, and slivers there
  folded.
- **Ray offset:** the step off the surface before casting rays is now
  1e-6 × the mesh diagonal, instead of 1e-4. The old 5 mm step on the
  55-unit tree was larger than the branch tips' radius, so thickness rays
  started past the far side.
- **Folds that can't be lowered:** any top triangle still turned over after
  24 lowering passes is left out of the mesh. These are tiny slivers where
  two input vertices about a millimetre apart got different floors.
  `BuildStats::folded` now counts these removals, and the mesh never has a
  turned-over top triangle. A closed clump walls off the pinhole.
- **Oak results, before → after:**
  - dropped folds: 1,587 still inside out → 143 removed, 0 inside out in
    the mesh;
  - crossing triangles: 20,458 → 8,998;
  - strict: 0 crossings, 5.4 s → 2.3 s.
- **On the oak,** room has a median of 0.12 tree units and a 90th percentile
  of 0.58. `min_support` 0.05 at `scale` 10 (0.5 units) leaves only the trunk
  area: 1.4k triangles, with no folds.
- **Rocks are unchanged:** 0 folds, 0 vertices outside, and strict reaches 0
  crossings.
- **Test:** `copies_at_the_same_position_act_as_one_vertex` checks that a
  slab whose triangles each carry their own corner copies gives the same
  clump as one with shared corners (same triangles; positions within 1e-5).

**Directions (added 2026-11-21).** `ClumpOptions::directions` lists where
material arrives from: falling snow, wind, or the damp side of a rock. Each
direction has a travel vector and a strength (default 1). Each direction
computes its own facing and openness. The per-direction masks add up, the
coverage weight is capped at 1, and one sheet is built from the total, so
overlaps merge. Directions are evaluated in list order, but the result
doesn't depend on that order. One shared `MaskOptions` (facing thresholds,
exposure rays, exposure power) applies to every direction.

## Public API sketch

Items already in the spike are marked "(spike)"; the rest are planned.

```rust
// (spike) Borrowed input; SurfaceMesh owns buffers and makes ground patches.
pub struct Surface<'a> { positions: &'a [[f32; 3]], normals: &'a [[f32; 3]], indices: &'a [u32] }
impl<'a> Surface<'a> {
    pub fn new(positions, normals, indices) -> Result<Self, SurfaceError>; // checks lengths and indices
}
pub struct SurfaceMesh { positions, normals, indices }   // SurfaceMesh::ground(size, divisions).surface()

pub struct Clump { options: ClumpOptions, levels: Vec<ClumpMesh>, stalks: Vec<ClumpStalk> }
impl Clump {
    pub fn new(surface: Surface, options: &ClumpOptions) -> Result<Self, ClumpError>; // (spike)
    pub fn from_recipe(surface: Surface, recipe: ClumpRecipe) -> Self;
    pub fn from_json(surface: Surface, json: &str) -> Result<Self, ClumpError>;
    pub fn stats(&self) -> BuildStats;      // (spike) folded and thinned counts
    pub fn levels(&self) -> &[ClumpMesh];   // one per DetailLevel, most detailed first
    pub fn mesh(&self) -> &ClumpMesh;       // levels()[0]
    pub fn stalks(&self) -> &[ClumpStalk];
}

pub struct ClumpOptions { seed: u32, directions: Vec<Direction>, scale: f32, mask: MaskOptions,
                          seeding: Seeding, shape: ShapeOptions, mesh: MeshOptions,
                          detail: ClumpDetail, stalks: StalkOptions, material: MaterialOptions }
// (done) Direction { vector: [f32; 3] (travel direction), strength: f32 (default 1) }
//        Default [Direction::DOWN] = [0, -1, 0]; 1 to MAX_DIRECTIONS (8) entries.
// (spike) MaskOptions { facing_min, facing_full, exposure_rays, exposure_power }
//         (renamed from sky_rays / sky_power on 2026-11-22: directions can point anywhere)
// (spike) ShapeOptions { at, radius, edge_width, thickness, sink, max_slope, lumpiness, lump_size }
//         `at` moves into Seeding::Single in phase 3.
// (spike) MeshOptions { edge_length }   // clumps always grow along the (blurred) surface normal
pub enum Seeding { Single { at: Option<[f32; 3]> }, Scatter { count: u32, min_spacing: f32 } }
pub enum ClumpRecipe { SnowCap, SnowPatches, MossCushions, MossCarpet, Mud, Clods, LeafPile }
```

Recipe intent:

| Recipe | Seeding | Mask | Shape | Stalks |
|---|---|---|---|---|
| SnowCap | Single | up-ness, exposure | wide, smooth, steep edge falloff | twigs (sparse) |
| SnowPatches | Scatter | up-ness, exposure, noise | medium, smooth | none |
| MossCushions | Scatter | cavity, moderate up-ness, noise | small, very lumpy domes | sporophytes |
| MossCarpet | Single, large radius | cavity, noise | thin, even | sporophytes (sparse) |
| **MossPatches** ✅ | Single, whole surface | up-ness (no exposure term), strong noise | 3 cm, patchy islands | sporophytes |
| Mud | Scatter | cavity, low height, noise | thin, flattened | none |
| Clods | Scatter | low height, weak | small, thick, lumpy | grass (sparse) |
| LeafPile | Single | low height, up-ness | mound, soft falloff | leaf cards |

## Phases

| Phase | Scope | Status |
|---|---|---|
| 0 | Workspace restructure into `crates/procgena_clump`, README, this plan | ✅ |
| 1 | **Spike:** `Surface`, ground, BVH, up-ness and exposure masks, and a single snow cap. Decision gate on the geometry approach. | ✅ subdivide-then-displace (see "Geometry: decisions and limits") |
| 2 | Options, recipes, `validate()`, `OptionsError` and `ClumpError` | ✅ recipes are `.clump.yml` files in the assets folder (fresh and dirty snow caps, moss patches and cushions, burl, and more) |
| 3 | Masks, scatter placement, lumpiness, neck, edge sink, and the `fade` attribute | 🟡 facing and exposure masks, scattered clumps with spacing, lumpiness, neck and `fade` are built; cavity, height and noise masks and clump groups are not |
| 4 | Stalks: `ClumpStalk` records, procgena_tree-style single and crossed cards, stalk texture kinds | ⬜ (stalk textures are sourced; see "Open items") |
| 5 | Detail levels on the shared LOD type, OBJ and glTF export, determinism and geometry tests | ⬜ |
| 6 | `tools/textures`: CC0 sets for snow, moss and leaf litter, plus alpha textures for stalks | ✅ (`clump/textures.yml`) |

### Geometry: decisions and limits

The spike (`cargo run --release -p procgena_clump --example spike`, OBJ
files in `target/spike/`) compared a closed voxel shell, its top sheet
alone, and a displaced copy of the input. The voxel shell spent about 45%
of its triangles on the buried underside and blew up on thin layers; the
top sheet curled under open borders. Git keeps the measurements.

- **Subdivide, then displace** (decided 2026-11-21). The clump is an open
  sheet copied from the input's connectivity, so it is manifold wherever
  the input is. What makes it work:
  - edges are split to `mesh.edge_length`, so detail doesn't depend on
    the input, and splitting is crack-free;
  - `shape.max_slope` (rise over run, default 1 = 45°) lowers heights
    until no clump edge is steeper, which removed most folds;
  - the push direction is blurred over about the thickness, so pushes
    don't converge in tight hollows;
  - refinement skips triangles the clump can't reach;
  - a clump fills at most half the gap to a surface facing it;
  - triangles sunk more than half the sink depth are dropped.
- **No "up" offset** (decided 2026-11-21): thickness follows the surface
  normal. Snow gets its look from the up-facing mask and `max_slope`.
- **The mask uses the raw surface normals** (decided 2026-11-21): on real
  rocks the snow breaks into speckles that follow the surface roughness,
  which the user likes.
- **Folds** (settled 2026-11-22): fold removal is always on and leaves
  about 0.1%; `strict` mode guarantees no self-crossings.
- **Limits, still open:**
  - sheets on overlapping input parts (a branch entering a trunk) cross
    instead of merging;
  - the sheet stops at an open input border (a patch edge, a tube end)
    with a visible cut, and a cap over a whole open input has no side
    wall;
  - every clump is a heightfield over the input, so there are no
    overhangs beyond what `max_slope` allows;
  - exposure casts up to 64 rays per input vertex and dominates on dense
    inputs (`exposure_rays` is the look-versus-speed setting). Open:
    running the ray stages in parallel with `rayon` (it changes
    `Cargo.lock`), and re-testing only changed triangles in strict mode.

### Tests (phase 5 onwards)

- The same seed and options give identical output, and a different seed gives
  different output.
- No edge is shared by three or more triangles, no top triangle is inside
  out, and strict builds have no self-crossings.
- Edge burial: every vertex with `fade == 0` is at or below the input
  surface it was pushed from, and no vertex is more than `sink + ε` inside
  it. Measure against the vertex's own source triangle, not the nearest
  surface: where input parts overlap (a branch entering a trunk), the
  nearest surface can be the other part.
- The mask holds: a SnowCap on an upside-down plane produces nothing.
- Lower detail levels have fewer triangles, and clumps don't move between
  levels.
- Stalk roots lie on the shell, and stalk orientations are unit quaternions.
- Export round-trips through `gltf` (a dev-dependency), as in the siblings.

### Verification commands

```
cargo test -p procgena_clump --all-features
cargo doc -p procgena_clump --all-features --no-deps
cargo run --release -p procgena_clump --example spike
```

## GPU twin

`procgena_clump::gpu` (feature `gpu`) builds clumps in batches with wgpu,
directly on input meshes already on the GPU, such as `procgena_stone`'s GPU
rocks. Output stays on the GPU, ready for indirect drawing.

- **Coverage:** every option the CPU has: scattered clumps and layers, open
  or closed, in strict mode too. One input mesh per request, placed with an
  affine transform; `grows_on` tag filtering is CPU only.
- **Parity:** the GPU builds the same surface as `Clump::new`. On the test
  inputs, counts and indices match exactly and positions agree within about
  a millionth of the input's size. On 48 rock clumps in the bench, 46 match
  exactly and 2 differ by a few vertices; that difference is not traced yet.
- **CPU change it needed:** simplification tries edges in a seeded hash
  order instead of triangle order, and the mean edge length adds in pairs,
  so the GPU can make the same decisions in parallel.
- **How it runs:**
  - Shaders are WESL, compiled to WGSL by `build.rs`.
  - Requests in a batch run in lockstep: one dispatch covers every request,
    and loops run as many passes as the slowest request needs.
  - All scratch lives in one `u32` arena split into regions, whose size
    counts against the device's 128 MiB storage binding limit.
- **Capacity:** each request reserves its output in advance. One that
  needs more draws nothing and reports what it needed;
  `GpuClumpRequest::grow_to_fit` and a retry fix it. A layer that overflows
  part way through only knows what it needed so far, so a closed or strict
  layer can take 3 or 4 tries.
- **Bench** (`examples/bench_gpu.rs`, M1 Max, 8 rocks at resolution 48):
  - layers are 3 to 6 times faster than the CPU, strict layers included;
  - scattered clumps are slower than the CPU (0.5 to 0.8 times);
  - closed layers fit only 1 or 2 rocks per batch under the arena limit.
- **Follow-ups:**
  - Strict layers pay for all 33 strict passes even when nothing crosses
    (57 against 27 ms for one clean layer): stop early and refit only the
    tree levels used.
  - Scattered clumps: the per-request serial loops (`scatter_weights`,
    `strict_decide`).
  - Layers: about 280 slope and fold end dispatches, and the neighbour
    search that builds the neighbour list, which is still quadratic in the
    number of neighbours.
  - Arena use per output slot, which limits batch sizes.
  - Fewer `grow_to_fit` rounds for closed and strict layers.
  - Trace the 2 rock clumps that differ from the CPU.
  - Feed `procgena_clump_bevy` from GPU output, and GPU tag filtering.

## Later

- Integration: done in `procgena_clump_bevy` and the studio's Clumps tab.
  Stone and tree describe their meshes as tagged
  `procgena_specimen::Specimen`s, and recipes choose what they grow on with
  `ClumpOptions::grows_on`. Still open there:
  - using `Part::shells` in the "inside another part" checks (needs
    per-shell ray queries in the BVH; measure folds and crossings on the
    oak and the rocks before and after);
  - wind on tree clumps (interpolate the tree's `wind` attribute onto
    clump vertices);
  - one clump level per host level;
  - clump on clump (snow on moss): gather the sibling clumps' specimens,
    in an explicit order;
  - sharing geometry: generators store `Arc<SurfaceMesh>` instead of
    copying;
  - a shared triplanar shader library for stone and clump.
- A fused mode for closed inputs: smooth-union the clumps with the input's
  signed distance field and remesh.
- Exclusion between passes, so moss avoids snow: pass an earlier `Clump` as an
  occluder or mask input.
- Geodesic falloff (Dijkstra on the edge graph), if Euclidean falloff bleeds
  through thin walls.
- Camera-facing stalk cards, and wind data for stalks.
- GPU twin follow-ups: see "GPU twin" above.

## Open items

- Leaf-pile recipes `russet_leaf_pile`, `autumn_leaf_litter` and
  `twiggy_leaf_litter` use [source sets](textures.yml) from Poly Haven
  (CC0). The source files use the same layout as snow and moss.
  `assets/textures/leaves/<id>-<size>-{color,normal,orh}-<format>.ktx2`.
  The full hand-over is in `textures.md` in the shared notes folder.
- Stalk textures, from the texture session:
  - **Kinds for `StalkOptions`:** `twig_bare` and `twig_budding` (Nobiax,
    CC0), and `sporophyte_sparse` and `sporophyte_dense` (AI-generated; no
    licence chosen yet).
  - **Files:** `assets/textures/stalks/<kind>-{color,normal}-{bc7,uastc}.ktx2`.
    The colour map is sRGB RGBA with straight alpha.
  - **Card layout:** square, with the stalk bases centred on the bottom edge.

- Texture hosting at `gs://ze_textures/clump/`. Patrick uploads, because
  `gcloud-claude` is read-only.

## Prior art

- Blender Real Snow add-on: selects faces by normal and fills them with
  metaball blobs (an overlay). https://projects.blender.org/extensions/real_snow
- Fearing 2000, "The Computer Modelling of Fallen Snow": launch sites on the
  surface and occlusion from the sky.
  https://www.cs.ubc.ca/labs/imager/th/2000/Fearing2000/
- Infinigen moss: clumps on rocks, masked to upward-facing and concave areas.
  https://arxiv.org/pdf/2306.09310
- Desbenoit et al. 2004: lichen growth driven by moisture, light and
  accessibility. https://perso.liris.cnrs.fr/egalin/Articles/2004-lichen.pdf
- Hsu & Wong 1995, dust accumulation, and Miller 1994, accessibility shading:
  the basis of cavity masks.
- Yuksel 2015, "Sample Elimination for Generating Poisson Disk Sample Sets".
  https://www.cemyuksel.com/research/sampleelimination/sampleelimination.pdf
- procgena_tree `mesh_leaf` and `SkeletonLeaf`: the card and placement-record pattern
  used for stalks.
- procgena_stone `DetailLevel` and `StoneDetail`: the LOD model.
