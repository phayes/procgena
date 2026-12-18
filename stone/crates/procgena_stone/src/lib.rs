//! # procgena_stone
//!
//! Generate repeatable rock shapes and triangle meshes from a seed and settings.
//! This crate is a Rust port of
//! [Unity-Procedural-Rock-Generation](https://github.com/przemyslawzaworski/Unity-Procedural-Rock-Generation).
//!
//! Create a [`Stone`] for a mesh in metres, ready to use in your application.
//! Choose a [`Mesher`] and a game-level [`StoneDetail`] (a named detail or
//! your own) to balance surface detail and generation cost. Each rock also
//! gets a coarser lower mesh, derived from its game level, for renderers to
//! draw when it is small on screen.
//! For direct shape queries, use [`StoneField`]: its values are negative inside
//! the rock, zero on the surface, and positive outside. Field coordinates use a
//! unit-width cube, before the world scale is applied.
//!
//! Start from a [`StoneRecipe`], or from a `.stone.yml` file that names a
//! recipe as its `base` and gives only the settings it changes. The
//! built-in recipes are files in procgena's assets folder; read through a
//! recipe library, which finds the base:
//!
//! ```
//! use procgena_core::library::{Library, assets_dir};
//! use procgena_stone::{Stone, StoneRecipe};
//!
//! let mut library = Library::new();
//! library.register::<StoneRecipe>();
//! library.load_assets(&assets_dir())?;
//! let recipe = library.read::<StoneRecipe>(
//!     "small_boulder",
//!     "base: boulder\n\
//!      stone:\n  \
//!        default_seed: 7\n  \
//!        mesh:\n    \
//!          game_level: { resolution: 32, texture_size: 1k }\n",
//! )?;
//! let stone = Stone::from_recipe(&recipe)?;
//! let mesh = stone.mesh();
//! assert!(mesh.triangle_count() > 0);
//! assert_eq!(mesh.positions.len(), mesh.normals.len());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`STONE_META`] describes every setting for tools that edit recipes: its
//! label, description, range and when it applies.
//!
//! Generation requires a compute adapter. Use [`Stone::with_compute`] to share a device
//! with a renderer. [`Stone::new`] uses a shared headless device.
//!
//! Enable an optional Cargo feature to turn meshes into 3D file contents:
//!
//! - `export-obj`: OBJ geometry and a companion MTL material description.
//! - `export-gltf`: a glTF scene (`.gltf` plus `.bin`) or binary GLB (`.glb`).
//!
//! Export functions return strings or bytes for your application to save. Images
//! are optional and must be supplied separately; glTF can also embed them.
//!
//! With `export-gltf` enabled, create GLB bytes containing a rock's
//! game-level and lower meshes:
//!
//! ```
//! # #[cfg(feature = "export-gltf")]
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! use procgena_stone::export::gltf::{GltfOptions, to_glb};
//! use procgena_stone::{Stone, StoneDetail, StoneOptions};
//!
//! let mut options = StoneOptions::default();
//! options.mesh.game_level = StoneDetail::LOW;
//! let stone = Stone::new(options)?;
//! let meshes: Vec<_> = stone.levels().map(|(_, _, mesh)| mesh.clone()).to_vec();
//! let glb = to_glb(&meshes, stone.options(), &GltfOptions::default())?;
//! assert_eq!(&glb[..4], b"glTF");
//! # Ok(())
//! # }
//! # #[cfg(not(feature = "export-gltf"))]
//! # fn main() {}
//! ```
//!
//! The example above creates bytes in memory. Each mesh is included as a
//! scene node; the receiving tool must select which one to show.
//!
//! To write sample OBJ, MTL, and GLB files to `target/procgena_stone_export` in this
//! workspace, run:
//!
//! ```text
//! cargo run -p procgena_stone --example export --features export-obj,export-gltf
//! ```

mod content;
mod detail;
#[cfg(any(feature = "export-obj", feature = "export-gltf"))]
pub mod export;
mod field;
pub mod gpu;
#[cfg(test)]
mod grid;
mod material;
mod mesh;
mod meta;
mod noise;
mod options;
#[cfg(test)]
mod parallel;
mod placement;
mod recipes;
pub mod shaders;
mod stone;
#[cfg(test)]
mod test_library;

pub use content::STONE_KIND;
pub use detail::StoneDetail;
pub use field::{CarveSet, CarveSphere, StoneField};
pub use material::{
    ImageMap, TEXTURE_SETS, TextureCompression, TextureMap, TextureSize, image_path, texture_path,
};
pub use mesh::{StoneMesh, mesh_field};
pub use meta::{STONE_META, meta_choices};
pub use options::{
    CarveOptions, MAX_CARVE_STEPS, MAX_OCTAVES, MAX_RESOLUTION, MIN_RESOLUTION, MaterialOptions,
    MeshOptions, Mesher, OptionsError, PlacementOptions, StoneOptions, SurfaceOptions,
};
pub use placement::StonePlacement;
pub use procgena_core::placement::{Mask, Placement, Rest};
pub use procgena_core::recipe::RecipeFileError;
pub use procgena_core::{
    ContentHash, FlatGround, Ground, HeightGrid, OptionsHash, PoolId, SpecimenId, content_hash,
};
pub use recipes::StoneRecipe;
pub use stone::Stone;
