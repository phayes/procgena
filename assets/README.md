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

## `derived/`

Previews, impostors and other files made from the recipes go in `derived/`.
You can delete it at any time: everything in it is made again when needed.
