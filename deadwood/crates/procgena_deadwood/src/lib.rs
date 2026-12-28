//! Procedural dead wood: fallen logs, fallen branches, sticks and stumps,
//! resting on the ground, meshed at a chosen detail.
//!
//! Describe a piece with [`DeadwoodOptions`], or start from a
//! [`DeadwoodRecipe`] such as a log blown down by wind, then create a
//! [`Piece`]. Each stem is a smooth outline swept along a curved centre
//! line, so it can be meshed at any [`DeadwoodDetail`], from close-ups with
//! splintered breaks down to a few dozen triangles. Its ends can be sawn,
//! cut with a chainsaw or an axe, snapped, or a natural tapering tip.
//!
//! One setting, [`DeadwoodOptions::decay`], ages the wood through the five
//! decay classes foresters use to describe how far fallen wood has rotted.
//! It runs from fresh wood resting on its stubs, through peeling bark and
//! lost twigs, to a soft, flattened mound sinking into the ground. Most
//! effects of decay also have their own setting that overrides it.
//!
//! The built-in recipes are files in procgena's assets folder; read them
//! through a recipe library:
//!
//! ```
//! use procgena_core::library::{Library, assets_dir};
//! use procgena_deadwood::{DeadwoodRecipe, Piece};
//!
//! let mut library = Library::new();
//! library.register::<DeadwoodRecipe>();
//! library.load_assets(&assets_dir())?;
//! let recipe = library.resolve::<DeadwoodRecipe>("windthrow_log")?;
//! let log = Piece::from_recipe(&recipe)?;
//! for (step, mesh) in log.lod_meshes() {
//!     println!("{}: {} triangles", step.name(), mesh.triangle_count());
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A `.deadwood.yml` file can name another recipe as its `base` and give
//! only the settings it changes. Read it through a library, which finds the
//! base:
//!
//! ```
//! use procgena_core::library::{Library, assets_dir};
//! use procgena_deadwood::{DeadwoodRecipe, Piece};
//!
//! let mut library = Library::new();
//! library.register::<DeadwoodRecipe>();
//! library.load_assets(&assets_dir())?;
//! let recipe = library.read::<DeadwoodRecipe>(
//!     "short_mossy_log",
//!     "base: mossy_log\n\
//!      deadwood:\n  \
//!        default_seed: 7\n  \
//!        length: 2.0\n  \
//!        ends:\n    \
//!          tip: { kind: axe, angle: 45 }\n",
//! )?;
//! let log = Piece::from_recipe(&recipe)?;
//! assert!(log.mesh().triangle_count() > 0);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`LeafOptions`] grows leafy shoots, ferns or shelf fungi out of the main
//! stem, as modelled shoots or see-through picture cards that a renderer
//! textures.
//!
//! A piece's [`game_level`](DeadwoodOptions::game_level) is its real
//! shape, drawn near the camera. Small on screen, renderers draw a coarser
//! mesh derived from it, then an impostor (a baked picture), following the
//! shared [`procgena_core::chain::DistanceChain`]. [`DeadwoodDetail::lod`]
//! gives both meshes' details, and [`Piece::lod_meshes`] builds them.
//!
//! Pieces rest on flat ground at `y = 0`, with Y up. Logs and branches turn
//! onto a stable resting side, as if dropped; see [`RestingPose`]. Stumps
//! stand upright with their roots and base below the ground. A piece's
//! [`Piece::specimen`] lets other generators, such as moss from
//! `procgena_clump`, grow on it.
//!
//! Ground distribution belongs to Ecotope point layers.
//!
//! With the `export-obj` and `export-gltf` features, [`export`] writes
//! meshes as files for 3D tools.
//!
//! All lengths are in metres.
//!
//! Snapped breaks and hollows follow ideas from Infinigen's deformed trees
//! (BSD-3-Clause, Princeton University). The search for a resting side
//! follows `procgena_stone`'s placement.

#[cfg(test)]
mod build;
mod colour;
mod content_hash;
mod curve;
mod decay;
mod detail;
#[cfg(any(feature = "export-obj", feature = "export-gltf"))]
pub mod export;
pub mod gpu;
mod leaves;
mod limb;
mod mesh;
mod meta;
mod options;
mod piece;
mod recipes;
mod rng;
mod seed_keys;
pub use procgena_core::{FlatGround, Ground, HeightGrid};
mod settle;
mod specimen;
pub mod surface;
#[cfg(test)]
mod test_library;
mod texture;

pub use colour::{linear_from_hex, srgb_to_linear};
pub use content_hash::DEADWOOD_KIND;
pub use detail::{DETAIL_REFERENCE_SIZE, DeadwoodDetail, DeadwoodLod, detail_size};
pub use limb::SizeClass;
pub use mesh::{BillboardVertex, DeadwoodMesh, MeshBuffers, PartRange, Ribbons, Zone};
pub use meta::{DEADWOOD_META, meta_choices};
pub use options::{
    BarkOptions, BranchingOptions, DeadwoodOptions, EndKind, EndsOptions, HollowOptions,
    LeafOptions, MAX_CHILDREN, MAX_DECAY, MAX_END_SHARE, MAX_LEVELS, MAX_LOBES, MAX_ROOTS,
    MAX_SEGMENTS, MAX_SPLINTERS, MAX_SPRAY_CARDS, MAX_SPRAYS_PER_METRE, MAX_STUBS_PER_METRE,
    MaterialOptions, OptionsError, PieceKind, RootOptions, SettleOptions, ShapeOptions,
    StubOptions,
};
pub use piece::Piece;
pub use procgena_core::recipe::RecipeFileError;
pub use recipes::DeadwoodRecipe;
pub use settle::RestingPose;
pub use specimen::specimen_from_meshes;
pub use texture::{
    BARK_TEXTURE_SETS, END_TEXTURE_SETS, LEAF_TEXTURE_SETS, LeafMap, TextureCompression,
    TextureMap, TextureSize, bark_texture_path, end_texture_path, leaf_texture_path,
};
