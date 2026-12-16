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

Start at [Generator::encode and encode_lower](../specimen/crates/procgena_gpu/src/lib.rs).
The shared [patch plan](../specimen/crates/procgena_gpu/src/plan.rs) contains
surface parameters, counts and part IDs. The compute kernel generates vertices.
Only Flora and Plant supply a second level through `encode_lower`. Check each
native Bevy consumer separately before removing its CPU builder.

| Family | Studio input and GPU work | Other consumers and retirement conditions |
| --- | --- | --- |
| Flora | [Flora](../specimen/crates/procgena_gpu/src/flora.rs) packs growth settings and capacities. Compute builds branches, wood, leaves, fern fronds, wind attributes and reduced geometry. | [Bevy](../flora/crates/procgena_flora_bevy/src/gpu.rs) uses the shared generator, splits draws and bakes on device. The [Rust oracle](../specimen/crates/procgena_gpu/src/flora_reference/mod.rs) checks geometry, tags and levels in tests only. Joint readback in `flora_rig.rs` inspects a generated rig. |
| Texture and flora maps | [Painter](../specimen/crates/procgena_gpu/src/flora_maps.rs) paints albedo, normals and ORM, projects fern geometry and filters mips. The texture preview card only displays them. | `procgena_texture` supplies recipes. Studio maps and export use the painter. The [Bevy texture plugin](../texture/crates/procgena_texture_bevy/src/lib.rs) queues procedural materials for tree, deadwood, mushroom, stone and clump in the render world. The Rust foliage mip filter belongs to GPU tests. Decoding authored tree and deadwood cards, reading external images and stacking existing layers in `procgena_core_bevy` are separate loading operations. |
| Stone | [Stones](../specimen/crates/procgena_gpu/src/stone.rs) dispatches the native GPU mesher then expands indexed triangles. | [Pools](../stone/crates/procgena_stone_bevy/src/pool/render/pools.rs) build both levels on device. [Pool impostors](../stone/crates/procgena_stone_bevy/src/pool/impostor.rs) reuse cached materials but rebuild the game mesh on CPU on a cache miss because `BakePart` requires a Bevy mesh handle. Standalone `StoneParams` builds both levels and a tagged specimen on CPU. |
| Tree | [Tree planner](../specimen/crates/procgena_gpu/src/tree.rs) calls `Skeleton::generate` for growth, pruning, leaves and slots. Compute sweeps branches and expands cards. | `procgena_tree_bevy/src/spawn.rs` builds native meshes and a specimen. Preserve fruit slot addresses, grove promotion and attached transforms. |
| Fruit and flower | [Cluster planner](../specimen/crates/procgena_gpu/src/fruit.rs) walks the CPU skeleton for both standalone and tree slots. Compute samples item surfaces and petals. | Native Bevy uploads fruit meshes. Move cluster formation before tree attachments, preserving detail thinning and fruit versus flower tags. |
| Deadwood | [Piece planner](../specimen/crates/procgena_gpu/src/deadwood.rs) supplies frames, cuts and burial. Compute evaluates radii, relief and topology. | Native Bevy `build_variant` converts CPU meshes. Preserve ribbons, hollow rims, end grain, placement and tagged host surfaces. |
| Mushroom | [Mushroom planner](../specimen/crates/procgena_gpu/src/mushroom.rs) supplies members and meridians. Compute revolves and deforms the profiles. | Native Bevy `build_variant` generates CPU surfaces. Its material paints warts separately. Preserve attached host sampling, per-body identity and specimen tags. |
| Clump | [GpuClumpGenerator](../clump/crates/procgena_clump/src/gpu/mod.rs) consumes resident host meshes and emits indirect draws outside Studio's dispatch table. | [Bevy](../clump/crates/procgena_clump_bevy/src/spawn.rs) calls `Clump::new` on host surfaces. Supply resident host parts, transformed directions, capacity retries, strict crossing handling and a queryable result first. |
| Plant | [Plant planner](../specimen/crates/procgena_gpu/src/plant.rs) enumerates crowns and child detail. Compute evaluates attachment and strips. | Native field rendering has a different placement contract described below. Preserve the test-only shader mirror. |

## Land, cover and rendering

1. [World](../world/crates/procgena_world/src/world.rs) selects regions and Biomes,
   applies pins and derives seeds for `WorldTerrain`. Keep bounded planning.
   Move dense sampling of fields and feature evaluation to device descriptors.
2. [Studio terrain](../procgena/src/preview/terrain.rs) uses
   `procgena_terrain_gpu` for field sampling, triangulation and resident queries.
   Its [profile 1](../terrain/crates/procgena_terrain_gpu/src/mesh.rs) builds
   levels independently. GPU classification also exists in `classification.rs`.
   [Bevy TinRead](../terrain/crates/procgena_terrain_bevy/src/canonical.rs)
   calls CPU `build_chunk_with`, builds normals, water and a query index.
   Qualify ancestry, edge contracts and classification revisions before
   replacing that producer. Keep canonical queries and water available.
3. [Studio surveys](../procgena/src/preview/biome.rs) sample terrain labels
   and paint weights on CPU even when the displayed ground is GPU-built.
   [Biome coverage](../biome/crates/procgena_biome/src/coverage.rs) negotiates
   boundaries and merges placement. [Ecotope placement](../biome/crates/procgena_biome/src/ecotope/placement.rs)
   evaluates candidates, masks, footprints and spacing on CPU. Studio
   `preview/ecotope.rs` and Bevy `placing.rs` consume those results.
   Port coverage and candidate evaluation against committed same-level
   ground, then compare addresses, exclusions, ranks and slots exactly
   across shuffled chunks and negative coordinates.
4. Native Plant fields use GPU placement and procedural drawing.
   [Host tables](../plant/crates/procgena_plant_bevy/src/shader_model.rs)
   supply blue noise, tufts, gusts and indices. [Mesh ground](../plant/crates/procgena_plant_bevy/src/ground.rs)
   bakes a CPU heightmap. [Ecotope cover](../biome/crates/procgena_biome_bevy/src/cover.rs)
   instead expands placed variants into explicit crown roots on CPU.
   Feed those placements directly into GPU expansion exactly once. Preserve
   imported mesh support when adding resident ground sampling.
5. The Lumberjack demo enables GPU stone pools through Biome Bevy and
   uses terrain streaming and Ecotope placement. Exercise it alongside
   standalone clients. GPU culling in `procgena_core_bevy` and the shared
   `procgena_specimen` surface data do not replace any of these producers.
   [Studio atlases](../procgena/src/preview/atlas.rs) filter on device.
   [Bevy impostor cache](../impostor/crates/procgena_impostor/src/cache.rs)
   reads atlases back for dilation and mip construction. Preserve its per-view
   coverage cutoff of 0.5 separately from flora foliage's 0.43.

## Order of retirement

First expose resident game and lower surfaces with counts, bounds, material
ranges, part IDs and a revision. Add asynchronous tagged readback for native
queries, colliders and OBJ/glTF export. Use that contract for the stone bake
and clump hosts before removing CPU meshing. Check both stone meshers,
settling, oversized requests, empty surfaces and pool replacement during a bake.

Then move the family planners above onto compute and switch each Bevy spawn,
promotion and bake path to the same output as Studio. Run the land and cover
steps in order alongside this work. Verify game and lower geometry, tags,
transforms, seams, mip coverage and exported files against independent fixtures.
Exercise device failure and retry without silently substituting a CPU result.

Finally trace all feature combinations, examples and headless tools for calls
to the old builder. Remove production entry points only after their consumers
can obtain equivalent products. Keep parity fixtures and executable oracles
behind test boundaries. A normal build must never invoke an oracle to fill a
missing product.
