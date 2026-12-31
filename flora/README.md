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
{"kind":"treegen-plant","version":1,"species":"English Oak","seed":334}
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
  profile: treegen_2_31_0
  default_seed: 334
  game_level: full
  recipe:
    species: English Oak
```

TreeGen `detail` chooses the authored form of the plant. Grasses, flowers,
crops and ferns default to `closeup`, which builds every blade, petal and
leaflet as geometry and reserves one atlas quadrant for their pigments.
The lower mesh reuses the three projected views in that atlas. When Studio
shows such a plant on its own, it paints only the pigments, which don't
need the plant to be grown again. Set
`detail: balanced` to draw the whole plant as crossed cards, which use all
four views. An imported TreeGen recipe that leaves out `detail` gets the
same defaults.

Trees and shrubs default to `sprigs`, which builds the crown from sprigs:
small pieces of it, shaped from triangles instead of drawn on cards. A few
are modelled once per recipe, and the plant shows copies of them. What a
sprig is depends on the plant:

| Plants | A sprig is |
|---|---|
| Most broadleaf trees and shrubs | One of 24 twigs with all its leaves. Flowers, berries, catkins and fruit are two more models. |
| Conifers with needles or scales | One of 4 small branches. Cones are models too. Very large trees have fewer, wider needles. |
| Palms, tree ferns, rosettes such as the Joshua tree, canes, willows, gums, araucarias and pollarded trees | One of 4 single leaves, leaflets, flowers or fruit. |

Plants with a great many leaves or flowers get plainer ones, to keep the
whole plant small enough to export.

Leaves borrowed from another species (`leafSource`, `shape`) are the sprigs of
that species. A `leafCard` stands for the leaves in its picture: the tree
grows those of a species that has them, in the colours of the picture, which
the recipe's leaf colours tint. White colours show them as they are. The twigs
of an uprooted tree that would lie below the ground are moved up to rest on it.

Set `detail: balanced` to draw a tree or shrub with leaf cards instead.

Studio shows sprigs when you open the plant itself and in its Ecotope and Biome
viewers, and writes them to exports. Bevy, impostors, the lower mesh and dense
cover draw leaf cards.
Procgena's `game_level` selects the first mesh in the distance chain.
`full` reduces to `game`, and `game` reduces to `mobile`.

Standalone seeds cover 0 through 999,999. Placement derives a full
32-bit seed from the base seed and the specimen's slot. Keep the specimen id
for the cache and use the high 32 bits of `seed * 1_000_000` for generation.
Different 32-bit seeds can therefore give one generation seed.
The pool hash includes the profile and effective recipe. The standalone
seed, base seed, file name and mesh level are separate from that hash.

A plant's sprigs, the models of its twigs, leaves and flowers, are seeded from
`FloraOptions::base_seed` and not from the plant's own seed. All variants of a
recipe therefore have the same sprigs, and another base seed gives others.
Recipe files can't hold a base seed: it belongs to the project.

## Tree architecture

Choose a botanical species or import a TreeGen plant. The
[catalogue credits](NOTICE-TreeGen.md) cover species profiles and regional
tags. Project recipe keys are independent of scientific and display names.

The original imported bigleaf maple is `tg_bigleaf_maple_treegen`. Choose
`tg_bigleaf_maple` for a tree of several stems packed close together or
`tg_bigleaf_maple_medium` for a single winding trunk.

`stems` is how many stems a tree has, from 1 to 16. Each species starts with the
number that it has in nature. Every stem carries at least one branch with leaves,
so a tree never has more stems than `branches`. A pollarded or pruned palm keeps
only some of its fronds, a fan palm with a low `density` has fewer blades, and the
lowest fronds of some fan palms are dry, so these can have fewer stems. With two
or more, these settings shape them:

- `stemForm: slender` grows one trunk with thinner stems around it that lean
  outwards, each with a part of the crown. `stemForm: trunks` grows full trunks
  that share one crown.
- `stemSpacing` is about how far apart neighbouring stems stand, in metres. At 0
  they share one base.
- `stemAngle` is the greatest angle in degrees between full trunks and the
  vertical. Slender stems don't use it.

Gums and other trees with scaffold arms, and a few with crowns of their own, such
as the doum palm, only grow full trunks and have no `stemForm`. Pollarding leaves
one stem of a tree whose slender stems grow from the ground. Seven species
decide on their stems themselves and ignore `stems`: each of the `branches` of a
serviceberry or staghorn sumac is a stem, and the red mallee, dwarf apple,
narrow-leaved paperbark, snow gum and coastal tea tree have stems that are part
of their crowns.

`crook`, from 0 to 1, makes the stems and branches of a tree turn at random as
they grow. Thin branches turn the most and stems the least. At 0, the usual
value, they grow in smooth arcs. `bend` and `twist` instead curve a whole
stem.

`crownDome`, from 0 to 1, sets how far the crown is rounded off. At 0,
branches end wherever they grow to and the outline is ragged. `null`, the usual
value, follows the species. The two maples use 0, with few, small leaves, so
that their limbs show through the crown.

Palms, trees that end in rosettes and trees with scaffold arms, such as gums,
have neither setting. On trees with a crown of their own, such as the monkey
puzzle, `crook` turns only the stems.

A recipe may set any setting of its species, but some do nothing for its kind of
crown: `shoots`, for example, needs boughs, which a palm doesn't have. Studio
leaves those out, and `has_effect` tells other tools which they are.

## Cut and pruned plants

`recipe.cutHeight` saws the stems of a tree or shrub off at a height in metres. A low cut
leaves a stump, or a coppiced stool with the stems of a shrub. A high one makes a pollard.

| Setting | What it does |
|---|---|
| `cutAngle` | Slope of the cut in degrees. |
| `cutBranches` | `keep` leaves the branches that grow below the cut. `clear` takes them away. |
| `regrowthYears` | Years of new shoots since the cut, 3 unless you change it. Set it to 0 for a bare stump. Palms and dead trees grow none. |
| `cutColour`, `cutWeathering` | Colour of the heartwood, and how grey and cracked it is. |
| `heightCap`, `widthCap`, `depthCap` | Size in metres of a box that the plant is pruned to, such as a hedge. 0 leaves that side free. Palms can't be pruned. |
| `vigour` | Below 1, the plant is smaller and thinner than usual. |
| `leafLow`, `leafHigh` | Leafy twigs grow only between these two shares of the height. Small branches left with none go too. The trunk, main limbs and a shrub's stems stay. |

Every cut ends in a flat face with the end grain of its species: its rings, heartwood and
bark. The face has a material and maps of its own in Studio, in Bevy and in exports. Its
triangles have material 3 and the class `Cut end` in `procgena_gpu::flora_rig`.

New twigs need room beyond that of the whole plant. A few trees with very many small leaves,
such as mountain beech and silky oak, have little left with `sprigs`. When you cut or prune
them, they get fewer leaves on every shoot, and larger ones to make up for it.

To compare the wood and the end grain with ProcThreeTree, record both and run the tests on
them:

```sh
node flora/tools/wood.mjs <checkout> /tmp/wood '{"cutHeight": 2}' "English Oak"
PROCGENA_FLORA_WOOD=/tmp/wood cargo test -p procgena_gpu wood_matches_treegen -- --ignored
node flora/tools/cuts.mjs <checkout> /tmp/cuts "English Oak"
PROCGENA_FLORA_CUTS=/tmp/cuts cargo test -p procgena_gpu cut_ends_match_treegen -- --ignored
```

## Plants described by plans

Many wildflowers and other small plants are described as data instead of code. The *plan*
of a plant lists its leaves, its flower head and the parts of one flower. All plans are drawn
by the same three compute passes, so a plant whose parts are already covered needs no
shader of its own. How many triangles it takes follows from its plan.

Most plans place leaves, branches and a flower head along each stem. Plants of the mint
family use `tiers` instead: pairs of leaves, with flowers in tiers above them.

A plant that fits neither has a `layout`, which it shares with its relatives. The layout's
shader, `flora_plan_<kind>.wesl`, places the leaves and flowers. The plan has the numbers, the
colours and the shapes of the leaves and petals, so that one shader draws them all.
A tufted grass has a `tuft` in its layout, which counts its flower stems apart from its leaves.

A `measured` layout draws the plant in metres at any size, and two more passes then find its
bounds and scale it to the recipe's height. Its plan holds little more than the number of
leaves, because the shapes and colours are in the shader. Such a plant has no cards: it is the
same mesh at every `detail`. See `herb` in [plan-layout.mjs](tools/plan-layout.mjs).

Raspberries, blackberries, currants, gooseberries, cloudberries, strawberries and the garden
rose grow as in ProcThreeTree, with leaves of Procgena's own: folded, with teeth cut into
their edges. Some of the berries differ in more, which `flora_plan_berries.wesl` lists.

| What | Where |
|---|---|
| Every field of a plan, and its unit | `procgena_flora::plan`, in [plan.rs](crates/procgena_flora/src/plan.rs) |
| The plans | [plans.json](crates/procgena_flora/data/plans.json), written by `tools/extract.mjs` |
| Flowers, heads and markings that ProcThreeTree draws with code | [plan-parts.mjs](tools/plan-parts.mjs), where they are written as data by hand |
| Plants that ProcThreeTree draws with a function of their own | A file for each such function, such as [plan-nettles.mjs](tools/plan-nettles.mjs) with the shader [flora_plan_nettles.wesl](../specimen/crates/procgena_gpu/shaders/flora_plan_nettles.wesl) |
| What the shader of a layout draws with | [flora_plan_brush.wesl](../specimen/crates/procgena_gpu/shaders/flora_plan_brush.wesl), and [flora_plan_own.wesl](../specimen/crates/procgena_gpu/shaders/flora_plan_own.wesl) for surfaces with code of their own. Layouts share the lobed leaf of [flora_plan_compass.wesl](../specimen/crates/procgena_gpu/shaders/flora_plan_compass.wesl) |
| What the shader of a `measured` layout draws with | [flora_plan_herb.wesl](../specimen/crates/procgena_gpu/shaders/flora_plan_herb.wesl) for blades, stalks and flowers, and [flora_plan_growth.wesl](../specimen/crates/procgena_gpu/shaders/flora_plan_growth.wesl) for thick stems and shoots |
| The skin of cacti, painted along their ribs | [flora_cactus_skin.wesl](../specimen/crates/procgena_gpu/shaders/flora_cactus_skin.wesl) |
| The passes | `procgena_gpu`: `src/flora/plans.rs`, and `shaders/flora_plants_plan.wesl` with the `flora_plan_*.wesl` files |

The recipe's settings change a planned plant as they change any other. `variant` picks its
stage: in bud, in seed, faded, sparse or in full flower.

`detail: closeup`, the default, draws the plan. The lower mesh and `detail: balanced` show
pictures of that mesh on cards.

To compare the plans with ProcThreeTree, record its plants and run the test on them:

```sh
node flora/tools/plants.mjs <ProcThreeTree checkout> /tmp/plants
PROCGENA_FLORA_PLANTS=/tmp/plants cargo test -p procgena_gpu plants_match_treegen -- --ignored
```

To compare them [through the year](#days-of-the-year), record `natural@year`. The settings here
leave out ProcThreeTree's snow, which Procgena doesn't have. The recordings take about 6 GB. The
test lists the few plants that differ, and why:

```sh
mkdir /tmp/year
node flora/tools/plants.mjs <ProcThreeTree checkout> /tmp/year natural@year \
  '{"phenology":{"cutback":365,"siteDay":180}}'
PROCGENA_FLORA_PLANTS=/tmp/year cargo test -p procgena_gpu plants_match_treegen -- --ignored
```

To compare the textures of their leaves, name the species to record:

```sh
mkdir /tmp/maps
node flora/tools/maps.mjs <ProcThreeTree checkout> /tmp/maps '{}' "Saguaro" "Golden Barrel Cactus"
PROCGENA_FLORA_MAPS=/tmp/maps cargo test -p procgena_gpu maps_match_treegen -- --ignored
```

`plants.mjs` also takes a list of variants, and a variant can have a day of the year after it.
Add `natural@bloom` to record each plant on the day with most flowers, or `natural@215` for
day 215.

## Hanging and climbing plants

A *vine* grows over the surface of another object, its *host*: ivy on a wall, jasmine around a
trunk, petunias over the edge of a balcony. Vines are recipes of a kind of their own,
`.vine.yml` files in `assets/recipes/vine/`. There are ten: English, variegated and Boston
ivy, Virginia creeper, creeping Jenny, golden pothos, star jasmine, bougainvillea, trailing
petunia and ivy geranium. Their stems, leaves and flowers are all modelled.

```yaml
name: Cottage Wall
vine:
  mix: {english_ivy: 1, star_jasmine: 0.5}
  start: {foot: true}
  climb_height: 4
```

| Setting | What it does |
|---|---|
| `mix` | Which plants grow, up to six, and how much of each. Only the proportions count. |
| `style` | `automatic` grows each plant as it does in nature. `hang`, `climb` and `both` decide for all of them. |
| `start` | Where a vine starts when you don't say: at the `foot` of the host, all around it, or along its upper `edges`. |
| `length`, `uneven` | Length of the longest strands in metres, and how much they differ. |
| `climb_height`, `climb_width` | How high a vine climbs, and how far it spreads to each side of its root, in metres. |
| `thickness`, `leaf_size`, `flowers` | Factors for how densely the plants grow, the size of leaves and the number of flowers. |
| `flower_colors` | The colour of each plant's flowers. |

Grow a vine with `procgena_gpu::Generator::grow_vine`. Its `VineInput` names:

- **The host.** `VineHost::of` takes the parts of a specimen that a `TagFilter` picks, such as
  the bark of a tree. `VineHost::new` takes the triangles of any other mesh.
- **Where the vine grows.** `roots` are points from which it climbs by itself, and `area` is a
  list of discs that it covers. Without either, it starts where the recipe says.
- **The ground.** Strands stop above that height.

The vine is a mesh of its own, in the host's coordinates. Its vertices have part 1 for stems, 2
for leaves and 3 for flowers. The same host, recipe and seed always give the same vine. It has at
most 400,000 triangles at full detail. A vine that would need more starts from fewer points, so
it still reaches its whole area. The lower level has at most about a third of the triangles.

`Generator::grow_vine_specimen` returns both levels as one specimen instead, with parts tagged
`stem`, `leaf` and `flower`, so that other generators can read the vine. It has shapes only,
without colours or maps.

`VinePainter` paints the maps that the mesh names. Studio
[shows vines](../procgena/README.md#hanging-and-climbing-plants) on a sample wall or trunk, and
exports them. See [the design](../docs/hanging-plants.md) for how they grow.

## Days of the year

`recipe.day` draws a plant as it looks on a day from 1 to 365. A tree is bare in winter, unfolds
small pale leaves in spring, flowers and fruits in its weeks, and turns and drops its leaves in
autumn. A meadow plant starts as a rosette or first leaves, grows its stem, opens its flowers,
sets seed and stands as dry stems until spring. Without a `day`, a plant shows everything at its
best, whatever the season.

Only species with a calendar have the setting, and `procgena_flora::has_calendar` tells which.
Studio shows it under "Time of year". Two more settings apply to plants whose dead stems stand
through the winter:

- `cutback` is the day in spring on which last year's stems are cut down to stubble.
- `siteDay` is the day at the place where the plant grows, for a plant that is some days ahead of
  its neighbours or behind them. It decides whether the stems are cut yet.

The recipe itself doesn't change with the day. `Recipe::on_its_day` returns the recipe that is
drawn, and `Recipe::season` in it says how far the plant is in its year. The dates come from
[calendar.json](crates/procgena_flora/data/calendar.json). Some small plants need other parts on
some days, and [seasonal-plans.json](crates/procgena_flora/data/seasonal-plans.json) has their
plans for these.

## Shrubs that spread

`recipe.branches` sets how many stems a shrub has. `recipe.stemSpacing` sets
the distance in metres between them, so that they rise from a patch of ground
instead of one base. The patch is flat: on a steep slope its outer stems start
above or below the ground. `stemForm: wand` grows long stems that hardly fork,
with `forks` short leafy branches along each. With wands, `newGrowth` brightens
the young leaves at the ends of the stems.

`tg_salal` is a low patch that covers the ground, and `tg_salal_bush` is the
same plant grown up into a dense mound.

## Surfaces

`bark_texture` names a texture recipe. An empty value uses the species
settings. A tree that names one is grown with `procgena_gpu`'s
`Generator::encode_flora`, which takes the texture's settings: look them up
with `TextureOptions::find(&library, name)`. `recipe.leafCard` selects the leaves of an authored picture independently of
the surface, and `native` keeps those of the species. Only plants drawn with
leaf cards show the picture itself. Bevy looks for the pictures in the
`leaves/` folder under `FloraCardRoot`, by default `textures/leaves/` in the
app's assets folder.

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
GPU tests compare plants and textures with samples recorded from ProcThreeTree,
in `procgena_flora/data/reference.json`. The runtime has no Node, Three.js or
network dependency for flora.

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

To compare the bark of every tree and shrub with a ProcThreeTree checkout,
record its maps in an empty folder first.

```sh
node flora/tools/bark.mjs <checkout> <folder>
PROCGENA_FLORA_BARK=<folder> cargo test -p procgena_gpu --lib bark_matches -- --ignored --nocapture
```

## Upstream data

This port uses [ProcThreeTree 2.31.0](https://github.com/SamG-Coder/ProcThreeTree/tree/514ea2f9926d839d377fef7f5620336e8c9c1f63)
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
