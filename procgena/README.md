# Procgena studio

Start from the workspace root with a compute-capable graphics adapter
and the [`bevy_egui` checkout](../README.md#procgena) beside it.

```sh
cargo run --locked -p procgena -- --kind flora --recipe tg_english_oak_full --seeds
```

The default is English Oak. Omit `--seeds` for a larger viewport.
Use `--kind flora --recipe tg_bigleaf_maple_medium` for a single-stem maple.
The Flora library contains trees, shrubs, grasses, crops, flowers and other
botanical recipes. Use the separate Plant family for dense ground cover.

A **recipe** is a reusable configuration. Generating it with a seed gives
you a **specimen**, a mesh or similar representation with its metadata.
Each occurrence of that specimen in a scene is an **instance**.

The specimen and Ecotope previews stand on a ground grid with a line
every metre, so you can judge sizes at a glance. Fainter lines every
10 cm appear around small specimens and as you zoom in. Turn the grid
off with **Ground grid** in the **Scene** menu.

**Scene**, at the right-hand end of the toolbar, sets the lighting, backdrop
and camera. **Reset scene** restores these settings, including sky occlusion
and voxel shadows, and keeps the LODlets quality and budgets. The Terrain
and World viewers don't have this menu.

**Person** in the toolbar shows a 1.75 m person silhouette that always
faces the camera. It starts beside a specimen or Ecotope, or at the
centre of a Biome's view. Click bare ground to move it there; clicking
a specimen still inspects it. In the Terrain viewer the person stands
where you last clicked the ground, which is also the orbit pivot.
Start with `--figure` to turn it on.

## Hanging and climbing plants

The **Vines** family holds plants that grow over another object. The preview
grows them on a sample wall with a ledge. Choose **Trunk** beside **Grows on**
in the toolbar to see them on a tree trunk instead, or start with `--trunk`.
The size of the wall or trunk follows the vine's length and climbing height.
Exports hold the vine alone, in the wall's or trunk's coordinates.

```sh
cargo run --locked -p procgena -- --kind vine --recipe english_ivy --trunk
```

## Import a TreeGen plant

Open the project menu (**Open project** or the project name), choose
**Import TreeGen plant…** and select a plant JSON file. Edit the draft,
then use **Save recipe** to write a project `.flora.yml`. The original JSON
stays untouched. See [Flora](../flora/README.md) for recipe fields and seeds.

```sh
cargo run --locked -p procgena -- --kind flora --recipe tg_english_oak_full
cargo run --locked -p procgena -- --ecotope --recipe tg_coastal_forest
cargo run --locked -p procgena -- --biome --recipe tg_coastal_glade
```

## See an asset at different levels of detail

Ecotopes and Biomes draw plants, stones and dead wood with LODlets, which use
fewer triangles as something gets smaller on screen. Plants, and shoots on dead
wood, then turn into small cubes. Open **LODlets** in the viewport bar to see
the open plant, stone or piece of dead wood this way.

Plants have the button if all their leaves, flowers and fruit are modelled.
Those that show some of them as flat pictures (cards) don't have it. The
**Full detail** setting decides this: for trees and shrubs, choose **Sprigs**.

Studio builds the asset's LODlet first, which can take a few minutes for a
large tree. The menu says **Building LODlet…** and the usual view stays until
it is ready. Finished ones are saved, so the next time is quick. You can keep
moving the camera and editing while the menu is open. Each edit builds the
LODlet again. Press the button again or **Escape** to return to the usual view.

- **Max** (default), **High**, **Medium** and **Low** set how much detail to
  keep. The sliders below change these settings one by one, and the menu then
  says **Custom**. None of them build the LODlet again. The menu leaves out
  sliders that do nothing for the open asset.
- **Show detail levels** colours triangles orange and cubes blue.
- In the **Default** view, open **Scene → Lighting**. For a single
  specimen, enable **Preview with LODlets**. Tick
  **Sky occlusion** for shade under the canopy and **Voxel shadows** to
  trace sunlight through foliage. Try them separately or together from the
  same spot. Both start off. The usual shadow map and contact shading remain.
- **GPU time** sets a target for drawing and lighting the LODlets in each
  frame. Drag the slider or click the number to type milliseconds. The
  selected quality is the ceiling. Detail returns whenever the GPU has time,
  even while the camera moves. Step 0 is full selected quality. At step 32
  the view uses Low or any coarser settings you chose. A device without GPU
  timestamps keeps your selected quality.
- With **GPU time** on, **Sharpen** can spend extra time when little moves on
  screen. **Extra time** caps the increase as a percentage of the usual target.
  **Delay** sets how long motion must stay low. **Ramp** is the target time
  to regain detail. Load can slow or pause the ramp. Both times are in
  milliseconds. Fast motion restores the regular target.
- **Memory** sets a soft target in MiB for the models, draw lists, shadows
  and lighting grid. A drag applies on release. Coarse fallback data and
  fixed storage can exceed the target. The rest of the editor and render
  targets use additional memory. With this control off, model streaming uses
  its usual 1 GiB allowance.
- **Override viewing distance** draws the asset with the detail it has from
  that many metres away, while the camera stays where it is. Use it to look
  at a distant plant up close.
- The status bar counts the triangles and voxels (the small cubes) drawn in the
  current view, without shadows.

Both budgets start off. Editing a limit enables it. Untick it to keep the
number for next time. The menu remembers separate settings for single assets
and scenes until Studio closes. These controls leave the recipe and camera
alone and reuse the same baked model.

**Parts**, **Wire** and **Isolate** need the usual view, so they are off while
the LODlet is shown.

## Choose a recipe

Some settings name another recipe: an Ecotope's plants and stones, a Biome's
terrain and Ecotopes, the neighbouring land, a World's Biomes, and the
textures of trees, stones, dead wood and mushrooms. Each shows a card with that
recipe's picture and name. Click the card to choose another.

- Only recipes that work there are listed. An Ecotope's cover layer lists
  plants, for example, and a points layer lists flora, stones, dead wood and
  mushrooms, with a button for each kind.
- Type to search names, other names, tags and descriptions. Narrow the list
  by group, tag or favourites, and flora by its plant filters.
- Click a recipe to see a larger picture and its details. Double-click it, or
  press **Enter** or **Choose**, to use it. The arrow keys move between
  recipes, and **Escape** closes the list without changing anything.
- Bark and stone textures start with the ones made for the job and those of
  your project. Tick **Show all textures** for the rest. Dead wood and
  mushrooms accept only the textures listed.

Choosing a recipe keeps the setting's other values, such as an entry's density
and spacing. A recipe is used as it was last saved, without unsaved edits.

## Edit an Ecotope

Choose **Ecotopes** in the Library or open a forest or a meadow.

```sh
cargo run --locked -p procgena -- --ecotope
cargo run --locked -p procgena -- --ecotope --recipe sunbreak_meadow
cargo run --locked -p procgena -- --ecotope --recipe pine_forest_floor
```

The preview places instances on a flat 24 × 24 m patch. Click a specimen to
identify its layer and entry. Reroll changes the seed. **Save recipe** writes
a project `.ecotope.yml`. Removing inherited keys can produce a standalone
recipe so the base cannot bring them back. Every asset you choose, built-in
or project, is stored by its key, so saved changes to that asset show in
the Ecotope. Unsaved edits to it show once they are saved.

- **+ Points** adds a layer where trees, flora, stones, mushrooms and deadwood
  compete for space. **+ Cover** adds plants that respect higher layers'
  footprints and leave no footprints of their own.
- Use **+ Entry** to add an asset, or click an entry's card to
  [choose another](#choose-a-recipe). Each layer and entry has a stable key. Renaming a key moves its copies. Changing an
  asset under the same key keeps where its copies stand.
- Higher priority goes first. Give each layer a distinct priority.
  **Level** selects the canonical ground level for terrain placement.
  All levels use the same flat surface in this preview.
- Density counts point instances or plant crowns per square metre before
  thinning. A plant specimen is a clump. Its **Crowns** and **Radius**
  settings control the number and spread of roots. **Stems** controls how
  many stems share a root. For example, 60 meadow grass crowns give five
  12-crown clumps per square metre. The sum of instance densities times
  cell width squared must be at most one. Smaller cells increase placement work.
  Dense previews display a sample of at most 4,096 points or 30,000
  clumps per plant specimen. The placement count includes all instances.
- Spacing is the minimum centre distance in metres. Footprint is a
  radius at unit scale. Clearance extends the disc for lower layers.
  Clustering thins candidates outside patches of the selected size.
- **Specimens** sets how many different specimens an entry asks for (1–32).
  Entries with the same recipe share their specimens: each draws from as many
  as the largest number any of them asks for. Plant entries default to four
  clumps. Each instance keeps its chosen slot when you
  adjust density. **Follow slope** ranges
  from upright (0) to aligned with the local surface normal (1). **Lean**
  adds up to the chosen number of degrees. **Sink** lowers the instance
  by a fixed distance in metres in addition to its recipe's burial.

Trees, shrubs, stones, dead wood and mushrooms in this preview are drawn
with LODlets. Up close you see every modelled leaf. Further away Studio
draws fewer triangles, then replaces leaves and thin branches with small
cubes about two pixels wide. Trunks turn into cubes only much further away.
Stones and logs stay triangles.

- **LODlets** in the viewport bar opens the
  [same menu as for a single asset](#see-an-asset-at-different-levels-of-detail).
  Lower presets use coarser shapes, so the view draws faster. Closing the menu
  keeps its settings, and the button then names the preset if it isn't Max, and
  any viewing distance you chose.
- **Show detail levels** in that menu colours each part by how it is drawn,
  which shows where triangles change to cubes.
- **Override viewing distance** goes by the middle of the view, and can only
  make the scene coarser. Another scene starts without it.
- While the menu is open, the status bar counts the triangles and voxels drawn
  for these assets.
- The first time you open an Ecotope, Studio prepares a model of each
  specimen in the background. This can take a few minutes for a mixed
  forest. The status bar counts the models left, and simpler stand-ins
  are shown until each is ready.
- Studio saves the model and its lighting densities together in
  `derived/models/` under the assets folder. It keeps up to 30 GB and
  rebuilds missing or outdated pairs as needed.
- Edges get smoother for about half a second after the camera stops.

For hand-authored files see [Sunbreak meadow](../assets/recipes/ecotope/sunbreak_meadow.ecotope.yml).
Move old `scatters:` content to `layers:`, choose `points` or `cover`,
and give each asset a key under `entries:`. Set density and spacing in
the entry. For trees, multiply the old trees per hectare by the stand and
species density scales, then divide by 10,000. For plants, multiply the
plant density by the field and entry scales. The resulting value is the
entry's `density`. The new lattice and seed streams can change positions.

The [Ecotope catalogue](../assets/recipes/ecotope)
includes the former tree and plant mixes under their original keys,
alongside `boulder_field`, `kindling`, `twig_litter` and `fallen_logs`.
For example, select `pine_stand` or `meadow` in the Ecotopes library.
The [Flora](../flora/README.md) and [plant cover](../plant/docs/cover.md)
guides give working file examples.

## Edit a Biome

Choose **Biomes** in the Library. **Pine glade** puts pines on the steeper
parts of rolling hills and meadow in the hollows. **Rock garden** adds
a third overlapping rule for grass. Each bare Terrain also has a Biome
you can use to start from scratch.

```sh
cargo run --locked -p procgena -- --biome
cargo run --locked -p procgena -- --biome --recipe rock_garden --tags
cargo run --locked -p procgena -- --biome --recipe pine_glade --neighbours rock_garden
```

The editor frames the region containing the origin and a strip of the
regions around it, on the same blended ground as the Terrain editor. The
ground passes smoothly from one Biome to the next, and the plants change
in patches: each spot near a border belongs to one region, and only that
region's Biome grows there. **Neighbours** picks the Biome of the regions
around the centre. Choose **Self** to repeat the Biome you are editing.
Under **Borders**, **Reach** sets how far its patches spread past a border
and **Patch size** how wide they are. **Coverage** and **Landforms** draw
the outlines of the regions. This ground has no rivers or roads, so rules
that ask for them match nothing here.

Scroll to zoom toward the
pointer, drag to orbit and right-drag to pan. Double-click or press
**F** to fit the region again. Click a specimen to inspect its rule.
Use `--biome --zoom 100` to start closer to the centre.

The Biome viewer uses the Terrain viewer’s GPU tiles and refinement
worker. It draws the whole region immediately, then refines from the
centre out toward 1 m sample spacing, even while the camera is still.
The finest tiles stay drawn wherever they fit the 200,000-triangle
terrain budget, including joins. The GPU cache keeps detail for return
visits within 256 MiB. Changing the terrain or seed starts fresh.
Editing Ecotope rules, switching overlays and moving the camera reuse
the terrain. As in Terrain, the mesh shows natural relief.

Studio shows an initial sample of the assets while it places every solid
layer across the region in the background. Once placement finishes,
zooming keeps the same trees, stones, dead wood and mushrooms in the
same horizontal positions. Ecotopes sample the ground for root heights,
terrain tags and coverage weights. These samples also supply the ground
tint for subpixel plants. Dense cover is sampled as you move closer.

**Asset LOD** in the viewport bar controls how trees, shrubs, stones, dead
wood and mushrooms are drawn in the Biome preview.

| Setting | Moving away from the specimen |
| --- | --- |
| LODlets (default) | Gradually fewer triangles, then small cubes for plants, as in the Ecotope preview |
| Three levels | Full mesh to reduced mesh over 240–176 px, then to a card over 88–56 px |
| Two levels | Full mesh directly to a card over 128–96 px |

With LODlets, the Biome is shown in perspective, and the **LODlets** menu works
as it does for an [Ecotope](#edit-an-ecotope). Studio prepares the same saved models, so the
first view of a Biome can take a few minutes to reach full detail. Trees far
from the middle of a close view have no shadows.

The other two settings have no perspective. They go by the longest side of
the scaled specimen in screen pixels, so a large tree and a small rock at
the same distance can draw at different detail. Specimens without a reduced
mesh, including stones, use the two-level transition with either of them.
Both share the same bake.
Each point placement keeps its own position and selection label.
Colour, picking and shadows use complementary pixels in each fade.
There is no shared triangle or draw quota for point placements.

A card is a flat picture of the specimen that turns to face you. Studio
bakes 25 views of each specimen from its GPU mesh and materials,
including the leaf cutouts, and shows the view closest to the camera's.

Dense `cover` layers keep their existing
ground tint, local meshes, cards and distant coverage tiles. The
terrain controls and budget are independent.

To open a project Biome, use its saved key. For instance, with a
`mountains_updated.biome.yml` in the default project's `recipes/biome` folder, run

```sh
cargo run --locked -p procgena -- --biome --recipe mountains_updated
```

1. Choose the Terrain. Toggle **Landforms** to see terrain tags or
   **Coverage** to see how the rule weights overlap. Both use the current
   camera. Narrow transitions can fall between samples at wide scales.
2. Use **+ Ecotope** and choose an Ecotope. Select any number of
   landforms. An empty selection matches all landforms. **Require all**
   and **Exclude any** apply to flags such as `wet`, `road` and `underwater`.
3. Set **Weight** from 0 to 1 to scale this rule's density. **Blend**
   is the transition reach in metres on each side of a landform edge.
   The wider request wins where rules exchange landforms. A pair of
   zeroes gives a sharp edge. Flags remain hard constraints.
4. Save a project `.biome.yml`. Every project and built-in choice stays
   linked by key, so saved changes to it show in the Biome. Unsaved edits
   to it show once they are saved.

Every rule has its own stable key. Changing a key changes the placement. All participating Ecotopes share one priority order and
footprint pass. Edit layers, assets and spacing in **Ecotopes**.
See the [Pine glade file](../assets/recipes/biome/pine_glade.biome.yml)
for a complete example.

## Edit a World

Choose **World** in the Library or start with one of the three landscapes.

```sh
cargo run --locked -p procgena -- --world
cargo run --locked -p procgena -- --world --recipe rain_shadow
cargo run --locked -p procgena -- --world --recipe headlands
```

**Archipelago** opens by default with islands, shelves and deep channels.
**Rain Shadow** spans dunes, desert ridges and badlands. **Headlands**
places mountains and rolling hills along the coast.

Drag to pan, scroll to zoom and click a region to inspect it. **Fit**
returns to the origin. The colours show the selected Biome for each
region. Percentages count the regions whose middles are in view. The
field layers show the values that chose each region's Biome, read at one
point per region, before local terrain relief. Use **Open terrain recipe**
to inspect the land separately with the Terrain editor’s seed and neighbours.

- **Biomes** selects the candidates. Expand one to change its relative
  weight and preferred field values. Compare **Initial draw** with the
  result after neighbour passes. The five scale recipes use **First match**
  until you explicitly switch to **Weighted**.
- Your project's Biomes are listed after the built-in ones. World files name
  them with the project's id, such as `my_forest:marsh`, so a project Biome
  never replaces a built-in one with the same key. Save a Biome to see its
  changes in a World.
- **Affinity** sets relative weights for neighbouring pairs. Select a
  cell to override the default. Both halves of the matrix change together.
- **Geography** edits World scale, region shape and fields. World elevation
  bumps raise or lower the shared field at a position in metres. This
  can change which Biomes are likely in surrounding regions.
- **Region** shows the selection probabilities for the displayed pass.
  Pin a Biome by region ID or anchor it to a point in the region. A pin
  fixes the assignment and leaves the World elevation field alone.

**Reroll** changes the seed. **Reset all** restores saved settings.
If a setting is invalid, the map keeps the last valid preview. Save
with **Save recipe…** under `recipes/world/`. If a change removes an
inherited candidate or preference, Studio writes a complete `.world.yml`
so the removed settings stay absent on reload. The camera, field layer
and **Initial draw** switch are view settings.

## Edit terrain

In **Library**, choose **Terrain** from the family filter or type a name
in **Search recipes**. Select a recipe to edit its region. To launch
directly into the same editor, run

```sh
cargo run --locked -p procgena -- --kind terrain --recipe mountains
cargo run --locked -p procgena -- --terrain --neighbours self
cargo run --locked -p procgena -- --terrain --recipe mountains --neighbours rolling_hills --wide --map
cargo run --locked -p procgena -- --terrain --recipe islands --neighbours shallow_ocean --map
cargo run --locked -p procgena -- --terrain --recipe desert --neighbours self
cargo run --locked -p procgena -- --terrain --wire
cargo run --locked -p procgena -- --terrain --tags --map
cargo run --locked -p procgena -- --terrain --recipe islands --neighbours shallow_ocean --wide --map --warp 1600,2400,4
```

`--warp` sets how much the borders of the ground wander, here and in the
Biome editor: the most a border can move, the length of its largest wiggles (both
in metres), and how fine the wiggles get, from 1 to 6. It must come in that
order, and the first can't exceed the second or 5,000 m. A World sets its own under
**Geography**.

Plants and stones have borders of their own, which wander further than the
ground's and keep each region in one piece. The World map shows those. In the
Biome editor, turn on **Biomes** to see whose plants and stones grow where.

The inspector controls elevation, erosion, swells, hills, mountains
and borders. **Base elevation** (`base.elevation`) adds a signed offset
in metres to this terrain’s local height. It leaves sea level and the
World elevation field unchanged. Try **Islands** at −12 m surrounded by
**Shallow Ocean** at −32 m. Raise the island base to expose more of its
ridges. **Deep Ocean** starts at −230 m. **Desert** uses two octaves
of low ridges, while **Dunes** uses one.
The height sliders for **Swells**, **Hills** and **Mountains** have a
centre mark at zero, which turns that layer off. Negative swells and
hills exchange rises and dips for the same seed. Negative mountains
cut trenches along the ridge lines. Both ridges and trenches need
nonzero coverage. **Blend** sets how far the land reaches past its
borders into its neighbours. A wider blend softens the transition.
**Stiffness** and **Margin** have no effect, here or in generated worlds.
**Save recipe…** creates a project variant under `recipes/terrain/`.
Studio preserves road and river settings in the file and previews natural ground.

While you drag a slider, the viewport draws the GPU height samples
directly. After release, the status bar shows how many chunks have
finished refinement. You can move the camera or keep editing during
the build. Each edit cancels the unfinished build. Export becomes
available as soon as the whole extent passes validation at its base level.

Zoom in to see progressively finer triangles. Studio starts at the
centre of the view and works outwards. It keeps the parent visible
until all four children pass validation and fit the triangle budget.
Moving the camera reorders pending work. A batch already running
finishes and stays available in the cache. After the visible work
finishes, Studio prepares the next level near the centre. Zooming back
out reuses the coarser meshes.

Click the **drawn · cached** readout in the status bar, or turn on
**Overlays → Tile detail**. Each tile shows its drawn sample spacing.
An arrow points to the finest cached spacing inside that tile. For
example, **16 m → 8 m** means a finer mesh is ready for a closer look.
The triangle count includes joins between levels. If the coarsest
view already exceeds the budget, Studio keeps the whole view visible.

The green outline marks the centre region. Choose **Neighbours → Self**
to edit every region together. Choose a named recipe to hold the
surrounding land at its saved settings, even if you pick **Mountains**
while editing Mountains. **Swap** puts the draft outside the
outline and the chosen recipe inside. The inspector keeps editing the same
draft. **Reroll** changes the land and the outlines together. The seed
control edits the recipe's standalone default seed. The library and seed
browser show a 1,024 m patch of each terrain in isolation.

The default world spaces region sites about 2 km apart, giving an
average area of 3.46 km². The status bar shows the actual area and
neighbour count. The dimensions on the left measure the entire preview.
**Overlays → Sea level · 0 m** shows a flat, translucent water surface
with a cyan shoreline. Shallows reveal more of the seabed. Deeper water
looks darker, and the cut edges of the preview show the water column.
The overlay starts on and covers every area below zero, including isolated
hollows. Turn it off to inspect the bare seabed. Picking and mesh export
always use the ground. The overlay stays out of saved recipes.

Under **Overlays**, **Region borders** traces the centre in green and surrounding
regions in white. Turn it off to judge the
blend, or launch with `--no-borders`. **Chunk edges** marks mesh tiles
in amber. A faint **1 m grid** fades in as you zoom closer, even from
**All neighbours**. The grid follows world X and Z across slopes.
Turn it off in **Overlays** for an unobstructed close-up.

**Whole region** starts at 4.096 km across. Scroll out or select
**All neighbours** for at least 8.192 km. Both views add tiles where
needed to fit the outlines. Choose **Extent** for smaller patches
around the world origin. The closest covers 128 m with 1 m samples.

Click the terrain to set the orbit pivot. A small green dot marks the
point. Drag to orbit around it or turn on **Turntable**. Right-drag or
Shift-drag to pan and scroll to zoom at the pointer. **Map** looks
straight down and keeps the pivot. Double-click, press **F** or choose
**Fit** to clear the pivot and frame the extent. Every extent can
zoom to a roughly 4 m span in Map. The finest terrain still uses 1 m
samples. **Default**, **Reference**, **Contours** and
**Wire** draw the same resident triangles. Hover over the triangle
count for the export dimensions, sample spacing, relief and maximum
vertical error at lattice samples. It gives no bound between samples.

Toggle **Tags** in the toolbar or **Terrain tags** under **Overlays**.
The overlay works over all four, in orbit or **Map**. Adjust **Opacity** to see the ground through it.
**All tags** shows one colour per tagged face. Open its colour key and
choose a single tag to highlight every matching face, including overlaps.
Unmatched faces retain their normal shading. A basin indicates bowl
geometry even on dry ground.

**Local** shows observations from the drawn level. **Inherited** shows
valley, basin, ridge, peak and cliff from coarser levels. **Combined**
includes both. Dots indicate the root level in **Inherited**. The selected
extent sets that root. Hatching marks missing support, including provisional
terrain and joins. Studio requests missing neighbours automatically.

Pause the pointer over a face to see its elevation, sample spacing,
slope and all local and inherited tags, even when filtering by one tag.
Choose **Slope**, **Convex bend**, **Concave bend** or **Relief** in
the same menu to map a local measurement from low (blue) to high (gold).
The hover readout then shows that measurement. Click still sets the pivot.
See the [classification profile](../docs/progressive-terrain-classification.md#fixed-classification-profile).

Neighbour choice, swap, extent, overlays and camera are preview settings.
**Export** writes the entire selected extent at its base spacing, including
neighbouring land, with relief colours and no overlay lines or display joins.
Zoom, pan and cached detail have no effect on the file. See the
[profile limits and checks](../terrain/crates/procgena_terrain_gpu/README.md).

## Set ground depth

In the stone or deadwood inspector, open **Placement**. Each instance
sinks by the recipe depth scaled to its size. The preview hides the part
below ground. Mesh export keeps the full specimen at its resting position.

- **Stone** looks for a broad cross-section near the base and sinks
  the rock to that depth. **Min Embed** and **Max Embed** limit the
  depth as fractions of the rock's height.
  Set both to the same value for a fixed fraction, or both to zero to
  disable burial.
- **Deadwood** uses **Burial** as a fraction of the base diameter. For
  example, 0.25 sinks a 40 cm log by 10 cm at unit scale. Taper has no
  effect on the amount. **Auto** sinks logs and branches by 5% to 30%
  depending on decay and leaves stumps at their built depth. An explicit
  value, including zero, overrides Auto for all three kinds.

## Try a variation

1. Pick a recipe from the library. Search by name, other name, tag,
   group or key, or filter to a family, your project or unsaved edits,
   then narrow by group (such as the Studio collection) and by tags. On
   narrow windows, open **Library** in the top bar.
2. Click the model. For example, click a limb to open its branch level,
   or click the trunk to edit its length, radius, taper and twist. Use
   **Isolate** to see the selection without the other parts. To reach a
   hidden part directly, use the buttons above the inspector.
3. Drag a slider, or click its number for precise entry. Hover over a
   setting name for its description and path. Search across sections
   with **Find a setting**. **Changed** shows unsaved differences. Use
   the curved arrow to restore an individual value, **Hold original**
   to compare at the same camera angle, or **Reset all** to revert.
4. Open **Seed browser** to try five neighbouring seeds. Choosing one
   changes only the seed. Camera, lighting, isolation and inspection
   modes never become recipe settings.
5. Click **Save recipe…**, name the result and press Enter. The new
   recipe is selected in **Project**. **Update** saves subsequent edits
   to that recipe. **Save as…** starts a separate variation.

Each hit has a part tag and an instance number. Controls apply to the
part type or branch level indicated under the search field. The Flora inspector groups
growth, branching, foliage and material settings. For trees and shrubs, **Wood**
and **Foliage** choose whose settings are listed. Settings for the whole plant,
such as the time of year and mesh detail, are listed under both, and a search
covers both. Other plants have a single list. The bark texture selector
and foliage card selector are independent. Imported plant recipes keep
their original species defaults until edited.

Each draft has its own undo and redo history. A continuous drag is one
edit. Undo and redo also cover the project's base seed: they take the latest
change, whether it was to the open draft or to the base seed. Switch recipes freely. **Overrides** compares a variant with its
saved parent, including differences already saved in the project. In
this mode the arrows restore parent values and **Hold base** previews
the parent. View the whole specimen again with **Esc**.

## Projects

The default project lives in `procgena/default` under your Documents
folder, falling back to your home folder. Use the project menu to
open an existing project or choose an empty folder. A new project
takes the folder name. Built-in and Studio drafts move with you. Save
or reset edits to project recipes before leaving their project. To set
the initial folder from the shell, run for example

```sh
PROCGENA_PROJECT="$HOME/Orchard" cargo run --locked -p procgena
```

Set the project's **Base seed** in the project menu. The shapes of the
plants, stones and other assets that Ecotopes, Biomes and Worlds place come
from it, and so does the land of every World. All plants also take their
twigs from it. An asset shown on its own still grows from its recipe's own
seed. The number is saved in `procgena.yml` at each change, or when a drag
ends, and is 0 until you set one; saving rewrites the file without
hand-written comments. In the library, the cards of Worlds show the project's
base seed, and all other pictures use base seed 0.

The editor maintains `procgena.yml` and ordinary recipe files such as
`recipes/flora/alley_oak.flora.yml`. Names get unique keys automatically.
Saved variants inherit from a built-in or project recipe. The Studio
collection is built-in recipes in the group `Studio`, variations of other
built-ins kept in the [assets folder](../assets/recipes) with the rest; a
copy of one records its differences from it. An update
rewrites the recipe file and does not preserve hand-written comments.
If files have changed on disk, built-in or project, choose **Reload** to
reapply unsaved changes over the current files. A deleted draft with
edits can be saved under a new name.

**Export** is optional. It writes the mesh in metres, including parts
hidden by isolation. Flora uses the recipe's **Game level**, so a thinned
recipe exports fewer triangles than the preview shows. GLB embeds
available colour maps and the leaf alpha mask. OBJ carries part groups,
colours, normals and UVs. Preview lighting, procedural shading and wind
are outside both formats.

## Fruit and vegetables

The **Produce** library holds single fruits and vegetables that rest on the
ground, such as an apple, a carrot or a pumpkin. Start with one of them:

```bash
cargo run --locked -p procgena -- --kind produce --recipe apple_fruit
```

In the Inspector, **Cut** halves a piece or takes a wedge or a slice from it,
with its flesh and seeds on the cut faces. Other settings change its
proportions, its colours, its age and the soil on it. A GLB export embeds the
colour, normal, roughness and occlusion maps. The fruit clusters that hang on
trees are in the separate **Fruit** library.

## Navigation

| Action | Input |
| --- | --- |
| Orbit, pan, zoom | Drag, right or middle drag, scroll |
| Fit | Double-click or F |
| Isolate the selected group | I |
| Close the open menu, then LODlets, then clear the selection | Esc |
| Turntable | Space |
| Browse seeds, reroll | B, R |
| Save, save as | Cmd/Ctrl S, Cmd/Ctrl Shift S |
| Undo, redo | Cmd/Ctrl Z, Cmd/Ctrl Shift Z |

**Default** shows an asset or a scene as lifelike as possible, outdoors under a
clear sky. **Reference** lights it with even white light on a plain background,
to judge its colours and shape by. **Parts** and **Wire** help inspect the
generated surfaces; Ecotopes and Biomes don't have them.
The status bar reports the triangle count and full dimensions of the current mesh.

## Rendering and checks

The [GPU path](../ARCHITECTURE.md#12-recipes-data-and-the-studio)
emits triangle buffers in compute shaders. TreeGen flora grows from settings
and a seed on the GPU. The host resolves recipe references and schedules
compute passes. Flora recipes are always previewed at full resolution,
whatever their **Game level**. Other assets use their configured detail.
Ecotope previews apply density and mesh transitions. The Bevy field renderer
adds wind and interaction.

Select **Textures** in the library to edit a [procedural surface](../texture/README.md).
**Front view** shows the tile face on. Save a project texture to make it
available in the tree bark and stone surface selectors. The preview and GLB
export use the same GPU painters for colour, normals and material maps.
The leaf card of a tree names the leaves it grows. Only a plant with
`detail: balanced` or a recipe of the older `tree` family shows the card's
picture. Studio downloads each card into the assets folder's `textures/leaves/`, checks it
against its checksum, and reads it from there afterwards. GLB embeds that image at the original top-level resolution.

The library's pictures are drawn once and saved as 256-pixel PNGs, so
later launches show them without drawing them again. `assets build`,
below, draws every built-in recipe's picture ahead of time. A built-in recipe's
picture is saved in the assets folder's `derived/previews/`, a project
recipe's in the project's `.cache/derived/previews/`. A picture always
shows a recipe's saved settings, never unsaved edits, and is drawn again
when those settings, the textures they name, or the shaders that draw
them change.

Files made from the built-in recipes are kept in the assets folder's
`derived/` (see [assets/README.md](../assets/README.md)). Make the missing
ones, list what is missing or unused, or delete what is unused, without
opening Studio:

```sh
cargo run -p procgena -- assets build
cargo run -p procgena -- assets check
cargo run -p procgena -- assets prune
```

Search matches words in the name, other names, tags, key, kind, group and
description, best match first. Press Enter to open the first match. A
recipe's other names and tags show under its name in the inspector, and
in the library's Details view and hover card. **Hide panels** expands the viewport.
Use **Show panels** to return to the library and inspector.

```sh
cargo test --locked -p procgena -p procgena_gpu -p procgena_terrain_gpu
cargo test --locked -p procgena -p procgena_gpu -p procgena_terrain_gpu -- --include-ignored --test-threads=1
cargo clippy --locked -p procgena -p procgena_gpu -p procgena_terrain_gpu --all-targets --no-deps -- -D warnings
```

The second command needs a GPU and includes comparisons with the
reference generators, cutout picking, isolation and export. Set
`PROCGENA_GALLERY` to a PNG path during that run to save the rendered
contact sheet. In a debug build, `PROCGENA_SCREENSHOT` saves the Bevy
window to a PNG and closes the app, without showing the window. With that
option, setting `PROCGENA_PICK=0.519,0.76` requests a pick in normalized
viewport coordinates before capture. `PROCGENA_CLICK=1204,417;700,300` clicks
those places in the window, one after another, to open a menu for example.

### Measure full-region Biome placement and drawing

Run the checks separately on an idle machine. The drawing check requires a GPU.

```sh
PROCGENA_BENCH_RUNS=5 cargo test --locked -p procgena measure_regional_population -- --ignored --nocapture
cargo test --locked -p procgena measure_regional_drawing -- --ignored --nocapture
```

The first check starts each run with a built Terrain and empty label
cache. It times full-density solid placement, grouping and specimen
assignment, then repeats with cached terrain labels. It compares a digest
of the tile coordinates, keys, seeds and transforms outside the timed
section. Set `PROCGENA_BENCH_WORKERS` to compare worker counts.

To check that a change leaves the drawn instances alone, print a digest
of what the cache submits for the whole region and for two refined
windows, before and after the change. The digest covers the order of the
batches, their labels and specimens, and every matrix in order.

```sh
cargo test --locked -p procgena measure_regional_instances -- --ignored --nocapture
```

The second check uses a fixed provisional terrain field to isolate asset
drawing. It records scene preparation and GPU generation separately.
It checks visible coverage against the same terrain without instances,
then compares individual cover cards with grouped cover at 1024 × 1024.
After loading textures it samples different pitches and zoom levels up to
192× and records mesh draws and triangle counts.
It reports the median CPU time through draw encoding and the median time
through GPU completion. Both include batching. Each view shares one
camera buffer. The GPU picks the detail of solid copies from a buffer
that stays on it, and changing transforms of cover are packed into at
most one upload.

Two more benchmarks time a change of view: `measure_new_views` prepares
it in the background, and `measure_publishing` uploads it on the render
thread and chooses its detail for a frame.

```sh
cargo test --locked -p procgena measure_new_views -- --ignored --nocapture
cargo test --locked -p procgena measure_publishing -- --ignored --nocapture
```

### Compare the GPU's solid copies with the CPU's

These checks need a GPU. One compares where solid copies stand in several
windows of two Biomes, and the other the level of detail each one gets.

```sh
cargo test --locked -p procgena solids::tests -- --ignored --nocapture
```

### Compare LODlets lighting and check budgets

This GPU check opens Studio offscreen, keeps the same camera on an oak,
captures the Scene and LODlets controls and each combination of the two
lighting effects, and checks Sharpen, coarse fallback and ordinary recovery.
The second check compares lighting on a woodland from a perspective camera.

```sh
PROCGENA_SCENE_IMAGES="$TMPDIR" \
cargo test --locked -p procgena studio_compares_lighting_and_budgets_in_place -- --ignored --nocapture
cargo test --locked -p procgena lighting_follows_the_ecotope_view -- --ignored --nocapture
```

### Look at Ecotopes at each quality

These checks draw built-in Ecotopes offscreen and need a GPU. The first
draws each one near, whole and far at every quality, beside its stand-ins,
and clicks on it. The second compares the colours of triangles and voxels.
`PROCGENA_SCENES` picks the Ecotopes, and `PROCGENA_SCENE_IMAGES` names an
existing directory for the pictures. The first run of a scene prepares its
models, which can take a few minutes. The first check compares areas, so it
can fail on scenes with nothing larger than pebbles.

```sh
PROCGENA_SCENES="pine_stand orchard" PROCGENA_SCENE_IMAGES="$TMPDIR" \
cargo test --locked -p procgena ecotopes_are_drawn -- --ignored --nocapture
cargo test --locked -p procgena voxels_have_the_colours -- --ignored --nocapture
```

### Look at the border between two Biomes

This check draws both sides of a border offscreen, from the side and from
above, and needs a GPU. Set `PROCGENA_BORDER_IMAGES` to an existing
directory to save the pictures. `PROCGENA_BORDER_PAIRS` picks built-in
Biomes as `centre:neighbour`, separated by commas.

```sh
PROCGENA_BORDER_IMAGES="$TMPDIR" PROCGENA_BORDER_PAIRS=pine_glade:rock_garden \
cargo test --locked -p procgena plants_of_both_biomes -- --ignored --nocapture
```

### Check placed assets on a saved Biome

Use a Biome containing point-placed trees. Set `PROCGENA_PROJECT` to
the project directory and `PROCGENA_BIOME` to a project recipe key.
Without either variable the check uses the built-in `pine_glade`.
An optional existing directory in `PROCGENA_BIOME_IMAGES` receives four
PNG files. The two middle views share a camera for comparing the two
**Asset LOD** settings that use cards.

```sh
PROCGENA_PROJECT="$HOME/Documents/procgena/default" \
PROCGENA_BIOME=mountains_updated \
PROCGENA_BIOME_IMAGES="$TMPDIR" \
cargo test --locked -p procgena biome_assets_draw -- --ignored --nocapture --test-threads=1
```

The check counts point placements against the regional cache and checks
which representations draw. It also checks the scene's chunk index: every
point instance belongs to one 128 m chunk, in the order of its group's
buffer, every chunk has bounds, and the whole region shows all that each
chunk owns.

### Look at a Biome drawn with LODlets

This check draws a whole Biome as Studio does, clicks on it and times its
frames, still and turning, at each **Quality** and without placed assets. It
takes the same `PROCGENA_PROJECT` and `PROCGENA_BIOME`. `PROCGENA_ZOOMS` lists
the views, and is `1 4 16 64` by default. An existing directory in
`PROCGENA_SCENE_IMAGES` receives pictures of each view: with models, with their
levels of detail coloured, and with cards. The first run also bakes any models
that aren't saved yet, which can take several minutes.

```sh
PROCGENA_BIOME=pine_glade PROCGENA_ZOOMS="1 16" PROCGENA_SCENE_IMAGES="$TMPDIR" \
cargo test --locked -p procgena biomes_are_drawn_with_models -- --ignored --nocapture
```
