# Texture recipes

A texture specimen is an image set. Choose a pattern, a seed and a resolution,
then edit the base sRGB colour, feature scale, relief, roughness and weathering.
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

Use the shared registry with `TextureRecipe` for inheritance and namespaces.
After resolving a project recipe, `texture.reference()` freezes effective
settings for handing off to a renderer without access to the project.
Resolve again when the dependency changes. `TextureOptions::from_reference`
also accepts a built-in key. Reuse a `procgena_gpu::flora_maps::Painter` per
device. Encode `paint_texture` before drawing, or use `readback_texture` for
export. Both synthesize the pixels on the GPU.

## Bevy

Add the asset plugins after Bevy's default plugins. Trees, deadwood,
mushrooms, stones and clumps share one render-world texture queue. Set
`textures: false` on a plugin for plain colours. The painter writes
mipmapped sRGB colour, a linear normal map and a linear surface map
directly into Bevy images. Triplanar materials use height in blue.
Bark uses green for roughness. A material holds the resulting handles.

## Authored cards

Native trees and deadwood select leaf, twig and branch artwork by card
kind. The colour image contains the alpha cutout. Bevy uses the authored
normal map where available. A surface recipe with the same key cannot
change the image, its alpha mask or the placement of the card.

Set `card_root` to the Bevy asset directory containing `leaves/`. The
plugins share the default `procgena_tree/textures`.
Choose BC7 or UASTC with `card_compression`. The biome viewer shares the
tree directory for both. Run `uv run --project tools textures download tree`
at the workspace root for that viewer. Studio also looks for the BC7 files
in the workspace, then uses a checksum-verified cache and download.

## Compare surface maps

The [catalogue](crates/procgena_texture/recipes) uses lowercase set IDs.
For example, tree and deadwood share `bark_brown_02` and `Bark001` resolves
to `bark001`. The source records are in
[tree](../tree/textures.yml), [deadwood](../deadwood/textures.yml),
[stone](../stone/textures.yml), [terrain](../terrain/textures.yml),
[mushroom](../mushroom/textures.yml) and [clump](../clump/textures.yml).
A matching ID associates the material with a reference, without implying
visual equivalence. Terrain colours start from recorded linear averages
converted to sRGB. Other sets use category colours and individual seeds
and surface settings. The painter never samples the photographs.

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

## Painter contracts

The TreeGen source revision is `255c8568de9326f328588ce5be78ea827061c4a4`
([licence](../flora/LICENSE-TreeGen)). Paths below are relative to that
checkout's `src/` and the [GPU shader directory](../specimen/crates/procgena_gpu/shaders/).

| Source | GPU implementation and scope |
| --- | --- |
| `bark.js`, `bark-patterns.js`, `noise.js` | `flora_bark.wesl` and `flora_paint_common.wesl` implement furrowed and scaly relief. Surface recipes pass their own colours, seeds and controls through `TextureOptions::paint_settings` using an English Oak base. |
| `maps.js`, `conifer.js`, `foliage.js` | `flora_broadleaf.wesl` and `flora_needles.wesl` paint the plant-specific atlases used by imported flora. |
| `plants/fern-surfaces.js`, `plants/crop-atlas.js` | `flora_fern_maps.wesl` and the projection pass in `flora_maps.rs` paint the Western Sword Fern atlas. |
| `maps.js`, `foliage-mips.js` | The GPU pass finishes normals, cavities and coverage-preserving mips from the fields. |
| Procgena surface patterns | `surface` in `flora_maps.wesl` uses periodic 2D noise for stone, cut wood, mushrooms, snow, moss, litter, soil, metal, ice and marble. These are independent approximations. TreeGen's `rocks/material.js` samples a 3D field on a six-face atlas. Its `nature/texture.js` assigns relief to organ tiles. Neither layout is interchangeable with a tiling surface. |

The [reference test](../specimen/crates/procgena_gpu/src/flora_maps.rs)
compares sampled pixels and alpha coverage against the [TreeGen fixture](../flora/crates/procgena_flora/data/reference.json).
It covers specific flora inputs with tolerances. It cannot establish
whole-image equality or validate the match to the source photographs.
See [TX1](../ROADMAP.md#tx1-procedural-texture-recipes) for coverage.

For a new surface pattern, add a choice to `texture.meta.yml`, a Rust
`Pattern` variant and a matching paint buffer selector. Implement the
height and colour function in `flora_maps.wesl`. Sample periodic fields
for tiling, keeping signed elevation until the shared normal and cavity
pass. Albedo has sRGB storage and coverage-preserving alpha mips.
Normal is encoded XYZ, ORM is occlusion, roughness, metalness and
height for opaque materials. The packed detail image holds normal XY,
roughness and occlusion. Check coverage and wrap boundaries before
assigning the pattern to a new mesh.
