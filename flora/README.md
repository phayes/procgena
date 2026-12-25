# TreeGen flora

The `flora` family grows individual plants from TreeGen recipes. Use it in
an Ecotope's `points` layer. The Ecotope still owns placement and
the Biome still determines where that Ecotope occurs on the terrain.
Use `plant` on `cover` for dense ground cover. Trees and shrubs are `flora` recipes. See [the port plan](../docs/treegen-port-plan.md) for design and
[the roadmap](../ROADMAP.md#fl1-treegen-vegetation-on-the-gpu) for coverage.

## Open a recipe

In [Studio](../procgena/README.md#import-a-treegen-plant) choose
**Import TreeGen plant…** in the project menu. The reader accepts a
`treegen-plant` v1 JSON project or a sparse recipe with an explicit species.

```json
{"kind":"treegen-plant","version":1,"species":"English Oak","seed":334,"detail":"balanced"}
```

Studio creates an editable draft and leaves the source file intact.
Use **Save recipe** to write a native recipe under `recipes/flora/`.
The same reader is available as `procgena_flora::import_treegen`.
It resolves defaults, donors and overrides, reports numeric adjustments
and ignores export-only `lod` settings with a diagnostic. A recipe that
requests an unsupported feature returns an error identifying the field.
A saved project with an edited height and no `heightMode` uses TreeGen's
legacy height rule. A sparse API recipe uses the species default.

For a plant project with a v1 editor shader graph, such as
`woodland-oak.json`, Studio offers to open the base plant. Accepting
omits the graph's geometry and material changes from the draft and saved
recipe. Cancelling leaves the library untouched. In code, use
`import_treegen_base` for this explicit option and check `omitted_shader`.
The strict `import_treegen` reader rejects the graph.

```yaml
name: English Oak
flora:
  profile: treegen_2_17_2
  default_seed: 334
  game_level: full
  recipe:
    species: English Oak
    detail: balanced
```

TreeGen `detail` chooses the authored form of the plant. Grasses, flowers,
crops and ferns default to `closeup`, which builds every blade, petal and
leaflet as geometry and reserves one atlas quadrant for their pigments.
The lower mesh reuses the three projected views in that atlas. Set
`detail: balanced` to draw the whole plant as crossed cards, which use all
four views. Every other plant defaults to `balanced`. An imported TreeGen
recipe that leaves out `detail` gets the same defaults.

`detail: sprigs` builds the crown from sprigs: small pieces of it, shaped
from triangles instead of drawn on cards. A few are modelled once per
recipe, and the plant shows copies of them. What a sprig is depends on the
plant:

| Plants | A sprig is |
|---|---|
| English oak, apple, quaking aspen, white ash, flowering dogwood, common hazel, salal, red huckleberry, pussy willow, bigleaf maple without a leaf card | One of 24 twigs with all its leaves. Shrub flowers, berries, catkins and apples are two more models. |
| Scots pine, eastern white pine, Douglas fir, western redcedar | One of 4 small branches with needles. Very large trees have fewer, wider needles. |
| Bigleaf maple with `leafCard: maple` | One of 4 forked twigs, which takes the place of the card. The recipe's leaf colours tint the leaves as they tint the card. |

These are the only species that accept it. Their built-in recipes use it,
except the one named Bigleaf Maple (treegen). Studio shows sprigs when you open the plant itself and writes them to
its exports. Ecotopes, Biomes, Bevy and the lower mesh draw leaf cards.
Procgena's `game_level` selects the first mesh in the distance chain.
`full` reduces to `game`, and `game` reduces to `mobile`.

Standalone seeds cover 0 through 999,999. Placement derives a full
32-bit seed from the specimen pool and slot. Keep that identity for the
cache and use the high 32 bits of `seed * 1_000_000` for generation.
The pool hash includes the profile and effective recipe. The standalone
seed, file name and mesh level are separate from that hash.

## Tree architecture and materials

Choose a botanical species or import a TreeGen plant. The
[catalogue credits](NOTICE-TreeGen.md) cover species profiles and regional
tags. Project recipe keys are independent of scientific and display names.

The original imported bigleaf maple is `tg_bigleaf_maple_treegen`. Choose
`tg_bigleaf_maple` for a five-stem tree or `tg_bigleaf_maple_medium` for a
single leader. The `continuation` branching option on Bigleaf Maple carries
the end frame of a stem into the next branch order. Each order includes a
continuation in its fork or shoot count. Height controls the total length
of the path before bending. Start controls the fraction spent on the stem.
The stem count determines how many leaders grow.

`bark_texture` names a texture recipe. An empty value uses the species
settings. A tree that names one is grown with `procgena_gpu`'s
`Generator::encode_flora`, which takes the texture's settings: look them up
with `TextureOptions::find(&library, name)`. `recipe.leafCard` selects an authored cutout independently of
the surface. The `native` choice uses the species atlas. Bevy looks for
authored cards in the `leaves/` folder under `FloraCardRoot`, by default
`textures/leaves/` in the app's assets folder. Keep the maple card
available when using the two Procgena maples.

## Run examples

```sh
cargo run --locked -p procgena -- --kind flora --recipe tg_english_oak_full
cargo run --locked -p procgena -- --ecotope --recipe tg_oak_woodland
cargo run --locked -p procgena -- --ecotope --recipe tg_coastal_forest
cargo run --locked -p procgena -- --biome --recipe tg_coastal_glade
cargo run --locked -p procgena_biome_bevy --example viewer -- --recipe tg_coastal_forest
```

[Coastal Forest](../assets/recipes/ecotope/tg_coastal_forest.ecotope.yml)
places `tg_douglas_fir`, `tg_salal` and `tg_western_sword_fern` over
native moss and litter. The oak woodland uses `tg_english_oak` at game
detail. Add `procgena_flora_bevy::FloraPlugin` to a Bevy app alongside
the Ecotope and cover plugins. Instances share a generated specimen,
its lower mesh, its maps and its impostor.

## Generation and checks

[GPU growth](../specimen/crates/procgena_gpu/src/flora.rs) takes scalar
settings and a seed. Compute passes generate structure, surfaces, canopy
occlusion and draw counts. [GPU material passes](../specimen/crates/procgena_gpu/src/flora_maps.rs)
paint bark and leaves, project fronds, derive surface normals and packed
occlusion, roughness and metalness, and preserve alpha coverage in the
foliage mip chain. Export reads the generated buffers and maps back.
Each specimen shares a [GPU rig](../specimen/crates/procgena_gpu/src/flora_rig.rs).
Branches and fronds carry their attached leaves. Studio picking reports the
botanical class and source ID. Export includes a skin, normalised weights and
inverse bind matrices in GLB. The optional bend pass poses one subtree in a
separate GPU buffer. A caller applying a pose must extend its culling bounds.
The independent Rust geometry implementation is a test oracle. The runtime has no Node, Three.js or network dependency for flora.

Run from the workspace root with a compute-capable adapter.

```sh
cargo test -p procgena_flora
cargo test -p procgena_gpu flora -- --include-ignored --test-threads 1
cargo test -p procgena_flora_bevy -- --ignored
PROCGENA_FLORA_GALLERY=/tmp/vegetation.png cargo test -p procgena flora_ -- --ignored
```

Each consecutive pair of rows in the gallery shows the chosen game mesh
and its lower mesh from eight angles. The test compares their rendered
coverage and shadows to an empty frame. The GPU tests separately check
triangle streams, selected texture samples and mip coverage.

## Upstream data

This port uses [ProcThreeTree 2.17.2](https://github.com/SamG-Coder/ProcThreeTree/tree/255c8568de9326f328588ce5be78ea827061c4a4)
under its [MIT licence](LICENSE-TreeGen). The tools read the pinned
generator's species defaults and limits and record small conformance
fixtures. The woodland oak fixture keeps the project intact so the tests
exercise both strict and base-plant import.
No geographic range or study data is required.

To reproduce the embedded data, install the pinned checkout's dependencies
with `npm ci --ignore-scripts` there. Then run these commands from Procgena.

```sh
node flora/tools/extract.mjs /opt/ProcThreeTree --check-revision
node flora/tools/reference.mjs /opt/ProcThreeTree --check-revision
```
