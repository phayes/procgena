# Decision records

Why procgena is built the way it is. Each record keeps the reasoning, the
options weighed and the user's answers, and opens with a status banner. The
current design is in [ARCHITECTURE.md](../../ARCHITECTURE.md), and what is
built in [ROADMAP.md](../../ROADMAP.md).

- **Decision gates** (named in ROADMAP's "Decision gates"): [D1](D1.md)
  crate names, YAML crate and coordinates; [D2](D2.md) masks on the GPU and
  chunk reach, with its prototypes in `d2/`; [D3](D3.md) stable keys, seeds
  and slot choice; [D4](D4.md) region size and shape; [D5](D5.md) World and
  Biome scale, with its research in `d5/`. Gate D6 is recorded in ROADMAP
  and in the canonical ground and road plans.
- **Milestone plans** (named after the milestone they planned): [C1](C1.md)
  the same inputs for every Scatter; [C2-plan](C2-plan.md) the `Scatter`
  trait; [IX-plan](IX-plan.md) the impostor experiment;
  [impostor-plan](impostor-plan.md) one shared impostor
  baker, in a standalone crate (I3).
- **Design records** for a track: [ecotope-layers](ecotope-layers.md)
  Scatters as Ecotope layers and keys at every level (EL);
  [ecotope-gpu](ecotope-gpu.md) the order of the GPU work; [ground-materials](ground-materials.md) ground layers
  (GM0–GM5; superseded 2026-11-26, paint removed); [saved-file-format](saved-file-format.md) recipe bundles
  (PB1–PB4); [terrain-features](terrain-features.md) the terrain features
  proposal and its [review](terrain-features-review.md);
  [terrain-gpu](terrain-gpu.md) terrain on the GPU (superseded by
  GPU-only generation with Pecania, see ARCHITECTURE §5),
  [terrain-speedup-options](terrain-speedup-options.md) the
  one-thread speed-up options that led to TB;
  [texture-sdf](texture-sdf.md) the proposal for independent material
  and 3D SDF patterns baked into surface maps (TX1).
- **The 2026-11-26 architecture change**, which amended D6a, D6b and D6d
  and superseded parts of several records here, is registered in
  [architecture-reconciliation-2026-11-26](../coordination/architecture-reconciliation-2026-11-26.md)
  (A01–A16). Each affected record carries a banner.
