# Procgena studio

Start from the workspace root with a compute-capable graphics adapter
and the [sibling shader checkouts](../README.md#procgena).

```sh
cargo run --locked -p procgena -- --preset oak_medium --seeds
```

The default is Oak Medium. Omit `--seeds` for a larger viewport. Use
`--kind tree --preset apple` or `--kind fruit --preset apple` for keys
shared by several families. Trees, mushrooms, plants, flowers, fruit,
deadwood, stones and terrain use the generators' native presets and settings.

A **preset** is a reusable configuration. Generating it with a seed gives
you a **specimen**, a mesh or similar representation with its metadata.
Each occurrence of that specimen in a scene is an **instance**.

## Edit terrain

In **Library**, choose **Terrain** from the family filter or type a name
in **Search presets**. Select a preset to edit its region. To launch
directly into the same editor, run

```sh
cargo run --locked -p procgena -- --kind terrain --preset mountains
cargo run --locked -p procgena -- --terrain --neighbours self
cargo run --locked -p procgena -- --terrain --region mountains --neighbours rolling_hills --wide --map
cargo run --locked -p procgena -- --terrain --wire
```

The inspector controls elevation, erosion, swells, hills, mountains
and borders. **Elevation** offsets the land from the world's elevation.
The height sliders for **Swells**, **Hills** and **Mountains** have a
centre mark at zero, which turns that layer off. Negative swells and
hills exchange rises and dips for the same seed. Negative mountains
cut trenches along the ridge lines. Both ridges and trenches need
nonzero coverage. **Stiffness** controls how strongly the land
keeps its shape at the boundary. A wider **Margin** softens the transition.
**Save preset…** creates a project variant under `presets/terrain/`.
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
to edit every region together. Choose a named preset to hold the
surrounding land at its saved settings, even if you pick **Mountains**
while editing Mountains. **Swap** puts the draft outside the
outline and the chosen preset inside. The inspector keeps editing the same
draft. **Reroll** changes the land and the outlines together. The seed
control edits the preset's standalone default seed. The library and seed
browser show a 1,024 m patch of each terrain in isolation.

The default world spaces region sites about 2 km apart, giving an
average area of 3.46 km². The status bar shows the actual area and
neighbour count. Hover over the count for a breakdown by shared edge
and corner. The dimensions on the left measure the entire preview.
**Overlays → Sea level · 0 m** marks zero world elevation with a cyan
line and tints ground below it blue. It starts on and leaves the terrain
visible and pickable, even in a dry hollow. The overlay is a visual guide
and stays out of saved presets and mesh exports.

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
samples. **Relief**, **Contours** and
**Wire** draw the same resident triangles. Hover over the triangle
count for the export dimensions, sample spacing, relief and maximum
vertical error at lattice samples. It gives no bound between samples.

Neighbour choice, swap, extent, overlays and camera are preview settings.
**Export** writes the entire selected extent at its base spacing, including
neighbouring land, with relief colours and no overlay lines or display joins.
Zoom, pan and cached detail have no effect on the file. See the
[profile limits and checks](../terrain/crates/procgena_terrain_gpu/README.md).

## Try a variation

1. Pick a preset from the library. Search by name, group or key, or
   filter to a family, the Studio collection, your project or unsaved
   edits. On narrow windows, open **Library** in the top bar.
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
   modes never become preset settings.
5. Click **Save preset…**, name the result and press Enter. The new
   preset is selected in **Project**. **Update** saves subsequent edits
   to that preset. **Save as…** starts a separate variation.

Each hit has a part tag and an instance number. Controls apply to the
part type or branch level indicated under the search field. Individual
limbs do not have independent overrides. In **Fruit** or **Flowers**,
choose a cluster, adjust its placement or expand **Edit … on this tree**
to change the attached shape, colour or arrangement. The local edit is
stored with the tree and leaves the source preset intact.

Each draft has its own undo and redo history. A continuous drag is one
edit. Switch presets freely. **Overrides** compares a variant with its
saved parent, including differences already saved in the project. In
this mode the arrows restore parent values and **Hold base** previews
the parent. View the whole specimen again with **Esc**.

## Projects

The default project lives in `procgena/default` under your Documents
folder, falling back to your home folder. Use the project menu to
open an existing project or choose an empty folder. A new project
takes the folder name. Built-in and Studio drafts move with you. Save
or reset edits to project presets before leaving their project. To set
the initial folder from the shell, run for example

```sh
PROCGENA_PROJECT="$HOME/Orchard" cargo run --locked -p procgena
```

The editor maintains `procgena.yml` and ordinary preset files such as
`presets/tree/alley_oak.tree.yml`. Names get unique keys automatically.
Saved variants inherit from a built-in or project preset. Copies of
[Studio collection](presets/) presets record their differences from
the built-in ancestor, so the files work outside the studio. An update
rewrites the preset file and does not preserve hand-written comments.
If files have changed on disk, choose **Reload** to reapply unsaved
changes over the current files. A deleted draft with edits can be saved
under a new name.

**Export** is optional. It reads the current mesh in metres, including
parts hidden by isolation. GLB embeds available colour maps and the leaf
alpha mask. OBJ carries part groups, colours, normals and UVs. Preview
lighting, procedural shading and wind are outside both formats.

## Navigation

| Action | Input |
| --- | --- |
| Orbit, pan, zoom | Drag, right or middle drag, scroll |
| Fit | Double-click or F |
| Isolate the selected group | I |
| Clear selection | Esc |
| Turntable | Space |
| Browse seeds, reroll | B, R |
| Save, save as | Cmd/Ctrl S, Cmd/Ctrl Shift S |
| Undo, redo | Cmd/Ctrl Z, Cmd/Ctrl Shift Z |

**Parts**, **Clay** and **Wire** help inspect the generated surfaces.
The light menu adjusts the sun and backdrop. The status bar reports
the triangle count and full dimensions of the current mesh.

## Rendering and checks

The [GPU path](../ARCHITECTURE.md#12-presets-data-and-the-studio)
uses native structural plans on the host and emits triangle buffers
in compute shaders. The editor shows a single specimen at its configured
mesh detail. Plants are shown as a single crown at rest. Field density,
wind and distance transitions belong to the scene renderer. Colour
textures are loaded from each family's assets or downloaded and cached
on demand with SHA-256 verification. For offline use, populate the
[texture folders](../tools/README.md) first.

```sh
cargo test --locked -p procgena -p procgena_gpu -p procgena_terrain_gpu
cargo test --locked -p procgena -p procgena_gpu -p procgena_terrain_gpu -- --include-ignored --test-threads=1
cargo clippy --locked -p procgena -p procgena_gpu -p procgena_terrain_gpu --all-targets --no-deps -- -D warnings
```

The second command needs a GPU and includes comparisons with the
reference generators, cutout picking, isolation and export. Set
`PROCGENA_GALLERY` to a PNG path during that run to save the rendered
contact sheet. In a debug build, `PROCGENA_SCREENSHOT` saves the Bevy
window to a PNG and closes the app. With that option, setting
`PROCGENA_PICK=0.519,0.76` requests a pick in normalized viewport
coordinates before capture.
