//! The recipe kinds an Ecotope or Biome names, and the library this crate
//! reads its own built-in recipes through.

use std::sync::LazyLock;

use procgena_core::library::Library;
use procgena_deadwood::DeadwoodRecipe;
use procgena_flora::FloraRecipe;
use procgena_mushroom::MushroomRecipe;
use procgena_plant::PlantRecipe;
use procgena_stone::StoneRecipe;
use procgena_terrain::TerrainRecipe;

use crate::EcotopeRecipe;

/// Registers in `library` every recipe kind an Ecotope or a Biome can name:
/// Terrain, Ecotopes, and the assets an Ecotope entry places (flora,
/// plants, stones, dead wood and mushrooms). It doesn't register Biomes.
///
/// # Panics
///
/// Panics if `library` already has one of these kinds.
pub fn register(library: &mut Library) -> &mut Library {
    library
        .register::<TerrainRecipe>()
        .register::<EcotopeRecipe>()
        .register::<FloraRecipe>()
        .register::<PlantRecipe>()
        .register::<StoneRecipe>()
        .register::<DeadwoodRecipe>()
        .register::<MushroomRecipe>()
}

/// The library that the Biomes built into this crate, and Biome settings
/// read without a library, look up the recipes they name in: the built-in
/// recipes of every kind [`register`] adds, and no project.
///
/// It is a temporary shortcut while built-in recipes still live in code,
/// to be removed with the code catalogues. Code outside this crate passes
/// its own library instead.
pub(crate) fn builtin() -> &'static Library {
    static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
        let mut library = Library::new();
        register(&mut library);
        library
    });
    &LIBRARY
}
