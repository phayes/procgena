# procgena_tree

> **Deprecated.** `procgena_tree` and `procgena_tree_bevy` are kept working
> but no longer developed. Use Flora instead: `procgena_flora` for tree
> recipes, and `procgena_flora_bevy` to draw them. Ecotopes place Flora's
> trees, not this crate's.

Generate procedural trees in Rust, from small bushes to branching oaks and pines.
A port of [ez-tree](https://github.com/dgreenheck/ez-tree), `procgena_tree` produces
branch and leaf meshes, repeatable shapes from a seed, and simpler meshes for
distant trees. Your application supplies the renderer.

## Generate a tree

Start with a built-in recipe. The built-in recipes are files in procgena's
assets folder; a recipe library reads them, along with the fruit and flower
recipes some trees name:

```rust
use procgena_core::library::{Library, assets_dir};
use procgena_tree::procgena_fruit::{FlowerRecipe, FruitRecipe};
use procgena_tree::{Tree, TreeRecipe};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut library = Library::new();
    library
        .register::<TreeRecipe>()
        .register::<FruitRecipe>()
        .register::<FlowerRecipe>();
    library.load_assets(&assets_dir())?;

    let recipe = library.resolve::<TreeRecipe>("oak_small")?;
    let tree = Tree::from_recipe(&recipe)?;
    let mesh = tree.mesh();

    println!("{} triangles", tree.triangle_count());
    println!("{} bark vertices", mesh.branches.positions.len());
    println!("{} leaf vertices", mesh.leaves.positions.len());
    Ok(())
}
```

`mesh.branches` and `mesh.leaves` contain positions, normals, texture coordinates,
and triangle indices. Upload these buffers to your renderer and give each mesh
its own material. Recipes include ash, aspen, oak, pine, bushes, a tree trained
along a trellis, a cedar, and flowering and fruiting trees such as apple and
flowering dogwood. `library.entries("tree")` lists them all, and
`library.resolve` finds one by its key, such as `"oak_small"`.

## Customize the shape

Edit a recipe's options, then generate a new tree. The same options and seed
produce the same shape; change the seed for another variation.

```rust
use procgena_core::library::{Library, assets_dir};
use procgena_tree::{Tree, TreeRecipe};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut library = Library::new();
    library.register::<TreeRecipe>();
    library.load_assets(&assets_dir())?;

    let mut options = library.resolve::<TreeRecipe>("oak_small")?.tree.clone();
    options.default_seed = 42;
    options.branch.length[0] = 1.2; // Trunk length, in metres.
    options.leaves.size = 0.15;

    let tree = Tree::new(options)?;
    println!("{} triangles", tree.triangle_count());
    Ok(())
}
```

Branch settings use index `0` for the trunk and indices `1` through `3` for
successive branch levels. You can also start with `TreeOptions::default()`.
`Tree::new` checks branch depth and section counts; it does not validate every
numeric setting, so use sensible dimensions and counts.

## Load and save recipe files

Recipes are saved as `.tree.yml` files. A file names a built-in recipe as its
`base` and gives only the settings that differ, in snake case. Settings under
the `tree` key merge into the base's, so nested settings may be partial; lists
replace the base's list whole. Lengths are in metres. Settings a file doesn't
know are errors. Read the file through a recipe library, which finds its base
and the fruit and flower recipes it names:

```rust
use procgena_core::library::{Library, assets_dir};
use procgena_tree::procgena_fruit::{FlowerRecipe, FruitRecipe};
use procgena_tree::{Tree, TreeRecipe};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut library = Library::new();
    library
        .register::<TreeRecipe>()
        .register::<FruitRecipe>()
        .register::<FlowerRecipe>();
    library.load_assets(&assets_dir())?;

    let recipe = library.read::<TreeRecipe>(
        "tall_oak",
        "base: oak_small\n\
         name: Tall oak\n\
         tree:\n  \
           default_seed: 42\n  \
           branch:\n    \
             length: { \"0\": 1.2 }\n",
    )?;
    let tree = Tree::from_recipe(&recipe)?;

    // Write it back, as only what differs from the base.
    let oak = library.resolve::<TreeRecipe>("oak_small")?;
    let text = recipe.to_yaml(Some(&oak));
    assert_eq!(library.read::<TreeRecipe>("tall_oak", &text)?, recipe);
    assert_eq!(tree.options(), &recipe.tree);
    Ok(())
}
```

The key, here `tall_oak`, is the file's name without `.tree.yml`. Every
built-in recipe is a file in the assets folder's `recipes/tree/` to copy
from. Deserializing `TreeOptions` directly with serde requires every field.

A tree's fruit and flowers name their clusters by recipe: under `fruit`,
`fruit: apple` names a `procgena_fruit` fruit recipe, and under `flowers`,
`fruit: dogwood_bloom` names a flower recipe. Each takes only its own kind,
so a flower recipe under `fruit` is refused. A map of cluster settings with
a `base` recipe changes only what differs. The library looks the recipe up,
and the tree writes its name back when saved.

## Create simpler meshes

A tree has two meshes. `Tree::mesh` is its game level: the tree's real
shape, set by `TreeOptions::game_level`, which colliders, picking and impostor
bakes use. `Tree::lower_mesh` is a coarser mesh derived from it, drawn only
when the tree is small on screen; beyond that, a renderer draws an impostor
(see `procgena_tree_bevy`).

```rust
use procgena_core::library::{Library, assets_dir};
use procgena_tree::{Tree, TreeRecipe};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut library = Library::new();
    library.register::<TreeRecipe>();
    library.load_assets(&assets_dir())?;

    let recipe = library.resolve::<TreeRecipe>("ash_small")?;
    let tree = Tree::from_recipe(&recipe)?;
    println!("Game level: {} triangles", tree.triangle_count());
    println!("Lower mesh: {} triangles", tree.lower_mesh().triangle_count());
    Ok(())
}
```

`Tree::lod` gives both details. To build any other detail, pass a `LodDetail`
to `Tree::mesh_with_detail`.

Only closed meshes (`LodDetail::closed`) are outward-facing solids suitable
for physics, collision and volumes; the lower mesh's bark is open and
simplified, so build colliders from the game level.
If you only need branch shapes and leaf placements, use `Skeleton::generate`
without building a mesh.

## Export a model

Optional Cargo features enable file export:

- `export-obj`: Wavefront OBJ geometry and MTL materials.
- `export-gltf`: glTF (`.gltf` and `.bin`) or a single binary `.glb` file.

With `export-gltf` enabled, save a tree as GLB:

```no_run
use procgena_core::library::{Library, assets_dir};
use procgena_tree::{Tree, TreeRecipe};
use procgena_tree::export::gltf::{GltfOptions, to_glb};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut library = Library::new();
    library.register::<TreeRecipe>();
    library.load_assets(&assets_dir())?;

    let recipe = library.resolve::<TreeRecipe>("pine_small")?;
    let tree = Tree::from_recipe(&recipe)?;
    let bytes = to_glb(
        std::slice::from_ref(tree.mesh()),
        tree.options(),
        &GltfOptions::default(),
    )?;
    std::fs::write("pine.glb", bytes)?;
    Ok(())
}
```

Exporters return file contents for you to save. By default, exports use material
colours without images; leaves appear as rectangles without a texture supplying
their outline. Use `GltfOptions::textures` to reference or embed PNG/JPEG images.
An optional rig prepares a model for bending animation, but does not add animation
clips. Exported LOD meshes require the receiving tool to choose which to display.

To export every recipe as OBJ and GLB from this repository:

```sh
cargo run -p procgena_tree --example export --features export-obj,export-gltf
```

Files are written to `target/procgena_tree_export` by default. The example accepts an
output directory and an optional source texture directory as positional arguments.

## Materials and animation

`BarkMaterial` and `LeafMaterial` describe the appearance settings for a renderer.
Studio and Bevy generate [texture recipes](../texture/README.md) from the selected IDs.

For standalone image export, the optional `assets/textures/` directory holds KTX2 textures, which are not
included in the crate. Download them with `uv run --project tools textures download tree`, which
fetches every leaf card, into the workspace's `assets/textures/leaves/`, and the 512 and 1k bark sizes (add `--sizes 512,1k,2k` for
2k bark). Every texture comes in two formats:

- BC7 for GPUs that support BC7 compression, including most desktop GPUs.
- UASTC for a Basis Universal loader to transcode to a supported GPU format.

`bark_texture_path` and `leaf_texture_path` give each file's path inside that
directory, such as `bark/sakura_bark-1k-color-bc7.ktx2`. The options' `bark.kind`
and `leaves.kind` select the texture names; bark comes in three sizes.
`LEAF_KINDS` lists 26 leaf textures: four single leaves from ez-tree, and 22
leafy branch tips from Nobiax's CC0 packs, which also have normal maps
(`leaf_has_normal_map`). Two of these, `cedar` and `maple`, are recoloured
arborvitae and field maple branches in a bright green that recipes can darken
or shift with a leaf tint. Every leaf kind also has a 256 × 256 clump image
(`LeafMap::Clump`), showing several leaves on one flat card. Use it with fewer,
larger cards for distant trees. For bark without texture images, multiply the
linear RGB colour from `bark_average_color` by the bark tint to approximate
the textured colour. `assets/textures/assets_manifest.json` lists every
file with its download address. Load colour images as sRGB and normal/roughness maps as linear data. Normal maps use the OpenGL/glTF convention; leaf alpha is straight,
not premultiplied. Keep the metallic factor at zero if using the roughness image
as a combined metallic-roughness texture.

Normal maps add lighting detail without extra geometry. Supply the directions
in `MeshBuffers::tangents` from the corresponding bark or leaf mesh to orient
that detail. For bark, keep the default `BarkUvMode::Continuous`.
`BarkUvMode::Mirrored` matches the JavaScript ez-tree generator's texture layout
but reverses normal-map lighting detail on every other branch section, so
Bevy and glTF export omit bark normal maps in that mode.

For GPU wind, pass `MeshBuffers::wind` and `WindParams` to the `WIND_WESL` shader
module and add its `wind_offset` to vertex positions. For joint-based animation,
create joints with `Tree::rig` and vertex weights with `Rig::skin`.
`BranchGrouping::parts` and `TreeMesh::part` let you extract separate tree parts.
`TrellisOptions::wires` and `TrellisMaterial` describe the optional support wires.

## Bevy integration

The workspace also includes `procgena_tree_bevy`. Add its `TreePlugin` after Bevy's
default plugins and spawn a `TreeParams` component to generate and display trees.
It handles background generation, materials, wind, and mesh detail switching.
It draws single trees only: to spread many trees over the ground, use Flora's
trees in an Ecotope (`procgena_biome`).
See that crate's documentation for setup and texture paths.
