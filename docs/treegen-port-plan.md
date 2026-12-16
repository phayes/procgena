# Port TreeGen vegetation to Procgena

See [FL1 for generator coverage](../ROADMAP.md#fl1-treegen-vegetation-on-the-gpu)
and [FL2 for plant classification and skeletal rigging](../ROADMAP.md#fl2-plant-classification-and-skeletal-rigging).

Port the recipe reader, plant generators and materials from
[ProcThreeTree v2.17.2](https://github.com/SamG-Coder/ProcThreeTree/tree/255c8568de9326f328588ce5be78ea827061c4a4)
to Rust and WESL. Run growth, mesh construction, detail reduction and
texture synthesis on the GPU in Studio and Bevy. Use Rust to validate
settings, schedule work, answer explicit queries and independently check
the compute output. Make flora the first choice for new trees, shrubs and
distinctive individual plants once they pass the tests below. Keep Procgena's
plant fields for dense ground cover. Start with one oak that can be imported,
edited, placed, drawn and exported before translating hundreds of species.

## Where the port belongs

Keep **World → Terrain → Biome → Ecotope → preset** as the way to follow
the content. The World still selects a regional Biome, the Biome binds a
reusable Terrain and uses its classification to select Ecotopes, and each
Ecotope places its entries. A preset and seed produce a specimen. Many
instances share it. The port only changes how that specimen is made.

| Use | Ecotope entry | Recommendation |
| --- | --- | --- |
| Canopy, saplings, individual shrubs | `points` with `flora:` | Port TreeGen wood, shoots, foliage, roots and materials together. |
| Distinctive ferns, flowers, crops, tussocks and other plants | `points` with `flora:` | Use detailed near geometry and derive a cheaper representation from the same recipe. |
| Lawns, meadow fill, moss, litter and dense low foliage | `cover` with `plant:` | Keep seeded clumps, ground following, thinning, wind, mowing and trampling. |
| Existing trees, trellises and interactive fruit trees | `points` with `tree:` | Keep loading and generating existing worlds. Migrate selected presets only after comparing them. |

Use **one `flora` asset kind** for the TreeGen families. It is a
sibling of `tree` and `plant` at the preset level. This keeps the shared
woody generator for trees and shrubs together and avoids changing the
meaning of existing files. In the library, group by botanical type. A
whole flowering plant is distinct from Procgena's attached `flower` clusters.
An artist can use both a prominent sword fern and a carpet of cheaper ferns.
Never change between the two placement algorithms as the camera moves.

The [coastal forest Ecotope](../biome/crates/procgena_biome/ecotopes/tg_coastal_forest.ecotope.yml)
uses this mix for a visual test.

```yaml
ecotope:
  default_seed: 11
  layers:
    canopy:
      algorithm: points
      priority: 900
      placement_level: 2
      clearance: 0.6
      entries:
        firs: { flora: tg_douglas_fir, density: 0.014, spacing: 4, radius: 0.4, variants: 3 }
    understory:
      algorithm: points
      priority: 300
      placement_level: 0
      entries:
        shrubs: { flora: tg_salal, density: 0.06, spacing: 1, radius: 0.35, variants: 2 }
        fronds: { flora: tg_western_sword_fern, density: 0.04, spacing: 0.8, radius: 0.3 }
    floor:
      algorithm: cover
      priority: 120
      placement_level: 0
      cell: 0.125
      entries:
        moss: { plant: moss, density: 12 }
        litter: { plant: leaf_litter, density: 4 }
```

The upper layers leave footprints for the floor. Point density counts
instances per square metre. Cover density counts crowns per square metre.
TreeGen's own `density` shapes the specimen. Keep it inside the recipe.
Copying [forest understory](../biome/crates/procgena_biome/ecotopes/forest_understory.ecotope.yml)
densities directly into point entries would change both density and spacing.

## Which features shape the result

TreeGen builds many of its recipes in JavaScript. The source of truth spans
defaults, species tables, donor profiles and generator code. Procgena's
[tree skeleton](../tree/crates/procgena_tree/src/skeleton.rs) models circular
sections and oriented leaves. Its [Studio tree builder](../specimen/crates/procgena_gpu/src/tree.rs)
sweeps rings and expands one or two cards per leaf. Translating only height,
branch count and colour into those controls loses the following features.

| Priority | TreeGen source under `src/` | Behaviour to reproduce |
| --- | --- | --- |
| First oak | `grow.js`, `height.js`, `shoot-layout.js`, `junction.js`, `surface-roots.js` | Trunk flare, taper, child radius limits, transported frames, fitted branch sockets and bark UVs across joints. Keep the actual parent links. |
| First oak | `foliage.js`, `leaf-design.js`, `leaf-transforms.js`, `grow.js` | Cluster shoots with species-specific spacing and roll. Keep blade curvature, atlas selection, normals, tint and the 48³ canopy occlusion pass. |
| First oak | `noise.js`, `bark*.js`, `maps.js`, `foliage-mips.js`, `tree.js` | Generate bark relief and leaf silhouettes with matching colour, normals and packed occlusion, roughness and metalness. Preserve alpha coverage per atlas tile, underside colour and transmitted light. |
| First mixed forest | `spruce.js`, `pine.js`, `conifer.js`, `branchlet.js`, `plants/shrub.js`, `plants/woody*.js` | Conifer tiers and needle sprays, multiple shrub stems and flowering shoots. Check Douglas Fir, Blue Spruce, Salal and Red Huckleberry. |
| Detailed plants | In `plants/`, port `cards.js`, `paint.js` and `surfaces.js`, then `fern-geometry.js`, `flowers.js`, `crop-geometry.js`, `tussock.js` and their painters. | Pair each mesh with its own atlas and cheaper cards. Start with Western Sword Fern, Oxeye Daisy, Maize and Pampas Grass. |
| Broader catalogue | `canopy.js`, `tree-blooms.js`, `crown-blooms.js`, regional woody modules, `nature/geometry.js`, `nature/brush.js`, `nature/texture.js` | Detailed flowers and fruit, palms, regional crowns, then specialist forms such as bamboo, succulents and aquatics. Track coverage by generator and species. |

Adapt structural reduction from `lod.js` and motion weights from
`leaf-wind.js`. Keep Procgena's wind controls, instancing, projected-size
transitions, impostors, collision, picking and promotion. Leave out TreeGen's
forest placement, terrain, soil, scene editor, scripting, prompt model,
engine plugins, rocks and scenery. Treat habitat tags as library search
metadata. They have no authority over Biome selection.

## Evidence and cost

I ran the pinned generator with Three.js 0.187.0 and replayed
the [catalogue counting method](https://github.com/SamG-Coder/ProcThreeTree/blob/255c8568de9326f328588ce5be78ea827061c4a4/scripts/library-stats.js).
All 1,459 entries in `speciesCatalog` matched `editor/library-stats.json` for full triangles,
leaf counts and the two planned reductions. All 14,412 advertised
species and variant pairs passed the project reader. That last check covers
parsing only. The larger `assetCatalog` also has 54 scenery assets and 25 rocks.
I built the reduced meshes and generated maps for nine sample species,
including the four in the first two scenes. The Procgena memory and draw
figures are estimates from the buffer layout and the preview budget.

| Generator path | Presets | Why it matters |
| --- | ---: | --- |
| Woody | 693 trees + 192 shrubs | 885 share a growth path with many species branches. The editor selects close-up detail for 127 trees and 3 shrubs. |
| Cutout or detailed patch | 98 grasses + 160 flowers + 32 crops + 19 ferns | All 309 use cards by default in the basic API. The full editor requests detailed meshes. Some seasonal inputs also select meshes. |
| Botanical `nature` | 265 | Form, collection and kind dispatch to separate builders. Port these in groups after the common paths. |

Triangle counts at the catalogue seeds follow. Full uses
`editor/detail.js::specimenDetail`. Game and Mobile use the first mesh
of each TreeGen profile on **balanced** input. These counts describe the
upstream representations. Frame times need a separate test in Procgena.

| Specimen | Seed | Full | Game | Mobile |
| --- | ---: | ---: | ---: | ---: |
| English Oak | 334 | 216,196 | 39,006 | 11,488 |
| Douglas Fir | 2,274 | 140,404 | 25,262 | 6,562 |
| Salal | 51,436 | 102,918 | 19,324 | 6,344 |
| Western Sword Fern | 83,656 | 61,136 | 6 | 4 |
| Cherry Bloom | 984 | 381,626 | 17,506 | 4,966 |
| Golden Wattle | 14,355 | 1,613,214 | 32,538 | 10,256 |

Two consequences drive the port order.

* **Reduce before expanding vertices.** [Studio](../specimen/crates/procgena_gpu/src/lib.rs)
  writes three 64-byte vertices per triangle. One full oak would take
  39.6 MiB for vertices alone, shared across its instances. Each draw still
  costs 648,588 vertices per oak. The [Biome preview](../procgena/src/preview/ecotope/lod.rs)
  budgets two million across the view, enough for at most three full oaks or
  17 Game oaks if nothing else draws. Golden Wattle, Fuji Cherry and Flame
  of the Forest each exceed the whole budget at Full. The preview checks
  full size before considering a lower mesh. Make a budgeted game mesh the
  reference for world use and check each eligible representation separately.
* **Keep both kinds of fern.** Procgena's [fern clump](../plant/crates/procgena_plant/assets/plants/fern.plant.yml)
  has two crowns of six fronds. The [Studio builder](../specimen/crates/procgena_gpu/src/plant.rs)
  gives `12 × (15 + 28 × 7) = 2,532` triangles at full detail and
  `12 × (7 + 8) = 180` reduced. TreeGen's six-triangle version is three
  cutout planes. Compare coverage, overdraw, silhouette and interaction at
  matched scale before choosing a distant representation. For a featured
  fern, preserve the actual fronds up close.

## Direct recipe compatibility

**An artist should be able to open an unmodified TreeGen plant JSON file
in Studio, change a setting, save a project preset and use it in an
Ecotope.** Also accept sparse API recipes with an explicit species. For
example, this input should reproduce the catalogue oak in isolation.

```json
{"kind":"treegen-plant","version":1,"species":"English Oak","seed":334,"detail":"balanced"}
```

Use a typed, versioned reader in a new engine-independent `procgena_flora`
crate. Store the result through the [preset registry](../core/crates/procgena_core/src/preset/)
as `presets/flora/<key>.flora.yml`. Keep the original JSON unchanged.
Save the imported oak at its authored detail as `tg_english_oak_full.flora.yml`.

```yaml
name: English Oak
flora:
  profile: treegen_2_17_2
  default_seed: 334
  game_level: full
  recipe:
    species: English Oak
    detail: balanced
```

For the woodland comparison, derive `tg_english_oak.flora.yml` from it.
This changes the reference mesh explicitly. The same preset always has the
same game level in isolation and in a World.

```yaml
name: English Oak Woodland
base: tg_english_oak_full
flora:
  game_level: game
```

* **Pin the generator separately from the file version.** Extract resolved
  species defaults with a small offline Node tool against the pinned source.
  Include aliases, donor profiles, crown and bark tables and dispatch keys.
  Port computations that depend on inputs. Keep a stable mapping from
  canonical species names to preset keys and detect collisions. Catalogue
  order and thumbnail IDs can change. Ship data and native code so Studio
  and games need neither Node nor a local TreeGen checkout.
* **Match the file reader first.** Follow [`readProject`](https://github.com/SamG-Coder/ProcThreeTree/blob/255c8568de9326f328588ce5be78ea827061c4a4/editor/projects.js)
  for saved v1 files and legacy unversioned input. Follow [`rules`](https://github.com/SamG-Coder/ProcThreeTree/blob/255c8568de9326f328588ce5be78ea827061c4a4/src/rules.js)
  for sparse defaults, donor precedence, nullable profile overrides,
  numeric limits and colour validation. Match import-time rounding and
  clamping with a diagnostic, then validate native settings strictly.
  Reject an unknown species before the low-level English Oak fallback.
  Preserve `habit` for trees and `variant` for other plants. Keep upstream
  `lod` export settings out of placement and quality policy.
* **Test what a file means.** The supplied `docs/files/woodland-oak.json`
  (seed 19) has a custom height without `heightMode`. I measured 410,092
  triangles after the reader restored `legacy`, versus 585,594 by calling
  `grow` on the raw object. It also contains a shader graph. Use it as a
  parser and geometry fixture, with an explicit unsupported-material
  diagnostic until that graph works. The other two examples exercise
  `branchSketch` and attached epiphytes. None is a plain oak smoke test.
* **Keep unknown features visible.** Reject unsupported versions, scenes,
  forests and non-botanical assets at import. Report every unsupported
  appearance or geometry field by path before saving or placing anything.
  Preserve source data for reimport. Distinguish successful parsing from
  matching geometry and matching appearance. On a species change, rebuild
  from its defaults so inherited fields from another family cannot leak in.
* **Keep the two seed domains separate.** Standalone import uses the saved
  seed, including zero. In an Ecotope, consume the selected slot and
  [`PlacedLayer::variant_seed`](../biome/crates/procgena_biome/src/ecotope/placement.rs)
  through a dedicated flora arm using `PoolId` and `SpecimenId`. TreeGen
  clamps to 0–999,999. Feeding it raw 32-bit seeds would collapse most
  variants onto 999,999. Map a derived seed once, for example with
  `(u64::from(seed) * 1_000_000) >> 32`. Version the mapping and keep the
  full identity as the cache key even when two mapped seeds coincide.
  Hash the generator revision and resolved
  effective options, excluding standalone seed, file name and game level.
  Key meshes by identity and detail, and bakes by identity, game level and
  bake settings. Never hash raw JSON or use the preset key as a seed.

## Implementation order and acceptance tests

### 1. Freeze the reference and import one oak

In a development-only tool, record normalized inputs, random sequences,
branch parents, ring counts, leaf frames, bounds, UVs, map samples and
fixed-view images from upstream. Start with English Oak 334, a second
seed, a leafless version, a donor override and a height edit. Exercise
all three supplied project files. Keep a small fixture set in tests and
regenerate a full catalogue report when updating the pinned release.
Use an upstream mesh and maps in an isolated render test to distinguish
lighting differences from geometry errors. Keep this fixture out of the
Studio generation path.

Reproduce JavaScript's wrapping integer operations, draw order and separate
wood and leaf streams inside the generator. For seed 334, the first two
random words are 2,257,275,044 and 4,007,200,587. Use double precision
where rounding selects topology. Check discrete choices exactly and geometry
with documented tolerances. Use these measured cases as the first tests of
the native generator at balanced detail.

| Oak seed | Density | Wood triangles | Foliage triangles | Leaf frames |
| ---: | ---: | ---: | ---: | ---: |
| 334 | 1.33 | 63,088 | 153,108 | 38,277 |
| 334 | 0 | 63,088 | 0 | 0 |
| 335 | 1.33 | 63,088 | 152,284 | 38,071 |

Compare actual wood positions and parent links. They are unchanged in the
leafless case and differ at seed 335 despite equal wood triangle counts.
Test import, YAML save, reload, override and undo. A missing species or
unsupported field must yield a useful error.

### 2. Deliver the whole oak in Studio and one Ecotope

1. Start each [GPU build](../specimen/crates/procgena_gpu/src/flora.rs)
   with scalar recipe controls and a seed. Construct parented axes, rings,
   sockets, blade frames, atlas coordinates and attachment sites on the
   device. Use indirect draws from the live GPU counts. Keep independent
   [Rust reference surfaces](../flora/crates/procgena_flora/src/lib.rs)
   and tagged [`Specimen`](../specimen/crates/procgena_specimen/src/specimen.rs)
   levels for conformance tests and explicit queries. Export the actual GPU
   mesh. Keep the structural records for FL2 separate from the material split.
2. Register `FloraPreset`, settings metadata and part picking in
   [`procgena_gpu`](../specimen/crates/procgena_gpu/src/preset.rs). Add
   an import action to [Studio's library](../procgena/src/studio/library.rs).
   Load catalogue metadata up front and generate thumbnails on demand. Extend
   [growth kernels](../specimen/crates/procgena_gpu/shaders/flora.wesl)
   for fitted joints and curved leaves. Use `Generator::encode_lower`
   to reproduce the same seeded structure at reduced detail. Keep the
   original leaf and parent IDs when pruning.
   Check storage and dispatch limits before allocation. Keep Studio's
   generation on the GPU with readback for conformance and export.
3. Add generated textures to [Studio's map cache](../procgena/src/preview/maps.rs)
   and [GLB export](../procgena/src/preview/export.rs). Key them by all
   painter inputs including seed, donor, atlas layout and resolution.
   Use filtered sampling in the [stage shader](../procgena/src/preview/stage.wgsl)
   and match the 0.43 default cutout across
   colour, shadows, picking and bakes. Test bark seams, backlit leaves and
   coverage at distance. Avoid baking placeholder textures into impostors.
4. Extend [`AssetOptions`](../biome/crates/procgena_biome/src/ecotope.rs),
   [entry parsing and reference expansion](../biome/crates/procgena_biome/src/ecotope/file.rs)
   and [Studio's point choices](../procgena/src/studio/ui/ecotope.rs).
   Allow `flora` only on `points`. Clone [Oak Woodland](../biome/crates/procgena_biome/ecotopes/oak_woodland.ecotope.yml)
   and change only the asset under `layers.canopy.entries.oaks` to
   `flora: tg_english_oak`.
   Verify equal addresses, positions and slots with distribution held fixed.
   Compare the new meshes at both levels, the exported oak and the original
   TreeGen views. Retune spacing in a separate experiment.

**Decision point.** Compare the game and lower reductions against TreeGen's
Game and Mobile profiles. Start there for woody plants. Use an explicitly
selected full game level for close inspection where it fits. A lower mesh
must keep the same branch attachments and a convincing silhouette. If the
oak loses its character, fix the generator, textures or reduction before
adding more species. If expanded buffers dominate memory, evaluate indexed
output before increasing the preview budget.

### 3. Prove the mixed forest in both renderers

Add Douglas Fir, Salal and Western Sword Fern. Use the Ecotope above first
on flat ground, then in a copy of [Pine Glade](../biome/crates/procgena_biome/biomes/pine_glade.biome.yml).
Keep the fern mesh near and test its matching cutout at the next step.
Measure the transition against the native fern clump. Adjust the reduction
if the crown collapses or the cards become obvious.

In [`procgena_flora_bevy`](../flora/crates/procgena_flora_bevy/src/lib.rs),
group the **already placed** transforms by specimen
and use the [shared instanced renderer](../core/crates/procgena_core_bevy/src/instanced/).
The [generic Ecotope adapter](../biome/crates/procgena_biome_bevy/src/lib.rs)
spawns individual tree entities, while the [grove path](../tree/crates/procgena_tree_bevy/src/grove.rs)
selects native trees. Reuse the latter's batching and promotion patterns
without running placement twice. Keep the [plant field path](../plant/docs/cover.md)
intact. Use the shared game → lower → impostor → cull chain. Bake from the
game mesh with its attachments and keep the lower mesh until the bake is ready.

Compare cold and warm builds, resident mesh and texture bytes, frame time,
shadow cost, draw count and foliage overdraw on the same device, camera path
and coverage. Include [regional drawing](../procgena/README.md#measure-full-region-biome-placement-and-drawing)
and a ground-cover-only control. Exercise seams, load order, rebasing,
promotion and reloading. Changing quality may move a transition. It must
preserve addresses, slots, placement levels and ground exclusions.

### 4. Expand by generator and migrate by choice

* Add representative conifers, drooping and flowering trees, then more
  shrubs. Test Cherry Bloom and an interactive fruit tree. Keep decorative
  organs on the host where appropriate. Route selectable or harvestable
  clusters through [attached fruit](../fruit/plan.md), with one owner per
  visible organ. Check wind, part picks, collision and impostors.
* Expand the four patch families, then specialist botanical forms. Add
  growth, phenology and damage as explicit recipe inputs. Keep branch
  sketches, support meshes, epiphytes, paint and shader graphs as separate
  compatibility milestones. Site-specific roots must never bake one
  instance's terrain into a shared specimen.
* For each family compare eight fixed views including alpha masks, shadows
  and close crops against upstream fixtures. Extend the [outline test](../tree/crates/procgena_tree/tests/silhouette.rs)
  beyond solid cards. Use the existing 0.88 average lower-to-game outline
  overlap as a starting target and inspect the worst view for each species.
  Deliberately break a donor, a parent link and an
  atlas tile to confirm that the tests catch each failure. Publish per-species
  support for import, geometry, materials and reduced detail separately.
* Offer new Ecotope variants first. Keep old saves, hashes and presets
  available. Change defaults only after side-by-side review and measured
  costs at the intended density. Rolling back should require switching
  preset references without rewriting Worlds or reassigning existing keys.

## Provenance and project boundaries

Retain the upstream [MIT notice](https://github.com/SamG-Coder/ProcThreeTree/blob/255c8568de9326f328588ce5be78ea827061c4a4/LICENSE)
for translated source and copied preset data, with the source revision and
an extraction manifest. Exclude range and study data from the initial import.
`src/plants/country-ranges.js` cites Kew's WCVP under CC BY 3.0,
`src/plants/brazil-domains.js` cites Flora e Funga do Brasil under CC BY 4.0,
and `src/studies/NOTICE.md` lists separate credits. Keep those attributions
with any later data import. Project settings and geometry can be tested
without importing those reference tables.

Follow [asset alignment](asset-alignment.md) and the [architecture](../ARCHITECTURE.md).
Related milestones are [EL](../ROADMAP.md#el-ecotope-layers),
[R3](../ROADMAP.md#r3-cpu-and-gpu-building-plant-alignment) and
[I1b](../ROADMAP.md#i1b-fruit-as-an-attached-asset).
