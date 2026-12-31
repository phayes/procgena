# Asset alignment

The asset crates grew one at a time, and each solved the same problems its
own way. This document gives the one rule every asset follows in each
area, so that an Ecotope can place, draw, query and edit any asset the
same way. [ARCHITECTURE.md](../ARCHITECTURE.md) describes the system these
rules serve. [ROADMAP.md](../ROADMAP.md) schedules the moves (R1–R4, I1,
I2, IX, X1) and says which are built. Other documents cite these rules
by number ("rule 7"); the numbers are frozen.

Each rule's "Change" line names the crates that still have to move.

Each crate also has things worth spreading:

- **Flora** uses a shared botanical rig, tagged organs and GPU-generated
  detail levels for trees, shrubs and individual plants.
- **Plant**: runtime edits and brushes, trampling with physics bridges,
  quality tiers, per-camera settings, GPU stats, a far-field material, the
  CPU oracle for shaders, golden images, the browser demo.
- **Stone**: GPU generation that matches the CPU, a GPU-driven pool with
  per-view and shadow culling, texture size per detail level.
- **Deadwood**: settling on uneven ground, LOD scaled by piece size.
- **Mushroom**: per-copy scale feeding LOD, cluster packing.
- **Clump**: growing on any tagged mesh, stacking (snow on moss).

## The rules

1. **GPU generation.** Author each production generator once on the GPU.
   Share its results across the renderer, impostor baker, export, queries
   and colliders. Use explicit, bounded transfers for host consumers.
   Keep independent test references where they catch regressions. Only
   retire a CPU implementation once every live consumer has a replacement.
   See [the generator audit](gpu-generation.md) for the migration order.
2. **One LOD model** (decided by the user 2026-11-25; see
   [IX](decisions/IX-plan.md)).
   - **A recipe is content; drawing is presentation.** A recipe carries
     its `game_level`: the one detail that is the object's real geometry,
     which colliders, picking, CPU queries and impostor bakes read. Its
     default is per kind (level 0 for trees, Medium Low for stone, `HIGH`
     for mushroom and dead wood), and a game cannot override it.
   - **One chain for every kind** (`procgena_core::chain`): the
     `game_level` mesh, one lower mesh derived from it by the kind's
     default rule (`LowerDetail`), then an impostor baked from
     `game_level`, until the copy is culled. Both meshes cast shadows;
     impostors do not.
   - **Steps switch by size on screen**: a copy's bounding-sphere
     diameter as a share of the screen's height, with one
     `DistanceChain` of thresholds for every kind, not on the recipe. The
     chain resolves to metre fade bands per view (`ViewScale`) and copy.
   - One transition: dither, the same in every render pass, from one shared
     shader module.
   - Grass keeps its far ground material (`FarForm::GroundMaterial`) for
     now; other far forms are impostors.
   - **Impostors are keyed by the bake key**: the specimen id, the hash of
     its `game_level` and the `BakeSettings`. `game_level` stays out of the
     options hash (rule 3), so a detail change never re-seeds a pool.
   - **Without an impostor** (still baking, or turned off), the lower mesh
     is drawn until the cull.
   - **Attached assets own their chain.** Fruit and flowers are their own
     asset: each cluster specimen has its own game level, lower mesh and
     impostor, sized by the cluster, keyed by its settings and seed like
     any specimen and inside the specimen budget. The host decides which
     attached copies each of its steps draws; the attached asset decides
     how each looks. The host picks them in two steps: a coarse range per
     host on the CPU, then, only for hosts that span more than one
     attached step, a fine check per attached copy on the GPU.
   - The cull ends the layer's draw range. An attached asset's chain ends
     where its host's impostor begins, and the host's impostor includes
     it. Every impostor covers the viewer elevations its recipe declares,
     from straight above down to a lowest elevation: −90° (the full
     sphere) by default. Trees declare −45°, so they look right from below
     on a mountain slope.
   - One quality setting (`LOW`..`ULTRA`) that scales every asset's
     distances together: it divides the chain's size-on-screen thresholds,
     and never changes a copy's `game_level`. Impostor views are sized for
     the largest size on screen any quality shows, so one mipmapped bake
     serves every quality.
   - Terrain keeps its own chunk levels (`procgena_terrain::ChunkLevels`);
     they are canonical ground levels, not an asset chain.
   - Change: clump follows its host's levels.
3. **One content hash.** Every options type gets a stable content hash
   (tree's `tree_id` is the model: floats hashed by their bits, the same
   across runs and machines). Two hashes come from it (ARCHITECTURE
   "Specimen pools"): the **options hash** (options alone) names a pool,
   and the **specimen id** (base seed, pool id and slot, where the pool
   id is the generator's kind plus the options hash) names one specimen.
   The specimen id plus the detail level keys one shared cache, pruned by
   use. `procgena_core` has the hasher (`ContentHash`, `ContentHasher`,
   `OptionsHash`) and the ids (`GeneratorKind`, `PoolId`, `SpecimenId`).
   - Change: plant and clump gain a hash.
4. **Two ids: one for the specimen, one for the copy.**
   - A **specimen id** (`SpecimenId`) is the content hash: copies with
     equal ids share one specimen.
   - A **copy id** is the integer `CopyAddress` that names a copy's spot
     in the world (ARCHITECTURE "Stable copy and part addresses"), so it
     survives edits, reloads and chunking.
   - Each copy carries its own transform, scale, tint and wind phase, drawn
     from its copy seed, so copies of one specimen still look unique.
   - Variants are seeded from the base seed and their slot by one shared
     function. The entries that share a pool set its size together: the
     largest number of variants any of them asks for.
   - Change: plant gains copy ids.
5. **Every asset is placed through the same contract.** An Ecotope layer
   places every entry ([Ecotope layers](decisions/ecotope-layers.md),
   ARCHITECTURE "Placement contracts"): canonical ground at the layer's
   placement level (with slope), the coverage mask, an area and a seed in;
   copies and the mask left for lower layers out. An entry has a slope
   limit. Placement is shared, runs on the GPU, gives the same copies
   whatever area is asked for, changes smoothly as density changes, and
   keeps copy ids stable through edits. It decides in integers, from
   inputs worked out at origins fixed to the World. A layer states what loading needs: a draw range, its reach
   distances `S`, `J` and `F`, and where its mask comes from; it places by
   chunk on a lattice fixed to the World. An asset never sees the
   `Ground`: it declares a `Placement` (`conform`, `rest`, `embed`,
   `max_bend`) and one executor puts every piece down.
   - Change: plant drops `PlantGround` for `Ground`; mushroom's placement on
     host meshes becomes `MushroomGrowth`.
6. **One renderer for many copies.** A shared, GPU-driven instanced
   renderer (`procgena_core_bevy::instanced`), from stone's pool (per-view
   and shadow culling) and the shared instanced renderer (dither in every pass).
   No asset draws an entity per copy. Plant builds in its own shader, but
   its copies follow the same id and query contract.
7. **Promotion and queries everywhere.** Every placed copy supports
   `within`, ray casts and promotion, generalising `GroveTrees` and
   `PromotedTree`.
   - Change: all but tree. Plant needs stable GPU copy and part identifiers first.
8. **`procgena_specimen` everywhere.** Every asset returns a tagged
   `Specimen`, and every tag lives in `procgena_specimen::tags`. Every
   single asset carries a `GeneratedSpecimen`. A layer is too big for one
   merged mesh, so it offers each slot's `Specimen` plus its list of
   copies.
   - Change: plant joins.
9. **One wind.** One wind resource and one shader module, for every asset
   that sways. Clumps on a tree sway with it.
   - Change: plant and tree merge their wind; clump follows its host.
10. **One recipe and file pattern.** Recipes are structs in plant's style:
    a key, name, description, group and the options. The built-in ones
    are files in the workspace's `assets/` folder, which a library lists
    by group and looks up by key. Every
    level uses the same shape, so an Ecotope or Biome recipe reads like an
    asset recipe. Placement has no recipe kind of its own: layers and
    entries live inside their Ecotope's recipe (EL). Every file is YAML,
    named `.<kind>.yml` (`.flora.yml`, `.stone.yml`, `.ecotope.yml` and so
    on), so people can read and hand-edit their recipes. Files hold a
    `base` recipe plus only what differs. Serde on every public options
    type, entry placement options included. `default_seed` in every
    recipe. Author placement in `.ecotope.yml` files. Tree mixes
    and plant fields belong in the Ecotope catalogue.
    - The shared code is `procgena_core::recipe`: the `Recipe` trait, the
      `recipe_type!` macro that implements it for a crate's recipe type, and
      reading and writing files. A recipe type reads a file that gives its
      settings in full with `from_yaml`; a file that names a `base` is
      read through a library. A file is the recipe written out: optional `base`,
      `name`, `description`, `group`, `tags` and `aliases`, then the
      options under the kind's key (`flora:`, `ecotope:`). Tags and
      aliases are words to find the recipe by: they belong to their own
      file, are not taken from its `base`, and never change settings,
      seeds or content hashes. Its settings merge into the base's:
      groups key by key (so an Ecotope file overrides one layer or entry
      by its key), lists and plain values replaced whole, and a group
      whose `kind` changes replaced whole (`kind` is kept for that; a plain
      setting named `kind` is written under another name). Unknown and
      wrongly typed settings are errors that name their path.
    - **Metadata in the crate.** Each kind ships a `<kind>.meta.yml` in
      its crate's `src/` (read by `procgena_core::meta`), giving its
      name, parts, and each setting's label, description, unit, range,
      conditions and revive value, and the crate exports it as a
      `<KIND>_META` constant with any choice lists it names
      (`meta_choices()`). A test in each crate (`tests/meta.rs`) keeps it in
      step with the options: every setting has an entry, every entry a
      setting. Tools build their settings panels from it.
    - **Writing is lossy for now** (user decision, 2026-11-24): saving
      rewrites the whole file as `base` plus differences, in a stable
      order, so hand-written comments and layout in an updated file are
      lost. Keeping them is a long-term goal (`procgena/studio_plan.md`,
      decision 5).
    - **The library** (`procgena_core::library::Library`): the built-in
      recipes of every registered kind, with a project's files
      (`recipes/<kind>/<key>.<kind>.yml`) over them. The built-in recipes
      are files in the workspace's `assets/` folder, laid out the same way
      and found by `assets_dir()`; a kind with no folder there has no
      built-in recipes, and no recipe type holds any in code. `register::<P>()`
      adds a kind, `load_assets` reads the built-in folder, `load_folder`
      a project's `recipes` folder, and `problems()` lists what it could
      not read. Any recipe may name another as its `base` (a loop is an
      error; a built-in names only built-ins), and a kind whose settings
      name other recipes by key (Ecotope entries) gives a `References`
      through `recipe_type!`'s `references:`, so those references resolve
      through the library. Built-in recipes refer only to built-in
      recipes, and their references are held as `builtin:key`.
      Reading a recipe links each reference: the setting holds what its
      author wrote beside the full settings it names, and writing the
      file puts back only what the author wrote. `relink(kind, &mut
      value)` links a reference again after an edit, and
      `unlinked_settings` gives a file's own settings without following
      its references. Settings read without a library, such as with
      `EcotopeRecipe::from_yaml`, refuse a recipe reference with an error
      that names it and says to open the file through a library
      (`Library::read` or `Library::resolve`); they accept links and
      settings given in full. A Biome file must name its `terrain`, and
      is refused without one. Texture names in materials are not linked, because
      specimen ids are computed from them: `TextureOptions::find(&library,
      name)` looks one up, the project's first.
      `resolve::<P>(reference)` returns an `Arc<P>`, `entries(kind)`
      lists a kind's recipes, and `used_by` answers "used by". A library
      is cheap to clone, remembers what it has resolved, returns what
      changed from `refresh()`, and searches and counts every kind with
      `search` and `counts`. In a Bevy app one `AssetLibrary` resource
      (`procgena_core_bevy`) holds it: each asset plugin registers its
      kinds there, systems look recipes and textures up in it, and asset
      loaders read a `LoaderLibrary` copy that is current from the start
      of each frame.
    - **Namespaced keys** (user decision, 2026-11-24): every layer of the
      library has a namespace, `builtin` (reserved) for the built-in
      recipes and the project's or bundle's `id` from its `procgena.yml`.
      References are bare keys while only one layer has the key, and
      `namespace:key` (`builtin:pine_small`, `my_forest:pine_small`)
      otherwise; a shared key is reported as a problem. The namespace is
      never part of a recipe's key, so it never reaches child keys or
      seeds.
    - **A reference resolves first in the namespace of the file that
      wrote it** (user decision, 2026-11-24): names in a built-in file
      always mean built-in recipes, and a project file sees the project's
      recipes first; a bare key goes to the general lookup only when that
      file's layer lacks it. A file's `base` never names the file itself.
11. **Export everywhere.** Every asset, and a patch of a placed Ecotope,
    exports OBJ and glTF from its generated buffers.
    - Change: plant and clump; Ecotope patches as a whole.
12. **One Bevy pattern.** `XParams::{Options, Asset}`, `XGenerating`,
    `XFinished`, `XPart`, a plugin with texture recipes and quality settings,
    and stats. Errors come from `validate()`, not from clamping.
    - Change: plant moves to this pattern.
13. **Shared plumbing.** One hashing and random-number module
    (`procgena_core`), a shared [texture recipe](../texture/README.md) library, texture size per
    detail level (stone's), one set of test helpers (CPU/GPU parity,
    silhouette IoU per level, goldens, bench).
    - Change: the assets move onto the shared texture loader (clump and
      stone still have their own), and everyone onto shared test helpers.
14. **Edits and interaction for all.** Plant's brushes and trampling grow
    into the shared edits (remove, reserve) and an interactor contract that
    any swaying asset can read.
    - Change: plant's edit and trample code moves to the shared crates;
      tree reads interactors.

## Ground and slope for assets

`Ground` (decided in D1) is `Send + Sync` and has `height(DVec2) -> f32`,
`gradient(DVec2) -> Vec2` and `sample(DVec2) -> GroundSample`, taking World
`f64` positions. The default gradient takes central differences of
`height`; where only one side has ground (at an edge or beside a hole), it
compares that side with the point itself, so the slope is known wherever
the height is, except in a gap narrower than the step. Flat ground,
closures and `HeightGrid` serve standalone previews.

In a World the `Ground` an asset's layer reads is the canonical TIN at the
layer's placement level (ARCHITECTURE "Queries and ground authority"),
not the analytic source H*. Slope there follows the scale-aware definition
the labels use, so labels and placement agree on what is steep.

- **Footprint checks stay.** A point slope says how steep the ground is at
  a spot. A layer that fits a wide object (a log, a broad trunk) still
  samples heights across its footprint to find where it rests, but can
  reject steep spots first from the slope alone.
- **GPU placement** (plants) gets slope as a texture from the chunk's
  ground, instead of differencing a height texture in the shader.

## Plant: the furthest from the rest

Plant is the most advanced at drawing and the furthest from the shared
contract. It is split into an engine-free core and a Bevy crate, takes a
seed, and places on World-fixed cells ([plant/alignment_plan.md](../plant/alignment_plan.md)).
To finish aligning it:

- Publish tagged GPU geometry and placements for explicit queries and
  export. Keep the independent reference in tests.
- Add copy ids.
- Use the shared `Ground` instead of `PlantGround`, and take slope from
  it so blades can follow the ground.
- Add `validate()`, a content hash, export and promotion.
- Become the inside of the Ecotope's `cover` algorithm (plant P4).
- Keep what it leads on (edits, trampling, quality tiers, stats, far
  material) and make those shared.

## Where shared code lives

Three shared crates (decided by the user 2026-11-23, gate D1, see
[D1](decisions/D1.md)):

- **`procgena_specimen`** describes one generated specimen: its detail
  levels, tagged parts and tags. `Ground` lives in the core crate, since
  it is about placement, not about one specimen.
- **`procgena_core`** (`core/crates/procgena_core`), engine-free, for the
  rules: content hash, seeds and ids, the specimen budget, the LOD chain,
  `Ground`, the shared placement pieces the layer algorithms use, masks,
  edits and queries, and recipes with their `.<kind>.yml` files. It uses
  no game engine, and `procgena_specimen` depends on it, not the other way
  round.
- **`procgena_core_bevy`** (`core/crates/procgena_core_bevy`), for shared
  runtime: the instanced renderer, the dither shader, the shared cache,
  wind, texture loading, promotion, and the coordinate bridge to the host
  scene.

One pair of utility crates stays apart: **`procgena_impostor`** (engine-free)
and its Bevy layer **`procgena_impostor_bevy`** bake a specimen into an
octahedral impostor, the last step of the shared LOD chain
(rule 2). A bake is keyed by the specimen's settings (their content
hash) and the seed it is built from, and by its bake settings, not by
where that seed came from. Baking ahead is done per Ecotope: every specimen slot its
layers can draw (ROADMAP I2). Each bake sets its own view count and frame
size, and its view coverage, which its recipe declares as the lowest
viewer elevation baked (`ViewCoverage`, −90°, the full sphere, by
default). The octahedral layout is warped so that the whole atlas covers
only the declared views. Views below the lowest elevation show the
lowest baked ring. Coverage is part of the bake key. An instanced draw may
compose a host's record with an attached copy's transform.

Changing `procgena_specimen` rebuilds most of the workspace, so the core
crates take whatever changes often.

## Naming

- **`procgena_specimen`.** What a generator hands over is one specimen: a
  generated example of a tree, stone or mushroom, with its detail levels
  and tagged parts, that many placed copies share. Not all specimens are
  meshes (a stone's shape field, plants built on the GPU), so "mesh" is
  too narrow. "Instance" is not used for it: here it means a placed copy,
  the opposite of the shared specimen.
- **The types follow the crate:** `Specimen`, `SpecimenError`,
  `GeneratedSpecimen` (the Bevy component), `Specimen::single`,
  `Specimen::merged`, `Specimen::height_grid` (`HeightGrid` lives in
  `procgena_core`, below `procgena_specimen`), each asset's `specimen()`
  method, and `SpecimenId`, the content hash naming one specimen.
  `Level`, `Part`, `SurfaceMesh`, `Surface`, `Tag`, `TagSet` and
  `TagFilter` describe pieces of a specimen.
- **New levels get a crate** in the same layout as the assets. The Biome
  and the Ecotope share one: `procgena_biome` in
  `biome/crates/procgena_biome`, with a `procgena_biome_bevy` beside it for
  drawing (decided by the user, 2026-11-24). The World gets its own.
- **"Specimen"** also replaces the earlier "shape" for one generated
  variant: specimen id, specimen budget.
- **Ecotopes own placement.** Keyed layers place keyed asset entries.
  `FloraBatch` draws the tree entries in Bevy. Each tree is an instance
  of a Flora specimen.
- **`StoneField` is not a placement type.** It is the signed-distance
  field of one rock.
