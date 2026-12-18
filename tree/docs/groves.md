# Groves and woodlands

Use an Ecotope to place trees. The [built-in Ecotopes](../../biome/crates/procgena_biome/ecotopes)
include `pine_stand` and `oak_woodland`. Each tree entry names a tree recipe
or contains inline tree options. Its key identifies the entry independently
of the tree recipe name.

For a sparser stand, save this as `assets/ecotopes/open_pines.ecotope.yml`.

```yaml
base: pine_stand
ecotope:
  layers:
    canopy:
      entries:
        young_pines:
          density: 0.025
          spacing: 1.2
          variants: 3
```

Density is a candidate count per square metre. Divide an old count per
hectare by 10,000. Spacing and radius are metres, slope limits are degrees,
and `variants` selects 1 through 32 specimens. Keep layer and entry keys
fixed when adjusting the mix. Changing a key changes its seed stream.

A file whose entries name recipes is read through a library:
`Library::read::<EcotopeRecipe>(key, text)`.
`EcotopeRecipe::from_yaml` reads only a file that gives every entry's
settings in full. Use `to_file` to save one.
[The Bevy integration](../crates/procgena_tree_bevy/README.md#plant-a-grove)
shows how to load a file through `GroveSource::Asset` or draw the built-in
recipe. A grove draws only trees, after the Ecotope has placed all its layers.

## Give single trees an entity

A game often needs a few trees as entities: those near the player get
colliders, or the one under the mouse gets selected. Spawn a `PromotedTree`
naming the grove and the address of the tree's spot, with whatever the tree needs:

```rust
use bevy::prelude::*;
use procgena_tree_bevy::{PromotedTree, GroveTrees};

#[derive(Component)]
struct Collider;

/// Gives every tree within 10 m of the camera a collider.
fn promote_nearby(
    mut commands: Commands,
    trees: GroveTrees,
    camera: Single<&GlobalTransform, With<Camera3d>>,
    promoted: Query<&PromotedTree>,
) {
    for (grove, tree) in trees.within(camera.translation(), 10.0) {
        let promotion = PromotedTree::new(grove, tree.address);
        if !promoted.iter().any(|p| *p == promotion) {
            commands.spawn((promotion, Collider));
        }
    }
}
```

- The entity becomes an ordinary tree with a `TreeParams`, a child of the
  grove standing where the grove drew the tree. It is drawn with the same
  meshes, materials, detail levels and wind, and the grove stops drawing its
  own copy, so nothing visibly changes.
- Despawn the entity to give the tree back. Removing only `PromotedTree`
  removes the tree but keeps the entity and your components.
- The entity follows the grove: if an edit leaves no tree on its spot, it is
  despawned; if the spot's tree changes, so does the entity's.
- `GroveTrees::within` finds trees whose base is near a point, and
  `GroveTrees::ray_cast` finds the tree a ray hits first, tested against
  the triangles of its nearest detail level. Use it with
  `Camera::viewport_to_world` to pick trees with the mouse.
- `GroveVariant::specimen` gives a variant's tree as a tagged
  `Specimen`, to build colliders from.

The `grove_promote` example shows both: `--mode distance` promotes the
trees near the camera, and `--mode click` the tree you click.

## Far trees as impostors

When a tree is small on screen, it is drawn as an impostor: one flat quad
per tree showing a picture of the tree, baked from its game-level mesh in
8 × 8 directions covering viewers from straight above down to 45° below,
and lit by the scene. This applies to groves and to single trees alike,
and makes large groves several times cheaper to draw. Where the switch
happens is the shared drawing chain's (size on screen, moved by the quality
level), not the tree's. Change how impostors are baked, or turn them off,
with `TreePlugin::impostor`:

```rust
use bevy::prelude::*;
use procgena_tree_bevy::TreePlugin;

App::new().add_plugins(TreePlugin {
    impostor: None, // draw each tree's lower mesh until it is culled
    ..default()
});
```

Each distinct tree is baked once, the first time it is generated, which takes
a few frames; until then its lower mesh is drawn until the tree is culled.
Impostors cast no shadows and don't sway in the wind.

Baked impostors are kept in memory. To keep them between runs, add
`procgena_impostor::ImpostorPlugin` yourself, before `TreePlugin`, with a
`cache_dir`. To ship them with a game, fill a folder with
`cargo run -p procgena_tree_bevy --example bake_impostors -- --out <dir> --compress <shipped>`
and point `shipped_dir` at `<shipped>`. `--compress` writes the impostors
compressed (BC7 in KTX2 files, with mip levels), which take a quarter of the
GPU memory and look smoother far away; every desktop GPU can draw them.

While impostors bake, the app has extra 3D cameras, marked
`ImpostorBakeCamera`. Leave them out of queries for your own camera:
`Single<&Transform, (With<Camera3d>, Without<ImpostorBakeCamera>)>`.

## Prepare a grove behind a loading screen

`PrepareGrove` generates every tree a Ecotope can use, and bakes their
impostors, without placing any. `GrovePreparing` on its entity shows
the progress, and `GroveReady` is triggered on it when everything is
ready. A `GroveParams` with the same Ecotope then appears within a few
frames.

```rust
use bevy::prelude::*;
use procgena_biome::EcotopeRecipe;
use procgena_tree_bevy::{
    PrepareGrove, GroveFinished, GroveParams, GroveReady,
};

fn start_loading(mut commands: Commands) {
    commands
        .spawn(PrepareGrove::recipe(EcotopeRecipe::pine_stand()))
        .observe(|ready: On<GroveReady>, mut commands: Commands| {
            let preparer = ready.entity;
            let stand = EcotopeRecipe::pine_stand();
            commands
                .spawn(GroveParams::recipe(stand, Vec2::splat(200.0)))
                // The grove holds its own trees once it is built.
                .observe(move |_: On<GroveFinished>, mut commands: Commands| {
                    commands.entity(preparer).despawn();
                });
        });
}
```

Keep the `PrepareGrove` entity until the grove has finished building,
or its trees may be freed and generated again. `grove_variants` lists
the trees of a Ecotope, for loading code of your own. See
`cargo run -p procgena_tree_bevy --example grove_loading`.
