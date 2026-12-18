# Procedural surfaces: texture patterns and 3D SDF patterns

> **Proposal for review.** This extends the design of the
> [texture library](../../texture/README.md) and the work tracked by
> [TX1](../../ROADMAP.md#tx1-procedural-texture-recipes). It is not a
> replacement for the current implementation or an adopted architecture
> decision.

## Design

A texture recipe combines two reusable patterns:

- A **texture pattern** describes the material: colour, roughness,
  metalness, mineral composition, pigment, grain and weathering.
- An **SDF pattern** describes the relief as a three-dimensional implicit
  surface: fractures, bevels, pores, protrusions, overlapping layers and
  other geometric features.

The generated texture specimen is a set of two-dimensional maps baked
from these patterns on the GPU. The SDF is an analytic procedural field,
not necessarily a stored voxel volume, and no high-poly mesh is required
to bake it.

```mermaid
flowchart TD
    S[SDF pattern and seed] --> H[First visible surface intersection]
    T[Texture pattern and seed] --> M[Evaluate material at intersection]
    H --> M
    H --> G[Height, normal, visibility and feature data]
    G --> M
    G --> B[Shared map finishing and packing]
    M --> B
    B --> A[Albedo]
    B --> N[Normal]
    B --> O[Packed surface and height maps]
```

The patterns are independently selectable, but geometry and material
sampling share a coordinate system and can exchange semantic information.
A material may respond to the shape it is applied to without having to
reimplement the shape.

This follows the GPU generation, deterministic identity, metre units and
shared recipe rules in [ARCHITECTURE.md](../../ARCHITECTURE.md) and
[asset alignment](../asset-alignment.md), particularly rules 1, 3, 10
and 13. The proposal concerns material-scale relief, not authoritative
terrain geometry, asset placement or the shared asset detail chain.

## 1. Existing contracts

[TextureOptions](../../texture/crates/procgena_texture/src/lib.rs)
contains one `Pattern` selector, seed, resolution, palette, scale, aspect,
relief and material controls. Each pattern owns both its material and its
surface height. The pattern discriminants are part of the GPU paint
buffer; zero is reserved for imported TreeGen plant settings.

The relevant GPU code is in
[procgena_gpu](../../specimen/crates/procgena_gpu/):

- [flora_paint_common.wesl](../../specimen/crates/procgena_gpu/shaders/flora_paint_common.wesl)
  defines `Texel` with albedo, ORM and a signed elevation.
- [flora_maps.wesl](../../specimen/crates/procgena_gpu/shaders/flora_maps.wesl)
  writes colour and an intermediate RGBA16F field. The shared
  `finish_maps` pass derives normals and cavity occlusion from elevation
  samples, then applies the height, roughness and occlusion map controls.
- [flora_maps.rs](../../specimen/crates/procgena_gpu/src/flora_maps.rs)
  manages shader pipelines, paint buffers, map generation, packing,
  fingerprints and readback. `Painter::paint_texture` and
  `paint_material` expose the generated maps.
- [procgena_texture_bevy](../../texture/crates/procgena_texture_bevy/src/lib.rs)
  resolves recipes and queues generation into shared Bevy images.

There are already useful foundations for the split.
[texture_rock_field.wesl](../../specimen/crates/procgena_gpu/shaders/texture_rock_field.wesl)
samples three-dimensional mineral and fracture fields on an oblique plane.
[texture_facets.wesl](../../specimen/crates/procgena_gpu/shaders/texture_facets.wesl)
computes the upper height envelope of individually oriented crystal
points. [texture_litter.wesl](../../specimen/crates/procgena_gpu/shaders/texture_litter.wesl)
selects overlapping shapes and couples their colour and height.

These are useful sources of geometry and material algorithms, but the
baked surface geometry is single-valued elevation. A true 3D implicit
surface can also describe undercuts, overhangs and several surfaces
above the same planar coordinate. The bake captures the visible surface,
rather than attempting to encode the entire volume into a heightmap.

## 2. Recipe composition and coordinates

Keep the existing `.texture.yml` recipe kind, library resolution,
inheritance and seed. A recipe selects both patterns, with controls
grouped according to their ownership. For example (illustrative syntax
and values, not an accepted schema):

```yaml
name: Fractured Granite
texture:
  pattern: granite
  default_seed: 803
  resolution: 1024
  roughness: 0.84
  weathering: 0.23
  sdf:
    pattern: fractured
    tile_size: 0.25
    depth: 0.04
    bevel: 0.003
    scale: 1.25
```

Here the SDF supplies a 0.25 m square tile of fractured relief, with
geometric lengths in metres, as elsewhere in Procgena. Scale is a
dimensionless multiplier. The precise field names, ranges, height
reference and mapping of existing controls need review. The same
material patterns can use a flat SDF, so every new texture need not
have substantial relief.

Examples of independent choices:

| Texture pattern | SDF pattern | Result |
| --- | --- | --- |
| Granite | Flat | Polished granite |
| Granite | Fractured slabs | Broken granite |
| Granite | Rounded clasts | Granite cobbles |
| Marble | Flat | Polished marble |
| Marble | Fractured slabs | Weathered marble |
| Basalt | Pores | Pumice-like volcanic material |
| Ice | Crystal prisms | Crystalline ice |

A texture-local frame has X/Z as the tile plane and Y as the outward
direction. UV maps to that plane; the SDF and material receive metric
positions in this frame. The bake bounds declare tile size and a finite
height interval enclosing the relevant surface. For an opaque tiling
surface the volume includes an underlying substrate, so every vertical
ray has a hit. These local dimensions do not change world terrain or
asset dimensions. Runtime mapping may still stretch a tile over an
asset; inspect materials at their intended physical scale.

Geometry and material variations use stable role-specific seeds derived
from the effective texture seed. Shared feature identities use wrapped
cell addresses and deterministic local indices. Changing colour should
not move the fractures, and changing resolution should not regenerate
the geometry. Neither camera state, dispatch order nor recipe display
name determines content.

## 3. The implicit surface

Use the convention `d(p) < 0` inside the solid, `d(p) > 0` outside, and
`d(p) = 0` on the surface. An SDF pattern combines a substrate with
bounded, seeded geometric primitives and fields. Useful building blocks
are planes, boxes, prisms, rounded shapes, capsules, unions, intersections
and subtractions. Coordinate warps and noise provide natural irregularity
at several scales.

A flat plane or a simple heightfield may have a direct analytical
intersection. More complex patterns need not have analytical
intersections. Distinguish an exact signed distance from an implicit
field whose zero set describes a surface: CSG, anisotropic transforms
and noise warps may lose the exact distance property. A value used as a
sphere-tracing step must be a conservative bound on the distance to the
surface, or be converted using a valid bound on the field's rate of
change. Do not rely on a fixed step that can skip thin layers.

The geometry interface should make distance evaluation cheap and avoid
computing material information at every tracing step. An illustrative
WESL contract is:

```wgsl
struct SurfaceSample {
    position: vec3f,
    normal: vec3f,
    material_id: u32,
    feature_id: u32,
    // Optional: local feature coordinates, curvature, exposure, etc.
}

fn distance_bound(position: vec3f) -> f32;
fn sample_surface(position: vec3f) -> SurfaceSample;
```

The first function's intended contract is a signed field evaluation
with conservative advancement outside the solid; the final interface
may keep the field value and step bound separate. The declarations
describe an interface, not compilable shader code.

Primitive ownership supplies stable material and feature IDs where
needed. A subtractive cavity should still identify the exposed solid
and may additionally identify the cut feature. Resolve overlapping
primitives, exact ties and blended regions deterministically.

## 4. Evaluate geometry before material

Cast an orthographic ray in the negative Y direction for a texel or
subtexel within the tile. Find the first visible zero crossing within
the declared vertical bounds. Do not simply sample the distance field
at the reference plane: distance is not the same as surface height.

For general shapes, use conservative sphere tracing, analytic
intersections where available, or another bounded intersection method
with an appropriate error guarantee. Refine a detected intersection
to a defined tolerance. Every pattern declares its search bounds and
maximum evaluation budget. Report unresolved rays rather than silently
treating exhaustion as a successful, flat surface; a miss in an opaque
substrate-backed tile is an error.

At the intersection, evaluate the texture pattern at the actual 3D
surface position. Thus veins, grains and material strata can continue
through a cut or around a protrusion. UV and optional feature-local
coordinates can still be useful for directional textures such as wood
fibres or leaf veins.

Geometry-aware material behaviour can use the surface normal, feature
identity, local curvature or AO when needed:

- Dirt collecting in crevices and weathering of exposed faces.
- A consistent set of mineral inclusions in one rock fragment.
- Distinct pigments on crystal faces.
- Different materials on the inner and outer faces of peeling bark.
- Different roughness on polished protrusions and fractured faces.

Compute only the attributes each pattern needs. Geometry should not
depend on colour, lighting or the renderer. Keep directional lighting
and highlights out of albedo; they belong to the renderer. Keep material
occlusion distinct from geometric visibility so the finishing pass does
not apply a cavity contribution twice. Fine relief belongs in a
geometric or bump component with a specified scale, not in an
unrelated height channel emitted by the pigment function.

## 5. Bake the maps

All geometry-dependent outputs refer to the same visible surface
intersection. The initial output contract remains that of the existing
baker.

| Map | Source |
| --- | --- |
| Albedo | Texture pattern sampled at the hit position (sRGB storage) |
| Normal | Normal of the implicit surface at the hit, expressed in the tile's tangent frame |
| Height | Hit elevation relative to the chosen reference plane |
| Roughness | Material response, optionally geometry-aware |
| Metalness | Material composition |
| Ambient occlusion | Bounded local visibility around the hit, optionally combined with material occlusion |

At smooth points the outward normal of an implicit field is the
normalised gradient, `n = normalize(grad d(p))`. Use analytical
gradients where the pattern supplies them or central differences in
metric coordinates. Convert this normal to the same tangent-space
handedness and green-channel convention as the existing normal maps.
At sharp edges or Boolean seams, use a defined tie and coverage
policy. SDF-derived normals do not require differentiating a quantised
heightmap and can preserve the normals of the topmost actual surface.

Where desired, sample ambient visibility along a small deterministic
set of outward hemisphere rays within a fixed metric radius. This
captures the effects of cavities and nearby overhangs, including
occluders the height field cannot describe. Offset the origin and
choose the tolerance to avoid self-intersection. Keep a cheap
height-based AO option for comparison and performance. Neither is a
substitute for view-dependent lighting or shadows.

Retain signed, metric elevation internally. The exported height
channel is encoded into its declared range; height midpoint and
contrast remain map-level controls applied after geometry evaluation,
so changing a blend mask does not amplify the normal slopes.

The existing `Painter` packs occlusion, roughness and metalness into
RGB (ORM), with height in alpha; triplanar consumers can request
occlusion, roughness and height (ORH) in RGB. Preserve that distinction
and the existing packed detail layout (normal XY, roughness, occlusion).
Preserve colour-space conventions and the albedo mip path. Consider
normal-aware filtering and scalar mip generation separately, rather
than unintentionally changing legacy map formats. Supersample
discontinuities if required: colour filtering should be linear-light,
and averaged normals must be renormalised. Define repeat addressing for
every sample, including those outside the tile.

## 6. Seamless tiling

Both the geometry and material field must be periodic in the same
texture-plane coordinates. Wrap discrete seed/hash addresses, but
evaluate distances to the correct neighbouring periodic copies. A
primitive that crosses a boundary must be identical to its counterpart
on the opposite side. Use periodic noise lattice periods and
period-compatible coordinate transforms.

The field, IDs, gradients (where smooth) and hit positions must agree
under X/Z translations by one tile period, including diagonal corner
crossings. The AO rays, derivative samples and subtexel samples use
that same periodic field and sample policy.

The rock painter currently blends near the tile borders to close its
oblique slice. Avoid a final-image crossfade for the new path: it can
blend incompatible heights or material boundaries. Prefer building
continuity into the pattern. Retain the existing approach for
unmigrated recipes.

## 7. Pattern candidates

The first useful patterns are those where explicit volume is a clearer
description than ad hoc elevation.

| Existing pattern | Proposed geometric equivalent |
| --- | --- |
| `crystals`, `facets` | Seeded prisms with flat faces, different orientations and overlapping bases |
| `flaky` | Thin, curled and overlapping bark sheets over a substrate |
| `pumice` | Subtract intersecting rounded gas cavities from stone |
| `breccia`, `aggregate` | Embed angular fragments and rounded clasts in a matrix |
| `litter`, `needle_litter` | Thin, bent leaves and twigs stacked over duff |
| `moss` | Bounded clusters of rounded growths |
| `cliff`, `spalled` | Fractured, displaced slabs with bevelled edges |

Crystals and pumice are good initial proof cases: their geometry has
simple primitives and clear tests for visible surfaces and occlusion.
Flaky bark is a more demanding test of very thin surfaces and
overlapping layers. Flat granite or marble provides a control for
the independent material sampler.

## 8. Implementation and migration

Use an incremental, opt-in migration alongside the current painters.
Do not reinterpret every shipped recipe or change imported TreeGen
plant atlases and authored cards as part of the first implementation.

1. **Options and validation.** Add the independent SDF selector and
   geometry controls to `procgena_texture`; add matching metadata and UI
   controls. Distinguish an absent SDF (legacy painter) from an explicit
   flat or heightfield-backed SDF (new baker). Preserve existing
   discriminants, defaults, file names, source IDs and references.
2. **Geometry primitives.** Add reusable WESL field modules in
   `procgena_gpu`. Reuse existing random-access noise and hash
   primitives where suitable. Keep primitive searches local and
   bounded; use an analytical path for flat surfaces and simple shapes.
3. **GPU baker.** Add a new surface-paint path to `Painter`. Use a hit
   pass for depth, normal and the data that later passes need, then
   material and optional AO passes. Fuse passes where benchmarking
   favours that, while retaining a clear field/material interface.
   Reuse existing finishing, output layouts, GPU queue and readback;
   bypass height-difference normals for the SDF path.
4. **Prototype recipes.** Implement a small number of materials and
   SDF patterns, including at least one material evaluated on two
   different shapes and one shape with two different materials.
   Compare legacy and new maps before selecting recipes to migrate.
5. **Consumers and cache identity.** Preserve `TextureRecipe`,
   `TextureOptions::find`, `reference`, the Bevy texture queue,
   GLB/export contracts and material channel layouts. Include both
   resolved pattern options, seed, tile size, output resolution,
   packing mode, relevant shader code and the bake profile in the
   appropriate bake/cache keys. Update the existing surface and
   texture fingerprints so dependent baked pixels (including
   impostors) are invalidated. Preserve seed derivation on migration
   unless a deliberate recipe change requires otherwise.
6. **Studio and comparison.** Show the SDF and material choices
   separately, and preview the individual maps, a tiled surface and
   the lit result. Retain the
   [comparison tool](../../texture/README.md#compare-surface-maps)
   for side-by-side and 2 x 2 tile review against previous bakes.

The production implementation is GPU-native and engine-independent.
Host code validates descriptors, resolves recipe references, submits
work and reads back products only when requested. Do not introduce a
second general-purpose CPU generator; use small independent references
for numerical tests.

Separate entry points or specialisation may be needed to avoid a
single enormous shader that evaluates every geometry/material
combination. Avoid compiling a new pipeline for every seed or palette,
and avoid storing a dense 3D volume. A two-dimensional bake scales with
texel count and the bounded cost of the field queries.

## 9. Validation and performance

Before migrating the catalogue:

- Check analytic intersections and normals for a plane, sphere and
  prism, plus a cavity and overlapping solids. Verify the outward
  normal and the encoded tangent-space convention.
- Exercise thin layers, grazing edges, Boolean ties, deep cavities,
  missing intersections and exhausted ray budgets. Ensure finite
  output, correct surface ownership and an explicit failure policy.
- Test field values, surface hits, feature IDs and derived maps over
  both tile seams and corners, including AO and derivative samples.
- Assert that changing only pigment or roughness leaves hit geometry
  unchanged; changing only height-map contrast leaves normals
  unchanged. Compare geometry at identical physical samples across
  resolutions.
- Check repeatable seed behaviour across request and dispatch order.
  Keep existing recipes, plant atlases and cards on their unchanged
  path. Check ORM/ORH packing and dependent fingerprints.
- Measure cold pipeline compilation, GPU bake time, ray iterations,
  unresolved hits, temporary memory and warm reuse at representative
  resolutions and feature densities, with and without AO. Compare
  against the existing height-field painter. Inspect the supported
  high-resolution limits, rather than assuming the new path is fast
  because it uses compute shaders.
- Use the existing catalogue comparison tool and scoped
  `procgena_gpu` tests to review colour, relief, feature size, normals,
  physical scale and seams.

The prototype should establish a measurable visual or authoring benefit
without an unacceptable increase in bake time or memory. Set a numerical
performance budget using those measurements before broad migration.

## 10. Limits and open choices

A 2D baked map represents the first visible surface from one projection.
It cannot reproduce hidden surfaces, true overhangs, silhouette changes,
or view-dependent parallax solely through a conventional normal map.
Even a displacement shader reading one height per texel cannot recover
multi-valued geometry.

The SDF can be a reusable source for future mesh generation, providing
actual geometric detail where that is valuable. This proposal does not
add a new detail step or change the authoritative game-level mesh,
collision, canonical terrain or placement. Any future mesh integration
must follow the existing asset contracts.

Decisions for review before implementation:

- Final recipe schema, control ownership and migration semantics,
  including the relationship between tile size and current scale.
- The field/step-bound contract and which analytic or numerical hit
  solvers the first patterns require.
- Whether to expose optional feature attributes, curvature, and
  material-scale microgeometry in the first version.
- The AO method, precision, sampling profile and performance budget.
- Which procedural patterns are migrated after the prototype meets
  quality and performance requirements.

The intended outcome is a first-class procedural representation of
surface relief, with texture baking as its first consumer. This permits
a reusable library of geometric structures and material patterns rather
than requiring one specialised combined painter for each appearance.
