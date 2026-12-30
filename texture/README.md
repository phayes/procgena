# Texture recipes

A texture specimen is an image set. Choose a pattern, a seed and a resolution,
then edit its palette, feature scale, relief, roughness and weathering.
The library groups help you browse. The `pattern` field chooses the GPU
function, and multiple recipes can share a pattern. A pattern can serve
several groups. For example, `papery_exfoliating_bark`, `eucalyptus_bark`
and `arbutus_bark` use the `flaky` pattern with different sheet sizes, pigments
and amounts of exposed wood. On peeling bark, encrusted rock and outcrops,
`aspect` stretches the main features vertically above one and horizontally
below one. Fine grain keeps its own scale.
A small example for a project file named `sandstone.texture.yml` follows.

```yaml
name: Sandstone
texture:
  pattern: rock
  default_seed: 803
  resolution: 512
  color: [0.77, 0.58, 0.36]
  scale: 1.25
  relief: 0.65
  roughness: 0.84
  weathering: 0.23
```

Use the shared library (`procgena_core::library::Library`) with
`TextureRecipe` for inheritance and namespaces.
`TextureOptions::find(&library, name)` looks a texture up by the name a
material or recipe gives. A bare name finds the project's texture first,
then a built-in one; `builtin:` in front names only built-ins. After resolving a project recipe,
`texture.reference()` freezes effective settings for handing off to a
renderer without access to the project, and `find` reads them back.
Resolve again when the dependency changes. A tree that names a bark
texture is grown with `procgena_gpu`'s `Generator::encode_flora`, which
takes that texture's settings; `encode` refuses such a tree. Reuse a `procgena_gpu::flora_maps::Painter` per
device. Encode `paint_texture` before drawing, or use `readback_texture` for
export. Both synthesize the pixels on the GPU.

## Bevy

Add the asset plugins after Bevy's default plugins. Trees, deadwood,
mushrooms, stones and clumps share one render-world texture queue, and
look textures up in the app's `AssetLibrary` resource, where each of
those plugins registers the texture kind. Set
`textures: false` on a plugin for plain colours. The painter writes
mipmapped sRGB colour, a linear normal map and a linear surface map
directly into Bevy images. Triplanar materials use height in blue.
Bark uses green for roughness. A material holds the resulting handles.

A built-in texture is painted once: its maps are then compressed to BC7
in the background and saved in the assets folder's `derived/textures/`,
and later runs load them from there instead of painting. The saved files
are used again only for the same settings, size, layout and painter
shaders, and only on a GPU that can sample BC7; otherwise the texture is
painted as before. A project's textures are always painted.

## Authored cards

Trees drawn with leaf cards select leaf, twig and branch artwork by card
kind. The colour image contains the alpha cutout. Bevy uses the authored
normal map where available. A surface recipe with the same key cannot
change the image, its alpha mask or the placement of the card.

The workspace's `assets/textures/cards.json` lists every card with its
download URL and checksum; the card files themselves are downloaded into
`assets/textures/leaves/` and are not committed. Run
`uv run --project tools textures download tree --only cards` at the
workspace root to fetch them for the viewers. Studio downloads each card
it needs into the same folder, checks it against its checksum, and then
reads the saved file, also offline.

In a game, set `card_root` to the Bevy asset folder containing `leaves/`.
The plugins share the default `textures`, so the cards go in
`<your assets folder>/textures/leaves/`; add `--dest <your assets
folder>/textures` to the download. Games that kept cards under the old
default, `procgena_tree/textures`, must move them or set `card_root`.
Choose BC7 or UASTC with `card_compression`.

## Compare surface maps

The [catalogue](crates/procgena_texture/recipes) uses descriptive names.
Weathered Marble has the key `weathered_marble` and the file
`weathered_marble.texture.yml`. Use the key in materials and project recipes.
`TextureRecipe::for_source` matches a published map set to its recipe.
[`surface_source_id`](../core/crates/procgena_core/src/texture.rs) gives the
case-sensitive filename stem used for downloads and exports. Specimen
hashes use that same ID so a surface rename preserves procedural seeds.

Trees and deadwood share `silver_furrowed_bark`. The clump recipe
`russet_leaf_pile` and the terrain recipe `russet_leaf_litter`
share one recipe file and the same source maps. The source records are in
[tree](../tree/textures.yml), [deadwood](../deadwood/textures.yml),
[stone](../stone/textures.yml), [terrain](../terrain/textures.yml),
[mushroom](../mushroom/textures.yml) and [clump](../clump/textures.yml).
Individual settings target the original palette, feature size, surface
relief and roughness. The names describe the appearance of the render.
The painter never samples the photographs.
`color` sets the base sRGB colour. `accent` and `highlight` control
secondary pigments such as exposed bark and lichen. On bark with lichen,
`highlight` sets the colony colour. The meaning of
`coverage`, `cracks`, `grain` and `scars` depends on the pattern.
For example, coverage controls mineral inclusions in rock, the density
of leaves in litter and the width of raised cords on a mushroom stem.

Under **Material maps**, roughness variation scales local changes around
the base roughness. Occlusion strength adjusts cavity shadows and bias
shifts the ambient level. The height midpoint and contrast determine
how elevations fill the packed height channel. These settings are
applied after normals are calculated, so a stone can have gentle slopes
and still provide a strong height mask for triplanar blending.

Run the following from the workspace root with a fresh output directory
and a GPU. The tool reads each family's 512-size BC7 maps locally or
from the Studio cache. Download any missing family with
`uv run --project tools textures download <family>`.

```sh
cargo run --locked -p procgena --example compare_surfaces -- /tmp/surface-review
```

Open `index.html` in the result. It compares decoded, checksum-verified
originals with GPU output at each built-in recipe's default seed and
resolution. The viewer preserves the dimensions of rectangular originals
and separates scalar channels without adjusting their values. It shares
output between families only after checking all source hashes. The
accompanying `manifest.json` records sources, checksums and settings.
Leaf litter is a surface. Leaf cards and stalk cutouts are excluded.
Standalone recipes have a single GPU preview.

To compare two passes, supply the previous export as a second directory.

```sh
cargo run --locked -p procgena --example compare_surfaces -- /tmp/surface-next /tmp/surface-review
```

**Changed and new** lists additions and recipes where at least one displayed
map has different pixels. The tool pairs renamed recipes by source set
or standalone title, checks the original hashes in the previous manifest
and copies the prior maps of changed recipes into the new export.
Use **Show previous GPU** to compare a pair of renders at the selected
channel. **Show original** returns to the decoded source. **Overview** and
**Tile 2 × 2** help compare feature scale and repeating boundaries.

## Painter contracts

The TreeGen source revision is `255c8568de9326f328588ce5be78ea827061c4a4`
([licence](../flora/LICENSE-TreeGen)). Paths below are relative to that
checkout's `src/` and the [GPU shader directory](../specimen/crates/procgena_gpu/shaders/).

| Source | GPU implementation and scope |
| --- | --- |
| `bark.js`, `bark-patterns.js`, `noise.js`, `plants/sheet-bark.js`, `plants/evergreen-bark.js`, `plants/gum-bark.js`, `treeFernBark` in `plants/countries/new-zealand/tree-ferns.js` | `flora_bark_forms.wesl` shapes every kind of species bark from the noise and splits in `flora_bark_fields.wesl`, and `flora_bark.wesl` colours it. `flora_maps/barks.rs` picks the shape and numbers of each species. `texture_bark.wesl` adapts nine treatments for texture recipes, and shares the fields and the finish. Surface controls are separate from imported plants. |
| `rocks/field.js`, `rocks/material.js` | `texture_rock_field.wesl` and `texture_rock.wesl` adapt the 3D field, fracture, grain, clast, bedding, granite, marble and quartz treatments. An oblique plane with blended borders makes a repeating tile from the field used by the six-face atlas. The ore treatment adds metallic inclusions. |
| `maps.js`, `conifer.js`, `foliage.js` | `flora_broadleaf.wesl` and `flora_needles.wesl` paint the plant-specific atlases used by imported flora. |
| `plants/fern-surfaces.js`, `plants/crop-atlas.js` | `flora_fern_maps.wesl` and the projection pass in `flora_maps.rs` paint the Western Sword Fern atlas. |
| `maps.js`, `foliage-mips.js` | The GPU pass finishes normals, cavities and coverage-preserving mips from the fields. |
| Procgena surface patterns | Shared `texture_facets.wesl`, `texture_litter.wesl` and `texture_stem.wesl` synthesize crystal faces, layers of leaves and twigs, and raised netting. Separate shaders handle cut wood, mushroom caps, snow, moss, soil and metal. These are Procgena designs. TreeGen’s `nature/texture.js` paints organ tiles and is outside this surface library. |

The following Procgena patterns use the same GPU paint buffer and finishing
passes. Their shape functions were designed from visual comparisons with
the reference maps. They are independent additions to the TreeGen ports.

| Pattern | Surface features |
| --- | --- |
| `flaky` | Layers of bark with curled lips, fibres and remnants of the older skin |
| `encrusted` | Patchy growth and mineral crusts over fractured stone |
| `outcrop`, `jointed` | Pitted ledges and inclined slabs with intersecting hairline cracks |
| `cliff` | Broad angular faces with stepped edges, deep faults and small mineral deposits |
| `aggregate`, `breccia` | Dissolved pits in a granular bed and raised fragments in a harder matrix |
| `grained`, `striated` | Clustered minerals in granite and diagonal bedding with fine pores |
| `spalled`, `pumice` | Broken layers of stone and chipped walls around gas pockets |
| `weathered_marble`, `veined_ore` | Angular cuts, dark cracks and mineral inclusions |
| `glacial`, `crystals` | Folded glassy hollows and clusters of reflective crystal points |
| `needle_litter` | Bent, overlapping needles, small chips and exposed forest soil |

The [reference test](../specimen/crates/procgena_gpu/src/flora_maps.rs)
compares sampled pixels and alpha coverage against the [TreeGen fixture](../flora/crates/procgena_flora/data/reference.json).
It covers specific flora inputs with tolerances. It cannot establish
whole-image equality or validate the match to the source photographs.
See [TX1](../ROADMAP.md#tx1-procedural-texture-recipes) for coverage.

For a new surface pattern, add a choice to `texture.meta.yml`, a Rust
`Pattern` variant and a matching paint buffer selector. Implement the
height and colour function in a shader module and connect its compute
entry in `flora_maps.wesl` and `flora_maps.rs`. Sample periodic fields
for tiling, keeping signed elevation until the shared normal and cavity
pass. Albedo has sRGB storage and coverage-preserving alpha mips.
Normal is encoded XYZ, ORM is occlusion, roughness, metalness and
height for opaque materials. The packed detail image holds normal XY,
roughness and occlusion. Check coverage and wrap boundaries before
assigning the pattern to a new mesh.
