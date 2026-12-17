# Impostor measurements

What impostors look like beside their meshes, and what they cost the GPU,
before the lighting changes of the [impostor plan](../impostor-plan.md)'s
step 4. Compare a change to impostors with these figures.

Measured on an Apple M1 Max. `size` is
the diameter of the sphere around the object, as a share of the screen's
height.

- [quality.tsv](quality.tsv): the median of twelve views for each recipe
  and size, measured on 2026-12-17 at commit `f1de745` plus the change
  that draws the compared pictures in floating point. `lower` is the lower
  mesh, `impostor` the impostor, and `noise_floor` the game mesh moved by
  half a pixel, which shows how much difference means nothing. The columns
  are explained at the top of
  [the tool](../../../biome/crates/procgena_biome_bevy/examples/impostor_compare/main.rs).
- [gpu-time.tsv](gpu-time.tsv): the GPU's time per frame to draw `copies`
  copies at each step, in two runs, with an empty frame's time taken off,
  measured on 2026-12-17 at commit `ebac5c9`, before the shared baker, with
  nothing else using the GPU. `texture_mib` is the memory
  one specimen's textures take. Times below 1 ms are mostly noise.

Since `quality.tsv` was first written, the tool draws its pictures in
linear floating point instead of 8 bits. Brightly lit surfaces used to be
cut off at white sample by sample in the mesh, but only once in the
impostor, which made the white-capped fly agaric's impostor measure up to
1.33 times as bright as its mesh at the smallest sizes; it now measures
1.13. `brightness` barely moved for the other recipes. `colour` is now a
share of the game mesh's brightness, so it has no upper limit and reads
about two and a half to six times its old values; don't compare it with older
figures. The new `mesh_brightness` and `candidate_brightness` columns show
which of the two pictures changes with size. `overlap`, `area` and
`edge_95` are the same as before for every lower mesh and for the trees'
impostors. The other impostors' moved slightly, by up to 0.01 in `area`,
because the shared baker now makes them.

To measure again, run these with nothing else using the GPU:

```bash
cargo run -p procgena_biome_bevy --features gpu --example impostor_compare > quality-all-views.tsv
```

```bash
cargo run -p procgena_biome_bevy --features gpu --example impostor_compare -- --time > time.tsv
```

The first takes about two minutes and prints every view, so take medians
before comparing. The second takes about eight.
