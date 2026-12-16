# Plant alignment: a staged plan

> [Ecotope layers](../docs/decisions/ecotope-layers.md) supersedes the
> standalone Scatter APIs and file kinds mentioned in this plan.
> See [EL](../ROADMAP.md#el-ecotope-layers) for the current work.

Plant's own roadmap for joining the shared contract in
[asset-alignment](../docs/asset-alignment.md) (rules 1–14, and "Plant:
the furthest from the rest"). In the Ecotope, plant becomes the inside of
a `cover` layer (EL); "plant Scatter" below means that layer's entry or
the former `PlantScatter` API. The early stages let the Ecotope
place and draw grass soon. The full move-over (roadmap R3's plant part)
comes after them, in pieces. Written 2026-11-24 with the user; no code was
changed.

## Bottom line

- **Four stages, then the rest of R3.**
  1. **P1, split:** plant becomes `procgena_plant` (engine-free: settings,
     recipes, files) plus `procgena_plant_bevy` (everything that draws),
     both under `plant/crates/`. Nothing drawn changes.
  2. **P2, plants in the early Ecotope:** the engine-free crate bakes a
     plant Scatter's ground and density over a `ScatterInput`, the Ecotope
     holds `ScatterKind::Plant`, and `procgena_biome_bevy` draws it as an
     ordinary `PlantScatter`. Grass gets a seed. Goldens stay identical.
  3. **P3, World cells and integer placement:** blades sit on tile cells
     fixed to the World, with D2's integer maths, so chunks and
     neighbouring fields agree. Every blade moves once: one golden bless.
  4. **P4, grass in the C3 Ecotope:** a new sibling of the `Scatter` trait
     for Scatters placed on the GPU, which plant implements. Needs the
     coordinator, because it changes `procgena_core`.
  - **Later:** GPU readback for export, promotion, content hash and
    slots, the shared Bevy pattern, shared LOD, slope-following blades,
    shared wind and edits, and streaming by chunk.
- **What the Ecotope can do after each stage:** nothing new after P1.
  After P2, grass under trees, boulders and logs, thinned by coverage, on
  any `Ground`, in the viewer and the studio's Ecotope tab. After P3, the
  same grass whatever the field's extent or split. After P4, grass as a
  first-class Scatter in the C3 Ecotope.
- **Grass has addresses but no copies.** A blade's address is its World
  tile cell plus its tile point (D3), defined in P3 and never
  materialised. Queries stay density-only (D2 decision 5), and edits stay
  area edits.
- **The GPU keeps placing blades** in every stage. The CPU mirror stays
  the oracle, and becomes bit-exact with the GPU in P3.

## Decisions (user, 2026-11-24)

1. **Typed options in the engine-free crate.** Plant's settings types
   (`PlantParams`, `ScatterPlant`, `PlantSegment`, `PlantBranches`,
   `PlantAccent`, `PlantVariation`, `GroundTint`), the recipe catalogue
   and the YAML file format move out of Bevy, so the Ecotope can hold,
   validate and edit them like any other kind. Rejected: the Ecotope
   holding only a recipe key plus untyped differences.
2. **House layout now.** The engine-free crate takes the name
   `procgena_plant`, the current crate becomes `procgena_plant_bevy`, and
   both live under `plant/crates/`, in one churn window.
3. **The split stays; Reflect comes from an optional feature.** The user
   asked whether each asset could instead be one crate with an optional
   `bevy` feature. What they were after was Reflect on every asset's
   options, not fewer crates. So the core/Bevy split stays (ARCHITECTURE
   "Workspace and dependency boundaries"). Each engine-free core,
   plant's first, gets an optional `reflect` feature that derives Bevy's
   `Reflect` on its options through `bevy_reflect` alone. Its Bevy crate
   turns the feature on. Scenes, inspectors and plant's reflection
   round-trip tests keep working. `glam` 0.33 is the version
   `bevy_reflect` 0.20 uses, so glam fields reflect directly.
   `procgena_specimen`'s optional `bevy` feature is the precedent. Adding
   the same feature to tree, stone, deadwood, mushroom and clump is a
   follow-up outside this plan.
4. **Grass gets a sibling trait, not copies.** `Scatter::place` returns
   one `ScatterCopy` per copy, which does not scale to hundreds of blades
   per m². A second trait in `procgena_core` covers Scatters placed on the
   GPU. They bake density and ground over an area, state their reach and
   draw range, give their mask from density, and answer density queries.
   Their addresses are defined but never listed. The Ecotope holds either
   kind (P4).
5. **Seed: interim XOR, one bless.** In P2 a field's seed is
   `corner hash ^ scatter seed`, so at seed 0 every golden is unchanged.
   P3 drops the corner hash along with field-anchored cells, and blesses
   once.
6. **Rotated fields keep turning, blades don't.** In P3 a turned field
   keeps its turned outline, mask and heightmap, but its blades sit on
   World cells: chunks cover the field's bounding box, and a blade is
   kept only inside the turned outline. That is up to about twice the
   chunks at 45°. Rejected: two placement paths, or dropping rotation.
7. **Integer placement lands with World cells (P3).** One rewrite of the
   placement twins and one bless, not two.

## What the Ecotope needs from plant, at minimum

| Need | Where it comes from |
|------|--------------------|
| Settings it can hold, validate, save in `.ecotope.yml` and edit | P1: typed options with serde, `validate()` and files in the engine-free crate |
| A seed from the Ecotope (`scatter_seed(ecotope seed, key)`) | P2: the field seed mixes in the Scatter's seed |
| Heights from any `Ground`, with holes | P2: a height raster baked from `Ground::height` (non-finite is a hole, as today) |
| A slope limit | P2: `max_slope`, applied from `Ground::gradient` into the density raster |
| Coverage, and the footprints of the Scatters above | P2: a density raster from the Ecotope's mask, with the discs above stamped in |
| Its own mask for the Scatters below | Nothing until P4: grass leaves no footprints. In P4, `MaskSource::Density` |
| Blending at Ecotope and region borders | P2: each field thins by its own coverage (below); P3 makes neighbours' blades independent of extent |
| Drawing | P2: `procgena_biome_bevy` spawns a plain `PlantScatter` |

**Blending at borders.** Until the Ecotope border protocol exists, two
Ecotopes meet through their coverage. Where coverage falls from 1 to 0
across a blend zone, and the neighbour's rises from 0 to 1, each Ecotope's
plant Scatter thins by its own coverage. The two fields' blades are
independent (different seeds), so the total density follows the blend, and
the plant mix shifts across the zone. Across region borders this is the
same, since each region seeds its own Scatters. Before P3, a field's
blades depend on its corner, so two fields that overlap draw unrelated
patterns, which is what a blend wants anyway. What P3 adds is that one
Scatter cut into chunks, or into two abutting fields, draws exactly the
blades of the whole.

## Stages

### P1: split into `procgena_plant` and `procgena_plant_bevy`

Built. The engine-free `procgena_plant` holds the settings types, a
`PlantScatterOptions` with everything of the old `PlantScatter` except
its size, ground and density map, the recipe catalogue, the YAML files,
`validate()`, an sRGB colour type (`Srgb`) and the optional `reflect`
feature. `procgena_plant_bevy` keeps everything that draws: plugins, the
`PlantScatter` component, the asset loaders (`PlantRecipeAsset`,
`PlantScatterRecipeAsset`), GPU tables, shaders, the CPU mirror, wind,
edits and trampling. Goldens did not change.

### P2: plants in the early Ecotope

Built. `PlantScatterOptions::bake` turns a `ScatterInput` into a
`PlantBake`: a height raster and a density raster at 0.5 m texels, with
density from the Ecotope's mask, zero past `max_slope`, on holes, and on
every texel a footprint disc above touches. The Ecotope has a `plant`
kind (C3a's adapter), the pine forest floor grows an `undergrowth`, and
`procgena_biome_bevy` draws one `PlantScatter` per plant layer from the
bake.

- **Not done:** a picker for the plant Scatter recipe in the studio's
  Ecotope tab, and plant recipes in the recipe registry's reference
  slots (plant doesn't implement `procgena_core::recipe::Recipe` yet; a
  ROADMAP follow-up).
- **Limits:** footprints are only as sharp as a texel, so a bare ring up
  to 0.5 m wide can show around thin trunks; one field per plant Scatter
  per Ecotope area hits the 4096-texel limit past 2 km.

### P3: World cells and integer placement

Built. Chunks sit on a 16 m grid fixed to the World, and tile cells are
World cells: a cell's hash comes from its World tile coordinates and the
Scatter's seed alone, so one field and the same area cut into abutting
fields grow the same blades. Tiles per chunk side are a power of two, so
cell positions are exact in `f32`, and the placement test is in whole
numbers against an integer-filtered mask. The GPU and the CPU mirror
agree on which blades are placed and where they root before any tuft
pull; view thinning, the tuft pull and the readback's packing stay
float. Turned fields keep their outline and maps, with blades on World
cells, and pay for up to about twice the chunks. Moving a field uncovers
World blades instead of carrying its own.

- **Not done:** the golden bless and the A/B bench run, both waiting for
  the user (ROADMAP "Follow-ups noted"). The blade address (World tile
  cell plus tile point) is defined and tested through the mirror, but is
  not a `CopyAddress` type yet.
- **Limit:** the density option sets the cell size, so changing a
  Scatter's density moves every address (D3 accepts it; open question
  3).

### P4: grass in the C3 Ecotope

- **Covers:**
  - The sibling trait in `procgena_core::scatter` (decision 4). It bakes
    density and ground over an area or chunk, gives `reach` (S = 0, J =
    the tuft pull, F = 0), `draw_range` (the plant radius), mask source
    `Density`, a density query at a point, and the address scheme.
  - Plant implements it in `procgena_plant`.
  - The trait is the inside of the Ecotope's `cover` layer algorithm
    ([ecotope-layers](../docs/decisions/ecotope-layers.md), milestone EL),
    which runs in one priority order with `points` layers.
- **Needs:** P3, C2, C3, and the coordinator's agreement, since a
  `procgena_core` change rebuilds the workspace.
- **Ecotope after it:** plant is a Scatter like the others in the full
  Ecotope; the C3a plant adapter goes. The C3 warning about a dense Scatter
  above a long-range one sees plant's draw range.
- **Done when:** C3's "pine forest floor" done-when holds with grass
  through the trait, and the trait has conformance checks: chunks match
  the area, and density queries match the bake.
- **Risks:** the trait's shape is new design. A plant Scatter above
  another, rare in practice, gives the ones below no footprints, only its
  density mask.
- **Twins and goldens:** none expected.
- **Files:** `core/crates/procgena_core/src/scatter/`,
  `crates/procgena_plant`, `biome/crates/procgena_biome/src/ecotope*`,
  `procgena_biome_bevy`.

### Later: the rest of R3 for plant

Each waits for a need, in roughly this order:

- **Streaming by chunk:** a field per World chunk, or one table spanning
  chunks; lift or rethink `MAX_ENTRIES`. With S1.
- **Content hash and slots:** `ContentHash` for the options and a `PoolId`
  per mix entry, if the sibling trait or impostor-free far forms need
  them.
- **GPU output**. Expose tagged placements and blade geometry from the
  production shader and keep `mirror.rs` as an independent test oracle.
- **Export:** OBJ and glTF of a patch from its GPU output (rule 11).
- **Queries and promotion:** density-only queries in the core first; per
  blade only if a game asks (rule 7, R4).
- **Slope-following blades:** slope as a texture from the chunk's
  canonical ground at the layer's placement level (asset-alignment
  "Ground and slope for assets").
- **The shared Bevy pattern:** `XParams`, `XGenerating`, `XFinished` and
  `XPart`, where they fit an asset built on the GPU (rule 12).
- **Shared LOD and quality:** `Quality` in place of `PlantQuality`, and the
  far form named in the shared `Lod` (rule 2).
- **Shared wind, edits and interaction:** rules 9 and 14.

## Open questions

1. **Bake cell size.** 0.5 m matches C2's footprint masks. Should a plant
   Scatter choose it, for example 0.25 m under dense trunks?
2. **The sibling trait's name and exact methods** (P4), settled with the
   coordinator when C3 starts.
3. **An explicit tile cell option.** Should the tile cell size be its own
   frozen setting, so that changing density no longer moves addresses? Or
   should it stay derived from density, as D3 accepts?
4. **Reflect feature for the other cores** (decision 3's follow-up): when,
   and whether the feature is named `reflect` or `bevy`.
