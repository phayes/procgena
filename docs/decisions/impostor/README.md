# Impostor measurements

What impostors looked like and cost before the three bakers became one, as
the [impostor plan](../impostor-plan.md)'s step 1 left them. Compare a
change to impostors with these figures.

Measured on 2026-12-17 at commit `ebac5c9`, on an Apple M1 Max, with
nothing else using the GPU. `size` is the diameter of the sphere around the
object, as a share of the screen's height.

- [quality.tsv](quality.tsv): the median of twelve views for each recipe
  and size. `lower` is the lower mesh, `impostor` the impostor, and
  `noise_floor` the game mesh moved by half a pixel, which shows how much
  difference means nothing. The columns are explained at the top of
  [the tool](../../../biome/crates/procgena_biome_bevy/examples/impostor_compare/main.rs).
- [gpu-time.tsv](gpu-time.tsv): the GPU's time per frame to draw `copies`
  copies at each step, in two runs, with an empty frame's time taken off.
  `texture_mib` is the memory one specimen's textures take. Times below
  1 ms are mostly noise.

To measure again, run these with nothing else using the GPU:

```bash
cargo run -p procgena_biome_bevy --features gpu --example impostor_compare > quality-all-views.tsv
```

```bash
cargo run -p procgena_biome_bevy --features gpu --example impostor_compare -- --time > time.tsv
```

The first takes about two minutes and prints every view, so take medians
before comparing. The second takes about eight.
