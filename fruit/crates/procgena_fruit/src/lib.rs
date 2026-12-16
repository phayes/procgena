//! # procgena_fruit
//!
//! Procedural fruit and flower clusters: an apple on its stalk, a dogwood
//! bloom, a spray of willow catkins. A cluster is an *attached asset*: a
//! host asset, such as a tree from
//! `procgena_tree`, grows copies of it on itself. The host decides where
//! each copy grows; this crate decides what a cluster is.
//!
//! Describe a cluster with [`FruitOptions`], or start from a
//! [`FruitRecipe`], then grow a [`Fruit`]. Each cluster is built in its own
//! frame, starting at the origin where it attaches and facing local +Y, so
//! one cluster can be drawn at many places on its host.
//!
//! ```
//! use procgena_fruit::{Fruit, FruitRecipe};
//!
//! let catkins = Fruit::from_recipe(FruitRecipe::pussy_willow_catkin())?;
//! let meshes = catkins.meshes();
//! println!("game level: {} triangles", meshes.game.triangle_count());
//! println!("lower mesh: {} triangles", meshes.lower.triangle_count());
//! # Ok::<(), procgena_fruit::OptionsError>(())
//! ```
//!
//! ## Drawing
//!
//! A cluster's [`game_level`](FruitOptions::game_level) is its real
//! geometry. Like every asset, it is drawn through the shared chain of
//! `procgena_core::chain`: the game-level mesh, a coarser mesh derived from
//! it, then a baked impostor, switching by the cluster's size on screen. A
//! cluster on a host has no cull of its own: it is drawn until the host's
//! impostor, which already shows it, takes over.
//!
//! ## Pools and slots
//!
//! Every cluster grown from one set of settings belongs to one pool
//! ([`FruitOptions::pool_id`]). A pool holds a small number of distinct
//! specimens, its slots, and every copy draws one of them, chosen with
//! [`procgena_core::choose_slot`]. [`Variation`] makes the specimens of a pool differ in
//! ripeness, colour and shape, so even single-fruit clusters vary.
//!
//! ## Recipe files
//!
//! A `.fruit.yml` file names a built-in recipe as its `base` and gives only
//! the settings that differ:
//!
//! ```
//! use procgena_fruit::FruitRecipe;
//!
//! let recipe = FruitRecipe::from_yaml(
//!     "green_apple",
//!     "base: apple\nfruit:\n  item:\n    kind: fruit\n    color: 0x8fc040\n",
//! )?;
//! assert_eq!(recipe.fruit.size, FruitRecipe::apple().fruit.size);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! ## Export
//!
//! With the `export-obj` and `export-gltf` features, [`export`] writes one
//! cluster as an OBJ or glTF file.

mod content_hash;
#[cfg(any(feature = "export-obj", feature = "export-gltf"))]
pub mod export;
mod fruit;
pub mod gpu;
mod material;
mod mesh;
mod options;
mod recipes;
mod skeleton;
mod specimen;

pub use content_hash::FRUIT_KIND;
pub use fruit::{Fruit, FruitPart, ITEM_PART, STALK_PART};
pub use material::FruitMaterial;
pub use mesh::{ClusterDetail, FruitMesh, ItemDetail};
pub use options::{
    ClusterKind, ClusterShape, Facing, FlowerShape, FruitOptions, FruitShape, ItemShape,
    OptionsError, Variation,
};
pub use recipes::{FlowerRecipe, FruitRecipe, cluster_recipes};

/// The text of `fruit.meta.yml`: each fruit setting's label, description,
/// range and conditions, for tools that edit fruit recipes. Read it with
/// [`KindMeta::parse`](procgena_core::meta::KindMeta::parse).
pub const FRUIT_META: &str = include_str!("../recipes/fruit.meta.yml");

/// The text of `flower.meta.yml`: each flower setting's label,
/// description, range and conditions, for tools that edit flower recipes.
/// Read it with [`KindMeta::parse`](procgena_core::meta::KindMeta::parse).
pub const FLOWER_META: &str = include_str!("../recipes/flower.meta.yml");
pub use procgena_core::recipe::RecipeFileError;
pub use skeleton::{ClusterItem, ClusterStalk, FruitSkeleton, ItemVariation};
