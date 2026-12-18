//! The recipe kinds an Ecotope or Biome names.

use procgena_core::library::Library;
use procgena_core::recipe::Recipe;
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
/// A kind `library` already has is left as it is, so this can be called on
/// a library that some of these kinds were registered in already, or
/// called twice.
pub fn register(library: &mut Library) -> &mut Library {
    add::<TerrainRecipe>(library);
    add::<EcotopeRecipe>(library);
    add::<FloraRecipe>(library);
    add::<PlantRecipe>(library);
    add::<StoneRecipe>(library);
    add::<DeadwoodRecipe>(library);
    add::<MushroomRecipe>(library);
    library
}

/// A library of every kind [`register`] adds, and of Biomes, with the
/// built-in recipes of the assets folder, for the unit tests.
///
/// # Panics
///
/// If the assets folder can't be read.
#[cfg(test)]
pub(crate) fn test_library() -> &'static Library {
    static LIBRARY: std::sync::LazyLock<Library> = std::sync::LazyLock::new(|| {
        let mut library = Library::new();
        register(&mut library).register::<crate::BiomeFile>();
        library
            .load_assets(&procgena_core::library::assets_dir())
            .expect("the assets folder reads");
        library
    });
    &LIBRARY
}

/// Registers `P` in `library` unless its kind is already there.
fn add<P: Recipe>(library: &mut Library) {
    if !library.kinds().any(|kind| kind == P::KIND) {
        library.register::<P>();
    }
}
