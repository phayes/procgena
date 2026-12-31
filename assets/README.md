# Built-in assets

This folder holds procgena's built-in assets: the recipes, textures and
licences that ship with it. Code finds it with
`procgena_core::library::assets_dir()`; set `PROCGENA_ASSETS` to use another
folder instead.

```
assets/
  procgena.yml                          # id: builtin, format: 1
  LICENSES/                             # notices for what is here
  recipes/<kind>/<key>.<kind>.yml       # one file per built-in recipe
  textures/
    cards.json                          # every card, its URL and checksum
    leaves/<kind>-<map>-<format>.ktx2   # downloaded, not committed
  derived/                              # generated, not committed
```

The layout is the same as a Studio project's, but `procgena.yml` must keep
the id `builtin`, which no project may take.

## Adding a built-in recipe

Write the recipe file as `recipes/<kind>/<key>.<kind>.yml`, where `<kind>` is
the kind of recipe, such as `flora`, and `<key>` is its key: lower case,
digits and underscores, starting with a letter. The file's folder and its
name must agree on the kind. Other files in `recipes/` are reported as
problems and skipped. If the recipe comes from someone else's work, add its
notice to `LICENSES/`.

## Cards

`textures/cards.json` lists the leaf cards: transparent images of leaves and
branch tips for trees that are drawn with leaf cards. The images are downloaded into
`textures/leaves/` rather than committed. Studio downloads each card it
draws and checks it against its checksum; for the Bevy viewers, run
`uv run --project tools textures download tree --only cards`. The
`textures` tool writes `cards.json` (see `tools/README.md`).

## `derived/`

Previews, impostors and other files made from the recipes go in `derived/`.
You can delete it at any time: everything in it is made again when needed.

Each file is named `<folder>/<name>.<key>.<ext>`, where the key is a hash of
everything the file was made from (see `procgena_core::derived`), so an edit
to a recipe or a shader makes a new file that replaces the old one. Baked
impostors, which the Bevy viewers save in `derived/impostors/`, are named by
their impostor key instead. From the workspace root:

```bash
cargo run -p procgena -- assets build   # make what is missing
cargo run -p procgena -- assets check   # list what is missing or unused
cargo run -p procgena -- assets prune   # delete what is unused
```

These leave `derived/impostors/`, `derived/textures/` and `derived/models/`
alone. Studio saves specimen models and their lighting densities in
`derived/models/` and evicts the least recently used files above 30 GB.
Generated textures are saved in `derived/textures/` by the Bevy asset
crates the first time they paint a built-in texture, as one BC7 KTX2 file
per map named `<key>-<size>-<orm|orh>`, and read back from there
afterwards; a project's textures are painted every time. Impostors are
made by the Bevy asset crates too: the viewers save what they bake there,
and

```bash
cargo run -p procgena_biome_bevy --example bake_impostors -- [--recipe <kind>/<key>]... [--prune]
```

bakes the impostor of every built-in stone, dead wood and mushroom recipe
(or only those named) at the recipe's own seed. An impostor belongs to a
recipe and a seed, so copies placed in a World, which grow from other
seeds, bake their own when first drawn. With `--prune` it then deletes the
other impostors in the folder, including ones the viewers baked for their
own scenes; they bake them again when next run.
