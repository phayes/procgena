# Asset library plan

> The five decisions below were made by the user on 2026-12-16. What is
> built is in ROADMAP's [asset library track](../ROADMAP.md#asset-library-track).

## Bottom line

Built-in assets move out of the crates and into one `assets/` folder at the
workspace root. A `Library` scans that folder into memory at startup and is
the only way to find, search or load an asset.

**What changes**

- **New folder `assets/`**, laid out like a Studio project, with
  `assets/derived/` for anything we can regenerate.
- **New type `procgena_core::library::Library`**, which replaces
  `recipe::Registry`. The built-in folder and the open project become two
  layers of the same index.
- **Removed:** `StoneRecipe::boulder()` and every accessor like it,
  `Recipe::all` and `Recipe::named`, the `PlantParams` and `BiomeRecipe`
  constants, the built-in recipes declared with the `catalogue!` macro
  (the macro keeps only the part that implements a recipe type),
  `RecipeRef`, and Studio's `collection.rs`.
- **One new rule: reading settings never looks anything up.** The library
  fills in every reference before typed settings are read. Today an Ecotope
  looks up its stones in a global catalogue while it is being parsed, and
  that has to go before the globals can.
- **Nothing new in `Cargo.toml`.** No step needs a new dependency.

**Main trade-offs**

- A program that uses built-in recipes must ship the `assets/` folder. The
  plant browser demo must serve it.
- A missing or broken recipe becomes an error at run time instead of at
  compile time. Tests that load every file make up for this.
- About 800 references to named recipes get rewritten, many of them in tests
  and examples.

**Order:** AL1 core library → AL2 remove global lookups → AL3 move recipes,
one kind at a time → AL4 delete the old catalogues. Cards (AL6) can run
beside AL2. Search in Studio (AL5) and derived files (AL7) follow AL4. AL1
and AL4 change the core crate for everyone, so each runs alone.

**One temporary shortcut:** from AL1 to AL4 the library can also read the old
code catalogues, so kinds can move one at a time. AL4 deletes that path.

## Decisions

Made by the user, 2026-12-16:

1. Named recipes in Rust are removed. Code asks a library that is passed in.
2. Optional `tags` and `aliases` live in each recipe file, not in a separate
   `library.yml`.
3. `assets/derived/` is ignored by git, named by content hash, and filled on
   demand or by a build command. A project's own derived files go in its
   `.cache/derived/`.
4. Every TreeGen plant gets a short recipe file. `profiles.json` stays
   compiled into `procgena_flora`, because the generator needs it.
5. Only the leaf and twig card images move into `assets/`. They are still
   downloaded, not committed. The bark and rock photos stay where they are.

The index is built in memory by scanning. There is no index file.

**Choices I made while writing this. Say so if you disagree.**

- **Recipes are listed by group, then name.** Today's hand-written order is
  lost. It doesn't change a World: `World::with_biomes` documents that Biome
  order has no effect. A few tests and examples do depend on the order, and
  each gets its own written-out list of keys so its result stays the same
  (see AL3).
- **The 18 Studio variations become ordinary built-ins.** A project recipe
  that already uses one of those 18 keys will be reported as sharing a key
  with a built-in. It still loads, and the project's own files still find
  their own recipe first.
- **The build command bakes impostors only for assets used by a built-in
  Ecotope**, not for all 1,459 TreeGen plants. Previews cover everything.

## Today

| Kind | Built-ins | Where they live |
|---|---:|---|
| stone, clump, mushroom, deadwood | 11, 5, 11, 16 | Rust code |
| terrain, world | 10, 8 | Rust code |
| plant | 27 | Rust constants, plus a YAML copy of each kept in step by a test |
| biome | 13 | 10 Rust constants, 3 embedded YAML files |
| texture, ecotope | 73, 58 | embedded YAML; names and groups in Rust |
| fruit, flower | 2, 1 | embedded YAML; names and groups in Rust |
| flora | 1,459 plants and a few variants | built from `profiles.json`, with 7 embedded YAML files over it |
| Studio variations | 18 | embedded YAML, loaded through a separate registry |

`Registry::load_folder` already reads a project's recipe folder into memory,
resolves `base` chains and answers "used by". This plan extends that code to
the built-ins.

## Design

### The folder

```
assets/
  procgena.yml                 # id: builtin
  LICENSES/                    # TreeGen notice, card licences
  recipes/<kind>/<key>.<kind>.yml
  textures/
    cards.json                 # committed: each card's URL, size and SHA-256
    leaves/<name>-<map>-<format>.ktx2    # ignored by git, downloaded
  derived/                     # ignored by git
    previews/<kind>/<key>.<hash>.png
    impostors/<impostor key>.{albedo,normal,depth,material}.ktx2   # material only when baked
    textures/<key>.<hash>.<map>.ktx2
```

- The layout matches the project and bundle layout in
  [saved-file-format](decisions/saved-file-format.md), so a later download is
  that same tree.
- `builtin` stays reserved. Only the built-in folder may use it as an id, so
  Studio refuses to open `assets/` as a project.
- **One function finds the folder:** `procgena_core::library::assets_dir()`.
  It returns `PROCGENA_ASSETS` if set, else the workspace's `assets/`. No
  other code builds this path. The app directory is added here later.

### The recipe file

Two optional header fields join `base`, `name`, `description` and `group`:

```yaml
name: Basalt
description: Blocky dark columns.
group: Rock
tags: [igneous, dark]
aliases: [trap rock]
stone: …
```

Neither is inherited from `base`, so a spruce based on a pine isn't listed as
a pine. Neither affects settings, seeds or content hashes.

### The library

```rust
let mut library = Library::new();
library.register::<StoneRecipe>().register::<TextureRecipe>();
library.load_assets(&assets_dir())?;                 // scans here
library.load_folder(&project.join("recipes"))?;      // a project, over the built-ins

let boulder: Arc<StoneRecipe> = library.resolve("boulder")?;
let dark = library.search(&Query::text("dark").kind("stone"));
```

- **Scan.** Reads each registered kind's folder and keeps the header and the
  unresolved settings in a hash map by layer, kind and key. A bad file is
  listed in `problems()` and skipped; the rest load.
- **Load.** `resolve` lays the file over its `base` chain, fills in
  references, checks the settings, and caches the typed result.
- **Built-ins may now have a `base`**, as long as it is another built-in.
- **Search.** Every word must match somewhere in the key, name, aliases, tags,
  group, kind or description. Key matches rank first, then name and aliases,
  then the rest. Filters and counts cover kind, group, tag and layer. The
  rules come from [library-metadata](library-metadata.md), P1.
- **Other assets.** The library also lists cards (present or still to
  download) and derived files, so one object answers "what do we have?".
- **Sharing.** A `Library` is cheap to clone. Copies share what they hold
  until one of them changes, so a render thread keeps a consistent view.
- **Refresh.** Reads the folder again, compares file contents, and returns the
  list of what changed. Comparing contents catches edits that keep the same
  timestamp, as Studio's project check does today. Studio calls it from its
  existing Reload action.
- **Without a file system.** `Library::load_builtin_files` takes paths and
  text, for the browser and for tests.

**Why no index file.** I timed a scan of 1,616 realistic recipe files (785 KB)
on this Mac, on one thread. Reading and parsing took 60–77 ms in release and
420–460 ms fully unoptimised. The files were already in the disk cache, so a
first launch will be slower.

AL1 then measured all 1,693 built-in recipes written out as full files (2.6
MB), in a release build. Reading them took 187 ms, the first search 6 ms, later
searches 0.14 ms, and reading every recipe's settings once 312 ms. The TreeGen
files will be much shorter than the ones measured.

### References are filled in before settings are read

The library replaces each reference with a linked pair: what the author wrote,
and the full settings it names. Studio already does this for Biomes
(`$reference` and `$resolved` in `procgena/src/recipes.rs`); it moves into the
library and covers every kind.

- Typed readers accept a linked pair or inline settings. A bare name is an
  error that says to open the file through a library, never a silent default.
- Saving writes back what the author wrote.
- Texture names in materials stay names, because specimen ids are computed
  from them. The painter looks them up in the library it holds. They are
  listed as references, so "used by" includes them.

| Looks things up globally today | After |
|---|---|
| `Asset::new`, while parsing an Ecotope | Reads the linked pair |
| `RuleOptions::resolve`, for a Biome's Ecotopes | Reads the linked pair |
| `BiomeTerrain::Recipe` and `Biome::terrain_options` | Holds the terrain settings and the name they came from; an unknown name fails at load |
| `World::new` | Removed; callers pass Biomes to `World::with_biomes` |
| `TextureOptions::from_reference` | Takes the library; painter functions take settings that are already resolved |
| `TextureQueue` (Bevy) and `Maps` (Studio) | Hold a `Library`; `Maps` drops its separate copy of project textures |
| `TextureOptions::paint_settings`, which starts from the English Oak recipe | Starts from the compiled-in English Oak profile |
| `CompiledCover::all` and `named`, and `embedded://procgena_plant/…` | The plant file loader holds the library |
| `metadata(kind)`, which reads texture titles | Takes the library |

In Bevy, a resource in `procgena_core_bevy` holds the library, and the asset
plugins read it from there.

### Derived files

A derived file's hash must cover everything that affects its pixels:

- the asset's full settings, including every recipe it refers to;
- the seed and the output settings, such as size;
- the text of the shaders that made it;
- a revision number, raised by hand when CPU code changes the result.

Three things in today's impostor keys need fixing for this:

- `surface_fingerprint()` hashes all 73 texture recipes, so editing one
  invalidates every impostor. It should cover only the textures used.
- Keys include the crate version, which is always 0.1.0, and not the
  generator's own shaders. Editing a stone shader leaves stale impostors.
- Deadwood's key includes the path of the card folder, so moving the folder
  or downloading a filled one would never match. It should use the card's
  checksum.

Files are written under a temporary name and renamed, as `files.rs` and the
impostor cache already do, so several processes can share the folder.

## Steps

Each step ends with scoped checks for the crates it touched. The coordinator
runs the full suite after AL2, AL4 and AL7. Each step also updates every
document that states what it just changed; the step lists them.

### AL1: Core library (churn window, runs alone)

1. Add an AL milestone block to ROADMAP.
2. Create `assets/` with `procgena.yml`, `LICENSES/` and the ignore rules, and
   add `assets_dir()`.
3. Add `tags` and `aliases` to `Document`, `RecipeMeta`, reading and writing.
4. Turn `Registry` into `Library`, with the folder-backed built-in layer,
   hash-map lookup, typed cache, `problems()`, `refresh()` and
   `load_builtin_files`. Update its four users: `procgena_core`, `procgena_gpu`,
   `procgena_biome` and `procgena`.
5. Move linked pairs into the library and delete Studio's `biome_link`.
6. **Temporary:** for a kind with no folder yet, the built-in layer reads the
   old code catalogue. This lets AL3 move one kind at a time. AL4 deletes it.
7. Add `search` and filter counts.

*Documents:* ARCHITECTURE section 12 and asset-alignment rule 10 (the library,
the folder, tags and aliases); `library-metadata.md` (tags live in the recipe
file); a banner on `saved-file-format.md` (`derived/` is a new folder, and
`thumbnails/` needs to line up with it); CLAUDE.md's `procgena_core` row.

*Done when* the existing registry tests pass against `Library`, and a scan of
a folder the size of the full catalogue is measured and recorded in ROADMAP.

### AL2: Remove global lookups

Starts after the impostor overhaul's step 1, which edits Studio's preview code
and `procgena_flora_bevy`. Work happens on its own branch, `al2-lookups`.

**How it works**

1. **The library links every reference itself.** Before typed settings are
   read, it replaces each reference with a link: what the author wrote, beside
   the full settings. It already knows where references are (`slots`), so each
   kind's own `expand` function and `expand_slot` are deleted.
2. **Full settings always means the typed, checked settings written back out,**
   with an entry's own changes laid over them. A short file's raw settings are
   not enough: a TreeGen file names only its species, and the rest is filled in
   when it is read. `Library::settings` follows the same rule, or a project
   recipe based on a short file would save every setting the species supplies.
3. **Typed values write links back out.** A Studio draft and a render job hold
   settings as data and read them again without a library, so the data must carry
   both halves. Only writing a file restores the author's reference, in
   `recipe::write` and `Library::file_text`.
4. **An edited reference is linked again.** `Library::relink(kind, &mut value)`
   does this, for example when a user picks another stone or changes a base's
   `game_level` in an Ecotope entry.
5. **`BiomeTerrain` stops being a choice between a name and settings.** It holds
   the settings and, if there was one, the reference. `Biome::terrain_options`
   can then no longer fail, and `BiomeError::UnknownTerrainRecipe` goes: an
   unknown name fails when the file is loaded. This changes a public type.
6. **`World::new` is removed.** `BiomeRecipe::built_in(&Library)` gives the list
   that callers pass to `World::with_biomes`. It lists built-in Biomes only, as
   now.
7. **Texture names are never linked or qualified,** because content hashes are
   computed from them. `TextureOptions::find(&Library, name)` looks one up, the
   project's first, as Studio does today. The painter takes the bark texture's
   settings as an argument instead of finding them itself.
8. **Bevy apps hold one `AssetLibrary` resource,** defined in
   `procgena_core_bevy`. Each asset plugin registers its own kinds if nobody has.
9. **In the end a bare name is refused,** with an error that says to open the
   file through a library. Readers accept both forms until every caller has
   moved, so each commit works on its own.

**One temporary shortcut.** The Ecotope and Biome files built into the code name
other recipes, so `procgena_biome` reads them through a small private library.
That is a hidden global, which decision 1 rules out, so AL3 removes it with the
code catalogues. `procgena_biome::register(&mut Library)` registers every kind
an Ecotope or Biome can name, and it stays.

**Left as it is:** `surface_fingerprint()` still hashes the built-in texture
catalogue. AL3 replaces it (see "Deleting waits" there).

**Tasks**

Each is one commit that passes its own checks, reviewed before the next starts.
Tasks 3 and 1 share no files and can run together.

| Task | Covers | Files | After |
|---|---|---|---|
| **0** Capture | A throwaway check outside the branch. See below | None | None |
| **1** Read and write links | Ecotope entries, Biome rules and Biome Terrain accept a link as well as today's forms, and write one back if they were given one; writing a file restores references | `procgena_biome`, `recipe/file.rs` | 0 |
| **2** Make links | Points 1, 2 and 4. Studio's two reference labels learn to read a link, so the pickers look the same | `procgena_core/src/library`, `procgena_biome`, two helpers in `procgena/src/studio/ui` | 1 |
| **3** Texture settings | `paint_settings` starts from the English Oak profile; the painter takes resolved bark settings | `procgena_texture`, `procgena_gpu/src/{flora,flora_maps}.rs` and its callers | 0 |
| **4** Biome Terrain | Point 5 | `procgena_biome` and its callers | 2 |
| **5** Worlds | Point 6 | `procgena_world`, Studio's World view | 4 |
| **6** Bevy library and textures | Point 8; `TextureQueue` uses the resource | `procgena_core_bevy`, `procgena_texture_bevy`, the asset Bevy crates | 3 |
| **7** Plant covers | `CompiledCover::all` and `named` take a library, and the file loader uses the resource | `procgena_plant_bevy`, its examples and docs | 2, 6 |
| **8** Studio | Pickers and drafts use links and `relink`; `Maps` and the exporter look textures up in a library; texture titles come from the library | `procgena/src` | 3, 5 |
| **9** Refuse bare names | Point 9 and the private library; move the last callers of `EcotopeRecipe::from_yaml`; remove the generator's bark lookup | `procgena_biome`, `procgena_gpu` and those callers | 7, 8 |
| **10** Documents and checks | The documents below; compare every crate's tests with `master` | `.md` files | 9 |

- **Task 0** records only what must not change, for every built-in and for a
  project with its own recipes: each entry's asset settings, Terrain settings at
  a fixed seed, every placed copy on a fixed patch, specimen ids and content
  hashes, the text a file is saved as, the Biome per region for every World
  recipe at three seeds, and `paint_settings` for every texture. It doesn't
  record the typed values' own layout, which changes by design. It runs twice:
  once on the code catalogues, and once on AL1's trial folder of files with a
  project recipe based on a short plant file.
- **Task 2** must keep `slots` and AL1's read-back tests honest: restore
  references before comparing, and keep the counts they assert.
- **Task 3** leaves one lookup behind: `Generator::encode` and `encode_lower` in
  `procgena_gpu` still find a plant's bark texture by name. Tasks 6 and 8 give
  the generator the texture from their library, and task 9 removes the lookup.
- **Task 7** changes the only crates CI checks. It also needs
  `plant/CHANGELOG.md`, the wasm check, and the tests with `--features rapier`
  and `--features avian`. `golden.rs` places each patch by its position in
  `CompiledCover::all()`, so it gets a written-out list of keys in today's
  order. The golden images must not change.
- **Task 8** connects Studio's current pickers to the library and leaves how they
  look and work alone. The planned asset picker for Studio comes after it, and
  replaces them.

*Documents:* `texture/README.md`, `plant/docs/api.md`, and the crate docs of
each changed API.

*Done when* only tests, examples, a recipe's own crate, `surface_fingerprint`
and AL1's temporary path still call `all()` or `named()`, and every result from
task 0 is unchanged.

### AL3: Move the recipes, one kind at a time

**First, every library reads the folder.** Today no library outside two tests
calls `load_assets`, so every one of them falls back to the code catalogues,
and deleting a kind's catalogue would quietly leave them without it. Before
any kind moves:

- A kind registered after `load_assets` also takes its built-ins from its
  folder there, so registration order doesn't matter. Bevy plugins register
  their kinds one at a time.
- `procgena_gpu::registry()` (and so Studio), `procgena_biome`'s private
  library and every test or example helper that builds a library of the
  built-ins call `load_assets(&assets_dir())`. Test helpers keep one library
  in a `LazyLock`, since reading the folder costs time.
- An `AssetLibrary` that the plugins insert reads `assets_dir()` on native
  builds. If it can't, it logs a warning and keeps the code catalogues until
  AL4. An app that inserts its own library loads what it wants. On wasm,
  nothing is read: plant's browser examples get their files when plant moves
  (wave 2).

No kind has a folder yet, so this changes no result.

The same four steps for each kind:

1. **Export** the built-ins to `assets/recipes/<kind>/` with a throwaway
   exporter that uses the existing `to_yaml`. Names, descriptions and groups
   move from Rust into the files.
2. **Prove they match.** While both exist, a test compares every recipe from
   the folder with the one from code: key, name, group and typed settings,
   plus the content hash for kinds that have one (plant doesn't yet).
3. **Switch** tests, examples and doc tests to the library.
4. **Delete** the code catalogue, the constants and the comparison test. Move
   `<kind>.meta.yml` into the crate's `src/`, where flora and texture already
   keep theirs. It stays compiled in.

**Where order matters today.** These get an explicit list of keys in today's
order, so no golden image or pinned value changes:

- plant's `golden.rs`, which places each recipe's patch by its position;
- terrain's `tests/shipped.rs` and `seam_spike` example, which pick a recipe
  for each region by position;
- mushroom's `tests/hash.rs`, whose pinned hashes are in catalogue order.

Tests in clump, terrain and fruit that assert the list of keys compare the
same keys in the new order. Module docs that promise an order, such as
deadwood's "logs, then branches, then stumps", are corrected.

Waves, where the kinds in one wave can be split between workers:

| Wave | Kinds | Notes |
|---|---|---|
| 1 | texture, stone, clump, mushroom, deadwood, fruit, flower | `russet_leaf_pile` shares another recipe's file today; it becomes a file with `base: russet_leaf_litter`. Clump's tests use stone recipes, so stone goes before clump. |
| 2 | plant, terrain, flora | Meadow grass stays in code as the default for `PlantParams`. Terrain's test `fixtures` stay in code. |
| 3 | ecotope | The files exist already; they move and gain headers. |
| 4 | biome, then world | The 10 bare Biomes become files. |

**Deleting waits where the impostor overhaul is working.** Until it hands
them back, the impostor overhaul owns `src/` in the stone, dead wood,
mushroom and flora Bevy crates, and `procgena/src/preview`. Mushroom and dead
wood are used by name there, so their catalogues are deleted only once those
folders are handed back (mushroom first). Texture's catalogue also waits for
`surface_fingerprint()` to go, which lists every built-in texture through it:
deleting it earlier would still compile, but impostors would no longer notice
texture edits. AL3 adds its replacement in `procgena_gpu`: a fingerprint of
the painter's shaders, and one of the full settings of the textures a
specimen names, looked up in the library it was grown with, so a project
texture that shares a built-in's name gives another key and an unused
texture changes nothing. Each asset kind lists the texture names its options
use. The impostor overhaul moves its impostor keys onto them when it next
changes those keys; then `surface_fingerprint()` is deleted. Fruit, flower, clump and
stone are used by name nowhere there, so their four steps run straight
through. Every kind still gets steps 1 to 3 now.

**One key must change.** `tg_rocky_mountain_bristlecone_pine` is 34 characters
and a recipe file's key may have at most 32, so it needs a shorter one. Nothing
in the repository refers to it. Every other built-in came back from files
unchanged in AL1's trial run (`built_in_recipes_read_back_from_files` in
`procgena/src/recipes.rs`).

**Flora** is exported from the final merged catalogue, so the extra variants
come along. Each file names its species and only what differs from the
profile. Botanical names become `aliases` and the tag text now appended to
descriptions becomes `tags`, so the comparison skips descriptions for flora. A
test checks that every profile has a recipe and every recipe names a real
profile.

**Ecotope: measure app start again.** The plant plugin puts every built-in
plant and cover file into the app, which takes about 93 ms per app in release
(172 ms for the first). Of that, 22 ms is spent telling which Ecotopes are
covers, through `Library::unlinked_settings`. Reading that from files should be
much cheaper. If the whole step still takes over 50 ms, put each built-in
file's own text into the app instead of reading it and writing it out again.

*Documents,* with each kind: its README and crate docs, its CLAUDE.md row, and
for the meta files, asset-alignment rule 10.

### AL4: Delete the old path (churn window, runs alone)

1. Rename the functions still called `registry()` in `procgena_gpu` and
   Studio, and `Project::registry()`, after the library they return.
2. Delete the temporary fallback, the built-in half of `catalogue!` (its
   groups, accessors, `all`, `named` and `groups`), and `all`, `named` and
   the `base` argument on the `Recipe` trait. What stays is the macro form
   with no groups, which AL3 adds and each kind uses once its built-ins are
   files: it implements the recipe type, `from_yaml` and `to_yaml`. Rename it
   then, since it no longer declares a catalogue.
3. Move the 18 Studio variations into `assets/recipes/` and delete
   `collection.rs`.
4. Add a test in `procgena` that opens the whole folder, loads every recipe
   and expects no problems. Clump and tree are the kinds it doesn't know, so
   their own tests cover those folders.

*Documents:* asset-alignment rule 10 (`catalogue!` and the recipe trait),
ROADMAP's ST2, and the Studio collection in ARCHITECTURE and Studio's README.

*Done when* a search of the workspace finds no `include_str!` of a recipe
outside plant's web example.

After AL4 the impostor overhaul renames `game_level` in every recipe. It waits
for AL4 so that each recipe exists once, as a file.

### AL5: Studio uses the index

1. List library entries directly and make a `Draft` only when a recipe is
   opened. Today Studio resolves all of them at startup.
2. Replace the substring filter with `Library::search`, and add tag and group
   filters. The plant-specific filters keep reading TreeGen's profile data.
3. Reload picks up edits to built-in files as well as project files.

*Done when* searching "blocky" finds Basalt, and startup time is measured
before and after.

### AL6: Cards

The folder keeps its name, `leaves/`, because that name is part of the card
names used in materials. Clump's twig and moss stalk images stay where they
are: no renderer loads them today.

1. Give the `textures` tool an output folder for cards, and have it write
   `assets/textures/cards.json`. Bucket paths stay the same, so nothing is
   uploaded again.
2. Studio reads that list through the library and saves downloads into
   `assets/textures/leaves/`, replacing its private cache for cards.
3. Change the default `card_root` in the Bevy plugins, and the viewers' asset
   folder.

*Documents:* `tools/README.md`, `texture/README.md`, the comments in
`tree/textures.yml`, ROADMAP's ST6, and the `bevy-screenshots` skill.

*Done when* Studio draws a maple from an empty `leaves/` folder by downloading
it, and again offline from the saved file.

### AL7: Derived files

1. **Keys and store.** Add the hash described above, plus listing and pruning.
   The impostor overhaul fixes the three impostor key problems when it rewrites
   its baker (agreed 2026-12-16).
2. **Previews.** Studio's library pictures are read back from the GPU, saved
   as 256-pixel PNGs in the background, and loaded next time. Unsaved edits
   are never written. Project recipes save to the project's `.cache/derived/`.
3. **Impostors.** Point `procgena_impostor_bevy`'s existing cache folder at
   `derived/impostors` in the viewers. Studio's small 25-view bakes use the
   same format from `procgena_impostor`, but stay in memory.
4. **Generated textures.** Measure painting against loading first. If loading
   isn't faster, stop and report rather than build it. Otherwise save BC7
   files with the encoder already in `procgena_impostor`, moved to
   `procgena_core` behind its `ktx2` feature, so the engine-free impostor
   crate keeps no Bevy dependency.
5. **Build command.** `cargo run -p procgena -- assets build` makes previews
   and textures, with `check` and `prune` beside it. Impostors need the Bevy
   asset crates, which Studio doesn't use, so they get an example in
   `procgena_biome_bevy`.

*Documents:* ROADMAP item 24 (previews are still uncommitted, but now live in
`assets/derived/`) and ST4, and Studio's README.

*Done when* a second Studio launch draws its library without generating
anything, and editing one shader or recipe rebuilds only what depends on it.

### AL8: Final sweep

Search every `.md` file for `catalogue!`, `Registry`, `named(`, `embedded` and
the old folder paths, and fix anything the earlier steps missed. Move what is
still open into ROADMAP and delete this plan.

## Not in this plan

- **Shaders and `<kind>.meta.yml` files** stay compiled in. They change with
  the code.
- **Writing built-ins from Studio.** Adding one means putting a file in
  `assets/recipes/` and pressing Reload. Studio won't open `assets/` as a
  project. A "save as built-in" action could come later.
- **Downloading the folder.** Later, `assets_dir()` also looks in an app
  directory, and Studio downloads and unpacks a pack with `derived/` already
  filled. The bundle format caps a file at 2 GiB and 10,000 entries, which is
  one reason to limit which impostors are baked.
- **Redrawing Bevy scenes when the library changes.** The Bevy crates read the
  library when they need an asset. What is already drawn keeps its look, and
  the texture and specimen caches go by name, so they can't tell that a recipe
  was edited. Redrawing needs caches that go by content. Studio has its own
  renderer and isn't affected.
- **The unused `tree/` crates.** They aren't in the workspace and aren't
  built. Their recipes don't move, but `tree/textures.yml` stays in use as the
  source list for cards and bark photos.
- **Choosing textures by tag.** The lists of allowed textures in stone,
  deadwood and mushroom stay in code. Reading them from the library is a good
  follow-up: adding a texture file would then be enough to offer it.

## Risks

| Risk | Handling |
|---|---|
| Moving a recipe quietly changes its output | AL3's comparison includes the content hash, and the code version is deleted only after it passes |
| AL2 touches Biome, World, textures and Studio together | It runs before any recipe moves, so a difference can only come from the lookup change |
| Agents collide in shared files | AL1 runs alone. In AL3 the worker moving a kind owns every call site of that kind |
| Stale previews or impostors | The key covers settings, shaders and a revision number |
| A test opens the wrong folder | Only `assets_dir()` builds the path |
