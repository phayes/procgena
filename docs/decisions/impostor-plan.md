# Impostor plan: full mesh, near impostor, far impostor

> **Record status: decided** by the user on 2026-12-16. What is built is
> in [ROADMAP.md](../../ROADMAP.md), milestone I3. This record replaces
> parts of [IX-plan](IX-plan.md); "What this replaces" lists them.

## Bottom line

Impostors take over from meshes much closer to the camera than they do
today. Anything that isn't part of the game loop should be able to be an
impostor.

- **Three drawing steps:** Full mesh → Near impostor → Far impostor. The
  steps are about distance only. How detailed the full mesh is belongs to
  the recipe, as an ordinary setting, so a low-poly game can have a
  low-poly full mesh. `game_level`, `GameLevel`, `LowerDetail` and the
  automatic lower mesh go away.
- **One general-purpose baker.** It takes geometry and a configuration,
  and returns geometry, textures, bounds and how sharp the result is. It
  knows nothing about drawing steps, distances or kinds of asset.
- **Two forms of impostor**, chosen by the configuration: views (today's
  octahedral impostor) and cards.
- **One crate pair.** `procgena_impostor` becomes engine-free, and
  `procgena_impostor_bevy` draws. Studio keeps its own renderer and shares
  the baker and the shaders.
- **No default changes before the user has passed a blind comparison.**

## Drawing steps

| Step | Draws | Notes |
|---|---|---|
| Full | The recipe's mesh | Anything the player interacts with always draws Full when close |
| Near | An impostor sharp enough to stand close by | Optional: `near: none` suits an object whose mesh is cheaper than its impostor |
| Far | A small, cheap impostor | Baked first, because there is no lower mesh to wait on |

Other scenery may draw Full inside the distance at which its near impostor
stops being sharp. Copies that have been promoted to entities always draw
Full.

The drawing code works out each distance from the sharpness that the baker
reports. The baker never sees a distance.

## The baker

```rust
struct BakeSource { parts: Vec<SourcePart> }

struct SourcePart {
    geometry: Geometry,          // vertex and index buffers
    surface: Surface,            // texture maps, or a shader returning colour, normal, roughness
    groups: Option<Buffer>,      // optional: "keep these triangles together"
}

enum Form {
    Views { frames: u32, frame_size: u32, coverage: ViewCoverage },
    Cards { max_cards: u32, tile_size: u32, max_error: f32 },
}
```

This is the intended shape, not a final API.

- **Views** bake the object from many directions and blend the nearest
  three. They suit solid, closed shapes, and anything far away. Loose,
  see-through shapes ghost up close.
- **Cards** cluster triangles that face roughly the same way, fit a flat
  card to each cluster, and bake the cluster onto its card. They suit
  loose or thin shapes such as crowns, ferns, twigs, ivy and fences.
  Smooth solids show seams.

Both forms accept any mesh. Whatever is particular to one kind of asset
stays with that asset. A tree's trunk, for example, is a plain mesh part
that Flora adds beside its baked crown, and branch numbers reach the baker
only as `groups`.

Card clustering has to run on the GPU, since Flora's meshes never reach the
CPU, and has to give the same result every time so that cached bakes stay
valid.

### Which of the old systems is the base

The Bevy crate (`procgena_impostor`) is the base. It handles views from
below, keeps leaf coverage in its small mip levels, and has the cache keys
and the tests. Flora's baker replaces its baker, because Flora's runs
entirely on the GPU. Studio brings shadows, soft edges and the far canopy.

## Steps

1. **Measure and fix.** Build a tool that compares impostors and meshes at
   many sizes, and fix the faults already known.
2. **Prototype behind a switch.** Cards for the oak, the fir and something
   that isn't a tree, such as a twiggy dead branch; improved views for a
   stone. Bake the oak with and without `groups`, and drop `groups` if they
   don't help.
3. **Gate.** The user judges blind footage. A form that looks wrong on a
   kind of asset, or draws slower than its mesh, isn't used for that kind.
4. **Combine.** Split the crate, build the one GPU baker, add per-pixel
   roughness and a memory budget. Flora moves first, then stone, dead wood
   and mushrooms. This goes ahead whatever the gate decides. It also fixes
   three gaps in the bake key: which textures it covers, a version for the
   shaders, and dead wood's card path.
5. **Move Studio over**: its drawing, picking and canopy code.
6. **Switch to Full, Near and Far**, and rename mesh detail. This waits for
   the asset library's recipe move ([AL4](../asset-library-plan.md)).
7. **Roll out** cards to the rest of the flora, impostor shadows, and
   baking ahead of need, with Far baked first.
8. **Delete the old paths** and update the documents.

## Decided by the user (2026-12-16)

- Drawing steps and mesh detail are separate things, and "game level" goes.
- The baker is general purpose and driven by its configuration.
- Step 1, with these answers to the open questions:
  1. Scenery the player can't interact with may draw Full inside the sharp
     distance.
  2. Flora's default mesh detail becomes the one the Ecotopes already use
     (about 39,000 triangles for the English oak), not full resolution.
  3. Studio keeps its own renderer, and shares the baker and shaders.
  4. The gate's bar is no visible difference in a blind test, and at least
     20% less frame time.
  5. The rename in step 6 may be made with a command-line tool.
- New shaders are written in WESL, and may use nibe and pecania.

The design assumes no temporal anti-aliasing.

## What this replaces

These rules describe today's code until step 6 lands:

- IX's chain of game level → lower mesh → impostor, its one lower mesh per
  kind, and its rule that impostors cast no shadows.
- How IX2 finds its switch distance. The sharpness that the baker reports
  sets it, and IX2 only decides whether the quality level may move it.
- [ARCHITECTURE.md](../../ARCHITECTURE.md) sections 11.1 to 11.3, and the
  part of its attached assets paragraph about the host's impostor.
- Rule 2 of [asset-alignment.md](../asset-alignment.md).
