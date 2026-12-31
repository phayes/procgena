# Procgena architecture

The [desktop studio](procgena/README.md) focuses on GPU-generated
specimens. Section 12 describes its editor and GPU pipeline. The wider
workspace also contains the following world-generation architecture.

Procgena is a Rust toolkit for generating coherent, explorable worlds, from an individual blade of grass to an entire landscape. A world is generated from a seed, reusable definitions and explicit edits. Its terrain, vegetation, materials and other assets agree with one another, whether the world is viewed from a kilometre away, explored on foot or queried by a server.

The architecture separates **what a world is** from **how it is constructed** and **how it is displayed**. Generation is deterministic and spatially bounded. Expensive construction, placement and rendering run in parallel on the GPU; the host prepares requests, consumes committed products and supplies independent tests. Bevy integrates the results into a running game or editor.

This document explains the system and its contracts. It is the starting point for developers joining the project. [ROADMAP.md](ROADMAP.md) tracks delivery; the subsystem plans and decision documents provide algorithmic detail.

## 1. The big picture

Procgena has four compositional levels:

| Level | Concept | Example |
|---|---|---|
| 4 | **World** | A seeded landscape with a region graph, elevation, climate and biome selection |
| 3 | **Biome and Terrain** | A temperate forest region, with its own ground and ecological rules |
| 2 | **Ecotope** | Pine forest floor, wet meadow, rocky scree; includes the distribution of its assets |
| 1 | **Asset** | One generated tree, stone, mushroom, plant or piece of deadwood |

There are two complementary stacks. The **ground stack** plans and constructs the land. The **cover stack** determines what lives or rests on that land. A Biome connects the two: terrain labels and measures determine which Ecotopes cover each point, and the Ecotopes define which assets occur there and how they are distributed. Scattering is part of an Ecotope definition, not a separate compositional level or independently authored content type.

```mermaid
flowchart TD
    W[World: seed, scale, region graph, biome selection]
    W --> WT[WorldTerrain: regions, borders and terrain settings]
    W --> B[Biome: one instance per region]
    B --> T[Terrain definition]
    T --> WT
    WT --> H[GPU H*: level-specific procedural target]
    T0[Earlier terrain classification] --> G[Plan eligible features]
    G --> H
    H --> M[Pecania: progressive canonical TIN hierarchy]
    M --> Q[Ground queries: height, slope, labels, measures]
    B --> E[Ecotope rules and coverage]
    Q --> E
    E --> C[Ecotope cover realization]
    Q --> C
    C --> A[Asset copies and shared specimens]
    E --> P[Ecotope ground textures]
    M --> R[Terrain rendering and collision]
    A --> D[Instancing, impostors, promotion]
    P --> R
```

A few distinctions underpin the whole system:

- A **region** is a geographical and planning domain. A **chunk** is a regular spatial storage, query and streaming domain. Neither is a GPU workgroup.
- A **recipe** is a reusable configuration. Generating it with one seed produces a **specimen**, a mesh or similar representation with its metadata. An **instance** (also called a **copy**) is one occurrence of that specimen in a scene. Thousands of instances can share one specimen.
- **H*** is the procedural construction target for terrain. The **canonical TIN hierarchy** is the authoritative realized ground, with one canonical surface per chunk level. Placement reads its designated level; the renderer selects which committed levels to show. Neither camera-dependent selection nor an unfinished mesh determines persistent placement.
- A **seed**, a stable key and the relevant generation inputs determine identity and content. A camera, allocation address, thread, GPU scheduling order or frame number does not.
- World generation, placement and presentation are separate operations. A camera requests work; it does not decide what exists. A change in displayed terrain can change a copy’s visual rest height, not its identity.

## 2. Workspace and dependency boundaries

Procgena is a Cargo workspace with engine-independent generator crates and Bevy-facing integration crates. The generator crates can be used without a window, render graph or ECS. Bevy plugins handle runtime scheduling, asset integration, drawing and scene interaction.

| Workspace area | Responsibility |
|---|---|
| `core/crates/procgena_core` | Shared contracts: coordinates, ground, seeds, stable addresses, content hashes, specimen IDs, placement, masks, quality, LOD, recipe and metadata handling, and the asset library |
| `core/crates/procgena_core_bevy` | Shared Bevy runtime: instancing, culling, transitions, render coordinates, textures and common render infrastructure |
| `specimen/crates/procgena_gpu` | Native specimen options, seeded surface construction and GPU-resident triangle buffers |
| `specimen/crates/procgena_specimen` | Generated specimen geometry, tagged parts, structure and mesh levels. GPU building blocks for modifiers and generators: prefix sums, a radix sort, and a search tree over a host's triangles |
| `terrain/crates/procgena_terrain` | Terrain options, recipes, sampling descriptors, spatial queries and chunk definitions. Its CPU height evaluation and planning are deprecated and move to the GPU |
| `terrain/crates/procgena_terrain_gpu` | GPU sampling with implicit region blending, adaptive triangulation, validation, progressive classification, publication and resident triangle queries |
| `terrain/crates/procgena_terrain_bevy` | Terrain streaming, GPU terrain work, surface rendering, water drawing and scene integration |
| `biome/crates/procgena_biome` | Biome definitions, Ecotope rules, coverage, Ecotope layers, asset entries, placement and each Ecotope's ground texture |
| `biome/crates/procgena_biome_bevy` | Cover realization, placement scheduling, rendering and ground-paint integration |
| `world/crates/procgena_world` | World definitions, world-scale settings, region-to-Biome selection, cross-region orchestration |
| `flora/`, `plant/`, `stone/`, `deadwood/`, `mushroom/`, `fruit/` | Individual asset generators, their recipes, and associated Bevy integration |
| `clump/` | Surface modifiers such as snow, moss, mud and litter |
| `impostor/crates/procgena_impostor` | Engine-free impostor baking: view directions, framing, atlas format and filtering, and the saved files |
| `impostor/crates/procgena_impostor_bevy` | Impostor requests, cache and drawing in Bevy |
| Pecania | Reusable WESL/WGPU dynamic triangle-mesh topology engine, independent of terrain policy |
| `procgena/` | Desktop recipe editor, GPU previews, project files and mesh export |

Generation targets the GPU across the workspace. The host resolves recipe
references, validates settings, schedules GPU work and reads back products
requested by tools and gameplay. A generator owns one production implementation.
Independent oracles and pinned outputs check conformance. See [the generator
audit](docs/gpu-generation.md) for consumer dependencies and [R3](ROADMAP.md#r3-gpu-generation-and-plant-alignment)
for migration status.

The essential dependency direction is from general contracts to specialized generators to composition to the application. `procgena_core` does not depend on `procgena_specimen`; the specimen crate builds on core. Individual assets do not depend on Biomes or Worlds. `WorldTerrain` does not depend on Ecotopes or Biomes: the World supplies a terrain source that resolves the selected Biome's terrain definition.

```mermaid
flowchart BT
    SPEC[procgena_specimen] --> CORE[procgena_core]
    ASSET[Asset generators] --> SPEC
    ASSET --> CORE
    TERRAIN[procgena_terrain] --> CORE
    TG[procgena_terrain_gpu] --> TERRAIN
    TG --> SHADERS
    BIOME[procgena_biome] --> ASSET
    BIOME --> TERRAIN
    WORLD[procgena_world] --> BIOME
    WORLD --> TERRAIN
    BEVY[Bevy integration crates] --> COREBEVY[procgena_core_bevy]
    COREBEVY --> CORE
    BEVY --> ASSET
    BEVY --> BIOME
    BEVY --> TERRAIN
    GAME[Host game] --> WORLD
    GAME --> BEVY
    STUDIO[Procgena studio] --> GPU[procgena_gpu]
    STUDIO --> TG
    STUDIO --> UI[Bevy and bevy_egui]
    GPU --> CORE
    GPU --> ASSET
    GPU --> SHADERS[Nibe, Pecania geometry and workgroup]
```

Arrows in this diagram indicate dependency on a lower layer, not an exact Cargo manifest graph. GPU algorithms use WESL modules and WGPU buffers; they do not require Bevy to define their mathematical or topology contracts. The application owns its scene, camera, physics configuration and render origin. A library should not duplicate functionality already owned by another layer.

## 3. World coordinates and spatial organization

All geometric quantities are in **metres**. X and Z are horizontal; Y is up. Slopes are gradients (rise per metre) or angles when explicitly named. World scale changes landscape dimensions, not the meaning of a metre.

### 3.1 Spatial units

| Unit | Owns | Does not own |
|---|---|---|
| World | Seed, settings, global fields, region graph, budgets and edits | A monolithic mesh or placement grid |
| Region | Biome instance, terrain plan, feature agreements and regional source descriptors | Canonical chunk topology |
| Level-0 chunk | A 64 × 64 m canonical TIN, edge contracts, query index and cache identity | Biome selection or independent random seeds |
| Higher-level chunk | Its own canonical TIN, query index and edge contracts; baseline for finer children | Camera-dependent content or permanent substitution for a finer requested level |
| Placement cell | Stable placement candidate identity and local spacing rules | Mesh or render ownership |
| Specimen | Reusable asset geometry and tagged structure | World position |
| Pecania patch | Connectivity and parallel topology-edit conflict domain | Geographic identity |
| GPU batch / arena | Buffer allocation and dispatch scheduling across chunks | Semantic ownership |
| Bevy positioning cell | Local entity transforms and floating-origin propagation | World generation, noise identity or chunk identity |

The region graph uses a staggered hexagonal site lattice with jittered Voronoi regions. Borders are not stored geometry: a point belongs to the nearest site after a domain warp of the point, which makes every border irregular ([implicit region blending](docs/implicit-region-blending.md)). Region topology and identity come from the unwarped lattice and precede final boundary geometry. Region sizes are configurable. The chunk lattice is regular, world-aligned and independent of the region graph. A chunk may intersect several regions. Its canonical triangulation covers the whole chunk; a smooth region boundary does not require a mesh edge. Roads, riverbanks and other actual breaklines do.

`ChunkKey` identifies a chunk with signed integer X/Z indices and a level. Level 0 is 64 m, level 1 is 128 m, level 2 is 256 m, and so on. The same grid supports loading, placement requests, render hierarchy and far-field products. Candidate lattices and GPU patch sizes are separate.

### 3.2 Numeric representation

| Quantity | Representation |
|---|---|
| CPU world-space position and origins | `DVec2` / `DVec3`, `f64` metres |
| Chunk address | Signed `i64` indices plus level |
| Canonical mesh positions | Chunk-local `f32` metres, Y up |
| Mesh indices | `u32` |
| Noise address in shader | Signed `i32` lattice cell plus `f32` fraction |
| Shared edge, feature and probe identity | Stable discrete keys |
| GPU instance and render coordinates | Local or origin-relative `f32` metres |

A chunk's horizontal origin is its minimum corner, so its level-0 vertex X/Z coordinates are between 0 and 64 m. The origin comes from the chunk key. A stable vertical anchor is included when needed to keep elevation precision within the same error budget. The local frame never changes with the camera.

Subtract large origins before narrowing to `f32`. Do not convert two large world positions to `f32` and then subtract them. At 64 m, the spacing between adjacent `f32` values is about 7.6 micrometres, so the canonical mesh does not use integer millimetres or centimetres. At higher levels and for large vertical ranges, the local frame and numeric profile must still meet the level-specific accuracy budget. Coordinate precision is not the same as geometric predicate accuracy: topology uses robust predicates, and identities and particular discrete decisions use integers where exactness is required. Discrete placement decisions have their own numerical requirements; changing the mesh representation does not change those requirements.

### 3.3 Bevy and floating origins

The shared coordinate bridge in `procgena_core_bevy` converts Procgena world coordinates into host-scene coordinates. It supports ordinary Bevy transforms and an optional [big_space](https://github.com/aevyrie/big_space) adapter for large worlds. The engine-independent crates and Pecania have no `big_space` dependency.

A `big_space` cell can align with the 64 m chunk lattice or use a larger power-of-two multiple. Its grid origin, cell centring and vertical cell conventions are handled by the bridge; its cell index is not automatically a `ChunkKey`. The host application owns grid roots, render origin and physics integration.

The camera's position in terrain world space is reconstructed through this bridge before selecting chunks. Rendering and GPU culling use origin-relative transforms, including custom instance buffers, indirect draws, shadows and picking. Physics uses compatible local scene coordinates and a synchronized rebase policy.

**Rebasing is not regeneration.** An origin shift changes scene transforms and view-dependent constants, not world coordinates, procedural seeds, H* evaluation, canonical vertices, placement addresses, caches or edits.

## 4. The World and regional planning

The World owns its seed, sea level, region graph configuration, broad elevation field E, selector fields, Biome catalogue, pins and the sizes of its specimen pools. Each region receives exactly one Biome instance. Neighbouring regions can use the same Biome recipe but have distinct regional identities, so their copies stand in different places.

### 4.1 Scale and biome selection

World scale is a horizontal/vertical pair that stretches generated landscape wavelengths and heights. Asset dimensions, player scale, road and river widths, chunk sizes, mask resolutions and LOD distances remain physical metres. World classes combine scale with region size and intended biome extent. Large continuous forests comprise many neighbouring regions of the same Biome type rather than one oversized region.

Biome selection uses the World seed, upstream geographical fields (such as elevation, ruggedness and moisture), candidate suitability, prevalence and neighbour preferences. Local probabilistic selection and bounded synchronous neighbourhood updates allow broad coherent areas without a global solver. Affinities are soft preferences, not hard constraints. Authored pins fix assignments; elevation changes are separate explicit inputs. The iteration count and all random streams are content settings, never functions of exploration order. World recipes can use ordered first-match rules or a versioned weighted selector.

The selector reads the canonical **unwarped** region topology, not terrain heights or the warped borders. Selection precedes final boundary geometry. The same region ID and neighbour graph survive changes in the boundary's shape. Weighted Worlds keep their region sites near enough to the lattice that every region touches exactly its six lattice neighbours before the warp. Position queries, point pins included, use the ground's warped lookup: the region whose site is nearest the warped point. Near a border, the cover there can belong to a neighbour (§4.2). The lookup reads no Biome, so a pin never depends on the Biomes it helps choose. A strong warp may fold regions into separate patches, but only regions that were neighbours before the warp share a border. A region a little further off can still have a share of the blend near a corner.

### 4.2 WorldTerrain and seams

`WorldTerrain` turns region definitions into coherent land. It obtains `TerrainOptions` through a source supplied by the World, without knowing Biomes, and describes the regions, their borders and their settings; the GPU samples the blended ground from that description. The signed `base.elevation` in each Terrain recipe is part of its local relief above E. It participates in border blending and leaves the shared elevation field, selector inputs and sea level unchanged. Any regional plan reads neighbouring resolved settings, not neighbouring completed plans. Planning remains analytic or bounded per region, with no world-wide simulation or mutable exploration frontier.

There are three independent continuity problems: geographical region geometry, geometric terrain continuity, and ecological cover continuity. The World owns the first, WorldTerrain the second, and Biomes the third. All three are worked out per point from the region sites, with no stored border geometry and nothing agreed between regions ([implicit region blending](docs/implicit-region-blending.md)):

| Owner | Owns | Reads |
|---|---|---|
| World | Region geometry: sites, the domain warp, per point the owner and the distance to the border between each pair of nearby regions, and the cover map | World seed, region graph settings |
| WorldTerrain | Height blending, with each Terrain recipe's blend width | The World's border distances, resolved Terrain recipes |
| Biome | Cover blending, with each Biome recipe's reach and patch size | The World's cover map, Biome recipes |

The ground and the cover have separate borders between the same regions. The ground blends smoothly from the World's border distances. The cover follows the **cover map**, a grid grown from the region graph, whose borders wander far more and keep every region in one connected piece. Near a border, some cover therefore grows on its neighbour's kind of ground. A region holds no settings; the width belongs to the recipe in it, and says how far that recipe reaches into its neighbours. Widths are capped at half the lattice spacing, which bounds the search for the regions near a point. Every border is irregular. The lookup is symmetric and deterministic, and never makes Biome selection depend on the warped borders.

Height is blended per point from the recipes of the regions with weight there. Every Terrain seed comes from the World seed; a recipe has no seed of its own inside a World. Each distinct recipe is evaluated once and the heights are averaged by weight, with no correction for the relief that averaging loses. Neighbours with equal settings blend to exactly their shared relief, with no extra work. The ground is one function everywhere, so heights agree across regions, chunks and levels by construction. Analytic gradients of the source remain useful for building the terrain, not as the authoritative runtime slope.

Cover belongs to one region at each point, and it mixes in patches rather than as an average. A region takes a spot if the cover map shows that region a short way off, up to its Biome's reach, in a direction that stays much the same over a patch. So its edge breaks up into patches that reach into its neighbours, and crossing into another Biome shows no line. The cover map depends on the region graph and the World seed alone, so every request reads the same borders. Ecotope cover still differs between instances of the same Biome recipe because placement draws include the region's identity. Coverage, spacing and exclusion stay coherent across regions, with bounded dependencies on neighbouring cover. Region planning does not need to realize every chunk or generate vegetation.

Road and river crossing offers and agreements remain independently necessary. They establish shared ports and semantic connections; they do not force region borders to become TIN edges. They are parked until roads and rivers are planned on the blended ground ([TF](ROADMAP.md#tf-terrain-features-as-proper-features)).

See [implicit region blending](docs/implicit-region-blending.md) and the [world selection design](docs/procgena-world-generation-plan.md).

## 5. Terrain: from procedural target to canonical ground

Terrain is a reusable definition in its own right. Several Biome recipes can share the same Terrain recipe. Terrain can be generated, queried and visualized without any vegetation or Biome cover; an empty Biome is valid.

### 5.1 Terrain pipeline

```mermaid
flowchart TD
    A[World elevation E and regional relief]
    A --> B[Implicit region blending]
    B --> C[Hydrology and river / lake plans]
    C --> D[Pre-construction surface for road planning]
    D --> E[Road routes, alignments and cross-sections]
    C --> F[Resolve feature intersections and edits]
    E --> F
    B --> F
    T[Earlier tags and measures] --> G[Plan eligible features at this level]
    G --> F
    F --> H[GPU H*: target for requested level]
    F --> S[Level-specific features and shared edge constraints]
    H --> M[Pecania: inherit and refine parent TIN]
    S --> M
    M --> V[Validate and commit canonical level]
    V -->|Baseline for finer child| M
    M --> P[Provisional render snapshots]
    V --> Q[Spatial queries and collision]
    V --> L[Derived rendering geometry]
    V --> K[Classify realized terrain with neighbour heights]
    K --> N[Context and measures for finer feature plans]
    K --> COV[Ecotope coverage, placement and materials]
    Q --> COV
```

The source surface H* combines the world elevation field, procedural relief blended between regions, terrain features, watercourse carving, roads, earthworks and terrain edits. Its evaluation is parameterized by the requested chunk level and that level’s active features. It is reconstructible from deterministic inputs and semantic feature plans. It exists to **construct** ground; runtime ground-dependent decisions read the committed canonical TIN instead.

Roads and hydrology are upstream semantic systems. Road routing uses pre-construction ground (a source field, temporary raster or preliminary mesh), not the final road-carved mesh that it is responsible for creating. A road network owns its route identities, horizontal/vertical alignment, widths, cross-sections, crossing semantics and engineered breaklines. At a water crossing it supplies linked bank nodes and points of interest; a later structure pass can construct a bridge. The road itself does not fill the river channel. Rivers and lakes own their channels and water levels. The triangulator realizes this geometry; it does not decide which roads or rivers exist.

A single-valued terrain surface describes `y = H(x,z)`. Bridges, tunnels, overhangs and other genuinely multi-valued geometry are separate structures; for example, a bridge deck does not replace the riverbed below it. Water surfaces are likewise separate from the ground mesh.

### 5.2 Terrain features and scale

A terrain feature is a planned, identifiable, spatially bounded contribution to the land. Its interface exposes semantic identity, spatial bounds, feature lines and breaklines, a carve/evaluation function, crossings and ports, and vector keep-off geometry. Feature composition and intersection rules precede triangulation. New feature kinds such as stamps, cliffs and gullies use this contract rather than becoming special cases in the terrain sampler.

A feature declares its **planning stage**, including the level, earlier classifications and measurement scales it needs. A generator can filter candidate sites by tags, use measures to shape a feature and emit provenance for later consumers. Plan a feature once under a stable spatial key. Finer levels realize that plan without repeating its eligibility decision or applying the same cut twice. A plan must precede every level that consumes its carve or edges.

Every feature declares an **edge level** (the coarsest chunk level retaining its explicit constraints) and a **carve level** (the coarsest level sampling its effect on elevation). These replace a separate Rough/Mid/Fine feature tier. Representative defaults are:

| Feature | Edge level | Carve level |
|---|---:|---|
| Road | 1 | 2 |
| River or pond | 2 | All levels |

A road need not distort the far landscape when its width is sub-resolution; a river valley can still shape a distant mountain. Keep-off and setback rules read semantic feature vectors at every placement level, even if the corresponding terrain mesh has no road or bank edge. Features may supply separate water or volumetric geometry; the heightfield TIN remains the normal ground representation.

### 5.3 The canonical TIN hierarchy

The canonical terrain is a constrained, adaptive **triangulated irregular network** (TIN). Each triangle defines an affine elevation function over X/Z. A canonical chunk contains vertices in its local metre frame, triangle indices, feature and boundary constraints, validation metadata and a spatial query index.

The TIN allocates triangles where the surface needs them. A steep planar hillside can be represented with large triangles. Curved terrain, narrow channels, road shoulders and sharp breaklines require finer representation. Accuracy is a geometric error criterion, not a globally fixed vertex spacing.

Every level has its own canonical chunks. Level `L` covers `64 × 2^L` metres per side. The reference probe spacing, base height tolerance and maximum edge length scale by `2^L`; adaptive probing can use fewer samples or refine further for features and error requirements. The base tolerance is a World content setting, not a graphics-quality parameter.

| Level | Chunk width | Reference probe spacing | Height tolerance (base ε) |
|---:|---:|---:|---:|
| 0 | 64 m | 1 m | ε |
| 1 | 128 m | 2 m | 2ε |
| 2 | 256 m | 4 m | 4ε |
| 3 | 512 m | 8 m | 8ε |
| 4 | 1,024 m | 16 m | 16ε |

Each chunk has four shared edge contracts at its own level, independent of which neighbour requests them. Contracts specify ordered positions, elevations, feature intersections and agreed boundary shading information. Both neighbours consume the same samples; interior refinement cannot independently split a locked edge. Region borders only become constraints where an actual geometric or feature requirement exists. Same-level seams are exact; parent and child edges need not have identical tessellation. Cross-level display joins are a presentation problem, not an additional constraint on canonical geometry.

### 5.4 H* evaluation in WESL

The CPU prepares immutable regional and chunk sampling descriptors. The GPU evaluates H* using WESL modules for noise, relief, elevation, region blending and feature carving. The WESL evaluation is the only H*. The CPU height evaluation in `procgena_terrain` is deprecated and will be removed ([TR](ROADMAP.md#tr-retire-the-cpu-terrain-height)): new terrain work targets the GPU only, and is not checked against the CPU. Feature indexes and local geometry identify the relevant contributors to each sample without scanning an entire world.

Gradient noise already has a natural split representation: an integer lattice cell and a fractional coordinate. For rotated and scaled noise octaves, the CPU evaluates the global chunk origin in octave space with `f64` and splits it into an integer cell and fraction. The GPU applies the octave transform to the sample's local displacement, adds the fraction and normalizes any cell carry.

```text
q = A * (origin + local)
  = (integer_cell + fraction) + A * local
```

Here `A` is the octave's rotation and frequency transform. The lattice address is `i32`; the fractional part and local transform arithmetic use `f32`. The existing PCG3D-style hash semantics include the signed cell address, including negative cells. No independent seed is assigned to a chunk.

The supported extent, octave frequencies, halos and local transformed displacement are checked explicitly. A valid integer cell address alone does not guarantee sufficient fractional precision. Sampling descriptors may use smaller origin blocks for high-frequency noise or larger tiles. Shared edge samples come from a common canonical owner rather than independently rounded chunk calculations.

### 5.5 Progressive adaptive construction with Pecania

Pecania is the dynamic GPU mesh engine. Its job is connectivity and topology, not terrain policy. Procgena supplies the height sampler, candidate probes, tolerances, feature constraints, chunk descriptors and boundary rules. Pecania supplies insertion, edge splitting, constrained legalization, conflict arbitration, allocation, patch maintenance and compaction.

Pecania follows the RXMesh patch-and-cavity model for parallel dynamic topology. The terrain algorithm is hierarchical in two senses: it progressively refines a single chunk to its target tolerance, and it uses each completed coarser level as the baseline for the next finer one. It does not independently restart triangulation at every level.

```mermaid
flowchart TD
    A[Deterministic coarse seed] --> B[Commit canonical parent]
    B --> C[Partition parent geometry into requested child chunks]
    C --> D[Reframe vertices and impose child edge contracts]
    D --> E[Apply newly active feature constraints and resample changed heights]
    E --> F[Score dirty faces against level-specific GPU H*]
    F --> G{Criteria met?}
    G -->|No| H[Select stable nonconflicting cavities]
    H --> I[Insert or split, legalize and update adjacency]
    I --> F
    G -->|Yes| J[Validate and commit canonical child]
    J -->|Next finer level| C
```

The parent supplies reusable geometry, probes, connectivity information and error history. At subdivision, triangles crossing new chunk boundaries are clipped or retriangulated; child edge contracts and newly active feature lines take precedence. Inherited samples are reusable only when their probe identity and source/feature dependencies match. If a finer level introduces carving that was absent from the parent, affected heights and error estimates are recomputed. A finer chunk can remove unnecessary inherited vertices or legalize edges as well as insert them: the parent is a baseline, not an immutable vertex set.

Canonical construction specifies a deterministic seed/ancestor policy and refinement schedule. A chunk requested directly reconstructs the same prescribed ancestry as one reached progressively through a camera's traversal. The seed extent and bounded ancestor policy are part of the canonical profile, not an arbitrary choice of whichever cached mesh happens to exist. A committed parent is immutable while its children refine. Scheduling and eviction do not change the committed result.

Each pass evaluates residuals at deterministic, hierarchically addressed probes, chooses violations, inserts points in non-conflicting cavities, legalizes unconstrained edges in the horizontal plane and rescans affected faces. Unchanged faces retain their error information when it is valid for the same level and source revision. GPU H* samples are cached by probe identity and source revision. The GPU retains work between dispatches and across frames; the renderer and queries read only safely published buffers.

Height error, slope/normal error, maximum edge length and feature fidelity are distinct criteria. Probe spacing and source bandwidth determine what variation can be missed. Where available, conservative derivative or curvature bounds certify regions without exhaustive sampling. Sparse probes alone are not proof of continuous error; the profile states the tested or certified accuracy and reports unresolved criteria. A centimetre-scale height target does not require centimetre-spaced vertices everywhere.

The mesh arena holds many chunks in persistent GPU buffers. Work is batched across chunks as well as within topology patches. Compute passes separate conflict selection, reservation, topology changes, legalization and scoring so the renderer and queries never read partially modified connectivity. Deterministic work limits, resource caps and validation protect against invalid or non-converging refinement.

The canonical profile defines the stopping criteria and deterministic decision rules. An intermediate mesh may be displayed as soon as it is valid for rendering, but it does not become authoritative until validation passes. Production terrain generation runs exclusively on the GPU, including in headless hosts. The CPU prepares descriptors and retains an independent reference for conformance tests. On incompatible devices, load compatible committed data or report unavailable ground. Qualification covers floating-point decisions, robust predicates and seam agreement, using exact arithmetic selectively where needed.

The [GPU terrain API](terrain/crates/procgena_terrain_gpu/README.md) separates sampling, construction and publication. The host supplies a device, an encoder and a revision. Failed attempts leave committed draw arguments and geometry intact. A preview profile may build a level independently to inspect a source or a triangulation. Persistent worlds require prescribed ancestry and a qualified profile.

### 5.6 Queries and ground authority

The canonical hierarchy is the only realized ground authority. Different consumers deliberately select different levels; they never silently change levels based on cache availability.

- An Ecotope placement layer has a fixed **placement level**. Candidate spots, eligibility, footing tests and placement slope read the canonical TIN at that level, independent of the camera.
- A displayed copy takes its visual rest height from the committed TIN currently drawn beneath it. It re-rests when the drawn level changes, without changing its placement identity, horizontal location or specimen. Physics and gameplay requiring fine ground use level 0, regardless of the displayed terrain level. Render rest height is not a persistent placement attribute.
- Terrain labels and measures combine the requested canonical level’s local shape, explicitly selected coarser context and feature provenance. Ecological gradients use metric neighbourhoods or smoothed TIN normals, not raw face gradients. Hard breaklines remain meaningful. Physical collision reads actual faces.
- Ground-dependent masks read canonical measures; feature keep-off and crossing queries read the feature vectors. H* is the construction target, not an alternative runtime ground surface.

`Ground` is the small engine-independent interface shared with Ecotope placement and other consumers. It accepts world X/Z positions in `DVec2` and returns a height and gradient; `sample` combines the two. `FlatGround`, closures and `HeightGrid` support standalone previews. Placement reads flat ground, height grids and `MaskLayer` masks on the GPU. If either the ground or the mask is a closure, or too large or fine for the device, the host is asked for it spot by spot. In a World, a ground provider binds a canonical level or an explicitly defined query policy before answering. The classification level used by Biome-wide and Ecotope coverage rules is explicit and camera-independent; the exact policy is not prescribed here.

Locate a containing triangle through a per-chunk index and evaluate barycentric height. Queries at boundaries have deterministic ownership. TIN-derived shading normals, with agreed shared edge data, do not require reevaluating H* at rendering time.

GPU consumers batch by chunk and keep mesh/index data resident. CPU consumers use a committed cache or bulk asynchronous transfer. An unbuilt required level triggers realization or explicit unavailability. Neither H* nor an unfinished snapshot may answer queries on committed ground.

### 5.7 Progressive terrain classification

[Progressive terrain classification](docs/progressive-terrain-classification.md) is part of generation. By default, classify each required level once after committing geometry. A parent supplies both a mesh to refine and a classification that can drive finer features. For example, L2 valley walls can select L1 gully sites. L0 retains those paths and measures the resulting incisions.

Classification uses a versioned internal profile shared by all terrain recipes. Studio filters only what it displays. Any future customization belongs at World scope, with the resolved profile included in classification identity. A geometric basin means a hollow with substantial concavity on both axes. It implies neither a closed drainage boundary nor a lake.

Generators read only earlier immutable stages. When newly introduced relief must guide features at the same level, an explicit intermediate classification may read a pre-feature construction field. It is private to construction. Realized labels use the committed TIN and semantic inputs. Shared measurement rules specify physical distances and a numeric profile. Missing inputs leave a dependent product unavailable.

Each face carries multiple tags. Its centroid samples compact XZ context grids from declared source levels, so flips and clipping need no face ancestry. Local shape and exposed feature provenance remain distinguishable from inherited context. A flat ledge can be part of a cliff without being steep. Point queries sample their own position. A dominant `Landform` supports single-colour maps. Exact exclusions read feature vectors.

GPU classification reuses triangle heights on a regular lattice, shares bounded stencils across rules and uses packed masks to skip ineligible work. Geometry can supply neighbouring stencils before its own tags are ready. A classification reads same-level geometry across seams and earlier classifications only. Consumers require matching revisions. The internal context grid is independent of ground textures.

## 6. Biomes, Ecotopes and cover

### 6.1 Biome

A Biome binds a Terrain definition to a set of Ecotopes and the rules that select them. It describes climate and character, not merely a polygon or a material. A Terrain recipe can be reused by different Biomes: the same mountain terrain may support alpine meadow or alpine forest.

The Biome evaluates canonical tags, flags and measures at explicit, camera-independent scales. Ordered rules combine landscape context, local shape and feature provenance into Ecotope weights. Noise and coverage geometry soften or shape boundaries, for example meadows breaking up a forest or a narrow fringe following a stream. The region's Biome identity and upstream climate fields remain separate semantic inputs.

Rules can overlap inside a region. Each matching rule multiplies its weight by the local share and any outer mask. Hard terrain exclusions still apply. Where Biomes meet, the cover blend of §4.2 gives each Biome its own patches, and a Biome's rules apply only inside its patches, before tag filtering. Every Biome with patches in an area feeds one placement pass, even when two of them use the same recipe.

### 6.2 Ecotope

An Ecotope represents one ecological cover character: a pine forest floor, a bog, a meadow. It is the unit of reusable cover content. The Biome determines where the Ecotope applies; the Ecotope determines which assets occur there, how they are distributed and how they interact. It also owns the ground texture beneath them ([§9](#9-ground-materials-and-surface-appearance)), which does not depend on where individual assets are placed.

Scatters are not independent content types or a compositional level. An `.ecotope.yml` definition contains keyed **layers**, each with keyed **entries**. A layer selects one of the built-in placement algorithms and owns its priority, clearance and layer-wide settings. Entries select assets and own their placement parameters: density, spacing, slope limits, size ranges, patches and clustering. An entry references an asset recipe or inline options. Asset generators receive options and a seed, never the recipe key or placement settings. For example, stand density and spacing belong to the entry rather than to a tree recipe.

| Algorithm | Purpose |
|---|---|
| `points` | World-anchored candidate lattice, density ranks, exact exclusion, slope and footing, bounded spacing and optional clusters. A layer can mix trees, stones, logs, mushrooms and other asset kinds on the same lattice. |
| `cover` | Density-field placement for plants drawn where they are placed; no hard footprints are emitted. |

The algorithm set is closed. Adding a new placement algorithm is a change to Procgena; adding a new asset is an extension through an entry. Custom assets may be supplied as a mesh or a generator returning a specimen. There is no public plug-in slot for an arbitrary Scatter algorithm. Exact settings and API type names belong to the layer design.

```yaml
name: Pine forest floor
ecotope:
  default_seed: 11
  layers:
    canopy:
      algorithm: points
      priority: 900
      clearance: 0.6
      entries:
        pines: { tree: pine_large, density: 0.018, spacing: 6.0 }
        rocks: { stone: lichen_boulder, density: 0.006, spacing: 5.0 }
    undergrowth:
      algorithm: cover
      priority: 150
      entries:
        floor: { plant: fern, density: 0.5, max_slope: 40.0 }
```

This illustrative recipe uses the layer/entry structure; parameter values are examples, not global defaults. The complete content contract is in [Ecotope layers](docs/decisions/ecotope-layers.md).

```mermaid
flowchart TD
    B[Biome: Ecotope coverage] --> E[Ecotope definition]
    G[Canonical ground at placement levels] --> E
    E --> P[Higher priority points layer]
    P -->|Exact footprints and density masks| Q[Lower priority points or cover layer]
    E --> Q
    A[Shared asset definitions and specimen pools] --> P
    A --> Q
    P --> C[Placed copies]
    Q --> C
    C --> D[Drawing, queries and interaction]
```

### 6.3 Placement contracts

Placement consumes canonical ground at the layer's designated level, coverage, seed, spatial requests and edits. It produces copies and bounded exclusion/influence products. Layers use one World-wide priority scale; ties across Ecotopes use stable address prefixes, not load order. Higher layers mask lower layers, including across Ecotope and region boundaries. Solid layers that share a priority, such as one Ecotope's layer in several regions, are placed against the higher priorities alone and then settled in one step: a copy gives way if it overlaps any copy of a layer with an earlier prefix, even one that gives way itself. The margin a request needs therefore grows with the number of distinct priorities and never with the number of regions. Duplicate priorities within an Ecotope are invalid. Long soft influence can come from density fields rather than forcing distant copies to be realized.

A mixed `points` layer uses a world lattice with a fixed cell width in metres. Each cell has at most one candidate. Total density times cell area sets the occupancy probability, multiplied by the local coverage. An independent draw selects an entry in canonical key order with probability proportional to its density. Per-entry streams control patches, scale and yaw. The layer has one explicit placement level shared by all its entries. Exact disc exclusion, slope and footing checks and bounded spacing then determine which candidates survive. The odd-round `K_d` spacing rule (five rounds by default) bounds the dependency reach; it is not an unbounded greedy global process. Placement coordinates are fixed point, and ranks and thresholds are compared as integers, independently of the float-metre mesh representation. Ground, patches and coverage are worked out from origins fixed to the World, never from the request's own, so a candidate gets the same bits from every request and in every neighbour's halo. Hard exclusions are distinct from sampled soft masks.

Requests include the required spacing, displacement and footprint margins. A layer can reuse neighbouring finished results from higher-priority layers. Placement built alone must agree with placement built in a larger neighbourhood. Camera, culling, draw order and quality do not determine candidate survival. Quality may limit which areas are realized, not what a realized area contains. An entry asks for a number of variants; the World sizes the pool that entries share ([Specimen pools](#82-specimen-pools)). Renderers use the slot chosen during placement. Whether higher layers may attract later copies is still open.

## 7. Assets, specimens and modifiers

An Asset generator owns its options, geometry construction, materials, tagged parts, structural representation, canonical game detail and derived detail. It has no knowledge of where a particular copy stands in the World. Its seed determines the specimen's shape; its copy record determines placement and per-copy variation.

| Asset family | Responsibility |
|---|---|
| [Texture](texture/README.md) | Named procedural material maps shared by surface and foliage slots |
| [Flora](flora/README.md) | TreeGen trees, shrubs and individual plants with tagged skeletons, placed by point layers |
| Plant | Grass, foliage and small plant geometry or patches |
| Stone | Rock forms, materials and surface geometry |
| Deadwood | Logs, branches, sticks and related pieces |
| Mushroom | Whole growth, including clusters and fairy-ring layouts |
| Fruit / flower | Attached clusters, with their own specimen geometry and detail |
| Produce | Single fruits and vegetables resting on the ground, whole or cut, with painted skin and flesh |

Flora uses a versioned recipe and a seed. Studio and Bevy submit scalar controls to the same GPU growth and material passes. Those passes build the plant structure, detailed and reduced geometry, projected cutouts, surface maps and mip levels. The Rust growth reference is a conformance fixture. Explicit queries read the GPU product. Dense ground cover uses the Plant generator and the cover placement algorithm at every distance.

A mushroom fairy ring is one asset-defined growth: members are structural parts of that copy, although each member can settle against the ground. A group of independently placed assets is distinct from the structural parts of a single specimen.

**Modifiers** operate on a tagged host surface rather than acting as standalone ground copies. Clump produces snow, moss, mud or litter over selected parts of a tree, stone or other specimen. Flora's [vines](docs/hanging-plants.md) climb a host or hang from it. A `TagFilter` selects eligible surfaces. The modifier's own inputs and cache are distinct from the host specimen's identity.

**Attached assets** are a different relationship. A tree places fruit or flowers as part of its own generated structure. The host chooses attached slots and transforms per host specimen. An attachment has its own asset options, specimen pool and LOD, but is placed by its host rather than by Ecotope ground placement. Its definition contributes to the host's content; its address is the host copy's address followed by a structural part path. When the host becomes an impostor, its attached appearance is included in the bake.

`procgena_specimen` is the exchange format for this geometry and structure. It lets generators, modifiers, exporters, collision builders and renderers share tagged data without knowing one another's implementation.

## 8. Determinism, seeds and identities

A world is a deterministic function of its seed, versioned definitions, relevant inputs and ordered edits. Request order, eviction, camera movement, execution schedule and GPU allocation do not define content. A numerical profile specifies the required repeatability of canonical computations and artifact encoding. Same-platform bitwise reproducibility is the baseline; cross-platform bitwise identity requires a qualified common arithmetic contract.

### 8.1 One base seed

Every seed comes from one **base seed**, a number the user sets for a project. There are two levels: the base seed, and the seeds of individual assets and Worlds made from it. Biomes, Ecotopes, layers and entries have no seeds of their own inside a World.

```text
base seed B
  root of a role:           pcg2(salt(role key), B)
  specimen seed of slot k:  pcg2(root of "core.specimen.seed", k)
  sprig seed s:             pcg2(root of "core.sprig.seed", s)
  World seed W:             pcg2(root of "core.world.seed", own seed)
    draws at a place:       hash of W, a role key and the World cell or region
    placement draws:        hash of W, a role key, the region, Ecotope and layer
                            (and the entry, once one is chosen), and the cell
```

`pcg` never maps two numbers to one, so two base seeds never give the same World seed for one own seed, the same specimen seed for one slot, or the same seed for one sprig. A generator may still use less than the whole seed: Flora shortens a specimen seed to six digits, so two base seeds can sometimes give one slot the same trunk and branches.

A project keeps its base seed in `procgena.yml`. Where nobody has set one, it is `DEFAULT_BASE_SEED`, 0, which is a seed like any other. Library callers pass it in; nothing reads it from a global. It is never part of a recipe file or an options hash.

A World recipe has its own `seed`, which tells the Worlds of one base seed apart. They share their specimens and differ in land and placement. World relief, Biome selection and other shared source fields hash the World seed with World coordinates, so neighbours reconstruct the same fields. Regional decisions and placement also hash the region's identity, so neighbouring regions with one Ecotope don't place on the same spots.

An asset shown on its own grows straight from its recipe's `default_seed`, which stands in for a specimen seed and never for the base seed. Its sprigs, and any pools it draws from, still use the base seed. An Ecotope or Biome placed on its own uses its `default_seed` as the World seed. Terrain recipes have no seed of their own, and Studio previews one inside a fixed preview World seed, so the preview runs the same noise path as a real World.

Seed roles are stable dotted code keys such as `terrain.relief.hills`. Data children use `ChildKey`, not list positions or display names. Inserting an unrelated definition or reordering a list must not move the copies of existing children. Renaming a frozen key means removal and addition; changing a display name is harmless. Key and salt uniqueness are validated. Recipe references are values, not identity: renaming a recipe does not reseed its references. Swapping an asset at a fixed entry key preserves the keyed placement streams, although changed geometry or eligibility may affect footing or exclusion. No key falls back to a referenced recipe name.

### 8.2 Specimen pools

An options hash represents asset options independently of seed or render LOD. A `PoolId` combines the generator kind and options hash. A `SpecimenId` identifies a base seed, pool and slot. The specimen seed follows from the base seed and slot alone, so slot k has the same seed in every pool, an edit to a recipe keeps its variants' seeds, and a specimen grown, baked or stored once serves every World of that base seed.

Entries with the same asset settings share one pool, wherever in the World they are. Each entry asks for a number of `variants`, from 1 to 32, and the pool holds the largest number that any entry of the World's definitions asks for. Every entry then draws from the whole pool. The sizes are worked out from all of the World's definitions before anything is placed, never from what has been loaded so far. Rendezvous hashing chooses a slot from the copy's stable key, so changing the number of variants moves only the copies that must move. The number is content, not graphics quality. It changes which specimen a copy uses, not where the copy stands. Per-copy scale, rotation, tint and wind phase add variation without generating more meshes.

Trees and shrubs are built from a small set of **sprigs**, models of a twig with its leaves or flowers. Their seeds come from the base seed and never from the specimen's, so all variants of one recipe have the same sprigs, byte for byte, and can share one stored set. The specimen's seed decides which sprig each shoot gets, and its turn, size and tint. Any cache key that covers sprigs or leaf pictures includes the base seed.

A custom generator includes a stable kind and version in its identity. An options change creates a new pool; avoid multiplying pools merely to vary per-copy presentation. Attached assets have their own pools too.

### 8.3 Stable copy and part addresses

A copy address identifies a placed occurrence as `(region, ecotope, layer, cell, index)`. Ecotope and layer use stable key salts; the cell and index name a candidate within the world lattice. The winning entry is resolved from the address and is not part of it. The address distinguishes different occurrences even when they use the same specimen. A part address adds a bounded structural path with steps pinned to the corresponding `SpecimenId`. These addresses are independent of current render LOD, entity allocation and chunk residency.

A runtime draw handle is different: it locates a copy in a loaded render buffer. It can change whenever buffers are compacted or streamed and is never saved. Picking, promotion and edits translate between draw handles and stable addresses.

### 8.4 Canonical numeric contracts

Float metres are the mesh representation, but ordinary floating-point comparisons are not sufficient for all topology decisions. The canonical terrain profile defines robust orientation/incircle predicates, degeneracy and tie rules, stable candidate priorities, conflict winners, finite coordinate encoding, normalized signed zero and serialization order. Allocation handles are not canonical identities. A parallel edit schedule cannot let whichever atomic operation happens first decide authoritative content.

The CPU and GPU either implement the same qualified profile or are explicitly distinct versioned profiles. A world pins its canonical profile; changing devices cannot silently change its ground. Provisional rendering is free to use approximate computations within its visual error policy. The same principle applies to asset and placement CPU/GPU parity, where exact discrete identity and geometric accuracy are separate requirements.

## 9. Ground materials and surface appearance

Each Ecotope owns its ground texture: a pine forest floor brings its needles and soil, and a bog brings its mud. Terrain describes what the land is, the Biome's rules decide from terrain tags which Ecotopes cover each point, and the Ecotopes there define what the surface is made of. The ground reads Ecotope coverage, never individual placed assets. Changing a texture does not retriangulate a chunk or move its vegetation; felling a tree does not repaint the authoritative ground.

| Responsibility | Owner |
|---|---|
| Height, normals, terrain tags and feature measures | Terrain |
| Rules mapping terrain tags to Ecotopes | Biome |
| Ground texture, asset distribution, exclusion and cover influence | Ecotope |
| Texture sampling, blending and view-dependent shading | GPU renderer |

For example, the cliffs of an alpine Biome may use an Ecotope of bare grey rock, while the cliffs of a desert Biome use one of sandstone. Textures are shared resources that any Ecotope can use; terrain geometry is not responsible for choosing them. What the ground looks like where no Ecotope grows is still to be decided ([phayes/procgena#42](https://github.com/phayes/procgena/issues/42)).

Where Ecotopes or Biomes meet, the ground blends their textures by the same coverage weights that place their cover, so ground and plants change together. World-space noise can break up the blend, but slope, height and aspect do not choose a texture on their own: they act only through terrain tags. Dense weight textures per terrain chunk are not the default.

Coverage uses a fixed canonical classification policy. Physical measurement scales are explicit, so a tag measured over 10 m need not mean the same thing as one measured over 200 m. The precise level for Biome-wide coverage classification remains a subsystem policy; it cannot follow the current camera selection. A CPU query of the ground's texture uses the same coverage at an explicit canonical level, not rendered colours.

Far-field vegetation is a separate **cover rendering product**. Tile impostors and canopy overlays represent vegetation at long range; an extreme-distance colour overlay can derive from Ecotope coverage without generating every tree. It is visual cover, not part of an Ecotope's ground texture and not a placement input. This keeps the ground independent of asset realization while maintaining forested horizons.

See [phayes/procgena#42](https://github.com/phayes/procgena/issues/42).

## 10. Streaming, loading and scheduling

A world is addressed on demand, not generated into a single in-memory scene. Cameras, gameplay areas, editors, exporters and explicit queries submit requests. Each request names the spatial area and products it needs. The loader merges compatible requests, expands their dependencies and prioritizes work under time and memory budgets.

### 10.1 Four stages of realization

```mermaid
flowchart LR
    A[Plan regions and features] --> B[Realize canonical ground]
    B --> C[Place required cover]
    B --> D[Prepare terrain display]
    C --> E[Build / reuse specimens and draw copies]
    B --> P[Ecotope ground textures]
    C --> F[Bake far-field cover tiles]
    D --> G[Render scene]
    E --> G
    F --> G
    P --> G
```

1. **Plan.** Resolve regional terrain, feature and Biome inputs and shared boundary agreements. Plans are cached by their actual generation dependencies.
2. **Realize ground.** For each required level, resolve features from earlier stages, construct and commit geometry, then publish the requested classifications. Include ancestor grids and geometry margins even for off-screen queries.
3. **Place.** Evaluate Ecotope definitions over the canonical ground and required margins. Reuse specimen slots and completed placement products. Realize the cover required by drawing, simulation, queries and other placement dependencies.
4. **Draw.** Select render LODs, schedule GPU work, instance meshes and impostors, paint materials and create physics or interaction proxies as requested.

These stages do not all have the same lifetime. A region plan may be needed long before any terrain chunk is visible. Canonical terrain can remain cached while its render mesh is evicted. A placement cache can outlive its instance buffer. A shared specimen may serve copies spread across many regions.

The scheduler accounts for authoritative dependencies as well as visible urgency. For example, a far tree query needs the canonical chunk under the tree and the relevant exclusion margins, even when the renderer draws only an inexpensive parent terrain tile. Authoritative work cannot starve behind view-dependent refinement.

### 10.2 Terrain streaming and progressive refinement

The terrain streamer selects draw chunks by projected size with hysteresis. The set of required canonical chunks is the union of those drawn, those within the build radius for their level, and explicit simulation/query requests, including required ancestry and dependency margins. Parent and child TINs may be resident simultaneously. Build radii and draw distances scale with graphics quality; canonical tolerances and placement levels do not.

| Level | Width | Example placement users | Example build radius |
|---:|---:|---|---:|
| 0 | 64 m | Grass, mushrooms, sticks, small stones; collision | 150 m |
| 1 | 128 m | Logs and boulders | 500 m |
| 2 | 256 m | Bushes and small trees | 1.5 km |
| 3 | 512 m | Large trees | 4 km |
| 4+ | 1,024 m+ | No default placement layer | On demand, including classification dependencies |

These are tuning defaults from the terrain LOD design, not invariants. A placement layer's range is bounded by its level's build radius, accounting for dependent layers. Beyond the individual-cover range, far-field cover products represent the vegetation.

The first committed coarse chunks cover the view while finer children are constructed by progressive Pecania passes. Within each level, safe intermediate snapshots can serve provisional previews but cannot satisfy canonical queries or replace a committed drawn level with persistent copies resting on it. A committed parent is a valid canonical product in its own right, not a cheap imitation of its children. Drawn chunks tile without overlap: replace a parent only when all four child areas can be drawn (possibly through their own descendants). Once the requested children are drawable, there is no permanent promotion of a parent in their place. When a world revision changes, publish coherent new coverage rather than mixing old and new ground across a seam.

Shared edge contracts guarantee same-level continuity. Draw-time skirts cover cross-level differences according to the currently drawn neighbours, without changing canonical topology or depending on load history. No exact parent-child edge nesting is required by default. A renderer can change levels without invalidating any committed mesh. It notifies cover rendering of changed footprints so copies re-rest on the new drawn surface in the same publication step.

Terrain planning is moving to the GPU ([TR](ROADMAP.md#tr-retire-the-cpu-terrain-height)); until it has, CPU terrain planning runs on the calling thread. The host owns scheduling and records batched WGPU dispatches against persistent Pecania arenas. Changes in work budgets and cache limits must preserve canonical outcomes.

### 10.3 Cover loading

Cover requests account for the ranges and fixed placement levels of Ecotope layers and their requested products, as well as placement dependency margins. Grass, small mushrooms and sticks generally need a much smaller drawing range than trees. Obstacles and other placement dependencies must still be realized when needed, even if they are not themselves drawn. The Ecotope owns the cover definition; requesting only the needed outputs does not imply a separate content type for each distribution.

The same tree on a distant ridge is the same copy when the player reaches it: same address, specimen, horizontal spot and placement eligibility. Its visual rest height changes with the committed TIN drawn beneath it, so it does not float above or sink into the rendered land. Physical rest and collision near the player use level 0. This is not a re-placement or reseeding. When required canonical ground is unavailable, authoritative placement waits for it. Visual previews do not commit persistent identities.

Loading has hysteresis and cancellation. Leaving an area releases unnecessary render, placement and query products subject to their dependencies and cache budgets. Re-entering it reconstructs the same content. In-flight work carries the generation revision that requested it, and stale results cannot replace newer state.

## 11. Rendering: from specimen to horizon

Rendering presents the generated world efficiently without redefining it. The same content supports close geometry, distant impostors, ground tint and the horizon.

### 11.1 One asset detail chain

Each asset has a recipe-defined `game_level`: its physical or reference detail used by collision, picking, CPU queries and impostor baking. The Bevy game renderer uses a common chain:

```text
Game-level mesh -> one lower-detail mesh -> specimen impostor -> cull
```

The switch uses projected size on screen, not a different geometric rule for each species. `DistanceChain` and `ViewScale` translate size thresholds into fade bands. The shared `Quality` setting changes presentation distances, not game geometry, specimen budgets or copy identities. Dither transitions use the same convention in relevant render passes. Mesh levels cast shadows; distant impostors generally do not.

An asset owns how its lower detail is derived. A renderer chooses when to draw it. An attachment follows its own size and detail chain until the host impostor takes over; the host bake includes its attachments. Grass can transition to a far cover appearance rather than retaining individual distant blades. This does not change the ground's own texture.

### 11.2 Shared instanced renderer

`procgena_core_bevy` supplies shared instance buffers, culling and draw scheduling, detail selection and transitions. A specimen slot owns the reusable mesh and its render representations. Copy buffers hold compact transforms, specimen references and variation data. Rendering thousands of copies does not require a Bevy entity or separately generated mesh per copy.

GPU culling and LOD operate on the current view and origin-relative transforms. GPU-generated geometry, placement and visibility products can flow through compute and draw buffers without CPU round trips. The CPU owns high-level requests and semantic revisions; the GPU owns batched construction and transient draw work. Shader modules share their mathematical contracts with the CPU reference.

**Promotion** creates an ordinary ECS entity for a copy that needs individual interaction or physics. The instanced copy is suppressed while its promoted entity is active. Promotion preserves its stable address, specimen and transform. Returning a copy to the instanced renderer does not create a new procedural object.

### 11.3 Impostors and far-field hierarchy

An impostor represents a specimen using baked views and associated surface information, rather than rebuilding the specimen geometry for each copy. The engine-free `procgena_impostor` baker serves the game renderer. It owns the view directions, the frame around the object, the atlas format, the filling and filtering of the atlases, and the saved files. Each renderer draws its own surfaces into the first level. `procgena_impostor_bevy` owns requests, cache keys, stored atlases and drawing in Bevy. A bake key is made from what the generator builds from: the content hash of the specimen's fully resolved settings, the seed it is built from, its game-level detail, and the bake settings, textures, shaders and code revisions that change the picture. Where the seed came from (base seed, pool, slot, Ecotope or region) is not in the key except through the seed itself, so every copy of one recipe and seed shares one impostor, whether it was placed or built on its own. Graphics quality does not change the underlying specimen.

Beyond the distance where individual specimen impostors are economical, rendering aggregates them spatially:

| Representation | Spatial unit |
|---|---|
| Detailed and lower mesh | Individual copy of a shared specimen |
| Specimen impostor | Individual copy of a shared baked specimen |
| Tile impostor | Fixed world-aligned tile, typically 128–512 m |
| Canopy layer | Larger tiles with height, colour and normals |
| Horizon cover colour | A visual cover overlay on the coarse terrain representation |

Each level is built from the preceding representation where appropriate. Tile products aggregate all copies inside the tile, regardless of Biome or Ecotope ownership. They are not baked as entire arbitrary-shaped Ecotopes. The tile hierarchy follows the world chunk grid and can merge four children into a larger product. This keeps rebuilds spatially bounded and makes far views practical.

Far canopy and cover tints approximate the visual effect of many objects, independently of Ecotope ground textures; they do not define new objects, collision or authoritative cover. The same principle applies to terrain LODs: visual aggregation is not world generation.

## 12. Recipes, data and the studio

Recipes are reusable content definitions. Each generator shares its options across code, built-in recipe files and project YAML files. Each level can reference recipes from the level below, so a World can be composed from a Biome catalogue, Ecotopes and assets without reproducing every setting.

A `.<kind>.yml` recipe can name a `base` and specify only its differences. Named content children use stable keys, so references and overrides do not depend on list positions. An Ecotope definition contains `layers:` and `entries:` maps with explicit frozen keys; the entries refer to asset recipes or inline options. There is no separate Scatter recipe kind. A recipe reference can be renamed without changing a child identity or its seed. Namespace qualifiers disambiguate built-in and project recipes; the namespace does not change generation seed keys.

A recipe file may also list `tags` and `aliases`, words to find it by. They belong to their own file, are not taken from its `base`, and never change settings, seeds or content hashes.

The asset library (`procgena_core::library`) is the one place to find recipes. Built-in recipes are files in the workspace's `assets/` folder, laid out like a project as `recipes/<kind>/<key>.<kind>.yml`; `assets_dir()` finds the folder, and `PROCGENA_ASSETS` overrides it. Its `procgena.yml` carries the reserved id `builtin`, and its `derived/` folder holds files that are regenerated on demand (a project's go in its `.cache/derived/`). `procgena_core::derived` names each such file by a key of everything it is made from: the recipe's full settings with the recipes it refers to, the seed and output settings, the shader text, and a revision number raised when CPU code changes the result. A file is written whole under a temporary name, a newer key replaces an older one, and `procgena assets build|check|prune` keeps the built-in folder in step; baked impostors live in its `impostors/` folder. A `Library` registers each kind (`register::<P>()`), reads the built-in folder (`load_assets`) and a project's `recipes` folder over it (`load_folder`), and lists every problem it finds without refusing the rest. It resolves references, lays each file over its `base` chain, validates options, detects ambiguous names and answers "used by". `resolve::<P>(reference)` returns an `Arc<P>`, and `entries(kind)` lists a kind's recipes. References written in a built-in recipe are held as `builtin:key`, so they always mean built-in recipes. Reading a recipe links every reference it holds: the setting keeps what the author wrote beside the full settings it names, so settings read again later need no library, and writing the file restores only what the author wrote. Settings read without a library refuse a bare reference, with an error that says to open the file through one. `relink` links a reference again after an edit. Texture names are not linked, because content hashes are computed from them; `TextureOptions::find(&library, name)` looks one up, and the painter takes the texture's settings rather than finding them itself. Nothing looks recipes up through a global: callers pass the library, and a Bevy app holds it in one `AssetLibrary` resource (`procgena_core_bevy`) that each asset plugin registers its kinds in. A library is cheap to clone and remembers what it has resolved; `refresh()` reads the folders again and returns what changed, and `search` and `counts` search and filter every kind by text, kind, group, tag and layer. Built-in recipes are files only: a kind with no folder under `assets/recipes/` has none, and a recipe type implements `Recipe` with the `recipe_type!` macro, which holds no recipes of its own.

The metadata system (`procgena_core::meta` and `<kind>.meta.yml`) describes settings, parts and editing constraints so tools can construct consistent controls. Options validation belongs in the generator or shared contract, not exclusively in a studio widget.

The [desktop studio](procgena/README.md) uses `bevy_egui`. It reads the
shared `procgena.yml` manifest and ordinary `recipes/<kind>/<key>.<kind>.yml`
files for assets, textures, Ecotopes, terrain, Biomes and Worlds. Each draft tracks saved options, current
options and an undo history. A project variant records differences from
its parent. If a World removes an inherited map key that a difference
cannot express, Studio writes the complete settings without a parent.
The Studio collection is built-in recipes in the group `Studio`, variations
of other built-ins kept in the assets folder like every built-in, and a
project copy of one takes it as its base.
The camera, lighting, inspector filters and part isolation are view state.
For terrain, the neighbour selection, swap, overlays and extent also belong
to the view. The studio combines the asset and terrain catalogues and routes
terrain drafts to `procgena_terrain_gpu`. The library and seed browser draw
each terrain in isolation. The viewport builds the active draft with its
surroundings. The sea-level overlay projects the drawn triangles onto
Y = 0 and clips them using their interpolated ground heights. It shares
the ground’s depth buffer. Picking targets the ground. Mesh export uses the committed terrain
triangles across the full preview extent.

The World editor draws a top-down map from `World::biomes` and the cover
map (§4.2), so its borders are the cover's and not the ground's. A
background worker draws one picture for each immutable World and view, and
reads a coarser cover map when zoomed out. While the view moves, the last
picture of the same World stands in. The map needs no terrain plans
or meshes. Field overlays, zoom and comparison with the initial draw
are view state. Selection settings, pins and authored bumps belong to
the World recipe.

`procgena_gpu` is independent of Bevy. Host code resolves and validates
the native options. TreeGen flora builds parented axes, foliage, rigs and
surface maps on the GPU from scalar controls and a seed. Each GPU specimen
shares a joint table across its instances. Part IDs identify botanical
structures independently of the material. [Texture recipes](texture/README.md)
supply generated colour, normal and packed surface maps to the editor and
exporter. The seed also drives mushroom profiles, deadwood axes, plant
crowns, and fruit and flower clusters on the device. WESL compute kernels evaluate the surfaces and write
positions, normals, UVs, colours and part and instance identifiers into
vertex buffers. Stones use the existing GPU stone generator followed by
a compute pass that expands its indexed output. There is no CPU mesh
fallback in the editor.

The shader build links workgroup for dispatch and lane configuration,
Nibe for keyed noise and ordered bounds, and Pecania's triangle module
for face normals. Both shader builds register the same packages through
`pecania::shader_packages()`. The preview consumes the resulting buffers directly.
The shadow and pick passes respect cutout foliage and isolation. A click
reads back one packed identifier and opens the corresponding metadata
group, including the growth level for branches. The renderer reads back
dimensions for the status strip. Only export and conformance tests read
back the full vertex buffer.

### Placed assets in Studio

The Biome and Ecotope viewports use the placement algorithm to separate
point instances from dense cover. How a point instance is drawn belongs to
the view, and leaves its placement, burial, selection label, the recipe's
`game_level`, the game renderer, collisions and export intact.

Both viewports draw point instances with LODlets. Each specimen's
triangles, sprig placements and painted textures come from the GPU. On a
background thread the CPU baker builds a model and samples a separate
lighting volume from the same geometry. The two files share a key made
from the specimen's settings, seed, base seed, textures and baker. Studio opens the
coarse model and streams finer triangles, voxels and texture levels on
demand, including on the first draw after baking.

Leaves, flowers, fruit, sprigs and branches that are thin for the plant's
height become voxels at a distance. Trunks and thick branches stay triangles.
Large crowns are divided, so that their far side can change first.
These finer voxels are opaque for speed. About eight times further away,
one set of voxels replaces the whole plant, trunk included. It preserves
partial coverage so the sky still shows between leaves and branches.
Stones, logs and mushrooms stay triangles. One thickness limit applies
to all flora. Until a model is ready, the specimen's meshes and cards
stand in.

The viewports use a perspective camera. They smooth edges by averaging
slightly shifted frames: a few while the view moves, and 32 once it is still.
The shadows of these models are kept while only the camera moves, and drawn
again when it stops. The optional GPU time budget adjusts detail up to
the selected quality. Sharpen uses motion in the unjittered view to allow
extra time for refinement. A separate working memory limit governs list
capacity and model streaming. Neither budget changes the stored specimen.

Studio uses the wgpu renderer directly. Its optional sky occlusion and sun
shadows share a camera-relative grid of specimen densities. Studio traces
the grid after drawing the stage. For the sky it keeps the lower visibility
from the grid and screen-space occlusion. For the sun it does the same
with the grid and shadow map. This avoids counting the same shade twice.
Studio adds the light, applies AgX once and then averages frames. The
ground can receive these effects without being a LODlets model.

The Flora viewport can draw its one plant from the same model, if none of the
plant's generated leaves, flowers or fruit are cards. It keeps its parallel
camera, and picks detail for the distance at which the perspective camera
would show the plant at the same size. The user can override that distance.
This scales the quality settings that are measured on screen, and leaves the
camera alone. The usual mesh stays until the model is baked and all the voxels
its view needs are loaded.

A Biome lists the point instances of its whole region. Its terrain tiles are
chosen by their size in perspective, and its canopy tiles take over from
cards at each point by the distance from the camera. The Biome viewport can
also draw point instances in parallel projection as the Studio mesh, a
reduced mesh when available, or the specimen's cards, chosen by projected
size.

Studio bakes 25 views of the full GPU mesh into one atlas per specimen
and draws the view closest to the camera's, with the baked depth, so roots
meet the ground on slopes. The sun picks its own view for shadows.
Materials arriving after generation refresh the bake. Dense cover uses the
same cards, and only dense cover enters a Biome's canopy tiles, which
replace its cards from far above.

## 13. Queries, edits and extension points

### 13.1 Query interfaces

Queries are separated into engine-independent world queries and Bevy runtime queries. They address the same world but have different residency and interaction costs.

| Query | Reads |
|---|---|
| Region, Biome or planned feature identity | World and regional semantic plans |
| Ground height, slope, labels, materials | Committed canonical terrain at an explicit level and relevant semantic/Biome inputs |
| Ecotope coverage and placement masks | Canonical site measurements and the ordered cover dependencies |
| Resolve a copy or part address | Deterministic placement and specimen structure |
| Find copies in an area / ray | Placement indices and, when required, specimen geometry |
| Pick or promote a rendered copy | Runtime render handles mapped to stable addresses |
| Collision and physical rest | Level-0 canonical ground and asset game-level geometry; displayed rest reads the drawn canonical TIN |

An unloaded-area query either requests the relevant bounded realization work or returns an explicit unavailable result, according to its API. It does not reinterpret an unloaded region as empty. Expensive queries can batch requests by chunk and cache intermediate placement or terrain products. CPU queries do not require synchronous GPU readback for every candidate; canonical chunk transfer is a bounded bulk operation when needed. Cover is placed on the GPU only, on the GPU's ground. Queries, physics and export read placed copies from asynchronous snapshots of whole chunks, keyed by stable address, never from a view-dependent instance list.

### 13.2 Edits are world data

An edit records a change to the generated world. Examples include removing a felled tree, replacing it with a stump, reserving an area for a building and stamping a new ground shape. Edits are serializable and keyed by stable addresses or spatial descriptors. A save identifies the world definition, generation profile and its edits, not the current set of ECS entities or render buffers.

Terrain stamps contribute to H* and feature constraints before canonical realization. Cover reservations contribute to placement masks. Replacements refer to a defined asset pool. Each edit invalidates only the generation products that depend on it, including the necessary seam contracts and placement margins.

An edit referencing a removed or incompatible definition is retained and reported as orphaned. It is never silently retargeted to a different copy. Structural part addresses are pinned to the specimen they index, preventing a changed tree shape from redirecting an old branch edit to another branch.

### 13.3 Hooks and custom generators

Hooks extend generation in Rust rather than embedding executable code in recipe files. There are three general categories: replacing a lower-level component, supplying additional inputs and filtering or transforming outputs. Custom asset generators and externally supplied specimens participate in the same content and placement contracts. Custom cover assets enter through Ecotope entries, not through a replaceable Scatter algorithm. The closed `points` and `cover` algorithms are maintained by Procgena; other permitted inputs and output hooks respect the Ecotope boundary.

A hook is deterministic, versioned, thread-safe and spatially bounded. It reads only dependencies that precede its generation stage. Cover dependencies must not form cycles; a final road-carved terrain cannot route its own road. Any hook that changes generation inputs participates in the appropriate cache identity. Runtime gameplay changes are edits, not hooks.

This keeps the composition open without sacrificing reproducibility or introducing dependency cycles.

## 14. Caches, GPU execution and invalidation

Caching is an optimization over a deterministic dependency graph. It is not part of the world's definition. A result obtained with empty caches must agree with the result obtained after arbitrary requests and eviction.

| Product | Typical dependency key |
|---|---|
| Region plan | World seed, region identity, relevant neighbouring settings, crossing agreements and feature revision |
| Classification-dependent feature plan | Stable candidate keys, planning stage, generator settings, earlier classification and measure dependencies |
| Shared edge contract | Canonical edge identity, profile, source and intersecting feature revisions |
| Canonical TIN | Chunk key and level, numeric profile, prescribed parent dependency, source and constraint revisions |
| Realized classification | Canonical geometry and halo revisions, source grids, feature contributions, scales, rule and bit layout versions |
| Placement | Chunk, Ecotope and layer identity, canonical placement level, classification inputs, coverage, placement dependencies and edits |
| Specimen | Specimen ID and relevant geometry detail |
| Impostor | Settings content hash and build seed, game-level geometry and bake settings |
| Ground texture | Canonical level and terrain tags, Biome rules, Ecotope coverage weights and relevant texture inputs (no dependency on placed assets) |
| Far-field tile | Tile identity and the revisions of its constituent visual products |

Cache entries include the information needed to identify incompatible versions and reject stale results. An edit to a material does not rebuild terrain topology. A change to a tree's options changes its specimen pool and any affected footprints or attachments. An edit to an Ecotope's layers can invalidate placement and far cover products, but not its ground texture. An edit to where Ecotopes grow changes both. An elevation or road edit propagates through canonical geometry and ground-dependent placement. A classification change rebuilds finer geometry only where a feature plan depends on the changed input. A camera move changes only requests and presentation. A floating-origin shift changes only frame transforms and origin-relative proxies.

GPU execution follows the same dependency graph. WESL modules expose reusable algorithms; WGPU compute pipelines dispatch independent work across batches, retain intermediate buffers and build compact draw data. Synchronization is explicit between dependent passes. Allocation and job ordering are implementation details, not inputs to canonical content. CPU implementations provide a reference for testing, except for terrain height: the CPU H* is deprecated and will be removed, and terrain is tested on the GPU. Terrain generation requires a compatible compute device even in headless tools.

GPU H* evaluation and progressive canonical TIN construction are core production capabilities, not conditional optimizations. The GPU also handles high-volume asset construction, placement, mask and material evaluation, culling, baking and rendering. For terrain the goal is everything on the GPU: height, classification, features, river tracing and hydrology, road routing and regional planning, with no CPU reference ([TR](ROADMAP.md#tr-retire-the-cpu-terrain-height)). The CPU keeps configuration validation, orchestration and scheduling, and reads results back for explicit queries. Elsewhere, choose the execution model by the workload while preserving the same content contract.

## 15. Walkthrough: requesting a forested hillside

Consider a camera moving toward a hillside several kilometres away, where a river crosses two regions.

1. The coordinate bridge reconstructs the camera's World position. The loader requests canonical draw levels, placement-level build radii and dependency margins. None of these requests changes seeds or content settings.
2. The World selects Biomes from upstream fields and bounded neighbourhood preferences on the unwarped graph. It supplies the region lookup (sites, warp and border distances). WorldTerrain blends the regions' ground from those distances and establishes feature crossing agreements.
3. Regional plans supply level-specific GPU H* descriptors and feature constraints. Pecania first commits coarser canonical TINs. Terrain classifies them. Their tags and measures guide finer feature plans, and their geometry, samples and error history seed finer meshes.
4. As requests reach finer levels, Pecania partitions the prescribed parent mesh, applies child contracts and newly active feature constraints, evaluates residuals and refines dirty cavities across GPU passes. Each completed canonical level becomes the next baseline. Physics requests level 0 where needed.
5. Each finer level publishes its own classification. The Biome independently evaluates Ecotope coverage and surface-material rules. TIN class weights and GPU shaders supply the ground's appearance.
6. Ecotope layers run their `points` or `cover` algorithms at their fixed placement levels. Trees and boulders can compete within one mixed layer; higher layers constrain lower ones. Feature vectors keep objects off roads even when their placement-level mesh does not carry road edges. Entries select asset definitions, and copies receive stable addresses and shared specimen slots.
7. Far cover first appears as canopy or tile products, then specimen impostors and meshes. As a committed finer child replaces its drawn parent, copies re-rest on that drawn TIN without changing their identity or horizontal placement. The ground's texture is independent of which trees are realized.
8. A player cuts down a tree. Picking resolves its stable address and the game records a removal or replacement. Affected placement, instance and far-cover products update; the terrain mesh, ground texture and unrelated specimens remain usable.
9. The render origin shifts during travel. Bevy entities, GPU view-relative transforms and physics proxies update together. No regional plan, TIN, placement stream or seed changes as a result.

The same requests can originate from a server without a camera or from an exporter. Display becomes richer without generating a different world.

## 16. Development contracts

When adding a feature, identify which representation it owns and which upstream inputs it reads. The following are the invariants that matter across crate boundaries:

| Invariant | Consequence for developers |
|---|---|
| Metres and Y-up everywhere | State any different units explicitly; use world-to-local conversion at the boundary |
| Stable spatial ownership | Regions plan, chunks own ground, placement cells name candidates, GPU patches schedule topology |
| Canonical ground at every level | Placement reads its fixed canonical level, physics uses level 0, visual rest reads the drawn TIN; no runtime ground fallback to H* |
| Hierarchical terrain reuse | A prescribed parent is the baseline for each finer canonical child; camera and cache history cannot decide topology |
| Ground owned by Ecotopes | Each Ecotope's ground texture follows its coverage, which comes from terrain tags, not from placed assets |
| Deterministic identity | Derive seeds from named roles and stable keys, never iteration or allocation order |
| Bounded dependencies | Declare margins, halos and feature influence; avoid unbounded global iteration |
| Explicit ordering | Keep dependency stages acyclic and use stable tie rules where operations conflict |
| CPU/GPU conformance | Compare canonical identities and numerical outputs under the correct profile, where a CPU version exists (terrain has none) |
| Content vs presentation | Camera, graphics quality, culling and origin changes cannot alter world content |
| Independent cache lifetimes | Cache by actual inputs; invalidate dependents rather than rebuilding unrelated products |
| Engine separation | Keep mathematical and semantic rules out of ECS/render glue |

Tests reflect these contracts. Build the same chunks alone, in different orders and across seams. Compare CPU/GPU outputs where both exist, shared edge contracts and stable identities. Exercise negative and far-world coordinates, numerical degeneracies, overlapping constraints and exhausted budgets. Test promotion, origin shifts, streaming transitions and edits without changing unrelated content. Benchmark complete cold and warm workloads, including off-screen terrain needed for placement, rather than isolated shader timings alone.

A new generator should supply validated options, recipes, stable content identity, deterministic reference behaviour, appropriate detail and tagged structure. New cover functionality belongs to Ecotope definitions and must preserve stable placement identity, bounded dependencies and consistent query results. A new terrain feature should define its bounded influence, semantic identity, H* contribution, breaklines, edge/carve levels, keep-off vectors, crossing and overlap policy and dependency invalidation. A new render path should consume existing content without introducing a new source of truth.

## 17. Where to start reading code

Use these entry points to follow a particular subsystem. Directory paths are workspace-relative; individual implementation details belong in subsystem documentation.

| Area | Entry points |
|---|---|
| Shared rules and identities | `core/crates/procgena_core/src/lib.rs`, `ground.rs`, `seed.rs`, `specimen_id.rs`, `address.rs`, `chain.rs` |
| Regional terrain and queries | `terrain/crates/procgena_terrain/src/world.rs`, `graph.rs`, `terrain.rs`, `noise.rs`, `relief.rs`, `border.rs`, `converge.rs`, `carve.rs` |
| Chunk topology and contracts | `terrain/crates/procgena_terrain/src/chunk.rs`, `tin/` |
| Terrain runtime | `terrain/crates/procgena_terrain_bevy/src/lib.rs`, `stream.rs`, GPU modules |
| World and Biome composition | `world/crates/procgena_world/src/`, `biome/crates/procgena_biome/src/biome.rs`, `ecotope/` |
| Shared rendering | `core/crates/procgena_core_bevy/src/instanced/`, `shaders/` |
| Impostors and assets | `impostor/crates/procgena_impostor/src/`, `impostor/crates/procgena_impostor_bevy/src/`, individual asset crate `src/`, examples and recipes |
| Studio and tools | `procgena/`, `tools/`, workspace [README.md](README.md) |

The design documents explain the detailed policies and rationale:

- [Terrain and canonical TIN](docs/procgena-canonical-tin-design.md), [Pecania terrain and coordinate design](docs/procgena-mopmesh-terrain-plan.md), [terrain plan](terrain/plan.md), [terrain features](docs/decisions/terrain-features.md), [world terrain](terrain/world_plan.md), [terrain editing and caching](terrain/edit_cache_plan.md), and [road builder](docs/procgena-road-builder-redesign.md).
- [Shared crate and Ground contracts (D1)](docs/decisions/D1.md), [placement and masks background (D2)](docs/decisions/D2.md), [seeds and identities (D3)](docs/decisions/D3.md), [region geometry (D4)](docs/decisions/D4.md) and [world scale (D5)](docs/decisions/D5.md).
- [Asset alignment](docs/asset-alignment.md): the numbered rules every asset follows (one LOD chain, one content hash, two ids, one renderer, recipes and files, export, the shared Bevy pattern) and naming.
- [Ecotope layers](docs/decisions/ecotope-layers.md), [canonical terrain levels](terrain/terrain_lod.md), [implicit region blending](docs/implicit-region-blending.md), [SDF terrain features](docs/sdf-terrain-features.md) (proposed), [World generation](docs/procgena-world-generation-plan.md), [shared LOD and impostors](docs/decisions/IX-plan.md), [Ecotope GPU design](docs/decisions/ecotope-gpu.md), and [saved-file format](docs/decisions/saved-file-format.md).
- [Architecture reconciliation (2026-11-26)](docs/coordination/architecture-reconciliation-2026-11-26.md): the change register (A01–A16) that brought earlier documents in line with this architecture.
- [ROADMAP.md](ROADMAP.md) organizes work and implementation dependencies. Historical decisions and plans record their original rationale; this architecture defines the unified system. Where earlier plans describe integer-centimetre meshes, conditional GPU construction, independently built terrain levels, standalone Scatters, Rough/Mid/Fine tiers, or placement-driven terrain paint, the float-metre, GPU-native progressive TIN hierarchy, Ecotope layers and Ecotope ground textures described here take precedence. The CPU terrain height reference is deprecated and will be removed; fixed-point H* is not an architectural prerequisite. Exact numeric qualification, classification level policy, selector tuning and point-pin semantics remain subsystem decisions.

The workspace uses Cargo. Run focused crate tests while developing, then the relevant integration and conformance suites. The workspace README describes build and texture acquisition commands; examples and studio views are useful for inspecting generated output independently of a full game.
