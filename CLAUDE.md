# procgena: rules for agents working in parallel

Several agents often work in this one checkout at the same time. They share
the working tree, the `target/` directory and the CPU. These rules keep them
from breaking each other's builds, overwriting each other's files, and paying
for the same workspace-wide build more than once.

## Read the architecture first

Before you design or change anything that crosses crates (a generator's
public API, placement, masks, seeds, ids, LOD, loading, recipes, or a new
crate), read [ARCHITECTURE.md](ARCHITECTURE.md). It sets the four levels
(World, Biome and Terrain, Ecotope, Asset; placement is an Ecotope's
layers and entries, not a level of its own), the canonical ground, the
coordinate and determinism contracts, and what runs on the CPU and the
GPU. [docs/asset-alignment.md](docs/asset-alignment.md) gives the
numbered rules every asset is moving towards. The current code is far
behind both, and that is expected for now: the gap is not a bug to fix as
you go. Don't take today's code as a sign the documents are wrong. Follow
them in new work, and only change existing code to match them when that
is your task.
If your change conflicts with them, stop and ask rather than diverging
quietly. Open design questions and work items live in ROADMAP.md: if
your change settles one, update it there (and the architecture, if the
design changes) and say so in your report.

## Keeping the documents in step

Documents drift when one fact is written in several places and only some
copies get updated. Two rules prevent that.

- **Status lives only in [ROADMAP.md](ROADMAP.md).** What is built, in
  progress or next, and what a milestone still lacks, is written in its
  milestone block there. ARCHITECTURE.md, plans, READMEs and decision
  records say what the design is, and link to the milestone instead of
  restating its status. When your work changes a status, update the
  milestone block, and no other copy.
- **A decision that supersedes another updates every echo of the earlier
  one in the same change.** Before you finish, search every `.md` file for
  the old decision's names, numbers and phrases (for example a retired
  type name, a dropped rule such as "level 1 is the default", or a moved
  milestone), and correct each one or mark it superseded. Decision
  records in `docs/decisions/` keep their bodies: give them a status
  banner at the top instead.

Evergreen documents (ARCHITECTURE.md, docs/asset-alignment.md,
ROADMAP.md, this file, READMEs and the crates' reference docs) describe only the current design and status,
with no history; git keeps the history. Plans for finished work are
deleted once anything still open has moved to ROADMAP.

## Your role: worker or coordinator

- **Worker**: an agent that was given one task. A worker runs only the checks
  scoped to what it changed (see "Scoped checks"), and never runs the full
  suite.
- **Coordinator**: the agent that launched the workers. When the sessions were
  started independently, the coordinator is the user. The coordinator runs the
  full suite once, after **every** worker has reported done (see "The full
  suite").

If nobody told you that you are the coordinator, you are a worker.

## Scoped checks (workers)

The root `Cargo.toml` is a virtual workspace manifest. Running a bare
`cargo test`, `cargo build`, `cargo clippy`, `cargo doc` or `cargo fmt` at the
repository root covers **every** crate. So does `--workspace`. Do not run any
of these.

Always name the package, and narrow it further where you can:

```bash
cargo test -p <package> --test <test-file> <name-filter>
cargo test -p <package> --lib <module::path>
cargo clippy -p <package> --all-targets -- -D warnings
cargo doc -p <package> --no-deps
cargo test -p <package> --doc
```

- Add `--features ...` only for features your change touches.
- Format only the files you edited: `rustfmt --edition 2024 <file>...`. If a
  full `cargo fmt` runs by accident, accept the result and move on.
- Run an example only if you changed that example, or the example is the only
  way to see your change.

| Folder   | Package              | Notes                                                                     |
|----------|----------------------|---------------------------------------------------------------------------|
| `stone/` | `procgena_stone`     | Features `gpu`, `export-obj`, `export-gltf`. The `gpu` shader tests are slow: run them only if you touched shaders or GPU code. |
| `stone/` | `procgena_stone_bevy`| Feature `gpu`                                                             |
| `flora/` | `procgena_flora` | TreeGen profiles, plant recipes and validation. GPU growth, rigs and maps live in `procgena_gpu`. |
| `flora/` | `procgena_flora_bevy` | Draws shared Flora specimens at game, reduced and impostor levels. |
| `biome/` | `procgena_biome`     | Engine-free. Biomes and Ecotopes share this crate. The built-in Biome files, in `assets/recipes/biome/`, bind terrain tags to Ecotopes; read them through a `Library` (`BiomeRecipe::built_in`, `BiomeRecipe::find`). Rules, coverage agreements and merged placement live in `src/coverage.rs` and `src/ecotope/placement.rs`; neighbouring regions on blended ground in `src/land.rs`, with tests in `tests/land.rs`. `--example border_cost` (run it with `--release`; also `--biome`, `--solid`, `--gpu`) times placing squares inside regions, on borders and at junctions, and prints a hash of each square's copies to compare two builds. Run the Ecotope and registry integration tests when changing layers or entries. |
| `biome/` | `procgena_biome_bevy` | Draws a placed Ecotope with each asset's Bevy crate, straight from the GPU buffers it was placed in (each stone is an entity without feature `gpu`); `EcotopeParams` places in the background and redraws only changed layers, and with a `GroundPatch` draws a plain grey ground patch under it. Headless tests in `src/lib.rs` and `src/placing.rs` (they place real stones, so allow a few seconds). `--example viewer -- --headless --screenshot <png>` (also `--recipe`, `--file`, `--seed`, `--size`, `--eye`, `--target`) draws the pine forest floor without textures. `--example bake_impostors -- --recipe <kind>/<key>` bakes those recipes' impostors at their own seed into `assets/derived/impostors` (every built-in stone, dead wood and mushroom recipe without `--recipe`); `--prune` deletes the rest of that folder. |
| `world/` | `procgena_world`     | Engine-free. The World: options and `.world.yml` recipes (the built-in landscapes and scale classes are files in `assets/recipes/world/`), the Biome chosen per region from E, the selector fields and pins, region seeds, and the land's regions, borders and settings through `WorldTerrain`. Tests in `tests/world.rs` and `tests/selection.rs`. `--example large_world -- <dir>` (also `--seed`, `--recipe`, `--span`, `--land`, `--size`) writes PPM maps of Biomes, E, ruggedness and moisture, and shaded land in the middle, sampled on the GPU. |
| `clump/` | `procgena_clump`     |                                                                           |
| `clump/` | `procgena_clump_bevy`| Headless lifecycle tests in `src/spawn.rs`. `--example viewer -- --headless --screenshot <png>` checks the shaders and generated textures. |
| `deadwood/` | `procgena_deadwood` | Features `export-obj`, `export-gltf`. One file per area in `tests/`. `--example export` writes every recipe as GLB/OBJ to `target/procgena_deadwood_export/`. |
| `fruit/` | `procgena_fruit` | Fruit and flower clusters. Features `export-obj`, `export-gltf`. One file per area in `tests/`. |
| `fruit/` | `procgena_fruit_bevy` | Draws one cluster on its own. Headless spawn tests in `src/spawn.rs`. |
| `deadwood/` | `procgena_deadwood_bevy` | Headless spawn tests in `src/spawn.rs`. `--test gpu -- --include-ignored` checks the shaders. `--example viewer -- --headless --screenshot <png>` (also `--recipe <name> --closeup`, `--no-impostors`) shows the recipes with generated bark and end grain. |
| `impostor/` | `procgena_impostor_bevy` | Bakes specimens into octahedral impostors and draws them (Bevy): requests, the disk cache, materials and lighting. `--example impostor -- --headless --screenshot <png>` bakes a primitive and draws it beside its impostor. |
| `impostor/` | `procgena_impostor` | Engine-free: finishes impostor atlases on the GPU (resolve, filling, smaller levels, and an optional half-size material texture) and measures bounding spheres. Its WESL modules also lay out the views, write baked texels, place impostor quads, find the surface a fragment shows and light it (`lighting`: light caught by a texel whose surfaces face different ways), and `saved` writes and reads saved impostors' KTX2 files (BC7, BC4 or exact), with format fixtures in `src/saved/fixtures/`. Run `-- --include-ignored --test-threads=1` on a compute adapter; it also prints a benchmark with `--nocapture`. |
| `core/`  | `procgena_core`      | Engine-free: shared hash and content hash, `Rng`, seeds (`seed`: `ChildKey`, `child_seed`, `region_seed`), slot choice (`slot`), `SpecimenId`, addresses (`address`: `RegionId`, `CopyAddress`, part paths), `Ground`, `FlatGround`, `HeightGrid`, `placement` (`PlacementInput`, masks, grids, spacing and footprints), the distance `chain` (`Lod`, `Step`, `DistanceChain`), `LodRange`, `Quality`, `recipe` (YAML recipe files with their `tags` and `aliases`, the `base` + differences merge, the `Recipe` trait and the `recipe_type!` macro), `library` (`Library`: built-in recipes from `assets/` found by `assets_dir()`, a project's recipes over them, references linked when a recipe is read, problems, "used by", search, and the cards `assets/textures/cards.json` lists), `derived` (files made from recipes, kept under a key of what made them: `DerivedStore`, `KeyBuilder`; tests in `src/derived.rs`), `meta` (settings metadata) and `texture` (each crate's `textures.yml` as a `TextureList`). Chain tests in `tests/chain.rs`, fade band tests in `tests/lod.rs`; recipe file tests in `src/recipe/tests.rs`; library tests in `src/library/tests.rs`, with the assets folder's in `src/library/folder.rs` and search's in `src/library/search.rs`. Every generator and `procgena_specimen` depend on it, so a change rebuilds most of the workspace. |
| `core/`  | `procgena_core_bevy` | Shared Bevy runtime: `LodPlugin`, `LodQuality`, `visibility_range`, the dither and triplanar shader modules (`src/shaders/`), texture sets loaded as arrays (`texture`), the shared instanced renderer and specimen cache (`instanced`), which draws copies listed on the CPU or already in a GPU buffer (`InstancedCopies`), with attached copies (`InstancedAttached`, such as fruit on trees), and the app's recipe library (`library`: the `AssetLibrary` resource, and the `LoaderLibrary` that asset loaders read). Library tests in `src/library.rs`. `--test dither` checks the shader with naga and against the Rust dither levels. `--lib -- --include-ignored gpu` runs the renderer's GPU culling tests, attached copies included. Every asset's Bevy crate depends on it, so a change rebuilds them all. |
| `specimen/` | `procgena_specimen` | Feature `bevy`. `Specimen`, levels, tags. Every generator depends on it, so a change rebuilds most of the workspace. |
| `mushroom/` | `procgena_mushroom` | Features `export-obj`, `export-gltf`. One file per area in `tests/`.   |
| `mushroom/` | `procgena_mushroom_bevy` | Headless spawn tests in `src/spawn.rs`. `--example viewer -- --headless --screenshot <png>` checks the shaders (also `--recipe <name>`, `--no-impostors`). `--test gpu -- --include-ignored` compiles every step's shaders and bakes the impostors. |
| `plant/` | `procgena_plant`     | Engine-free: plant settings and their YAML recipe files; the built-in plants are files in `assets/recipes/plant/`, and only meadow grass, the default, stays in code. Feature `reflect` (Bevy's `Reflect` on every settings type). Also check it with `--no-default-features`. |
| `plant/` | `procgena_plant_bevy`| Feature `debug`. The grass renderer, its WESL shaders and CPU mirror; examples and goldens live in this crate. `-- --ignored gpu` runs the readback tests. |
| `terrain/` | `procgena_terrain` | Border tests in `tests/seams.rs`, rivers and roads in `tests/features.rs`, chunk meshes, their levels (`ChunkLevels`, `src/chunk_levels.rs`) and level transitions in `tests/chunks.rs`, `Measures` (`src/measure.rs`, `Terrain::query`) in `tests/measures.rs` (about a minute), labels (`src/label.rs`, `Terrain::annotate`) in `tests/labels.rs` (a few minutes). Those suites build on the medium-scale `fixtures` (keep it so their figures stay valid); the shipped Valheim-sized recipes on the default world's regions are tested in `tests/shipped.rs`. Those tests, `tests/tin.rs` and the cost examples join a patch of real regions with `tests/patch/mod.rs`. `WorldTerrain` (`tests/world.rs`) gives an endless world's regions, borders and settings, and has no ground of its own on the CPU. `--example seam_spike -- <dir>` writes shaded images of joined regions; `--example measures_dump -- <dir>` PPMs of each measure; `--example labels_dump -- <dir>` PPMs of the landforms. The region lookup for blended borders (`src/lookup.rs`: the regions near an area, their weights at a point, and the warp) has its tests in that file (`--lib lookup`). The map of which region's cover grows where (`src/cover_map.rs`) has its tests in `src/cover_map/tests.rs` (`--lib cover_map`). |
| `terrain/` | `procgena_terrain_bevy` | Streams terrain chunks around the camera on one background thread: every drawn chunk, at every level, is that level's canonical TIN, flat grey with its own `TerrainMaterial` (`src/shaders/terrain_fragment.wesl`), with skirts where levels meet; chunks within each level's `BuildRadii` are built too. A stream draws a World's blended ground, or one terrain with its rivers and roads (`StreamGround`). Streaming tests in `src/lib.rs` need a compute adapter (`--lib -- --include-ignored`), the build and draw selection in `src/levels.rs`, the read queue in `src/reads.rs`, TIN reads and `CanonicalGround` in `src/canonical.rs`, ground to collide with away from the camera (`CollisionAnchor`, `CollisionGround`) in `src/collision.rs`. `--example viewer -- --headless --screenshot <png>` (also `--recipe`, `--seed`, `--eye`, `--target`, `--view`, `--levels`, `--borders`, `--cell-pixels`, `--wireframe`); `-- --headless --measure <frames>` prints chunks, triangles, cell size on screen per level and frame times, and with `--fly <m/s>` how long coarse ground stays near a moving camera. |
| `terrain/` | `procgena_terrain_gpu` | Run `--lib --test gpu -- --include-ignored --test-threads=1` on a compute adapter for terrain fields, triangulation, seams, queries and publication, and `--test blended -- --include-ignored --test-threads=1` for the blended ground of a World (regions mixed per sample, `src/field/blended.rs`) and whose cover takes each spot on it (`src/field/cover.rs`). `--test lookup -- --include-ignored` checks batched ground lookups (`src/lookup.rs`) and prints how many triangles each point was tested against. `--example blended_world -- <dir>` writes shaded PPMs of the default world's blended ground. |
| `procgena/` | `procgena` | Recipe editor for assets and terrain. See `procgena/README.md` for checks, previews and shortcuts. |
| `specimen/crates/procgena_gpu` | `procgena_gpu` | WESL generation for Studio's asset families. Run the ignored GPU tests on a compute-capable adapter. |

### The comment-rewrite step

The global instructions say to run `cargo doc --all-features` and
`cargo test --doc --all-features` after a comment rewrite. This file narrows
that rule. While other agents are active, add `-p <package>` to both commands,
and do it for each package you touched.

## The full suite (coordinator only, after all workers are done)

Wait until every worker has reported done before you start. Then run each
step once, and send each failure to the worker that owns those files. Do not
fix failures in files that a worker is still editing.

The list comes from `.github/workflows/ci.yml`. CI checks only the plant crates,
so the first three lines add the rest of the workspace.

1. `cargo fmt --all --check`
2. `cargo clippy --workspace --all-targets --all-features -- -D warnings`
3. `cargo test --workspace --all-features`
4. `python tools/plant/lint.py`; `cargo test -p procgena_plant` and
   `cargo check -p procgena_plant --no-default-features`; then from
   `plant/crates/procgena_plant_bevy/`: `cargo test` and
   `cargo test --example bench`
5. `RUSTDOCFLAGS=-D warnings cargo doc --workspace --no-deps --all-features`
6. `cargo machete`, `typos`, `cargo deny check`
7. From `plant/crates/procgena_plant_bevy/`, if your machine supports these:
   `cargo check --target wasm32-unknown-unknown --lib --examples`, the
   MSRV check `cargo +1.100.0 check --all-targets --all-features`, and the
   goldens with `cargo run --example golden`

Coverage, benches (`tools/bench_*.py`) and golden blessing (`--bless`) are
run only when the user asks for them. Workers must never bless goldens.

## The shared `target/` directory

- When cargo prints `Blocking waiting for file lock`, another agent is
  building. Wait for it to finish. Never kill another agent's `cargo`
  process.
- Never run `cargo clean`, and never delete anything under `target/`.
- Do not change `[profile.*]` sections, `rust-toolchain.toml` or `RUSTFLAGS`.
  Any of these forces every agent to rebuild Bevy from scratch.
- Run long builds and tests in the background, so that other work can
  continue while you wait.

## Shared files

- Only one agent at a time may edit the root `Cargo.toml`, `Cargo.lock`,
  `deny.toml`, `_typos.toml`, `rustfmt.toml`, `rust-toolchain.toml` or
  `.github/`. Before adding or bumping a dependency, tell the coordinator
  first. A new dependency rewrites `Cargo.lock`, and every agent then
  rebuilds.
- Edit only the files that your task needs. Do not reformat or tidy files
  outside your task.
- If a file that you need is part of another agent's task, stop and ask the
  coordinator.

## Git

- Never run `git stash`, `checkout`, `switch`, `reset`, `restore`, `clean` or
  `rebase` in this checkout. Each of these changes the files that other
  agents are working in.
- Stage files by explicit path. Never use `git add -A` or `git add .`. Commit
  only when you have been asked to.

## Delegating to other tools

Codex, Pi and other agents do not read this file. When you pass work to one
of them, put the "Scoped checks", "Shared files" and "Git" rules in the
brief you give it, and point it at ARCHITECTURE.md when the work crosses
crates.
