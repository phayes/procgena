//! Procedural mushrooms: single mushrooms, clusters and attachments to host surfaces.
//!
//! Describe a mushroom with [`MushroomOptions`], or start from a
//! [`MushroomRecipe`] such as a fly agaric, then create a [`Mushroom`]. Its
//! cap and stem are smooth side-view outlines spun around a curved stem, so
//! it can be meshed at any [`MushroomDetail`], from closed, smooth meshes
//! for close-ups to coarse open ones.
//!
//! Each mushroom's [`game_level`](MushroomOptions::game_level) is its real
//! shape. Renderers draw a coarser mesh derived from it when the mushroom is
//! small on screen, then an impostor baked from it, as every procgena asset
//! does (see [`procgena_core::chain`]). [`Mushroom::lod_meshes`] builds the
//! two meshes. The built-in recipes are files in procgena's assets folder;
//! read them through a recipe library:
//!
//! ```
//! use procgena_core::Quality;
//! use procgena_core::chain::{DistanceChain, ViewScale};
//! use procgena_core::library::{Library, assets_dir};
//! use procgena_mushroom::{Mushroom, MushroomRecipe};
//!
//! let mut library = Library::new();
//! library.register::<MushroomRecipe>();
//! library.load_assets(&assets_dir())?;
//! let porcini = library.resolve::<MushroomRecipe>("porcini")?;
//! let mushroom = Mushroom::from_recipe(&porcini)?;
//! let chain = DistanceChain::DEFAULT;
//! let factor = DistanceChain::factor(mushroom.bounding_diameter(), ViewScale::DEFAULT);
//! let ranges = chain.ranges(factor, Quality::High);
//! for (step, mesh) in mushroom.lod_meshes() {
//!     let until = ranges[step.index()].fade_out.end;
//!     println!("{} until {until} m: {} triangles", step.name(), mesh.triangle_count());
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A recipe can also come from a `.mushroom.yml` file, which can name
//! another recipe as its `base` and give only the settings it changes. Read
//! it through a library, which finds the base. Colours start with `#`, so
//! quote them in the file:
//!
//! ```
//! use procgena_core::library::{Library, assets_dir};
//! use procgena_mushroom::{Mushroom, MushroomRecipe};
//!
//! let mut library = Library::new();
//! library.register::<MushroomRecipe>();
//! library.load_assets(&assets_dir())?;
//! let recipe = library.read::<MushroomRecipe>(
//!     "pale_porcini",
//!     "base: porcini\n\
//!      mushroom:\n  \
//!        default_seed: 7\n  \
//!        material:\n    \
//!          cap_centre: \"#c09060\"\n",
//! )?;
//! let mushroom = Mushroom::from_recipe(&recipe)?;
//! let porcini = library.resolve::<MushroomRecipe>("porcini")?;
//! assert_eq!(mushroom.options().size, porcini.mushroom.size);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A mushroom can also be a group: with [`ClusterOptions::stems`] above 1,
//! several mushrooms of one species grow together in a tuft, a row or a
//! fairy ring. Ecotopes place these groups on terrain. [`AttachedMushrooms::on`]
//! grows them on another generator's [`procgena_specimen::Specimen`], such
//! as a rock. It returns a list of
//! placed copies of a few different [`MushroomBody`] meshes, so a renderer
//! can mesh each one once and draw it many times.
//!
//! With the `export-obj` and `export-gltf` features, [`export`] writes
//! meshes as files for 3D tools.
//!
//! All lengths are in metres, Y is up, and a mushroom stands on the ground
//! at the origin. A closed stem bottom hangs a little below it.
//!
//! Cap outline families follow Infinigen's mushroom generator (BSD-3-Clause,
//! Princeton University).

mod cluster;
mod colour;
mod detail;
#[cfg(any(feature = "export-obj", feature = "export-gltf"))]
pub mod export;
pub mod gpu;

mod attachment;
mod mesh;
mod meta;
mod mushroom;
mod options;
mod profile;
mod recipes;
mod rng;
mod shape;
mod specimen;
mod specimen_id;
#[cfg(test)]
mod test_library;
mod texture;

pub use cluster::{
    ClusterLayout, ClusterOptions, FairyRingOptions, MAX_STEMS, MAX_VARIANTS, MushroomInstance,
};
pub use colour::{linear_from_hex, srgb_to_linear};
pub use detail::{BodyShape, MushroomDetail};

pub use attachment::{AttachedMushrooms, AttachmentError, AttachmentOptions, MAX_SITES};
pub use mesh::{MeshBuffers, MushroomMesh, PartKind, PartRange, Zone};
pub use meta::{MUSHROOM_META, meta_choices};
pub use mushroom::{BodyId, Mushroom, MushroomBody};
pub use options::{
    AnnulusOptions, BulbOptions, CapOptions, MAX_GILL_LINES, MAX_LOBES, MAX_SEGMENTS, MAX_WARTS,
    MaterialOptions, MushroomOptions, OptionsError, Pattern, StemOptions, UndersideOptions,
    WartOptions,
};
pub use procgena_core::recipe::RecipeFileError;
pub use profile::{CapFamily, Profile};
pub use recipes::MushroomRecipe;
pub use shape::{AnnulusShape, Shape, Wart};
pub use specimen::specimen_from_meshes;
pub use specimen_id::GENERATOR_KIND;
pub use texture::{
    CAP_TEXTURE_SETS, STEM_TEXTURE_SETS, TextureCompression, TextureMap, TexturePart, TextureSize,
    stem_texture_average, texture_path,
};
