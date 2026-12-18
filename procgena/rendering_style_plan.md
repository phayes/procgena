# Studio rendering styles: Anime and Painterly

Implementation proposal for the [Studio track](../ROADMAP.md#studio-track).
Source baseline: master at `320466d2d6035b369f281321e21110e41d09b6ec`.
The scope is Studio's preview renderer, not the Bevy runtime renderer;
the choices and initial numerical settings below are proposed, not
previously approved design decisions or measured results.

## 1. Goal and constraints

Add two selectable rendering styles to Procgena Studio:

- **Anime:** clean colour masses, warm directional sunlight, cool coloured
  shadows, softly stepped diffuse lighting, restrained highlights and clear
  atmospheric separation. Aim for anime-inspired outdoor background art,
  not thick black outlines around every object.
- **Painterly:** a gentler, matte illustration look with broad colour
  transitions, restrained contrast and microdetail, a limited palette and
  optional subtle, surface-anchored pigment variation.

Both should work on the *same* recipes, specimens, instances and Terrain
as the existing renderer. The objective is a convincing change to
presentation, not a claim that any mesh can be made indistinguishable from
hand-painted artwork. Existing silhouettes, fine cutout foliage and
source colours constrain the result.

### Hard invariants

- Keep **Original** as the default and as the existing shading path.
- No edits to recipe YAML, seeds, species options, specimen IDs, vertex
  data (including stored normals and UVs), indices, placement transforms,
  terrain sampling, TIN refinement, classification, ground paint, source
  or generated texture maps, or authored card alpha masks.
- Style may change how existing colours and normals are *sampled and
  interpreted in the display pass*. It must not change their stored values.
- Switching styles on a settled viewport does not request new geometry,
  placement, texture generation, impostor bakes, canopy composites or
  terrain refinement. The style is not a content or bake-key dependency.
- Mesh/GLB/OBJ export remains style-neutral. A screenshot of the viewport
  captures the selected style; exported material textures do not.
- Keep clipping, depth, picking, shadows, focus/isolation, LOD selection,
  dither, alpha-to-coverage and editor overlays intact.
- Follow [architecture §§12, 14, 16](../ARCHITECTURE.md): presentation is
  view state, not world data. Do not change the Bevy-facing crates or
  `procgena_gpu` generation in this feature.

## 2. Integration points in the current Studio

Studio uses Bevy for its application shell but draws its preview with
its own wgpu pipelines. Do not start by modifying Bevy PBR materials or
the runtime plant renderer's toon style. Those paths do not implement
this Studio viewport.

The WESL refactor is a useful foundation. [build.rs](build.rs) links five
entry modules (stage, impostors, biome, downsample and terrain) into WGSL
in OUT_DIR. Sources live under [preview/shaders](src/preview/shaders);
the generated files are not the implementation source. WESL imports
share code across the distinct shader modules and their binding layouts.

| Current path (relative to this directory) | Role and integration |
|---|---|
| [preview/render.rs](src/preview/render.rs) | View, stage Camera uniforms, pipeline creation, mesh/card rendering and backdrop; style redraw inputs |
| [preview/shaders/camera.wesl](src/preview/shaders/camera.wesl) | Stage uniform layout; specimen/scene framing |
| [preview/shaders/light.wesl](src/preview/shaders/light.wesl) | Shared illumination for cards and Biome ground; natural integration for a style-selecting wrapper |
| [preview/shaders/stage.wesl](src/preview/shaders/stage.wesl) | Mesh shade, editor backdrop, existing shadow and pick passes |
| [preview/shaders/material.wesl](src/preview/shaders/material.wesl) | Cutout, sampled pigment and surface finish; also used during impostor baking |
| [preview/shaders/impostors.wesl](src/preview/shaders/impostors.wesl) | Neutral bake, colour/normal/depth reconstruction, actual receiver shadow lookups, card shading, tile bake |
| [preview/shaders/canopy.wesl](src/preview/shaders/canopy.wesl) | Very distant aggregated cover lit over ground; needs the same style |
| [preview/shaders/biome.wesl](src/preview/shaders/biome.wesl) | Painted ground with the stage's camera and light, including field and mesh joins |
| [preview/terrain.rs](src/preview/terrain.rs) and [terrain.wesl](src/preview/shaders/terrain.wesl) | Standalone Terrain study: separate camera, tile uniforms, base shading, diagnostic overlays, sea-level water and export |
| [preview/mod.rs](src/preview/mod.rs) | Redraw stamps, specimen/region reuse and thumbnail scheduling |
| [studio/mod.rs](src/studio/mod.rs), [viewport.rs](src/studio/ui/viewport.rs), [terrain.rs UI](src/studio/ui/terrain.rs) | Editor view state and controls |

The current `light.wesl::illumination` combines a cool sky, warm ground
bounce and direct sunlight. The mesh `stage.wesl::shade` computes a
closely related diffuse term plus gloss, transmission and rim light.
They should converge on a common stylized lighting function, without
changing the legacy branch's arithmetic.

An important limitation: `impostors.wesl::bake_pixel` already bakes pigment
multiplied by occlusion and the *finished* normal into its atlas; the
normal is not a separate geometric normal and the AO is not separately
recoverable. The recent texture-fingerprint changes to impostor keys
reinforce that the bake represents actual painted content. Do not add
style keys or bake style-specific copies merely to support this feature.

## 3. View state and interface

### 3.1 State

Introduce `preview/style.rs` and register it in `preview/mod.rs`.

Suggested first version (names may follow local conventions):

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum RenderStyle {
    #[default]
    Original = 0,
    Anime = 1,
    Painterly = 2,
}
```

Use one selection for the active Studio session. Keep it on the render
view, not in a recipe or the inspector's undo/redo machinery. A simple
implementation is a common selection in the editor copied into `View`
and the standalone Terrain draw state when populating `Preview`.
Alternatively use `View.style` as the canonical selection and pass it
explicitly to Terrain drawing. Do not maintain two independent user
settings. Fitting, rerolling seeds, switching recipes, toggling comparison,
selecting parts and navigating between asset, Ecotope, Biome and Terrain
should not reset the style.

In the first release presets are fixed. A later release may expose a
compact, optional tuning panel with a reset-to-preset button. No
persistence in project files is needed; if session preferences are
eventually persisted, keep them outside recipes.

### 3.2 Controls and precedence

Add a **Style** selector alongside the existing Shaded / Clay / Parts /
Wire controls in `asset_controls`, and in `terrain_controls` beside the
base view selection. Use labels Original, Anime, Painterly. It is an
orthogonal art-style choice, not an extra value in `View.mode` (mode
currently controls diagnostic rendering). Keep existing Light controls,
including sun angle and power, as meaningful inputs to both new styles.

Effective style is Original for Clay/Parts/Wire, isolated/selected-part
inspection if necessary to preserve legibility, texture editing, and
Biome Coverage/Landforms. Do not clear the selected style merely because
a diagnostic is active. Preserve the current overlays and exact
categorical colours. Standalone Terrain map/hypsometry and wire modes
remain technical. For a shaded Terrain view with tags, borders or other
overlays requested, either use Original for the diagnostic or blend the
existing overlays *after* art shading so their meaning is intact.
Explicitly document the precedence. Keep World (the 2D map) unchanged.

Keep gallery and seed thumbnails Original initially: their cache remains
content-based, not view-style-dependent. Keep texture Front view and
export unchanged. This provides a stable visual reference and avoids
regenerating a library's worth of thumbnails on each switch.

### 3.3 Invalidation and uniform ABI

`Renderer::draw` already uses (View, specimen, target ID) as its redraw
stamp. Include the style in that stamp (automatically if added to View).
Ensure a style-only change is not mistaken for a content edit. Audit
the code inside the redraw branch that can schedule Biome population,
refinement and atlas work; those operations should still depend on
actual specimen, terrain, window or LOD inputs, not a changed style.

Terrain has separate `planned` and `drawn` stamps; its `update` uses
`TerrainView` equality to decide whether to select/refine geometry.
Keep the style in the *colour redraw stamp*, not the plan comparison.
Do not include style in `TerrainKey`, cache selection or worker requests.
A completed worker must still publish while changing style. Do not fail
to redraw a stationary Terrain after a style change. In a Biome the
stage draws its ground using the same camera as the specimens; the
Terrain stage provides resident buffers, not the Biome colour shader.

Add a compact explicit uniform value (e.g. a u32 selector with three
padding words, or an existing-compatible vec4 slot appended to the
uniform) rather than overloading the material, selection or LOD fields.
Mirror it in Rust stage Camera and shaders/camera.wesl; for Terrain
append a matching slot in the per-tile params in terrain.rs and its
separate Camera. Make zero represent Original so default, bake, canopy
and thumbnail cameras are neutral. Use the same enum-to-number mapping,
explicit sizes/offset assertions and the existing uniform alignment
handling (`size_of::<Camera>()` and device minimum offset alignment).
Audit every camera construction, including tests, pick/shadow-only
pipelines, refresh, composite and thumbnail allocations. Automatic
pipeline layouts must still see the intended bind groups.

Avoid a new shader pipeline per style or per specimen; a uniform
branch is sufficient and changes only when the view changes. Inspect
the actual generated WGSL and validate the linked modules via the GPU
tests. If changing the packing of Terrain camera shared with tooling,
also audit exports (they use a separate Tile uniform in the export
entry point) and provisional field/mesh/join rendering.

## 4. Shared shading design

Add a small, **binding-free** WESL module
`preview/shaders/style.wesl` for pure functions. In particular, do not
import the stage camera into that module: standalone Terrain has its
own Camera and uses group 0 for its terrain buffers. The new module
should accept the style selector, surface colour, normal, sun
direction, shadow visibility and intensity explicitly. Use
`light.wesl` as the stage-specific wrapper that supplies the camera to
the shared module; Terrain supplies its own values. Keep the original
illumination function available to existing paths and diagnostics.

Proposed pure helpers:

- Colour simplification and palette mapping in linear RGB.
- Soft diffuse bands, warm direct light and cool hemispherical fill.
- A bounded stylized specular contribution and optional transmission
  for close meshes.
- Atmosphere factor and colour (later milestone).
- Optional stable low-frequency pigment modulation (later milestone).

Keep dependencies acyclic; no need for another WESL package, new
dependency or crate. `build.rs` already watches the shaders directory
and resolves package imports. Do not hand-edit generated WGSL. Use
existing package noise helpers if adding procedural effects.

### 4.1 Lighting mathematics

Work in linear RGB. Studio's current colour attachment/output is
Rgba8UnormSrgb: the render target encodes linear shader results into
sRGB. Do not gamma-correct again in the shader, and convert any palette
specified as sRGB hex to linear RGB once. Source-map sampling must keep
the existing format interpretation.

For a lit surface:

1. Let `d = clamp(dot(N, L), 0, 1)`, where N is the normalized shading
   normal, L is the actual light direction.
2. Take a softly stepped function of d, e.g. a two-transition ramp:
   `0.18 * smoothstep(t0-w,t0+w,d) + 0.82 *
   smoothstep(t1-w,t1+w,d)`. Where warranted, use a mid-level
   with two intermediate steps instead. Compute width from an
   artist-set minimum and a bounded `fwidth(d)` near raster edges.
   A very shallow sun or zero light intensity must remain well-behaved.
3. Retain the existing PCF/shadow visibility `s`, multiplying the ramp
   by s (not thresholding the shadow map itself).
4. Use a sky/ground hemispherical fill, a cool shadow tint and a warm
   direct-light tint. The shadow colour must be a real light
   contribution, not a blue overlay over everything; with no direct sun,
   retain ambient form and contact cues.
5. Multiply by bounded, hue-preserving styled pigment. Add reduced
   specular and foliage transmission only where the existing material
   supplies those terms. Make sure existing sunlight controls still
   scale the direct term, not the fill. Avoid clipping large portions
   of the image at white.

For Painterly use mostly smooth wrap lighting (e.g.
`max((dot(N,L)+wrap)/(1+wrap),0)`), mixed with a very soft three-level
ramp. Use the same shadow visibility and contact cues. Keep saturation
moderate and suppress sharp speculars. Preserve depth at shaded overlaps
rather than flattening every dark region to one colour.

Illustrative preset starting points, to be tuned using the fixed-scene
tests below; these are dimensionless except stated:

| Parameter | Anime | Painterly |
|---|---:|---:|
| Palette saturation multiplier | 1.12 | 0.91 |
| Diffuse ramp blend (vs smooth) | 0.85 | 0.35 |
| Ramp thresholds | 0.30, 0.66 | 0.25, 0.65 |
| Minimum transition width (N dot L) | 0.045 | 0.14 |
| Diffuse wrap | 0.05 | 0.25 |
| Specular multiplier | 0.18 | 0.08 |
| Rim multiplier (of original contribution) | 0.25 | 0.10 |
| Close mesh detail-normal contribution (optional, later) | 0.55 | 0.35 |
| Close mesh texture smoothing (optional LOD bias, later) | +0.5 mip | +1.0 mip |

Use existing illumination's energy as a baseline. For example, start
with blue-green sky fill, muted lavender/blue shadow tint, restrained
warm yellow direct tint and muted earth ground bounce; choose them in
a single palette function rather than scattering hard-coded style
colours through shaders. A subtle initial luminance compression is
preferable to RGB channel posterization. Preserve recognizable greens,
stone, bark, spring flowers and snow. Quantize light, not the hue of
every material.

Evaluate derivatives before nonuniform per-fragment branches or
discard when necessary; do not place implicit-derivative texture
sampling inside newly divergent control flow. Avoid NaN when
normalizing weak normals, and clamp grazing angles, alpha, ramps and
parameters appropriately. Do not use noisy per-pixel random bands.

## 5. Integration by pass

### 5.1 Full specimen meshes (stage.wesl)

Preserve `clip_ground`, `transition` and the existing two-sided normal
and material sampling. For the new styled colour path, reuse
`finish(v, geometric_normal)` and `pigment(v, finished_normal)` to
obtain the same base surface that the neutral impostor bake uses.
Original and diagnostic modes must continue through existing code.

After `pigment` is evaluated, apply style to the sampled linear colour
including the existing occlusion, and compute the styled diffuse
illumination with the existing `visibility` result. Reduce the
existing `gloss`, reflection, rim and transmission terms rather
than discarding this material knowledge; keep shadows particularly
important for grass/flower contact with the ground. For foliage,
transmission can remain a modest broad lift, not a bright rim around
every leaf. Preserve focus/isolation logic after style. No universal
dark outline and no per-triangle ink lines.

Only when full meshes, cards and canopy already agree should a second
pass introduce special near-detail suppression:

- For normal maps, interpolate *for lighting only* between the normalized
  face-oriented interpolated mesh normal and finished shading normal.
  Keep the original normal for existing projection/material sampling
  and shadow bias. This avoids changing the way a stone texture wraps.
- For bark and projected textures, add optional RGB-only LOD bias or
  gradient scaling to sample the same texture at a slightly coarser mip.
  Avoid unconditional `textureSampleLevel(..., 0)` in new RGB-only
  sampling at distance where the maps have valid mips; derive safe
  scale from derivatives and respect actual mip bounds. Do not alter
  the existing export or bake sampling. If separate RGB sampling is
  needed for cutout leaves, preserve the original alpha lookup and
  cutoff in pick, colour and shadow passes.
- Keep recognizable veins, rings, mushroom patterns and flower markings.
  Do not replace their patterns with new generated material maps.
- Fade this *additional mesh-only* treatment toward zero before
  mesh/impostor crossfade. Use the existing projected-size/LOD
  decision or expose a render-only blend coefficient; never change
  the thresholds in order to hide discontinuities. A single specimen
  preview can use the full close-detail treatment.

These refinements are optional: if attenuation cannot be made consistent
across cards using the existing atlas representation, leave it off rather
than adding a style-specific bake. It is impossible to restore a true
low-frequency mesh normal or separate AO from the current stored card
channels. Match the style at the transition using common operations on
the neutral baked-compatible colour and normal instead.

### 5.2 Relit impostors and far canopy

In `impostors.wesl::shade_card`, apply the same palette and shared
diffuse lighting to the unpremultiplied reconstructed colour, normal
and `sunlit(v,s)`. The new receiver shadow function uses the reconstructed
surface and an intentional self-shadow bias. Preserve it; do not replace
it with sunlight = 1. Keep depth via `card_depth`, coverage discard,
alpha-to-coverage, transition and canopy fade exactly as before. Do not
stylize alpha, offset, normal/depth atlas storage or mip padding.
Style is applied after the existing atlas read. Mesh-only gloss and
transmission should be weak enough that their absence on cards is
not visible at handoff.

In `canopy.wesl::canopy_colour`, use the same style and apply it to a
straight (unpremultiplied) canopy colour, then premultiply correctly
before the existing composite. Preserve the Original expression
exactly. Guard tiny alpha and avoid applying palette remapping to
premultiplied RGB as if it were straight RGB. Keep crown heights,
offsets, coverage and mip selection. The existing far representation
has approximate lighting (including illumination with sunlight = 1)
and cannot reproduce fine individual shadowing: tune for a gradual
match, not identical pixels. The soil is already lit/styled: do not
apply the palette or fog to it a second time.

Specifically do **not** call the stylization from `bake_pixel`,
`tile_pixel` or the downsample pass, or modify `material.wesl::finish`
or `pigment` globally in a way that affects their use in baking.
`Stage::refresh` and `Stage::composite` use default cameras. Preserve
all existing fingerprints, atlas reuse and content provenance,
including the newly revised texture-derived keys. The same resident
bake must service all three styles.

### 5.3 Ground and grass

In `biome.wesl::ground_colour`, remap the sampled ground paint only in
the shaded colour pass and call shared illumination with current shadow
visibility. Keep the texture lookup's region-local coordinate, texel
alignment, mesh/field/join projection and clipping. Preserve Ecotope
ground/vegetation relationships; a global palette applied to both soil
and grass should prevent an arbitrary seam at representation boundaries.
For diagnostic ground-paint overlays keep the current colours, including
the paths in `ecotope.rs::frame` that deliberately suppress canopy.

The Ecotope backdrop's flat ground and its simple contact/cast shadow
are separate from painted Biome ground. Reuse the style palette for that
patch and keep grounding, grid and shadow intact. Do not add grass
blades, change density or use the runtime plant shader's `toon_bands`
as a Studio generation input. Test the existing natural and cel-shaded
Ecotope recipes with the same seeds in all styles.

### 5.4 Standalone Terrain and water

In `shaders/terrain.wesl::shade`, preserve the existing ground normals
and shadow calculation (`sunlight`), and apply the same pure lighting
and palette helpers to `ground_colour`'s output. Do not change
`ground_colour` itself to be style-dependent: `export_mesh` calls it
to establish exported vertex colour. Standalone Terrain has its own
fixed LIGHT and projection; pass that light direction explicitly to
style. Do not alter the direction of shadow projection unless the
existing light and shadow passes are changed together in a separate
feature. Standalone Terrain styling need not introduce new sun controls.

Preserve the shader's tag classification, hypsometry, metre grid,
sea-level contour, boundary and wire overlays; apply diagnostics after
style, or use Original when they demand exact colours. Same result
for mesh, provisional field and joins. In the existing standalone
Terrain water shader, remap shallow/deep tones toward a stylized
turquoise/blue, and soften or simplify the existing world-space
ripples only at colour output. Keep Y = 0, discard condition, water
depth, alpha, side surfaces, blend, raster order and pick semantics.
Do not introduce a new sea mesh or change the interpretation of the
sea-level diagnostic. Adding new water geometry to Biome is out of
scope.

## 6. Atmosphere, sky and painterly detail

Treat these as later milestones after basic style parity and LOD checks.
A lighting ramp alone is not the target appearance.

### Atmospheric perspective

Use analytic haze with a controlled transition from foreground to
distance: `image = mix(lit, haze_colour, 1 - exp(-density * max(depth -
start, 0)))`. Treat density as inverse metres when using scene metres.
Use blue-grey horizon colours (softer in Painterly) and lower
contrast/saturation at distance. Avoid putting a uniform blue veil
over an isolated specimen.

The Studio stage is **orthographic** today. `camera.eye.xyz` is a
unit direction, not the camera's metre position; `v.p` is framed /
normalized, while Biome ground `v.local` and Card.world are local
metres. Do not calculate distance by subtracting eye from a mixture of
these inputs. For Biome scenes choose one documented view-axis depth
reference in local metres (relative to the actual visible scene or
frame centre), map each surface to it and clamp to the nonnegative
range. Use the reconstructed card surface
`v.world + camera.eye.xyz * s.offset`, not the quad. Convert mesh
framed coordinates and ground local coordinates consistently with
`camera.entry.w` (scene span); account for Ecotope's frame offset.
Evaluate a comparable depth for the aggregate canopy and apply haze
once to the final ground/canopy composite, or haze each component
before composing if heights matter. Standalone Terrain has separate
world/frame coordinates; compute its depth relative to its existing
view origin/axis in metres. Keep top-down maps and specimen inspection
unfogged. Avoid depth discontinuities at scene/region seams and
camera/zoom changes. Test before exposing any distance controls.

This is atmospheric *layering for an orthographic art preview*, not
physically accurate aerial perspective from a walking camera. An actual
perspective/free-flight camera would be separate work.

### Sky and backdrop

Adapt `stage.wesl::backdrop` for stylized modes. Use a sky gradient
and optional restrained procedurally shaped cumulus patches for shallow
landscape views; derive cloud coordinates from a stable view basis,
not changing random values each frame. In orthographic views a literal
perspective sky sphere can appear odd, so use an illustration backdrop
and keep the existing neutral/paper floor for steep or inspection
views. Preserve the existing ground plane/ray calculation where enabled;
guard near-horizontal rays to avoid huge coordinates. For standalone
Terrain the background is currently a render-pass clear; a gradient
would need a separate fullscreen background colour draw before terrain,
not a change to the geometry pass. Clouds should be an affordable,
static opt-in decoration, not volumetric ray marching. No new texture
assets are required.

### Painterly finish

Start with gentle compression of luminance contrast; optionally add
broad coherent variation driven by object-space coordinates on close
specimen meshes or stable scene-local coordinates on ground. Filter the
procedural frequency with projected footprint and fade it out near LOD
handoffs. Apply only a small modulation to the displayed pigment; do
not alter the sampled alpha or bake. This is a stylized rendering
effect, not a simulation of literal brushwork.

Do not ship a costly full-screen Kuwahara/filter pipeline in the first
version. If the material-level look is insufficient, prototype an
opt-in edge-preserving colour filter as its own pass after the current
4x MSAA resolve. Use separate input/output textures, explicit
linear/sRGB handling and resize management; do not sample and render
the same attachment. Depth/normal-aware filtering would require
additional resolved data and careful coverage handling—do not assume
the MSAA depth already supports ordinary sampling. Test for bleeding
across foliage silhouettes, haloing, strokes swimming during orbit,
and UI/overlay contamination. Keep diagnostics/picking unfiltered.
A handful of samples at a quality-controlled resolution is a safer
first experiment than unconstrained many-tap filtering. No screen
readback, additional generation or dependency required. An ink outline
pass is likewise optional, not a prerequisite for the outdoor anime
look.

## 7. Work sequence and acceptance gates

Every phase should be independently reviewable. Do not combine a
renderer refactor or asset-library migration with this feature.

1. **Style plumbing.** Add selector, neutral-default state, camera ABI
   and redraw separation. Wire UI and debug override policy. No visible
   changes yet. Test style switch and exact default behaviour.
2. **Shared shader / prototype.** Add binding-free helpers, keep Original
   and diagnostics intact, implement both palettes and diffuse ramps in
   mesh shading. Compare seeded single specimens and an Ecotope.
3. **Scene parity.** Integrate cards, canopy, Biome ground, standalone
   Terrain and existing water colour. Verify shadows and all transitions
   before tuning normal/specular strengths. Test no bake/regeneration
   on style-only switch. This is the minimum useful feature.
4. **Refinement.** Tune normal-detail suppression and style-aware RGB
   sampling, only if LOD consistency is maintained. Develop haze and
   optional backdrop using one coordinate contract. Inspect steep
   views, low angles, wide terrains and close specimens.
5. **Painterly polish.** Try bounded pigment modulation, and decide by
   side-by-side review whether any screen-space filter is justified.
   Keep it optional and independently reversible.
6. **Document and ship.** Extend [Studio guide](README.md) with style
   controls, diagnostic precedence, neutral export/thumb policy and
   limitations. Update the Studio milestone in ROADMAP when scope and
   implementation are approved; do not duplicate milestone status
   in other documents. No implementation is implied by this proposal.

## 8. Tests, measurements and visual review

### Automated regression tests

Extend [preview/tests.rs](src/preview/tests.rs) and
[terrain tests](src/preview/terrain/tests.rs). Use the existing GPU
device and readback harness, which renders real colour and pick outputs.
No permanent readback is added to production.

- Unit tests: all enum/preset cases, zero initial style, finite bounded
  parameter values; uniform size, field alignment and selector encoding;
  style-only change modifies redraw stamp but not TerrainKey, planning
  stamp or content identity. Assert editor toggle changes no recipe
  draft/undo state and diagnostic effective-style precedence.
- GPU validation: compile all WESL-linked modules; create pipelines,
  render each mode and verify nonempty finite output. Run existing
  `gallery`, `pick_oak`, `recipe_burial_lowers_visible_and_pickable_surfaces`,
  `pick_translated_ecotope_instance` and
  `draw_biome_at_region_and_specimen_scales` where appropriate.
- Render one fixed specimen and one fixed Biome using Original, Anime,
  Painterly, Original, without rebuilding. Count geometry, texture,
  population, atlas and canopy builds after the initial settling; no
  increments are attributable to toggling style. Record stable instance
  transforms, triangle counts and specimen identity/digests. Existing
  content/texture fingerprint tests must remain unchanged. On the same
  adapter and settings require Original before/after equality (or use a
  documented tiny GPU tolerance); compare silhouettes, coverage and
  pick IDs across all styles, allowing antialiasing, but not changed
  depth or alpha.
- Use the new card-shadow regressions
  `impostor_in_another_objects_shadow_gets_darker` and
  `lone_impostor_does_not_shadow_itself` across styles. Both direct and
  reconstructed card surfaces must still show the correct caster
  shadow. Extend `biome_pick_and_shadow_survive_mesh_impostor_split`
  and `bracken_zoom_preserves_placement_and_switches_mesh` with style
  variants. Inspect the transition bands; do not require identical
  pixels across fundamentally different LOD representations.
- Bake once, use the same atlas for all modes. Assert that atlas
  colour/coverage, encoded normal/depth, and canopy targets are
  identical before and after switching modes. Tests may compare GPU
  readbacks; do not read those buffers each frame in production.
- Verify standalone Terrain field, committed mesh, joins, water,
  pan/pivot picking and overlays. Test stationary style switch during
  an active terrain job and after it has settled. Haze must not hide
  debug labels or alter pick depth.
- Extend `flora_preview_bake_and_export`,
  `exported_maple_has_embedded_cutout_foliage` and
  `texture_preview_and_project_export` as needed. Compare parsed
  exported vertices/indices, UVs and image bytes/colour channels
  across styles, ignoring incidental serialization metadata.
  Terrain export still uses neutral base vertex colour. Test with
  an authored leaf card and a generated/project texture and check
  that changing style does not touch their files.

Suggested scoped commands (actual filters for new tests chosen during
implementation):

```sh
cargo test --locked -p procgena
cargo test --locked -p procgena gallery -- --ignored --test-threads=1
cargo test --locked -p procgena biome_pick_and_shadow_survive_mesh_impostor_split -- --ignored --test-threads=1
cargo test --locked -p procgena impostor_in_another_objects_shadow_gets_darker -- --ignored --test-threads=1
cargo test --locked -p procgena lone_impostor_does_not_shadow_itself -- --ignored --test-threads=1
cargo clippy --locked -p procgena --all-targets --no-deps -- -D warnings
```

Run GPU checks on a supported adapter, follow [CLAUDE.md](../CLAUDE.md)
for scoped builds and shared workspace rules. Use the documented
PROCGENA_SCREENSHOT and PROCGENA_GALLERY capture paths. Do not bless
goldens or run the benchmark suite without the requested coordination.

### Visual A/B/C matrix

Capture identical camera, viewport resolution, sun, seed, recipe,
texture state and settled LODs for all three modes. Keep changes
traceable to a render parameter, not a different generated scene.
Use available catalogue recipes such as pine_glade, rock_garden,
tg_coastal_glade and Cel field / Stylised Ecotopes (check current
registration names). Include a mix of:

| Scene or test | What to inspect |
|---|---|
| Near grass and flowers, mid-distance meadow | Cohesive foliage masses, no sparkly highlights or colour steps crawling as the camera moves |
| Dense broadleaf tree and conifer | Silhouette, cutouts, interior colour grouping, shade and backlighting |
| Textured rock, deadwood, mushroom | Surface identity, reduced microdetail, broadly lit volumes |
| Mixed Ecotope | Grass and ground treatment, shadows, material consistency |
| Biome with hills and distant canopy | Readable atmospheric layers; mesh/card/tile transitions at multiple zooms |
| Terrain with slopes, joins, and sea-level water | Slope shading, coherent haze, water/land boundary and diagnostic overlays |
| Same view at multiple sun angles and powers | Stable ramp, controllable light intensity, no opaque black foliage or clipped whites |
| Parts/Clay/Wire/landform/coverage/texture view | Original diagnostic colour and picking, no accidental style leakage |

Advance the implementation only after Anime and Painterly are
visually distinct from Original *and* from each other. Aim for a
soft anime background aesthetic rather than a globally outlined
low-poly look. In Painterly the image should be matte and cohesive
rather than just blurred. If a style looks good only when asset
geometry is changed, it has failed the primary constraint; document
the limiting specimen rather than quietly adjusting it.

Performance target for the initial style-only path: a suggested
budget of at most 10% additional median GPU draw time versus Original
on a representative settled Biome, with the same target resolution,
adapter, scene and LOD. Measure rather than promise this result.
No new geometry/atlas memory proportional to the number of styles;
only constant-sized uniform changes for v1. Use the existing
`measure_regional_drawing` structure, with the coordinator's approval
before running benchmarks. Report CPU draw encoding, GPU completion
and image quality separately; evaluate optional post-processing on
its own budget. The Original mode should stay within measurement
noise of its baseline; if not, investigate the branch or use separate
pipeline specialization without changing content.

## 9. Decisions to review before implementation

- Approve fixed session-level presets and neutral default; postpone
  custom saved presets and styled thumbnails.
- Approve smooth background-anime lighting as the art direction; hard
  toon bands and outlines are optional controls, not the default.
- Approve a practical requirement that all resident LODs share one
  neutral bake, including retaining baked AO and finished normals.
  If that constrains stylistic detail, accept the limit first rather
  than modifying the representation.
- Approve orthographic haze/backdrop as a preview effect; perspective
  camera and application/game runtime rendering are separate projects.
- Approve the initial performance target and A/B/C review gates.

The key engineering choice is to change the *display* of existing
surfaces using shared WESL lighting, while holding the generation and
bake contracts fixed. This gives Studio two genuinely alternative
visual styles without duplicating assets or coupling the look of a
world to its deterministic content.
