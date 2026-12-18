//! Engine-free plant specimens and the data consumed by the cover renderer.

mod bake;
mod clump;
mod cover;
pub mod detail;
mod files;
mod look;
mod recipes;
pub mod tables;
#[cfg(test)]
mod test_library;

pub use bake::{MAX_BAKE_TEXELS, PlantBake};
pub use clump::Crown;
pub use procgena_specimen::gpu::Compute;

pub use cover::CoverBuffer;
pub use files::{PlantFileError, PlantSettingsError};
pub use look::{
    CoverEntry, GroundTint, MAX_BRANCHES, MAX_PLANTS, MAX_STEMS_PER_CLUMP, MAX_STEMS_PER_PLANT,
    PlantAccent, PlantArrangement, PlantBranches, PlantParams, PlantSegment, PlantVariation, Srgb,
};
/// Why a recipe file's text could not be read, as held by
/// [`PlantFileError::File`].
pub use procgena_core::recipe::RecipeFileError;
pub use recipes::PlantRecipe;
