# TreeGen vegetation in Procgena

The [recipe guide](../flora/README.md) describes the authoring workflow.
[FL1](../ROADMAP.md#fl1-treegen-vegetation-on-the-gpu) tracks fidelity
and performance. [FL2](../ROADMAP.md#fl2-plant-classification-and-skeletal-rigging)
covers botanical classification and rigs.

## Where the port belongs

Keep **World → Terrain → Biome → Ecotope → recipe** as the way to follow
the content. The World still selects a regional Biome, the Biome binds a
reusable Terrain and uses its classification to select Ecotopes, and each
Ecotope places its entries. A recipe and seed produce a specimen. Many
instances share it. The port only changes how that specimen is made.

| Use | Ecotope entry | Recommendation |
| --- | --- | --- |
| Canopy, saplings, individual shrubs | `points` with `flora:` | Port TreeGen wood, shoots, foliage, roots and materials together. |
| Distinctive ferns, flowers, crops, tussocks and other plants | `points` with `flora:` | Use detailed near geometry and derive a cheaper representation from the same recipe. |
| Lawns, meadow fill, moss, litter and dense low foliage | `cover` with `plant:` | Keep seeded clumps, ground following, thinning, wind, mowing and trampling. |

The `flora` asset kind includes trees, shrubs and individual flowering
plants. Standalone `fruit` and `flower` recipes describe clusters. Use
the `plant` family for instanced ground cover. Keep the placement algorithm
fixed as the camera moves.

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

## Source and data contract

[ProcThreeTree 2.17.2](https://github.com/SamG-Coder/ProcThreeTree/tree/255c8568de9326f328588ce5be78ea827061c4a4)
is the pinned reference. The [extractor](../flora/tools/extract.mjs) reads
the botanical catalogue, resolves species defaults and collects donor,
crown, leaf, shrub, meadow and other plant parameters. Its output contains
data and controls. The engine grows each plant from the selected recipe
and seed on the GPU. Keep [attribution](../flora/NOTICE-TreeGen.md)
with the generated data and translations.

The [reader](../flora/crates/procgena_flora/src/import.rs) accepts a
`treegen-plant` v1 project or a sparse object with a species. Keep the
input unchanged. Resolve aliases, units, donors, adjustments and bounds
before saving the result to `recipes/flora/<key>.flora.yml`. Report
unsupported edits explicitly. Omitting a shader graph requires an
explicit base-plant import.

The [catalogue](../flora/crates/procgena_flora/src/recipes.rs) materialises
a recipe for every species in the import data. Source keys are stable
across display-order changes. Give independent compositions their own
keys so an authored variation cannot hide an upstream setting. For
example, `tg_bigleaf_maple_treegen` retains the source tree. The large
and medium Procgena compositions select continuation branching, an
authored maple spray and a separate procedural bark recipe.

## Growth and materials

| Source in ProcThreeTree | Entry in Procgena | Contract |
| --- | --- | --- |
| `grow.js`, `height.js`, `junction.js`, `surface-roots.js` | [Woody passes](../specimen/crates/procgena_gpu/shaders/flora.wesl) | Preserve parent links, frames, radius limits, roots, sockets and UV continuity. |
| `foliage.js`, `leaf-transforms.js`, `shoot-layout.js` | [Sprays](../specimen/crates/procgena_gpu/shaders/flora_spray.wesl) | Resolve attachment, scale, roll, tint, organ tile and carrier joint before building each blade. |
| `plants/`, `nature/` | [Botanical kernels](../specimen/crates/procgena_gpu/shaders/flora_plants.wesl) | Compile the selected family on demand. Use detailed near geometry or projected views according to the recipe. |
| `bark*.js`, `maps.js`, `leaf-design.js` | [Painter](../specimen/crates/procgena_gpu/src/flora_maps.rs) | Keep colour, alpha, normal, roughness and occlusion in the same UV space. A donor supplies leaf morphology. The host supplies flowers and fruit. |
| `pine.js`, `spruce.js`, `conifer.js`, `branchlet.js` | [Needle atlas](../specimen/crates/procgena_gpu/shaders/flora_needles.wesl) | Project species-specific sprays and preserve coverage through mip levels. |

## Review protocol

Compare species settings, seeds, donor controls and bounds to the pinned
catalogue. Render several seeds from the same directions at full, game
and mobile detail. Inspect the plant upright and from above. Check the
silhouette, flare, branch collars, foliage attachment, crown gaps, flower
shape, needle density and the unlit maps. Compare authored cards at full
UV extent. In mixed scenes check footprint priority and the transition
between levels of detail. In exported GLBs check joint parenting,
part tags, bind transforms, cutout coverage and embedded textures.
