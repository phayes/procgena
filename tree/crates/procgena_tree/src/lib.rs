//! # procgena_tree
//!
//! **Deprecated.** This crate and `procgena_tree_bevy` are kept working but
//! no longer developed. Use Flora instead: `procgena_flora` for tree
//! recipes, and `procgena_flora_bevy` to draw them.
//!
//! Generate procedural trees in Rust, from small bushes to branching oaks and pines.
//! Based on [ez-tree](https://github.com/dgreenheck/ez-tree), `procgena_tree` produces
//! branch and leaf meshes, repeatable shapes from a seed, and simpler meshes for
//! distant trees. Your application supplies the renderer. It uses ez-tree's
//! settings and growth rules but its own random numbers, so a seed grows a
//! different tree here than in ez-tree.
//!
//! ## Generate a tree
//!
//! Start with a built-in recipe. The built-in recipes are files in
//! procgena's assets folder; a recipe library reads them, along with the
//! fruit and flower recipes some trees name:
//!
//! ```rust
//! use procgena_core::library::{Library, assets_dir};
//! use procgena_tree::procgena_fruit::{FlowerRecipe, FruitRecipe};
//! use procgena_tree::{Tree, TreeRecipe};
//!
//! let mut library = Library::new();
//! library
//!     .register::<TreeRecipe>()
//!     .register::<FruitRecipe>()
//!     .register::<FlowerRecipe>();
//! library.load_assets(&assets_dir())?;
//!
//! let recipe = library.resolve::<TreeRecipe>("oak_small")?;
//! let tree = Tree::from_recipe(&recipe)?;
//! let mesh = tree.mesh();
//!
//! println!("{} triangles", tree.triangle_count());
//! println!("{} bark vertices", mesh.branches.positions.len());
//! println!("{} leaf vertices", mesh.leaves.positions.len());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! `mesh.branches` and `mesh.leaves` contain positions, normals, texture coordinates,
//! and triangle indices. Upload these buffers to your renderer and give each mesh
//! its own material. Recipes include ash, aspen, oak, pine, bushes, a tree trained
//! along a trellis, and flowering and fruiting trees such as apple and flowering
//! dogwood. `library.entries("tree")` lists them all.
//!
//! ## Customize the shape
//!
//! Edit a recipe's options, then generate a new tree. The same options and seed
//! produce the same shape; change the seed for another variation.
//!
//! ```rust
//! use procgena_core::library::{Library, assets_dir};
//! use procgena_tree::{Tree, TreeRecipe};
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let mut library = Library::new();
//!     library.register::<TreeRecipe>();
//!     library.load_assets(&assets_dir())?;
//!
//!     let mut options = library.resolve::<TreeRecipe>("oak_small")?.tree.clone();
//!     options.default_seed = 42;
//!     options.branch.length[0] = 1.2; // Trunk length, in metres.
//!     options.leaves.size = 0.15;
//!
//!     let tree = Tree::new(options)?;
//!     println!("{} triangles", tree.triangle_count());
//!     Ok(())
//! }
//! ```
//!
//! Branch settings use index `0` for the trunk and indices `1` through `3` for
//! successive branch levels. You can also start with `TreeOptions::default()`.
//! `Tree::new` checks branch depth and section counts; it does not validate every
//! numeric setting, so use sensible dimensions and counts.
//!
//! ## Load and save recipe files
//!
//! A `.tree.yml` file names a built-in recipe as its `base` and gives only the
//! settings that differ, using ez-tree's settings in snake case. Lengths are in
//! metres. Settings under the `tree` key merge into the base's, so nested
//! settings may be partial; lists replace the base's list whole. Read the
//! file through a recipe library, which finds its base and the fruit and
//! flower recipes it names:
//!
//! ```rust
//! use procgena_core::library::{Library, assets_dir};
//! use procgena_tree::procgena_fruit::{FlowerRecipe, FruitRecipe};
//! use procgena_tree::{Tree, TreeRecipe};
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let mut library = Library::new();
//!     library
//!         .register::<TreeRecipe>()
//!         .register::<FruitRecipe>()
//!         .register::<FlowerRecipe>();
//!     library.load_assets(&assets_dir())?;
//!
//!     let recipe = library.read::<TreeRecipe>(
//!         "tall_oak",
//!         "base: oak_small\n\
//!          name: Tall oak\n\
//!          tree:\n  \
//!            default_seed: 42\n  \
//!            branch:\n    \
//!              length: { \"0\": 1.2 }\n",
//!     )?;
//!     let tree = Tree::from_recipe(&recipe)?;
//!
//!     // Write it back, as only what differs from the base.
//!     let oak = library.resolve::<TreeRecipe>("oak_small")?;
//!     let text = recipe.to_yaml(Some(&oak));
//!     assert_eq!(library.read::<TreeRecipe>("tall_oak", &text)?, recipe);
//!     assert_eq!(tree.options(), &recipe.tree);
//!     Ok(())
//! }
//! ```
//!
//! A tree's fruit and flowers name their clusters by recipe: under `fruit`,
//! `fruit: apple` names a fruit recipe, and under `flowers`,
//! `fruit: dogwood_bloom` names a flower recipe; a recipe of the other kind
//! is refused. The assets folder's `recipes/tree` folder holds every
//! built-in recipe as a file to copy from. Deserializing `TreeOptions`
//! directly with serde requires every field.
//!
//! ## Create simpler meshes
//!
//! A tree's `game_level` is its real geometry: the mesh detail it is drawn at
//! up close, and the shape the rest of a game uses. Full detail is the
//! default. A coarser lower mesh, derived from it, is drawn when the tree is
//! small on screen, and an impostor after that; `procgena_tree_bevy` switches
//! between them by the tree's size on screen.
//!
//! ```rust
//! use procgena_core::library::{Library, assets_dir};
//! use procgena_tree::{Tree, TreeRecipe};
//!
//! let mut library = Library::new();
//! library.register::<TreeRecipe>();
//! library.load_assets(&assets_dir())?;
//!
//! let recipe = library.resolve::<TreeRecipe>("ash_small")?;
//! let tree = Tree::from_recipe(&recipe)?;
//! println!("Game level: {} triangles", tree.triangle_count());
//! println!("Lower mesh: {} triangles", tree.lower_mesh().triangle_count());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! To choose your own mesh detail, pass a `LodDetail` to
//! `Tree::mesh_with_detail`.
//!
//! The game level's trunk and branches are closed, outward-facing solids
//! (`LodDetail::closed`), suitable for physics, collision and volumes. The
//! lower mesh is for drawing small-on-screen trees only: its bark is open and
//! simplified, so don't build colliders or volumes from it.
//!
//! If you only need branch shapes and leaf placements, use `Skeleton::generate`
//! without building a mesh.
//!
//! ## Export a model
//!
//! Optional Cargo features enable file export:
//!
//! - `export-obj`: Wavefront OBJ geometry and MTL materials.
//! - `export-gltf`: glTF (`.gltf` and `.bin`) or a single binary `.glb` file.
//!
//! With `export-gltf` enabled, save a tree as GLB:
//!
//! ```no_run
//! # #[cfg(feature = "export-gltf")]
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! use procgena_core::library::{Library, assets_dir};
//! use procgena_tree::{Tree, TreeRecipe};
//! use procgena_tree::export::gltf::{GltfOptions, to_glb};
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let mut library = Library::new();
//!     library.register::<TreeRecipe>();
//!     library.load_assets(&assets_dir())?;
//!
//!     let recipe = library.resolve::<TreeRecipe>("pine_small")?;
//!     let tree = Tree::from_recipe(&recipe)?;
//!     let bytes = to_glb(
//!         std::slice::from_ref(tree.mesh()),
//!         tree.options(),
//!         &GltfOptions::default(),
//!     )?;
//!     std::fs::write("pine.glb", bytes)?;
//!     Ok(())
//! }
//! # main()
//! # }
//! # #[cfg(not(feature = "export-gltf"))]
//! # fn main() {}
//! ```
//!
//! Exporters return file contents for you to save. By default, exports use material
//! colours without images; leaves appear as rectangles without a texture supplying
//! their outline. Use `GltfOptions::textures` to reference or embed PNG/JPEG images.
//! An optional rig prepares a model for bending animation, but does not add animation
//! clips. Exported LOD meshes require the receiving tool to choose which to display.
//!
//! To export every recipe as OBJ and GLB from this repository:
//!
//! ```sh
//! cargo run -p procgena_tree --example export --features export-obj,export-gltf
//! ```
//!
//! Files are written to `target/procgena_tree_export` by default. The example accepts an
//! output directory and an optional source texture directory as positional arguments.
//!
//! ## Materials and animation
//!
//! [`BarkMaterial`] and [`LeafMaterial`] describe appearance settings for a renderer.
//! Texture images are not bundled with the crate. From the workspace root, run
//! `uv run --project tools textures download tree` to save ready-made KTX2
//! textures: bark in `tree/assets/textures/` and leaf cards in the workspace's
//! `assets/textures/leaves/`. The command downloads all leaf textures and the 512 and 1k bark sizes by default;
//! add `--sizes 512,1k,2k` to include 2k bark. Each image comes in two formats:
//!
//! - BC7 for GPUs that support it, including most desktop GPUs.
//! - UASTC for loaders that convert Basis Universal textures to a supported GPU format.
//!
//! Set `bark.kind` and `leaves.kind` to names from [`BARK_KINDS`] and [`LEAF_KINDS`].
//! [`bark_texture_path`] and [`leaf_texture_path`] give paths inside the texture folder,
//! such as `bark/sakura_bark-1k-color-bc7.ktx2` or `leaves/white_oak-normal-bc7.ktx2`.
//! Bark has three sizes; leaves have one size per kind. [`leaf_has_normal_map`] tells
//! you whether a leaf kind includes a normal map, which adds lighting detail without
//! extra geometry. `assets/textures/assets_manifest.json` lists the downloadable files.
//!
//! Load colour images as sRGB, and normal and roughness maps as linear data without
//! colour conversion. Normal maps use the OpenGL (+Y) convention. Leaf colour images
//! include straight alpha: transparency is stored separately from the RGB colours.
//! Keep the metallic factor at zero when using a roughness image as a combined
//! metallic-roughness texture.
//!
//! Normal maps add lighting detail without extra geometry. Supply the directions
//! in [`MeshBuffers::tangents`] from the corresponding bark or leaf mesh to orient
//! that detail. For bark, keep the default [`BarkUvMode::Continuous`].
//! [`BarkUvMode::Mirrored`] matches the JavaScript ez-tree generator's texture layout
//! but reverses normal-map lighting detail on every other branch section, so
//! Bevy and glTF export omit bark normal maps in that mode.
//!
//! For GPU wind, pass `MeshBuffers::wind` and `WindParams` to the `WIND_WESL` shader
//! module and add its `wind_offset` to vertex positions. For joint-based animation,
//! create joints with `Tree::rig` and vertex weights with `Rig::skin`.
//! `BranchGrouping::parts` and `TreeMesh::part` let you extract separate tree parts.
//! `TrellisOptions::wires` and `TrellisMaterial` describe the optional support wires.
//!
//! Ecotopes in `procgena_biome` place Flora's trees, not this crate's.
//!
//! ## Bevy integration
//!
//! The workspace also includes `procgena_tree_bevy`. Add its `TreePlugin` after Bevy's
//! default plugins and spawn a `TreeParams` component to generate and display trees.
//! It handles background generation, materials, wind, and mesh detail switching.
//! See that crate's documentation for setup and texture paths.

mod attached;
mod cluster;
mod compose;
mod content_hash;
#[cfg(any(feature = "export-obj", feature = "export-gltf"))]
pub mod export;
mod jiggle;
mod material;
mod mesh;
mod meta;
mod options;
mod part;
mod recipes;
mod rig;
mod skeleton;
mod specimen;
#[cfg(test)]
mod test_library;
mod tree;
mod trellis;
mod units;
mod wind;

pub use attached::{AttachedFruit, ClusterPlacement, DEFAULT_FRUIT_SLOTS, FruitSource};
pub use cluster::{ClusterPart, SkeletonCluster};
pub use compose::{ClusterLink, ClusterRow, FLOWER_PART, FRUIT_PART};
pub use content_hash::{TREE_KIND, TreeCacheKey};
pub use material::{
    BARK_KINDS, BarkMap, BarkMaterial, LEAF_KINDS, LeafMap, LeafMaterial, TextureCompression,
    TextureSize, TrellisMaterial, bark_average_color, bark_texture_path, leaf_has_normal_map,
    leaf_texture_path,
};
pub use mesh::{BranchSpan, ClusterSpan, LeafSpan, LodDetail, MeshBuffers, TreeMesh};
pub use meta::{TREE_META, meta_choices};
pub use options::{
    BarkOptions, BarkUvMode, Billboard, BranchOptions, GrowthForce, LeafOptions, MAX_LEVELS,
    OptionsError, PerLevel, TreeOptions, TreeType, TrellisForce, TrellisOptions,
};
pub use part::{BranchGrouping, MeshPart, PartMesh};
pub use procgena_core::placement::{Footprints, Mask, Placement, Rest};
pub use procgena_core::recipe::RecipeFileError;
pub use procgena_core::{AddressPrefix, ChildKey, CopyAddress, FlatGround, Ground, HeightGrid};
pub use procgena_fruit;
pub use recipes::{EZ_TREE_KEYS, TreeRecipe};
pub use rig::{Joint, MAX_RIG_JOINTS, MeshSkin, Rig, RigError, RigOptions, SkinWeights};
pub use skeleton::{Attachment, Section, Skeleton, SkeletonBranch, SkeletonLeaf};
pub use tree::Tree;
pub use trellis::{TrellisPull, TrellisWire};
pub use wind::{WIND_WESL, WindParams};
