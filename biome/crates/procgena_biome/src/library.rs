//! The recipe kinds an Ecotope or Biome names, and the library this crate
//! reads its own built-in recipes through.

use std::sync::LazyLock;

use procgena_core::library::{ASSETS_ENV, Library, assets_dir};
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

/// Registers `P` in `library` unless its kind is already there.
fn add<P: Recipe>(library: &mut Library) {
    if !library.kinds().any(|kind| kind == P::KIND) {
        library.register::<P>();
    }
}

/// The library that the Ecotopes and Biomes built into this crate are read
/// through, so the recipes their files name are found: the built-in
/// recipes of every kind [`register`] adds, and of Biomes, and no project.
///
/// It reads the folder of built-in assets, [`assets_dir`], the first time
/// it is used. It is a temporary shortcut while built-in recipes still live
/// in code, to be removed with the code catalogues. Code outside this crate
/// passes its own library instead.
///
/// # Panics
///
/// If the folder of built-in assets can't be read, or isn't one: the
/// message names the folder, and says to set `PROCGENA_ASSETS` to the
/// `assets` folder of a procgena checkout.
pub(crate) fn builtin() -> &'static Library {
    static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
        let mut library = Library::new();
        register(&mut library);
        library.register::<crate::BiomeFile>();
        let assets = assets_dir();
        if let Err(error) = library.load_assets(&assets) {
            panic!(
                "can't read the built-in assets folder {}: {error}. Set {ASSETS_ENV} to the \
                 `assets` folder of a procgena checkout",
                assets.display()
            );
        }
        library
    });
    &LIBRARY
}
