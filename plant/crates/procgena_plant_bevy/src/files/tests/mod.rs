use bevy::MinimalPlugins;
use bevy::asset::{AssetPlugin, AssetServer, Assets, Handle};

use super::*;

#[test]
fn every_recipe_is_shipped_as_an_embedded_file_that_is_the_recipe() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<PlantRecipeAsset>()
        .init_asset::<CoverAsset>()
        .add_plugins(PlantFilePlugin);
    let (plants, covers): (Vec<Handle<PlantRecipeAsset>>, Vec<Handle<CoverAsset>>) = {
        let server = app.world().resource::<AssetServer>();
        let plants = PlantRecipe::all()
            .map(|recipe| {
                server.load(format!(
                    "embedded://procgena_plant/plants/{}.plant.yml",
                    recipe.key
                ))
            })
            .collect();
        let covers = CompiledCover::all()
            .map(|recipe| {
                server.load(format!(
                    "embedded://procgena_plant/ecotopes/{}.ecotope.yml",
                    recipe.key
                ))
            })
            .collect();
        (plants, covers)
    };
    let loaded = |app: &App| {
        let plant_assets = app.world().resource::<Assets<PlantRecipeAsset>>();
        let cover_assets = app.world().resource::<Assets<CoverAsset>>();
        plants
            .iter()
            .all(|handle| plant_assets.get(handle).is_some())
            && covers
                .iter()
                .all(|handle| cover_assets.get(handle).is_some())
    };
    for _ in 0..500 {
        app.update();
        if loaded(&app) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    // A loaded file's key is its file name, and it keeps its group.
    let plant_assets = app.world().resource::<Assets<PlantRecipeAsset>>();
    for (recipe, handle) in PlantRecipe::all().zip(&plants) {
        let loaded = plant_assets
            .get(handle)
            .unwrap_or_else(|| panic!("{} did not load", recipe.key));
        assert_eq!(&loaded.0, recipe, "{}", recipe.key);
    }
    let cover_assets = app.world().resource::<Assets<CoverAsset>>();
    for (recipe, handle) in CompiledCover::all().zip(&covers) {
        let loaded = cover_assets
            .get(handle)
            .unwrap_or_else(|| panic!("{} did not load", recipe.key));
        assert_eq!(&loaded.0, recipe, "{}", recipe.key);
    }
}
