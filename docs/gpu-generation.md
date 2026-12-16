# GPU generation and CPU retirement

Use this guide to trace a recipe and seed to the product a consumer actually
uses. [Architecture](../ARCHITECTURE.md) defines the contracts.
[Roadmap](../ROADMAP.md) tracks delivery, particularly R3, R3a, GP, TG and FL1.

A GPU-only generator accepts recipe controls, identity and bounded spatial
inputs. The GPU decides structure and builds the product. A CPU loop that
chooses every branch, tuft or candidate still generates content, even if
compute expands those records into triangles. Uploading finished vertices,
culling instances and shading a mesh tell us nothing about where it grew.

Keep host validation, seed and address derivation, regional planning,
coordinate splitting, scheduling, cache management and file encoding.
Export, queries, attachment and collision may need a bulk copy of committed
data. Give them that copy with its revision and tags. Keep independent
reference algorithms in tests once the last client has migrated. A headless
producer needs compute too. Load a compatible committed product or surface
unavailability when a device cannot produce it.

## Specimens and materials

[Studio dispatch](../specimen/crates/procgena_gpu/src/lib.rs) consumes
validated native settings. [Compute](../specimen/crates/procgena_specimen/src/gpu.rs)
supplies the device and bulk readback operations for native callers. A
renderer can supply its device. Synchronous standalone readbacks require a
native compute adapter. Report device or capacity errors to the caller.

| Product | Device work | Consumer boundary |
| --- | --- | --- |
| [Flora](../specimen/crates/procgena_gpu/src/flora.rs) | Parent axes, sprays, specialised plant forms, wood, leaf surfaces, joints, canopy shading and reduction | [Bevy](../flora/crates/procgena_flora_bevy/src/gpu.rs) draws instances. The editor reads tags for picks and joint tables on export. |
| [Texture](../specimen/crates/procgena_gpu/src/flora_maps.rs) | Procedural colour, relief, normals, material maps and mip generation | Surface recipes and authored cutouts have distinct selectors. File clients read back complete maps. |
| [Stone](../stone/crates/procgena_stone/src/gpu/mod.rs) | Analytic field, cuts, meshing, placement and game surface | The pool and collider readers share the result. A game surface can also feed the impostor bake. |
| [Clump](../clump/crates/procgena_clump/src/gpu/mod.rs) | Host triangles, attachment, thickness and mesh expansion | Imported hosts can upload indexed triangles. GPU hosts supply resident data. |
| [Deadwood](../deadwood/crates/procgena_deadwood/src/gpu.rs) | Axes, growth, settling and mesh | Native callers decode the result, including ground contact and cards. |
| [Mushroom](../mushroom/crates/procgena_mushroom/src/gpu.rs) | Cluster scatter, profiles, shape and mesh | Native and Bevy clients consume the generated members. |
| [Fruit and flowers](../fruit/crates/procgena_fruit/src/gpu.rs) | Skeleton, item transforms, petals and fruit surfaces | Exporters assemble indexed surfaces from GPU output. |
| [Plant](../plant/crates/procgena_plant/src/) | Crown layouts, density, blue noise, gust tables, cover acceptance, mesh height raster and draw expansion | External ground and mask functions supply raw samples. The renderer schedules tiles and buffers. |

## Terrain, placement and cover

[World](../world/crates/procgena_world/src/world.rs) selects regional
Biomes, pins and seeds. Regional planning supplies spatial bounds, feature
controls and border agreements. [Terrain compute](../terrain/crates/procgena_terrain_gpu/src/)
evaluates planned fields, surveys and triangulates. The
[Bevy reader](../terrain/crates/procgena_terrain_bevy/src/canonical.rs)
requests captures for land, water, seams and queries. A custom source must
provide field plans for this path. Treat density, edge samples, constrained
features and cross-level ancestry as separate fidelity checks.

[Ecotope kernels](../biome/crates/procgena_biome/src/gpu/) perform
candidate selection, mask application, spacing, exclusions, specimen
slots and transforms. The host supplies layer order and answers arbitrary
user callbacks in batches. Preserve address ordering and quantised
footprints when changing candidate partitioning. The [cover adapter](../biome/crates/procgena_biome_bevy/src/cover.rs)
feeds placed records to Plant for crown expansion.

## Consumer checks

Trace each active renderer, standalone tool and exporter back to its
producer. Check tags, bounds, coverage, wind weights, cross-level edges,
collision surfaces and device failure. Compare independent seed fixtures
before removing a reference algorithm. Include negative positions, holes,
oversized allocations and empty surfaces. Track outstanding differences
and host work in [R3](../ROADMAP.md#r3-gpu-generation-and-plant-alignment).
