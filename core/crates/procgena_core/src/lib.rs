//! The engine-free rules that every procgena level shares.
//!
//! - [`hash`]: repeatable pseudo-random integers and floats from integer
//!   inputs, matching the generators' GPU shaders, and seeds derived from
//!   named seed keys.
//! - [`Rng`]: a small seeded stream of random numbers.
//! - [`ContentHash`]: a stable hash of an options type, the same in every
//!   run and on every platform. [`OptionsHash`] holds one asset's.
//! - [`WorldSeeds`]: a project's base seed ([`DEFAULT_BASE_SEED`] unless
//!   set) and the seed of one of its Worlds. [`specimen_seed`] seeds the
//!   specimens, [`sprig_root`] the twigs they share, [`region_seed`] the
//!   choices of a region and [`placement_seed`] the places of copies.
//! - [`SpecimenId`]: names one generated specimen, from its base seed, its
//!   [`PoolId`] and its slot, and gives the seed it is built from.
//! - [`Ground`]: the shape of the land things are scattered on, with its
//!   height and slope at any World position. [`FlatGround`], closures and
//!   [`HeightGrid`] are ready-made grounds.
//! - [`chain`]: how every asset kind is drawn: its game-level mesh, one
//!   coarser mesh, then an impostor, switched by size on screen and scaled
//!   by the [`Quality`] setting.
//! - [`LodRange`]: the fade bands in metres a chain step is drawn over.
//! - [`placement`]: World lattice, footprints, masks and ground contact.
//! - [`CopyAddress`]: names one placed copy anywhere in a World, and
//!   [`Address`] a part of one, through pinned [`PartStep`]s.
//! - [`choose_slot`]: which specimen of a pool a placed copy draws.
//! - [`recipe`]: named, ready-made options, and `.<kind>.yml`
//!   recipe files that name a base recipe and give only what differs.
//! - [`library`]: the [`Library`](library::Library) of built-in and
//!   project recipes, looked up by key, with the references between them;
//!   the folder of built-in assets; and searching assets in memory.
//! - [`derived`]: files made from recipes, such as previews, kept on disk
//!   under a key of everything they were made from.
//! - `ktx2`, with the feature of that name: textures compressed to BC7 or
//!   BC4 blocks and saved as KTX2 files, and read back.
//! - [`meta`]: each kind's names, parts and settings metadata, read from
//!   `<kind>.meta.yml` files, for tools that edit recipes.
//! - [`texture`]: the tiling texture sets each crate lists in its
//!   `textures.yml`, their sizes and file paths, and a catalogue of
//!   several lists.
//!
//! This crate uses no game engine. Code about one generated specimen's
//! shape belongs in `procgena_specimen`, which builds on this crate.

mod address;
pub mod chain;
mod content_hash;
pub mod derived;
mod ground;
pub mod hash;
#[cfg(feature = "ktx2")]
pub mod ktx2;
pub mod library;
mod lod;
pub mod meta;
pub mod placement;
mod quality;
pub mod recipe;
mod rng;
mod seed;
mod slot;
mod specimen_id;
pub mod texture;

pub use address::{
    Address, AddressPrefix, CellId, CopyAddress, MAX_PART_STEPS, PartStep, RegionId,
};
pub use content_hash::{ContentHash, ContentHasher, OptionsHash, content_hash};
pub use ground::{FlatGround, GRADIENT_STEP, Ground, GroundSample, GroundShape, HeightGrid};
pub use lod::{FarForm, LodRange};
pub use quality::Quality;
pub use rng::Rng;
pub use seed::{
    CHILD_KEY_MAX_LEN, ChildKey, DEFAULT_BASE_SEED, KeyError, WorldSeeds, placement_seed,
    region_seed, specimen_seed, sprig_root, world_seed,
};
pub use slot::{MAX_SLOTS, choose_slot};
pub use specimen_id::{GeneratorKind, PoolId, SpecimenId};
