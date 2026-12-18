# Recipe library metadata

**Recommendation.** Give each recipe file optional `tags` and `aliases`
lists in its header, beside `name`, `description` and `group` (built in the
[asset library track](../ROADMAP.md#asset-library-track)'s AL1). Index them with the
resolved library by **(namespace, kind, key)**. A recipe with no tags must
still be discoverable. Start by indexing existing text. Add curated tags
only where they improve retrieval. Search and its filters live in
[`procgena_core::library`](../core/crates/procgena_core/src/library/mod.rs).

## Evidence and scope

- ProcThreeTree at `255c856`, [library overview](https://github.com/SamG-Coder/ProcThreeTree/blob/255c8568de9326f328588ce5be78ea827061c4a4/docs/library/overview.md),
  lists 1,538 models. Reading the exported arrays confirms 1,459 botanical
  entries (693 trees), 54 scenery assets and 25 rocks. All 1,538 have
  nonempty regions, habitats, traits, tags and variants. Only four have
  an alias. All have a botanicalName value, even Granite Boulder
  (“Igneous · boulder”). Review the meaning before mapping that field
  to a scientific name.
  Its [catalogue](https://github.com/SamG-Coder/ProcThreeTree/blob/255c8568de9326f328588ce5be78ea827061c4a4/src/catalog.js) combines aliases, scientific
  names, regions, habitats and visual traits across kinds. Its stone facet
  mixes size/form (pebble) and geology (igneous). Keep those dimensions
  separate. Its scene tags explicitly describe representative settings.
- Procgena at `6b77323` has 18 tracked Studio project files (now built-ins in the group `Studio`, in the
  [assets folder](../assets/recipes))
  across seven kinds (5 tree, 3 flower, 3 mushroom, 2 fruit, 2 plant,
  2 stone, 1 deadwood). These counts exclude built-ins. All 18 declare
  name, description, a built-in base and the same group, Studio.
  At this revision [library search](../procgena/src/studio/ui/library.rs) checked a lowercase
  substring of key, name, group and kind. Searching for “blocky” missed
  [Basalt](../assets/recipes/stone/basalt.stone.yml) even though its
  description says exactly that.
- Counting list entries beginning with an id in the six top-level
  `*/textures.yml` manifests gives 101 rows and 69 distinct id strings.
  [Clump](../clump/textures.yml) and [terrain](../terrain/textures.yml)
  both use `moss_002`. These are source records, not a count of procedural
  recipes. Never use a bare source id as a global key.

### Built-in coverage at `6b77323`

The [Studio registry](../procgena/src/recipes.rs) combines eight
[asset catalogues](../specimen/crates/procgena_gpu/src/recipe.rs) with
four world-building kinds. Counting catalogue declarations gives **185
built-ins**, or **203 recipes** with the 18 Studio files above. Every entry
in every row has a nonempty name, description and group. The group column
counts distinct labels within the kind.

| Kind | Built-ins | Distinct groups | Studio files |
|---|---:|---:|---:|
| World | 8 | 2 | 0 |
| Terrain | 10 | 3 | 0 |
| Biome | 13 | 3 | 0 |
| Ecotope | 58 | 15 | 0 |
| Tree | 23 | 10 | 5 |
| Flora | 5 | 4 | 0 |
| Mushroom | 11 | 1 | 3 |
| Plant | 27 | 4 | 2 |
| Flower | 1 | 1 | 3 |
| Fruit | 2 | 1 | 2 |
| Deadwood | 16 | 4 | 1 |
| Stone | 11 | 3 | 2 |

Count each catalogue key once, including the four
[plant groups](../plant/crates/procgena_plant/src/recipes/mod.rs) and
[ten bare and three covered Biomes](../biome/crates/procgena_biome/src/file.rs).
The [Ecotope catalogue](../biome/crates/procgena_biome/src/ecotope/recipes.rs)
uses Forest twice. Combine its counts when faceting. The five
[clump recipes](../clump/crates/procgena_clump/src/recipes.rs) sit outside
this Studio snapshot. Group alone cannot distinguish any of the eleven
built-in mushrooms. Searching descriptions benefits all 203 recipes
without a tagging pass.

## P0 · One record per resolved recipe

Follow [asset alignment rule 10](asset-alignment.md) and the
[library](../core/crates/procgena_core/src/library/mod.rs).
The collection supplies the namespace, including `builtin` for the
built-in `assets/` folder. Each recipe file carries its own tags and
aliases in its header:

```yaml
name: Basalt
description: Blocky dark columns.
group: Rock
tags: [blocky, dark, igneous]
aliases: [trap rock]
stone: …
```

| Treatment | Fields and meaning |
|---|---|
| Reuse | Read key, kind, namespace, layer, display name, description, group and base from existing definitions. Keep the current fallback rules. Group is an editorial shelf. Display names can repeat or change. |
| Adopt as optional lists | `aliases` holds human spellings. `tags` describe appearance, scene suitability (habitats and regions), rock classes and texture targets. Use canonical lower-kebab-case tokens and maintain display labels and synonyms once per vocabulary. Missing means unknown. |
| Proposed, not adopted | Separate domain fields: `scientific_name` as text for an identified organism, including fungi, and `sources` referring to collection credits. Avoid claiming an exact species for a generic shape. |
| Derive | Build normalized search terms, facet counts, available outputs, direct dependencies, “used by” and base lineage. Derive supported variants from generator capabilities. Show declared dimensions only when units and semantics agree. |
| Exclude | No sequential thumbnail IDs, name-based identity, duplicate flattened tag bags, hand-maintained counts, popularity, model dates, camera state, selected seed, triangle counts or measured specimen bounds. Keep settings controls in `<kind>.meta.yml`, measurements with the specimen and transforms with the instance. |

**Inheritance.** Resolve generator settings through the normal base chain.
Tags and aliases are never taken from the base, and never change settings,
seeds or content hashes. For example,
[Agave](../assets/recipes/plant/agave.plant.yml) derives from
`builtin:broad_leaf`. Inheriting a broad-leaved weed's names or range would
mislabel the agave. Offer explicit copying of selected tags at creation.
Keep dependency credits even when
the child has no sources of its own. Preserve them when flattening a recipe.

**Composition.** Browse world → terrain → biome → ecotope → recipe using
typed references and reverse links. Keep the actual reference direction
from [the architecture](../ARCHITECTURE.md), including Biome's terrain
choice. Show “used in” separately from “suitable for”. An alpine habitat
tag must never change an Ecotope's placement, terrain masks or weights.
Index attached fruit and flowers independently. Link the host as a user.

**Textures.** Register `texture` as a recipe kind with its own generator,
options, base, seed and preview. Let materials refer to it by qualified
reference. Index tileability, output channels and physical repeat size in
metres from the generator contract when known. Keep generation parameters
in settings and baked resolution with the output. A texture can be found
without a consumer. Reference downloaded inputs by manifest owner and id,
resolving provider defaults through the [manifest](../stone/textures.yml).
Keep a surface tag distinct from a material binding.

## P1 · Search and facets

Index key, qualified reference, kind, group, name, aliases, scientific name,
description and facet labels. Case-fold, fold accents and split punctuation
for matching while preserving original display strings and exact reference
lookup. Match every word across fields. Rank exact identifiers first, then
names and aliases, then descriptive text. Break ties by qualified identity.
Search is an in-memory scan of precomputed records, in
`procgena_core::library`.

Offer kind, collection and group first, then relevant domain facets. OR
choices within a facet, AND across facets, and subtract exclusions. Support
explicit all-of for traits. Count distinct recipes per value after applying
text and every other facet. Hide irrelevant dimensions. Provide an unknown
filter for curation. Save canonical tokens, never display labels or indices.

## P2 · Provenance and compatibility gates

- For imported data require a collection credit keyed by source id with
  creator, URL, revision or retrieval date, terms identifier or link,
  attribution text and modifications. Scope each reference to the affected
  fields or input. Carry the union of applicable notices into exports.
  Flag unknown terms for review before redistribution. ProcThreeTree's
  [MIT notice](https://github.com/SamG-Coder/ProcThreeTree/blob/255c8568de9326f328588ce5be78ea827061c4a4/LICENSE) is distinct from the
  [Ecuador notes](https://github.com/SamG-Coder/ProcThreeTree/blob/255c8568de9326f328588ce5be78ea827061c4a4/docs/library/ecuador.md) citing Kew
  WCVP v16 under CC BY 3.0. Adopt the schema ideas without importing rows
  or photos. Preserve the [stone manifest](../stone/textures.yml) CC0 rule.
- [Document parsing](../core/crates/procgena_core/src/recipe/document.rs)
  reads `tags` and `aliases` with the other header fields and rejects
  unknown top-level fields. Reject invalid tags and missing credit
  references in the catalogue check. Tags and aliases move with their
  file when a recipe is renamed or copied. Include referenced credits in
  portable bundles.
- **Acceptance checks** should find Basalt via “blocky”, distinguish
  same-key entries in two namespaces, find a standalone tileable texture,
  and exclude pine aliases from Black spruce. Verify a tags-only edit
  updates search and counts while preserving resolved settings, seed,
  specimen identity and bake caches. A recipe without tags must still be
  found by its text. Test that saving a recipe keeps its tags and aliases.
