# Hanging and climbing plants: proposed design

**Status: proposal, not agreed and not built.**

## Summary

- A hanging plant is a **modifier** (ARCHITECTURE.md, section 7), like Clump:
  it reads the tagged surface of another object and returns a separate tagged
  specimen. The host object isn't changed. No new architectural concept is
  needed.
- The recipes and settings live in `procgena_flora`, as a new recipe kind
  `vine` (`.vine.yml`). The growth runs in `procgena_gpu`.
- Clump's GPU triangle tree (`bvh.wesl`: rays and closest points) moves to a
  shared place, so that both use the same code.
- Ten plants from ProcThreeTree 2.31: English Ivy, Variegated Ivy, Boston Ivy,
  Virginia Creeper, Golden Pothos, Star Jasmine, Creeping Jenny, Bougainvillea,
  Trailing Petunia and Ivy Geranium. All leaves and flowers are modelled.
- Studio shows the plant on a sample wall with a ledge, or on a tree trunk.

## Input

| Input | Meaning |
|---|---|
| Host surface | Triangles of a specimen, chosen with a `TagFilter` such as `bark` or `rock`, or any triangle mesh |
| Where it grows | *Roots*: points from which a vine climbs by itself. *Area*: discs on the surface to cover. A recipe can also ask for roots at the foot of the host or strands from its upper edges, so that no point has to be given by hand |
| Ground | A height below which strands stop |
| Recipe and seed | Up to six plants with a share each, and the settings below |

Settings, with upstream's ranges: growth style (automatic, hang, climb, both),
strand length, thickness, leaf size, flowers, uneven ends, climb height, climb
width.

## Output

An ordinary specimen in the host's coordinates, tagged for stems, leaves and
flowers. It moves with its host. It is cached under the host's content, the
recipe and the seed, and is grown again when any of them changes.

## Growth on the GPU

Upstream grows strands one after another, and each one looks at those before
it. That can't run in parallel, so the shapes will be alike but not identical
to upstream's.

1. **Climbing stems**, one generation at a time (main stems, then up to three
   generations of branches). Each stem walks along the surface in 5 cm steps
   and may end where it meets a stem of an earlier generation.
2. **Starting points** of the shoots, evenly spaced over the area. Each
   candidate has a random rank, and a candidate survives if no neighbour within
   the spacing has a higher one.
3. **Strands and creeping shoots**, each on its own: fall, slide over edges,
   lean together into tongues, stop above the ground.
4. **Leaves and flowers** along them. Where too many share a spot, those with
   the highest rank stay.
5. **Light**: leaves with others in front of them are darker.

A plant that would exceed the triangle budget starts from fewer points, so it
still covers its whole area.

## Levels of detail

Full and reduced levels with modelled leaves, as for other field plants. Far
away, the plant is baked into its host's impostor, as attached assets are.

## Not included

- Painting on surfaces in an editor. The area is data, so a tool can be added
  later.
- Swaying in the wind, which Flora doesn't have yet.
- Placing vines in Ecotopes ("one oak in five has ivy"). That needs a rule for
  modifiers in an Ecotope's entries, which ROADMAP already lists as
  "Modifiers pushed down".

## Open questions

1. **Own kind or part of `flora`?** Proposed: own kind `vine`, because it can't
   be built without a host. As part of `flora`, every flora recipe would have
   to say whether it needs one.
2. **English Ivy, Golden Pothos and Creeping Jenny also exist as free-standing
   plants.** Proposed: keep both, and share the leaf shapes where they match.
3. **How much now?** Proposed: everything above. A smaller first step would be
   strands from an area only, without climbing stems.
