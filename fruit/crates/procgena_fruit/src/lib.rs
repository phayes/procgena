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
//! The built-in recipes are files in procgena's assets folder; read them
//! through a recipe library:
//!
//! ```
//! use procgena_core::library::{Library, assets_dir};
//! use procgena_fruit::{Fruit, FruitRecipe};
//!
//! let mut library = Library::new();
//! library.register::<FruitRecipe>();
//! library.load_assets(&assets_dir())?;
//! let recipe = library.resolve::<FruitRecipe>("pussy_willow_catkin")?;
//! let catkins = Fruit::from_recipe(&recipe)?;
//! let meshes = catkins.meshes();
//! println!("game level: {} triangles", meshes.game.triangle_count());
//! println!("lower mesh: {} triangles", meshes.lower.triangle_count());
//! # Ok::<(), Box<dyn std::error::Error>>(())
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
//! A `.fruit.yml` file can name another recipe as its `base` and give only
//! the settings that differ. Read it through a library, which finds the
//! base:
//!
//! ```
//! use procgena_core::library::{Library, assets_dir};
//! use procgena_fruit::FruitRecipe;
//!
//! let mut library = Library::new();
//! library.register::<FruitRecipe>();
//! library.load_assets(&assets_dir())?;
//! let recipe = library.read::<FruitRecipe>(
//!     "green_apple",
//!     "base: apple\nfruit:\n  item:\n    kind: fruit\n    color: 0x8fc040\n",
//! )?;
//! let apple = library.resolve::<FruitRecipe>("apple")?;
//! assert_eq!(recipe.fruit.size, apple.fruit.size);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! ## Produce
//!
//! [`ProduceOptions`] describes a different asset: one piece of fruit or a
//! vegetable on its own, whole or cut open, resting on a table. Its recipes
//! are `.produce.yml` files, read as [`ProduceRecipe`]. This crate holds the
//! settings; the `procgena_gpu` crate builds the mesh and paints the maps.
//!
//! ```
//! use procgena_core::library::{Library, assets_dir};
//! use procgena_fruit::{CutKind, ProduceRecipe};
//!
//! let mut library = Library::new();
//! library.register::<ProduceRecipe>();
//! library.load_assets(&assets_dir())?;
//! let recipe = library.resolve::<ProduceRecipe>("avocado_fruit")?;
//! let mut half = recipe.produce.clone();
//! half.cut.kind = CutKind::Half;
//! half.validate()?;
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
mod produce;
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
pub use produce::{
    CutKind, PRODUCE_KIND, PRODUCE_META, PRODUCE_NOTICE, ProduceCondition, ProduceCut,
    ProduceDetail, ProduceForm, ProduceOptions, ProduceRecipe, ProduceShape,
};
pub use recipes::{FlowerRecipe, FruitRecipe};

/// The text of `fruit.meta.yml`: each fruit setting's label, description,
/// range and conditions, for tools that edit fruit recipes. Read it with
/// [`KindMeta::parse`](procgena_core::meta::KindMeta::parse).
pub const FRUIT_META: &str = include_str!("fruit.meta.yml");

/// The text of `flower.meta.yml`: each flower setting's label,
/// description, range and conditions, for tools that edit flower recipes.
/// Read it with [`KindMeta::parse`](procgena_core::meta::KindMeta::parse).
pub const FLOWER_META: &str = include_str!("flower.meta.yml");
pub use procgena_core::recipe::RecipeFileError;
pub use skeleton::{ClusterItem, ClusterStalk, FruitSkeleton, ItemVariation};
