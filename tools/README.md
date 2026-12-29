# procgena tools

Command-line tools shared by the projects in this workspace. They are one
[uv](https://docs.astral.sh/uv/) project; uv installs Python and the
dependencies on first run. Run them from the workspace root:

```bash
uv run --project tools textures --help
```

## textures

Downloads, prepares and publishes the textures of `stone`, `tree`, `clump`,
`mushroom` and `deadwood`.
Each project lists its textures in `<project>/textures.yml`: surface sets (rock,
bark, snow…) and cards (transparent leaf or stalk images). The finished files
live in a public bucket, `gs://ze_textures/<project>/`, and are listed with
SHA-256 checksums in `<project>/assets/textures/assets_manifest.json`.

A project's `textures.yml` may give its cards their own folder, as `tree`
does: its leaf cards go into the workspace's `assets/textures/leaves/`, which
Git ignores, and `assets/textures/cards.json`, which is committed, lists them
with their download URLs and checksums for Studio and the library. They are
still published in the project's bucket folder, at `tree/leaves/`.

### Getting the textures

Most people only need the finished textures, to run the viewers, examples and
texture tests:

```bash
uv run --project tools textures download tree
```

This saves the 512 and 1k sizes in both GPU formats into
`<project>/assets/textures/`, and cards into their own folder if the project
names one. Add `--sizes 512,1k,2k` for the large size,
`--formats bc7` for one format, `--only cards` or `--only surfaces` for part
of the files, or `--images` for the JPEG/PNG images that
model export (glTF, OBJ) uses. `--dest <folder>` saves everything, cards
included, into one folder, such as a game's `assets/textures`. Files that
already match the manifest are kept. Studio downloads the cards it needs by
itself.

### Making textures

To add or change textures, edit the project's `textures.yml`, then:

| Step | Command | What it does |
|------|---------|--------------|
| 1 | `textures fetch <project> [ID…]` | Downloads each surface set's 2k source images from its website into `<project>/prior_art/textures/<id>/`, with an `info.json` holding the title, authors and licence. |
| 2 | `textures convert <project> [ID…]` | Writes the KTX2 GPU textures into `<project>/assets/textures/`, and cards into their own folder if the project names one. `--only surfaces`, `cards` or `clumps` limits the work. |
| 3 | `textures manifest <project>` | Writes `assets_manifest.json` from the KTX2 files, and `cards.json` beside the cards if the project names a folder for them, and prints the upload commands. It uploads nothing itself. |
| 4 | `textures images <project>` | Writes the JPEG/PNG export images and `images/images_manifest.json`, and prints the upload command. |

`prior_art/` is ignored by Git. Cards and hand-downloaded (`manual`) sets read
files you place there yourself; the comments in each `textures.yml` say where
each comes from.

Every surface set comes in three sizes (512, 1k and 2k pixels on the long side),
unless the project's `textures.yml` lists its own `sizes` (from 128, 256, 512,
1k and 2k; `terrain` uses 128, 512 and 1k). Every texture comes in two
formats, both with mipmaps and Zstandard compression:

- `bc7` — read directly by GPUs that support BC7, which is most desktops.
- `uastc` — Basis Universal; the loader converts it for the GPU it runs on (in
  Bevy, enable the `basis-universal` feature).

A project's `layout` decides how surface maps are stored:

- `orh` (stone, clump): `color`, `normal`, and `orh`, which packs ambient
  occlusion (red), roughness (green) and height (blue) into one image. Export
  images use `orm`: occlusion, roughness and metalness, as glTF expects.
- `roughness` (tree bark): `color`, `normal`, and `roughness` on its own.

Load colour as sRGB and every other map as linear data. Normal maps use the
OpenGL (+Y) convention.

`convert`, `images` and `average-colors` need ImageMagick 7 (`magick`);
`convert` also needs KTX-Software 4.4+ (`ktx`) and ctt-cli 0.6
(`cargo install ctt-cli --version 0.6.1 --locked`); `manifest` needs `ktx`.

### Other commands

- `textures average-colors <project>` prints each surface set's average colour
  as Rust table rows, for tables such as procgena_tree's `BARK_AVERAGE_COLORS`.
  Run it after changing bark textures and paste the output into the table.
- `textures cards <project>` writes `cards.json` from the project's committed
  `assets_manifest.json`, without reading any texture file or downloading
  anything. Use it when the manifest changed but the KTX2 files aren't at hand.
- `textures key-card INPUT PREFIX` cuts reddish stalks (such as moss
  sporophytes) out of a photo on a light background, writing a card image and
  a normal map for a `generated` card.

### Card recolouring

A card's `recolor` setting regrades its colour image to green. Each pixel's
brightness picks a colour on the `dark` → `mid` → `light` ramp. Greyish
pixels, such as twigs, keep a muted version of their own colour instead:
`twig_level` is an ImageMagick `-level` range on inverted saturation (higher
values pick only greyer pixels) and `twig_modulate` the twig colour's
`-modulate` brightness,saturation percentages.

## plant

Scripts for procgena_plant only. Run them from the workspace root; each file's
opening comment explains its options.

| Script | What it does |
|--------|--------------|
| `python tools/plant/lint.py` | Runs clippy with warnings as errors for each feature set of procgena_plant and procgena_plant_bevy, and for the web demo. |
| `python tools/plant/bench_ab.py` | Paired A/B benchmark runs of the `bench` example. |
| `python tools/plant/bench_240.py` | The 240 Hz frame-time gate, on a machine listed in `tools/plant/reference-machines.json`. |
| `uv run --project tools python tools/plant/record_walk.py` | Records the `walk` example as the README's animated film; uv supplies Pillow. |

## flora-merge

Flora's plants come from [ProcThreeTree](https://github.com/SamG-Coder/ProcThreeTree).
This tool tells you which recipes we have changed since they were last merged
with it, so that you know which ones a newer version can simply replace.

```bash
uv run --project tools flora-merge status
```

| Verdict | Meaning |
|---|---|
| `fast-forward` | We have not changed this plant. Take ProcThreeTree's version. |
| `look` | A commit names the plant, or changed code that checks for it. Read that commit first. |
| `merge` | We changed this plant. Merge it by hand. |

It lists our commits to each plant that isn't a `fast-forward`, and what each
one changed: the recipe file, the species data, or code that names the plant,
such as the table of flower shapes. Uncommitted changes count too.

Name recipes or species to see only those (`status salal "Dog Rose"`). Add
`--verdict merge` to filter, or `--json` for use in a script. Code and shaders
that every plant uses don't affect a verdict: `--shared` lists the commits that
changed them.

After you merge plants, commit, then record it:

```bash
uv run --project tools flora-merge record --version 2.31.0 --revision <commit id> mango --took-upstream
uv run --project tools flora-merge record --version 2.31.0 --revision <commit id> salal --kept "leaves and wands"
```

A plant recorded with `--kept` stays a `merge` from then on, so that a later
upgrade doesn't replace our work. Leave out the plants to record that the whole
catalogue is merged. Plants with changes of ours are then remembered as ours.

The records are in `flora/upstream.yml`. Its `rewrites` list holds commits that
touched many recipes without changing a plant, which the tool ignores. The
records name Procgena commits, so squashing or rebasing those commits breaks
them.

Run the tests from `tools/` with `uv run python -m unittest discover tests`.
