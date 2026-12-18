# Impostor plan: one shared baker, in a standalone crate

> **Record status: decided** by the user on 2026-12-16. On 2026-12-17 the
> user narrowed it after step 1's measurements, then added the lighting
> fix and the standalone crate. On 2026-12-18 the user moved Flora's
> trees and Studio back to their own bakers, because their impostors on
> the shared baker looked worse; only the Bevy assets use it. What is
> built is in [ROADMAP.md](../../ROADMAP.md), milestone I3.

## Bottom line

- **One baker replaces three.** The Bevy assets (stones, dead wood and
  mushrooms), Flora, and Studio each turn a mesh into impostor textures
  with code of their own. They will share one baker instead.
- **The drawing steps stay as they are.** The chain of game level → lower
  mesh → impostor keeps its steps and its switch distances.
- **Impostors get their own lighting**, so that they are as bright as the
  mesh they replace.
- **Everything that doesn't need Bevy ends up in a standalone crate**, with
  a thin Bevy layer beside it.
- **The baker is general purpose.** A configuration drives it. It knows
  nothing about drawing steps, distances or kinds of asset.
- **It makes only today's kind of impostor**, an octahedral set of views.
  Flat cards and nearer impostors are put off; see "Put off".

## The baker

A new engine-free crate, `procgena_impostor`, works on `wgpu` devices,
buffers and textures. Its Bevy layer, `procgena_impostor_bevy`, keeps
requests, keys, the disk cache and drawing in Bevy. Studio and Flora use
the engine-free crate directly. Step 7 moves everything that doesn't need
Bevy into it.

The baker owns everything the three have in common:

- the view directions, and the shader functions that match them;
- the frame around the object, from a sphere the caller gives or one the
  GPU measures from the vertices;
- the textures, their formats and their sizes;
- how normals and depth are stored;
- filling the empty texels around the object;
- the smaller sizes (mip levels), including keeping leaves from thinning;
- handing the sphere back once the GPU has measured it.

**The caller draws.** Each renderer colours its surfaces with its own
shaders: dead wood draws growth rings, and mushrooms draw warts and
patterns. So the caller draws its object into the first level, and the
baker supplies the view axes, the frame and the shader functions that write
the result. That leaves three ways to draw and one of everything else:

| Caller | Draws the first level with |
|---|---|
| Bevy assets | Bevy cameras and the asset's own material |
| Flora | One pass over its GPU buffers, with its texture maps |
| Studio | One pass over its GPU buffers, with its own material shader |

One drawing path for all three would need each kind's surface shader
rewritten to work outside Bevy. That isn't part of this plan.

### One format

The three store their textures differently today. The shared format is the
last column. A setting marked "configured" belongs to the bake's
configuration.

| | Bevy assets | Flora | Studio | Shared |
|---|---|---|---|---|
| Views, by default | 8 × 8 of 256 texels | 6 × 6 of 192 | 5 × 5 of 64 | Configured |
| Lowest view | 45° below the horizon | 45° below | The horizon | Configured |
| Frame | Sphere around every vertex, measured on the CPU | The same, measured on the GPU, with a 0.8% margin | Diagonal of the box, with a 4% margin | Sphere around every vertex, with a margin of under a texel |
| Depth | 1 near, 0 far | 1 near, 0 far | 0 near, 1 far | 1 near, 0 far |
| Colour | Not multiplied by coverage | Not multiplied | Multiplied by coverage | Not multiplied |
| Samples per texel | 1 | 1 | 4 | Configured |
| Empty texels | Nearest covered texel in the view | Filled one texel out | Left empty | Nearest covered texel in the view |
| Smallest view | 8 texels | 3 texels | 1 texel | Configured |
| Coverage in smaller sizes | Kept at the cut-off | Not kept | Averaged, for soft edges | Configured: kept at a cut-off, or averaged |
| Where smaller sizes are made | CPU, after reading the textures back | GPU | GPU | GPU |

The textures are read back from the GPU only to save them to the disk
cache. The cache stores every size, so loading an impostor never makes sizes
on the CPU.

Studio's canopy tiles use the same texture code today, but they are
top-down pictures of whole areas, not views of one object. They stay in
Studio, with their own code.

### Saved files

Every saved impostor is a set of KTX2 files, one per texture, whether it is
in a cache folder or shipped with a game. There are no PNG files, no text
file, and no separate step to compress a cache for shipping.

- **Colour, normals and the material texture are BC7, and depth is BC4 in
  a file of its own**, all of which the GPU reads directly. The normal
  file holds no depth. A 2048-texel impostor loaded from disk takes
  14.0 MB without its material texture, against 44.7 MB for a fresh bake
  and 50.3 MB loaded as exact pixels. Compressing runs in the
  background after a bake, and nothing waits for it.
- **Each size is also compressed with Zstd**, through KTX2's own setting for
  it, written with the `ruzstd` crate that Bevy already uses to read it. For
  the stone impostor measured, that is about 4.4 MB in all, against 14.9 MB
  as PNG.
- **Where the GPU has no BC7 or BC4**, the same files hold exact pixels
  with Zstd: RGBA, and one byte per texel for depth.
- **A fresh bake keeps depth in the normal atlas's alpha** on the GPU, as
  the bake writes it; depth moves to its own texture only when the
  impostor is saved.
- **The bounds and the view layout** are stored in the file's key and value
  data. A set counts only when every file is there and they belong to the
  same bake, so a half-written one is never used.
- Every size must be a whole number of 4 × 4 blocks, so Flora's smallest
  view, 3 texels, is dropped.

Saved impostors must meet the limits a move is judged by, against fresh
bakes. Depth in the normal atlas's alpha as BC7 does not: it moves the
outline and the overlap. Depth as BC4 in its own file, with BC7 normals,
does, for every subject tested.

## Lighting

One impostor texel covers many small surfaces that face different ways. The
bake averages their normals into one, and the shader then lights that as a
smooth surface, which is too bright. The length of the averaged normal says
how much the surfaces disagree, and today it is thrown away.

The fix keeps that length, and works out how much light from each light a
spread of directions catches. Bevy's lighting has no hook for that, so:

- The maths is a WESL function with no Bevy in it. It takes the mean
  normal, its length, the direction to one light and the direction to the
  viewer.
- The Bevy layer goes through the scene's lights, shadows and fog itself,
  and calls that function for each light. Studio calls it with its own sun.
- On a smooth surface the result must match Bevy's own lighting. A test
  checks this, so that a change in a new Bevy version shows up.

### The material texture

Today every impostor is drawn as rough and as reflective as every other,
which is the main reason the fly agaric is too bright and the Douglas fir
too dark. So a bake also stores how the surface reflects light, in a third
texture:

- It holds roughness, reflectance, metallic and occlusion, one per channel.
- It is half the size of the other two along each side, because these change
  slowly across a surface. That adds an eighth to an impostor's textures:
  a stone goes from 43 to 48 MiB.
- The drawing shader reads it once per pixel, from the view that weighs
  most in the blend there, instead of once per blended view.
- Its smaller sizes average these values by coverage. How much the normals
  disagree stays in the normal's length, and the shader widens the roughness
  with it when it draws.

An asset that doesn't write its material gets today's fixed values.

Build the material texture and the light calculation together, and judge
them together. Each one alone hides or exaggerates the other's fault: with
the old fixed roughness, simply lighting the short normal looked right for
the dead branch, and with the right roughness it is too dark.

## The standalone crate

| Standalone | Bevy layer |
|---|---|
| Baking | Drawing assets with their own materials for the bake |
| View directions, card placement and the search through stored depth | Passing in the camera |
| Lighting a spread of directions | Going through the scene's lights, shadows and fog |
| The file format | Asset handles, caching and scheduling |

The Bevy layer stays because the lights, shadow maps and fog of a game
belong to Bevy, and an impostor has to match the meshes around it.

`procgena_impostor` is the standalone crate and `procgena_impostor_bevy`
the layer, named like the other crates here.

## Steps

1. **Measure and fix.** Build a tool that compares impostors and meshes at
   many sizes, and fix the faults already known.
2. **Build the baker**, with tests that compare its filling and smaller
   sizes with today's CPU code for the Bevy assets.
3. **Move the Bevy assets over.** First make the disk cache store every
   size, since loading, compressing and baking all use the CPU code today.
   Then finish bakes on the GPU, and keep the CPU code only as a test
   reference. Close the gaps in the bake key: which textures it covers, a
   version for the shaders, and dead wood's card path.
4. **Fix the lighting**, as "Lighting" describes: the light calculation, the
   material texture in the baker and the drawing shader, then each asset
   writing its own material. The assets' part follows AL2, which is changing
   the same crates.
5. **Move Flora over**, and delete its baker. This follows the asset
   library's [AL2](../../ROADMAP.md#asset-library-track), which changes how Flora finds
   its textures. Compare keeping coverage with not keeping it, and choose
   the better for each recipe measured.
6. **Move Studio over**, and delete its baker. Its cards, picking, shadows
   and canopy tiles all read the old format, so they change together. Save
   pictures from before the move to compare with. Studio also takes the new
   lighting.
7. **Make the crate standalone.** Save every impostor as KTX2, as "Saved
   files" describes. Move card placement, the depth search and the file
   format out of the Bevy crate. All of that touches only the two impostor
   crates, so it can happen at any point. Then rename the two crates to
   `procgena_impostor` and `procgena_impostor_bevy`, which touches nearly
   every asset crate, so it needs a time when no other session is working
   in them.
8. **Tidy up:** delete what nothing uses any more, and update the
   documents.

**A move is accepted when**, against [step 1's measurements](impostor/README.md)
for that kind:

- at every recipe and size, median brightness, covered area and silhouette
  overlap are each no more than 0.02 further from 1 than before;
- outlines (`edge_95`) are no more than 10% worse, or half a pixel where
  that is larger;
- drawing takes no more than 10% longer, for times above 1 ms. Repeated
  runs of the same code differ by up to 6%;
- impostor textures take no more memory, apart from the material texture's
  eighth.

The comparison tool doesn't cover Studio. Its move is checked with Studio's
own tests, and pictures from before and after.

**The lighting fix aims for** a median brightness between 0.95 and 1.05 for
every recipe and size measured, with the other limits above unchanged. It
may not be tuned for one recipe. Save new measurements after it, since the
later moves are judged against those.

## Put off

Step 1 found that today's impostors cost less to draw than the lower mesh
only for trees that are small on screen. ROADMAP has the figures. So these
wait for a later decision by the user:

- **Full → Near → Far:** drawing steps that are about distance only, with
  mesh detail as an ordinary recipe setting and no "game level".
- **What Near draws:** a simpler mesh, an impostor, or whichever wins for
  each kind.
- **Cards:** triangles that face roughly the same way are grouped, and each
  group is baked onto one flat card. They skip the search through stored
  depth that makes today's impostors slow, so they may suit crowns, ferns
  and twigs. They would have to beat the lower mesh as well as the full
  one.
- **A memory budget** for impostors, and baking ahead of need.

The user has already settled these points for when that work starts
(2026-12-16):

- Scenery the player can't interact with may draw Full inside the distance
  at which its near impostor stops being sharp.
- Flora's default mesh detail becomes the one the Ecotopes already use
  (about 39,000 triangles for the English oak), not full resolution.
- The bar for a nearer impostor is no visible difference in a blind test,
  and at least 20% less frame time.

## Decided by the user

- 2026-12-16: the baker is general purpose and driven by its
  configuration.
- 2026-12-16: new shaders are written in WESL, and may use nibe and
  pecania.
- 2026-12-16: Studio keeps its own renderer, and shares the baker and
  shaders.
- 2026-12-17: the current drawing system stays in place for now, and one
  new baker replaces the three.
- 2026-12-17: fix the lighting by working out how much light a spread of
  directions catches from each light, after finding the fly agaric's and
  the Douglas fir's causes.
- 2026-12-17: store roughness and reflectance in a half-size third texture.
- 2026-12-17: save impostors only as KTX2, with BC7 and Zstd, and drop PNG.
- 2026-12-17: the impostor system becomes a standalone crate with a thin
  Bevy layer, in the order the steps give.
