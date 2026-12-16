# procgena

Edit presets and generate seeded 3D specimens on the GPU with Rust and Bevy.

The workspace uses two sibling checkouts for shader packages. Place
[Pecania](https://github.com/phayes/pecania) at `../pecania` (tested with
`fa76684`) and [Nibe](https://github.com/phayes/nibe) at `../nibe` (requires
the gradient cell API from `f7bd8948`). These path dependencies are
resolved when Cargo loads the workspace.

```sh
cargo run --locked -p procgena
cargo run --locked -p procgena -- --terrain
cargo run --locked -p procgena -- --ecotope
cargo run --locked -p procgena -- --biome
cargo run --locked -p procgena -- --world
```

The [studio](procgena/README.md) includes trees, [TreeGen flora](flora/README.md), mushrooms, plants,
flowers, fruit, deadwood, stones, [Ecotopes](procgena/README.md#edit-an-ecotope), terrain,
[Biomes](procgena/README.md#edit-a-biome) and a [World map editor](procgena/README.md#edit-a-world).
Explore a World, tune its Biomes and pin individual regions. For assets
and terrain, edit a preset in the inspector,
browse nearby seeds and save variants directly to a project. Export a
GLB or OBJ for use in other tools. The studio's compute shaders
run on the same device as the preview. The workspace also contains
standalone generators and world-building libraries.

How the pieces fit together, from one asset up to a whole world, is in
[ARCHITECTURE.md](ARCHITECTURE.md), and the rules every asset follows in
[docs/asset-alignment.md](docs/asset-alignment.md); what is built and what
comes next is in [ROADMAP.md](ROADMAP.md).

| Folder   | Crates                                   | What it makes                                                   |
|----------|------------------------------------------|-----------------------------------------------------------------|
| `stone/` | `procgena_stone`, `procgena_stone_bevy`  | Procedural rocks, built on the CPU or the GPU, with a Bevy plugin |
| `tree/`  | `procgena_tree`, `procgena_tree_bevy`    | Procedural trees and groves, with a Bevy plugin for wind and impostors |
| [`flora/`](flora/README.md) | `procgena_flora`, `procgena_flora_bevy` | Import TreeGen recipes and grow individual trees, shrubs and ferns on the GPU |
| `fruit/` | `procgena_fruit`, `procgena_fruit_bevy`  | Fruit and flower clusters that trees carry on their branches |
| `deadwood/` | `procgena_deadwood`, `procgena_deadwood_bevy` | Fallen logs, branches, sticks and stumps |
| `mushroom/` | `procgena_mushroom`, `procgena_mushroom_bevy` | Procedural mushrooms, clusters and fairy rings |
| `plant/` | `procgena_plant`, `procgena_plant_bevy` | Grass and foliage, grown on the GPU |
| `clump/` | `procgena_clump`, `procgena_clump_bevy`  | Clumps of snow, moss, mud and litter on top of a surface mesh, with a Bevy plugin that grows them on rocks, trees and tagged meshes |
| `terrain/` | `procgena_terrain`, [`procgena_terrain_gpu`](terrain/crates/procgena_terrain_gpu/README.md), `procgena_terrain_bevy` | Terrain regions, GPU fields, adaptive triangle meshes and streaming |
| `biome/` | `procgena_biome`, `procgena_biome_bevy`  | Biomes, and Ecotopes: keyed layers of placed assets over the same ground |
| `world/` | `procgena_world`                         | A World of regions, each with its own Biome |
| `impostor/` | `procgena_impostor`                   | Octahedral impostors baked from any specimen |
| `specimen/` | `procgena_gpu` | GPU specimen presets, WESL mesh generation and wgpu buffers |
| `specimen/` | `procgena_specimen`                   | The tagged specimens generators hand to each other, so one can build on another's result |
| `core/`  | `procgena_core`, `procgena_core_bevy`    | Rules every level shares: hashing, seeds, ids, ground, placement, the LOD chain, presets; and the shared Bevy renderer, dither and textures |
| `procgena/` | `procgena`                            | The bevy_egui desktop editor for GPU specimens |

## Units

Every crate uses metres: mesh positions, and every setting that is a length,
size or distance. Assets from different crates can share one scene without
rescaling. Detail levels switch by size on screen, not by distance. Docs write "metres"
(British spelling), or "m" and "cm" next to numbers.

## Assets

Each folder keeps its own `assets/` and docs. The large texture sets are not
in the repository. The studio looks in each family's assets folder, then
checks the texture cache. It fetches missing published maps on demand and
verifies downloads against the family's SHA-256 manifest. For offline use,
standalone viewers, examples and texture tests, download a project's textures from the
workspace root with the shared tools in `tools/` (see `tools/README.md`):

```bash
uv run --project tools textures download tree
```

```bash
cargo build --workspace
```
